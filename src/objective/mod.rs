//! Lightweight drive objective: road waypoint + arrival cycle.
//!
//! Called from: `src/main.rs` via `ObjectivePlugin`.
//! Why new module: spans map roads, world marker, and HUD copy — not owned by
//! `hud` (display-only) or `vehicle` (physics/camera).
//! User: P0 game loop (waypoint · distance · time).

use bevy::prelude::*;

use crate::osm::parse::MapFeature;
use crate::osm::roads::{collect_road_polylines, pick_waypoint};
use crate::osm::{chunk_size_m, generate_chunk, MapData};
use crate::ui_font::UiFonts;
use crate::vehicle::PlayerCar;
use crate::world::{MapDataResource, ProcStream, TerrainSeed};

const ARRIVE_M: f32 = 14.0;
const WP_MIN_M: f32 = 90.0;
const WP_MAX_M: f32 = 260.0;
const FLASH_S: f32 = 2.2;
const PATH_CHUNK_RADIUS: i32 = 2;

pub struct ObjectivePlugin;

impl Plugin for ObjectivePlugin {
    fn build(&self, app: &mut App) {
        app.add_systems(
            Startup,
            (setup_objective, setup_objective_hud)
                .chain()
                .after(crate::vehicle::spawn_vehicle),
        )
        .add_systems(
            Update,
            (tick_objective, sync_waypoint_marker, update_objective_hud).chain(),
        );
    }
}

#[derive(Resource, Debug, Clone)]
pub struct Objective {
    pub target: Vec2,
    pub elapsed_s: f32,
    pub reached: u32,
    /// Remaining "Checkpoint!" flash after an arrival.
    pub flash_s: f32,
}

#[derive(Component)]
struct WaypointMarker;

#[derive(Component)]
struct ObjectiveText;

fn setup_objective(
    mut commands: Commands,
    mut meshes: ResMut<Assets<Mesh>>,
    mut materials: ResMut<Assets<StandardMaterial>>,
    map: Res<MapDataResource>,
    stream: Option<Res<ProcStream>>,
    terrain: Res<TerrainSeed>,
) {
    let roads = roads_near(&map.0, stream.as_deref(), map.0.spawn);
    let target = pick_waypoint(&roads, map.0.spawn, WP_MIN_M, WP_MAX_M, 1)
        .or_else(|| pick_waypoint(&roads, map.0.spawn, 40.0, 400.0, 1))
        .unwrap_or(map.0.spawn + Vec2::new(80.0, 0.0));

    commands.insert_resource(Objective {
        target,
        elapsed_s: 0.0,
        reached: 0,
        flash_s: 0.0,
    });

    let y = ground_y(terrain.as_ref(), target) + 4.0;
    let mesh = meshes.add(Cylinder::new(1.1, 8.0));
    let mat = materials.add(StandardMaterial {
        base_color: Color::srgb(1.0, 0.45, 0.12),
        emissive: LinearRgba::new(6.0, 2.0, 0.4, 1.0),
        unlit: true,
        ..default()
    });
    commands.spawn((
        WaypointMarker,
        Mesh3d(mesh),
        MeshMaterial3d(mat),
        Transform::from_xyz(target.x, y, target.y),
        Name::new("WaypointMarker"),
    ));
}

fn setup_objective_hud(mut commands: Commands, fonts: Res<UiFonts>) {
    commands.spawn((
        Text::new("Target · —"),
        fonts.text_bold(18.0),
        TextColor(Color::srgba(1.0, 0.85, 0.45, 0.95)),
        Node {
            position_type: PositionType::Absolute,
            left: Val::Px(16.0),
            top: Val::Px(16.0),
            ..default()
        },
        ObjectiveText,
        Name::new("ObjectiveHud"),
    ));
}

fn tick_objective(
    time: Res<Time>,
    map: Res<MapDataResource>,
    stream: Option<Res<ProcStream>>,
    mut objective: ResMut<Objective>,
    car: Query<&Transform, With<PlayerCar>>,
) {
    let Ok(tf) = car.get_single() else {
        return;
    };
    let dt = time.delta_secs();
    objective.flash_s = (objective.flash_s - dt).max(0.0);
    objective.elapsed_s += dt;

    let pos = Vec2::new(tf.translation.x, tf.translation.z);
    if pos.distance(objective.target) > ARRIVE_M {
        return;
    }

    let roads = roads_near(&map.0, stream.as_deref(), pos);
    let salt = objective.reached as u64 + 2 + (pos.x as i32).unsigned_abs() as u64;
    let next = pick_waypoint(&roads, pos, WP_MIN_M, WP_MAX_M, salt)
        .or_else(|| pick_waypoint(&roads, pos, 50.0, 420.0, salt))
        .unwrap_or(pos + Vec2::new(100.0, 40.0));

    objective.reached += 1;
    objective.elapsed_s = 0.0;
    objective.flash_s = FLASH_S;
    objective.target = next;
}

fn sync_waypoint_marker(
    objective: Res<Objective>,
    terrain: Res<TerrainSeed>,
    mut q: Query<&mut Transform, With<WaypointMarker>>,
    mut last: Local<Option<Vec2>>,
) {
    if *last == Some(objective.target) {
        return;
    }
    *last = Some(objective.target);
    let Ok(mut tf) = q.get_single_mut() else {
        return;
    };
    let y = ground_y(terrain.as_ref(), objective.target) + 4.0;
    tf.translation = Vec3::new(objective.target.x, y, objective.target.y);
}

fn update_objective_hud(
    objective: Res<Objective>,
    car: Query<&Transform, With<PlayerCar>>,
    mut q: Query<&mut Text, With<ObjectiveText>>,
) {
    let Ok(mut text) = q.get_single_mut() else {
        return;
    };
    let Ok(tf) = car.get_single() else {
        return;
    };
    let pos = Vec2::new(tf.translation.x, tf.translation.z);
    let dist = pos.distance(objective.target);
    let line = format_objective_line(
        objective.reached,
        dist,
        objective.elapsed_s,
        objective.flash_s > 0.0,
    );
    if text.0 != line {
        text.0 = line;
    }
}

fn ground_y(terrain: &TerrainSeed, p: Vec2) -> f32 {
    terrain
        .0
        .map(|s| crate::osm::height_at(s, p.x, p.y))
        .unwrap_or(0.0)
}

fn roads_near(map: &MapData, stream: Option<&ProcStream>, origin: Vec2) -> Vec<Vec<Vec2>> {
    if let Some(stream) = stream {
        let cs = chunk_size_m();
        let pcx = (origin.x / cs).floor() as i32;
        let pcz = (origin.y / cs).floor() as i32;
        let mut features: Vec<MapFeature> = Vec::new();
        for cz in (pcz - PATH_CHUNK_RADIUS)..=(pcz + PATH_CHUNK_RADIUS) {
            for cx in (pcx - PATH_CHUNK_RADIUS)..=(pcx + PATH_CHUNK_RADIUS) {
                features.extend(generate_chunk(stream.seed, cx, cz));
            }
        }
        collect_road_polylines(&features)
    } else {
        collect_road_polylines(&map.features)
    }
}

pub(crate) fn format_objective_line(
    reached: u32,
    dist_m: f32,
    elapsed_s: f32,
    flash: bool,
) -> String {
    if flash {
        return format!("Checkpoint! ×{reached} · next…");
    }
    let mins = (elapsed_s / 60.0).floor() as u32;
    let secs = (elapsed_s % 60.0).floor() as u32;
    format!(
        "Target · {dist:.0} m · {mins}:{secs:02} · ✓{reached}",
        dist = dist_m
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn format_objective_line_flash_and_timer() {
        assert!(format_objective_line(2, 10.0, 0.0, true).contains("Checkpoint"));
        let line = format_objective_line(0, 123.4, 65.0, false);
        assert!(line.contains("123"));
        assert!(line.contains("1:05"));
        assert!(line.contains("✓0"));
    }
}
