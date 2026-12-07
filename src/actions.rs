//! Keyboard → named game actions (no leafwing; pad/rebind later).
//!
//! Called from: every input-driven system via `ActionState`.
//! Why new module: shared across vehicle / weather / minimap / pause — not owned
//! by any one of those plugins.
//! User: GDD item 5 (input as actions).

use bevy::prelude::*;

pub struct ActionsPlugin;

impl Plugin for ActionsPlugin {
    fn build(&self, app: &mut App) {
        app.init_resource::<ActionState>()
            .add_systems(PreUpdate, collect_actions.after(bevy::input::InputSystem));
    }
}

#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
pub enum GameAction {
    Throttle,
    Brake,
    SteerLeft,
    SteerRight,
    Handbrake,
    SoftReset,
    CycleCamFwd,
    CycleCamBack,
    WeatherCycle,
    WeatherClear,
    WeatherCloudy,
    WeatherRain,
    WeatherFog,
    ToggleDayPause,
    ScrubTimeFwd,
    ScrubTimeBack,
    ScrubFast,
    DayMorning,
    DayNoon,
    DayDusk,
    DayNight,
    MinimapZoomIn,
    MinimapZoomOut,
    MinimapZoomReset,
    TogglePause,
}

#[derive(Resource, Default, Debug)]
pub struct ActionState {
    pressed: Vec<GameAction>,
    just_pressed: Vec<GameAction>,
}

impl ActionState {
    pub fn pressed(&self, action: GameAction) -> bool {
        self.pressed.contains(&action)
    }

    pub fn just_pressed(&self, action: GameAction) -> bool {
        self.just_pressed.contains(&action)
    }
}

fn collect_actions(keys: Res<ButtonInput<KeyCode>>, mut state: ResMut<ActionState>) {
    let mut pressed = Vec::with_capacity(16);
    let mut just = Vec::with_capacity(8);

    let shift = keys.pressed(KeyCode::ShiftLeft) || keys.pressed(KeyCode::ShiftRight);
    if shift {
        pressed.push(GameAction::ScrubFast);
    }

    press(
        &keys,
        &mut pressed,
        &[
            (KeyCode::KeyW, GameAction::Throttle),
            (KeyCode::ArrowUp, GameAction::Throttle),
            (KeyCode::KeyS, GameAction::Brake),
            (KeyCode::ArrowDown, GameAction::Brake),
            (KeyCode::KeyA, GameAction::SteerLeft),
            (KeyCode::ArrowLeft, GameAction::SteerLeft),
            (KeyCode::KeyD, GameAction::SteerRight),
            (KeyCode::ArrowRight, GameAction::SteerRight),
            (KeyCode::Space, GameAction::Handbrake),
            (KeyCode::BracketRight, GameAction::ScrubTimeFwd),
            (KeyCode::BracketLeft, GameAction::ScrubTimeBack),
        ],
    );

    just_press(
        &keys,
        &mut just,
        &[
            (KeyCode::KeyR, GameAction::SoftReset),
            (KeyCode::KeyM, GameAction::WeatherCycle),
            (KeyCode::Digit1, GameAction::WeatherClear),
            (KeyCode::Digit2, GameAction::WeatherCloudy),
            (KeyCode::Digit3, GameAction::WeatherRain),
            (KeyCode::Digit4, GameAction::WeatherFog),
            (KeyCode::KeyN, GameAction::ToggleDayPause),
            (KeyCode::F5, GameAction::DayMorning),
            (KeyCode::F6, GameAction::DayNoon),
            (KeyCode::F7, GameAction::DayDusk),
            (KeyCode::F8, GameAction::DayNight),
            (KeyCode::Equal, GameAction::MinimapZoomIn),
            (KeyCode::NumpadAdd, GameAction::MinimapZoomIn),
            (KeyCode::BracketRight, GameAction::MinimapZoomIn),
            (KeyCode::Minus, GameAction::MinimapZoomOut),
            (KeyCode::NumpadSubtract, GameAction::MinimapZoomOut),
            (KeyCode::BracketLeft, GameAction::MinimapZoomOut),
            (KeyCode::Digit0, GameAction::MinimapZoomReset),
            (KeyCode::Numpad0, GameAction::MinimapZoomReset),
            (KeyCode::Escape, GameAction::TogglePause),
        ],
    );

    if keys.just_pressed(KeyCode::KeyC) {
        if shift {
            just.push(GameAction::CycleCamBack);
        } else {
            just.push(GameAction::CycleCamFwd);
        }
    }

    state.pressed = pressed;
    state.just_pressed = just;
}

fn press(keys: &ButtonInput<KeyCode>, out: &mut Vec<GameAction>, map: &[(KeyCode, GameAction)]) {
    for &(key, action) in map {
        if keys.pressed(key) && !out.contains(&action) {
            out.push(action);
        }
    }
}

fn just_press(
    keys: &ButtonInput<KeyCode>,
    out: &mut Vec<GameAction>,
    map: &[(KeyCode, GameAction)],
) {
    for &(key, action) in map {
        if keys.just_pressed(key) && !out.contains(&action) {
            out.push(action);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn action_state_defaults_empty() {
        let s = ActionState::default();
        assert!(!s.pressed(GameAction::Throttle));
        assert!(!s.just_pressed(GameAction::TogglePause));
    }
}
