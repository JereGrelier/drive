//! Lightweight drive objective: road waypoint + arrival cycle.
//!
//! Called from: `src/main.rs` via `ObjectivePlugin`.
//! Why new module: spans map roads, world marker, and HUD copy — not owned by
//! `hud` (display-only) or `vehicle` (physics/camera).
//! User: P0 game loop (waypoint · distance · time) + GDD compass/PB/stinger.

mod pb;

use std::time::Duration;

use bevy::audio::{AudioPlayer, Pitch, PlaybackSettings, Volume};
use bevy::prelude::*;

use crate::osm::parse::MapFeature;
use crate::osm::roads::{collect_road_polylines, pick_waypoint};
use crate::osm::{chunk_size_m, generate_chunk, MapData};
use crate::pause::{not_paused, RunIdentity};
use crate::ui_font::UiFonts;
use crate::vehicle::{CarState, PlayerCar};
use crate::world::{MapDataResource, ProcStream, TerrainSeed};
use pb::{leg_pace_s_per_100m, load_best_times, record_leg, save_best_times, BestTimes};

const ARRIVE_M: f32 = 14.0;
const WP_MIN_M: f32 = 90.0;
const WP_MAX_M: f32 = 260.0;
const FLASH_S: f32 = 2.2;
const PATH_CHUNK_RADIUS: i32 = 2;
const STINGER_HZ: f32 = 880.0;
const STINGER_VOL: f32 = 0.28;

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
            (
                tick_objective,
                sync_waypoint_marker,
                update_objective_hud,
                update_compass_glyph,
                play_checkpoint_stinger,
            )
                .chain()
                .run_if(not_paused),
        );
    }
}

#[derive(Resource, Debug, Clone)]
pub struct Objective {
    pub target: Vec2,
    /// Crow-flies meters to current target (for pace PB).
    pub leg_dist_m: f32,
    pub elapsed_s: f32,
    pub reached: u32,
    /// Remaining "Checkpoint!" flash after an arrival.
    pub flash_s: f32,
    /// Best pace (seconds / 100 m) for this run identity.
    pub best_pace: Option<f32>,
    /// True while flash shows a newly beaten PB.
    pub new_pb: bool,
}

#[derive(Resource, Default)]
struct PendingCheckpointStinger(bool);

#[derive(Component)]
struct WaypointMarker;

#[derive(Component)]
struct WaypointOrb;

#[derive(Component)]
struct ObjectiveText;

#[derive(Component)]
struct CompassNeedle;

fn setup_objective(
    mut commands: Commands,
    mut meshes: ResMut<Assets<Mesh>>,
    mut materials: ResMut<Assets<StandardMaterial>>,
    map: Res<MapDataResource>,
    stream: Option<Res<ProcStream>>,
    terrain: Res<TerrainSeed>,
    identity: Res<RunIdentity>,
) {
    let roads = roads_near(&map.0, stream.as_deref(), map.0.spawn);
    let target = pick_waypoint(&roads, map.0.spawn, WP_MIN_M, WP_MAX_M, 1)
        .or_else(|| pick_waypoint(&roads, map.0.spawn, 40.0, 400.0, 1))
        .unwrap_or(map.0.spawn + Vec2::new(80.0, 0.0));

    let times = load_best_times();
    let best_s = times.get(&identity.pb_key);

    let leg_dist_m = map.0.spawn.distance(target).max(1.0);
    commands.insert_resource(Objective {
        target,
        leg_dist_m,
        elapsed_s: 0.0,
        reached: 0,
        flash_s: 0.0,
        best_pace: best_s,
        new_pb: false,
    });
    commands.insert_resource(PendingCheckpointStinger(false));
    commands.insert_resource(times);

    let y = ground_y(terrain.as_ref(), target) + 2.2;
    let pole = meshes.add(Cylinder::new(0.18, 5.5));
    let orb = meshes.add(Sphere::new(1.15));
    let tip = meshes.add(Cone::new(0.85, 1.6));
    let mat = materials.add(StandardMaterial {
        base_color: Color::srgb(1.0, 0.42, 0.1),
        emissive: LinearRgba::new(8.0, 2.4, 0.35, 1.0),
        unlit: true,
        ..default()
    });
    let orb_mat = materials.add(StandardMaterial {
        base_color: Color::srgb(1.0, 0.55, 0.15),
        emissive: LinearRgba::new(12.0, 4.0, 0.6, 1.0),
        unlit: true,
        ..default()
    });

    commands
        .spawn((
            WaypointMarker,
            Transform::from_xyz(target.x, y, target.y),
            Visibility::default(),
            Name::new("WaypointMarker"),
        ))
        .with_children(|root| {
            root.spawn((
                Mesh3d(pole),
                MeshMaterial3d(mat.clone()),
                Transform::from_xyz(0.0, 2.75, 0.0),
                Name::new("BeaconPole"),
            ));
            root.spawn((
                WaypointOrb,
                Mesh3d(orb),
                MeshMaterial3d(orb_mat),
                Transform::from_xyz(0.0, 6.2, 0.0),
                Name::new("BeaconOrb"),
            ));
            root.spawn((
                Mesh3d(tip),
                MeshMaterial3d(mat),
                Transform::from_xyz(0.0, 7.6, 0.0),
                Name::new("BeaconTip"),
            ));
        });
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

    // 8-way label (Noto lacks ▲; UI Transform rotation is unreliable for Text).
    commands.spawn((
        Text::new("N"),
        fonts.text_bold(36.0),
        TextColor(Color::srgba(1.0, 0.5, 0.1, 0.98)),
        Node {
            position_type: PositionType::Absolute,
            left: Val::Percent(50.0),
            top: Val::Px(56.0),
            margin: UiRect::left(Val::Px(-28.0)),
            width: Val::Px(56.0),
            justify_content: JustifyContent::Center,
            ..default()
        },
        CompassNeedle,
        Name::new("CompassNeedle"),
    ));
}

#[allow(clippy::too_many_arguments)]
fn tick_objective(
    time: Res<Time>,
    map: Res<MapDataResource>,
    stream: Option<Res<ProcStream>>,
    identity: Res<RunIdentity>,
    mut objective: ResMut<Objective>,
    mut times: ResMut<BestTimes>,
    mut stinger: ResMut<PendingCheckpointStinger>,
    car: Query<&Transform, With<PlayerCar>>,
) {
    let Ok(tf) = car.get_single() else {
        return;
    };
    let dt = time.delta_secs();
    objective.flash_s = (objective.flash_s - dt).max(0.0);
    if objective.flash_s <= 0.0 {
        objective.new_pb = false;
    }
    objective.elapsed_s += dt;

    let pos = Vec2::new(tf.translation.x, tf.translation.z);
    if pos.distance(objective.target) > ARRIVE_M {
        return;
    }

    let pace = leg_pace_s_per_100m(objective.elapsed_s, objective.leg_dist_m);
    let (new_best, beat) = record_leg(&mut times, &identity.pb_key, pace);
    if beat {
        if let Err(err) = save_best_times(&times) {
            eprintln!("failed to save drive_pb.json: {err}");
        } else {
            objective.best_pace = Some(new_best);
            objective.new_pb = true;
        }
    }

    let roads = roads_near(&map.0, stream.as_deref(), pos);
    let salt = objective.reached as u64 + 2 + (pos.x as i32).unsigned_abs() as u64;
    let next = pick_waypoint(&roads, pos, WP_MIN_M, WP_MAX_M, salt)
        .or_else(|| pick_waypoint(&roads, pos, 50.0, 420.0, salt))
        .unwrap_or(pos + Vec2::new(100.0, 40.0));

    objective.reached += 1;
    objective.elapsed_s = 0.0;
    objective.flash_s = FLASH_S;
    objective.leg_dist_m = pos.distance(next).max(1.0);
    objective.target = next;
    stinger.0 = true;
}

fn sync_waypoint_marker(
    time: Res<Time>,
    objective: Res<Objective>,
    terrain: Res<TerrainSeed>,
    mut q: Query<&mut Transform, (With<WaypointMarker>, Without<WaypointOrb>)>,
    mut orb: Query<&mut Transform, (With<WaypointOrb>, Without<WaypointMarker>)>,
    mut last: Local<Option<Vec2>>,
) {
    if *last != Some(objective.target) {
        *last = Some(objective.target);
        if let Ok(mut tf) = q.get_single_mut() {
            let y = ground_y(terrain.as_ref(), objective.target) + 2.2;
            tf.translation = Vec3::new(objective.target.x, y, objective.target.y);
        }
    }
    // Soft bob on the emissive orb.
    if let Ok(mut tf) = orb.get_single_mut() {
        let bob = (time.elapsed_secs() * 2.4).sin() * 0.25;
        tf.translation.y = 6.2 + bob;
    }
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
        objective.best_pace,
        objective.flash_s > 0.0,
        objective.new_pb,
    );
    if text.0 != line {
        text.0 = line;
    }
}

fn update_compass_glyph(
    objective: Res<Objective>,
    car: Query<(&Transform, &CarState), With<PlayerCar>>,
    mut needle: Query<&mut Text, With<CompassNeedle>>,
) {
    let Ok(mut text) = needle.get_single_mut() else {
        return;
    };
    let Ok((car_tf, state)) = car.get_single() else {
        return;
    };
    let pos = Vec2::new(car_tf.translation.x, car_tf.translation.z);
    let relative = compass_relative_rad(pos, objective.target, state.yaw);
    let glyph = compass_glyph(relative).to_string();
    if text.0 != glyph {
        text.0 = glyph;
    }
}

fn play_checkpoint_stinger(
    mut pending: ResMut<PendingCheckpointStinger>,
    mut pitches: ResMut<Assets<Pitch>>,
    mut commands: Commands,
) {
    if !pending.0 {
        return;
    }
    pending.0 = false;
    let handle = pitches.add(Pitch::new(STINGER_HZ, Duration::from_secs_f32(0.14)));
    commands.spawn((
        AudioPlayer(handle),
        PlaybackSettings::DESPAWN.with_volume(Volume::new(STINGER_VOL)),
        Name::new("CheckpointStinger"),
    ));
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
    best_pace: Option<f32>,
    flash: bool,
    new_pb: bool,
) -> String {
    if flash {
        if new_pb {
            return format!("New PB! x{reached} · next…");
        }
        return format!("Checkpoint! x{reached} · next…");
    }
    let mins = (elapsed_s / 60.0).floor() as u32;
    let secs = (elapsed_s % 60.0).floor() as u32;
    let pb = match best_pace {
        Some(b) => format!(" · PB {b:.1}s/100m"),
        None => String::new(),
    };
    format!(
        "Target · {dist:.0} m · {mins}:{secs:02}{pb} · x{reached}",
        dist = dist_m
    )
}

pub(crate) fn compass_relative_rad(from: Vec2, target: Vec2, yaw: f32) -> f32 {
    let to = target - from;
    let bearing = to.x.atan2(to.y);
    bearing - yaw
}

/// Screen-up = car forward. ASCII labels so Noto never tofu.
pub(crate) fn compass_glyph(relative_rad: f32) -> &'static str {
    use std::f32::consts::TAU;
    let oct = ((relative_rad.rem_euclid(TAU) / TAU) * 8.0).round() as i32 % 8;
    ["N", "NE", "E", "SE", "S", "SW", "W", "NW"][oct as usize]
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn format_objective_line_flash_and_timer() {
        assert!(format_objective_line(2, 10.0, 0.0, None, true, false).contains("Checkpoint"));
        assert!(format_objective_line(2, 10.0, 0.0, Some(12.0), true, true).contains("New PB"));
        let line = format_objective_line(0, 123.4, 65.0, Some(42.0), false, false);
        assert!(line.contains("123"));
        assert!(line.contains("1:05"));
        assert!(line.contains("PB 42.0s/100m"));
        assert!(line.contains("x0"));
    }

    #[test]
    fn compass_relative_faces_target_ahead() {
        // Car at origin facing +Z (yaw 0); target on +Z → relative ~0.
        let r = compass_relative_rad(Vec2::ZERO, Vec2::new(0.0, 10.0), 0.0);
        assert!(r.abs() < 1e-4);
        // Target on +X → roughly +π/2 relative when yaw 0.
        let r = compass_relative_rad(Vec2::ZERO, Vec2::new(10.0, 0.0), 0.0);
        assert!((r - std::f32::consts::FRAC_PI_2).abs() < 1e-4);
    }

    #[test]
    fn compass_glyph_octants() {
        assert_eq!(compass_glyph(0.0), "N");
        assert_eq!(compass_glyph(std::f32::consts::FRAC_PI_2), "E");
        assert_eq!(compass_glyph(std::f32::consts::PI), "S");
    }
}
