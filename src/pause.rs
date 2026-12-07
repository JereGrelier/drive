//! Esc pause overlay with run seed / mode label.
//!
//! Called from: `main` via `PausePlugin`.
//! Why new module: pause + `RunIdentity` span HUD and gate many systems —
//! not owned by `hud` (display-only) or `actions` (input only).
//! User: GDD item 5 (pause + show seed).

use bevy::prelude::*;

use crate::actions::{ActionState, GameAction};
use crate::ui_font::UiFonts;

pub struct PausePlugin;

impl Plugin for PausePlugin {
    fn build(&self, app: &mut App) {
        app.init_resource::<GamePaused>()
            .add_systems(Startup, setup_pause_overlay)
            .add_systems(Update, (toggle_pause, sync_pause_overlay).chain());
    }
}

/// When true, drive / objective / traffic Fixed+tick systems skip.
#[derive(Resource, Default, Debug, Clone, Copy)]
pub struct GamePaused(pub bool);

pub fn not_paused(paused: Res<GamePaused>) -> bool {
    !paused.0
}

/// Stable id for PB storage + pause overlay copy.
#[derive(Resource, Clone, Debug)]
pub struct RunIdentity {
    pub label: String,
    pub pb_key: String,
}

impl Default for RunIdentity {
    fn default() -> Self {
        Self {
            label: "proc".into(),
            pb_key: "proc:default".into(),
        }
    }
}

#[derive(Component)]
struct PauseOverlayRoot;

#[derive(Component)]
struct PauseOverlayText;

fn setup_pause_overlay(mut commands: Commands, fonts: Res<UiFonts>, identity: Res<RunIdentity>) {
    commands
        .spawn((
            Node {
                position_type: PositionType::Absolute,
                left: Val::Px(0.0),
                top: Val::Px(0.0),
                width: Val::Percent(100.0),
                height: Val::Percent(100.0),
                justify_content: JustifyContent::Center,
                align_items: AlignItems::Center,
                display: Display::None,
                ..default()
            },
            BackgroundColor(Color::srgba(0.02, 0.03, 0.05, 0.55)),
            PauseOverlayRoot,
            Name::new("PauseOverlay"),
            ZIndex(100),
        ))
        .with_children(|root| {
            root.spawn((
                Text::new(pause_line(&identity)),
                fonts.text_bold(28.0),
                TextColor(Color::srgba(0.95, 0.96, 0.98, 0.98)),
                PauseOverlayText,
                Name::new("PauseOverlayText"),
            ));
        });
}

fn toggle_pause(
    actions: Res<ActionState>,
    mut paused: ResMut<GamePaused>,
    mut virtual_time: ResMut<Time<Virtual>>,
) {
    if !actions.just_pressed(GameAction::TogglePause) {
        return;
    }
    paused.0 = !paused.0;
    // Pausing Virtual also freezes Fixed/avian so Dynamic bodies don't keep sliding.
    if paused.0 {
        virtual_time.pause();
    } else {
        virtual_time.unpause();
    }
}

fn sync_pause_overlay(
    paused: Res<GamePaused>,
    identity: Res<RunIdentity>,
    mut root: Query<&mut Node, With<PauseOverlayRoot>>,
    mut text: Query<&mut Text, With<PauseOverlayText>>,
) {
    let Ok(mut node) = root.get_single_mut() else {
        return;
    };
    node.display = if paused.0 {
        Display::Flex
    } else {
        Display::None
    };
    if paused.0 {
        if let Ok(mut t) = text.get_single_mut() {
            let line = pause_line(&identity);
            if t.0 != line {
                t.0 = line;
            }
        }
    }
}

pub(crate) fn pause_line(identity: &RunIdentity) -> String {
    format!("PAUSED · {} · Esc resume", identity.label)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn pause_line_includes_label() {
        let id = RunIdentity {
            label: "seed 7".into(),
            pb_key: "proc:7".into(),
        };
        let line = pause_line(&id);
        assert!(line.contains("PAUSED"));
        assert!(line.contains("seed 7"));
        assert!(line.contains("Esc"));
    }
}
