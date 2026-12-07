//! Local best-pace (PB) persistence per run mode/seed.
//!
//! Called from: `objective` on checkpoint arrival.
//! Why submodule: pure load/save/compare kept out of tick/HUD noise.
//! User: GDD item 2 (PB persisted locally).
//! Metric: seconds per 100 m so unequal leg lengths stay comparable.

use std::collections::HashMap;
use std::fs;
use std::io;
use std::path::{Path, PathBuf};

use bevy::prelude::Resource;
use serde::{Deserialize, Serialize};

const PB_FILE: &str = "drive_pb.json";

#[derive(Resource, Debug, Clone, Default, Serialize, Deserialize)]
pub struct BestTimes {
    /// Key → best pace (seconds per 100 m).
    pub legs: HashMap<String, f32>,
}

impl BestTimes {
    pub fn get(&self, key: &str) -> Option<f32> {
        self.legs.get(key).copied()
    }
}

/// Pace in seconds per 100 m of crow-flies leg distance.
pub fn leg_pace_s_per_100m(elapsed_s: f32, dist_m: f32) -> f32 {
    let dist_m = dist_m.max(1.0);
    elapsed_s.max(0.0) / dist_m * 100.0
}

/// Record a completed leg pace. Returns `(best_after, did_beat)`.
pub fn record_leg(times: &mut BestTimes, key: &str, pace: f32) -> (f32, bool) {
    let pace = pace.max(0.0);
    match times.legs.get(key).copied() {
        Some(prev) if pace >= prev => (prev, false),
        _ => {
            times.legs.insert(key.to_string(), pace);
            (pace, true)
        }
    }
}

pub fn load_best_times() -> BestTimes {
    load_from_path(&pb_path())
}

pub fn save_best_times(times: &BestTimes) -> io::Result<()> {
    save_to_path(times, &pb_path())
}

fn pb_path() -> PathBuf {
    PathBuf::from(PB_FILE)
}

pub(crate) fn load_from_path(path: &Path) -> BestTimes {
    let Ok(bytes) = fs::read(path) else {
        return BestTimes::default();
    };
    match serde_json::from_slice(&bytes) {
        Ok(t) => t,
        Err(err) => {
            eprintln!("drive_pb.json corrupt ({err}); starting fresh PB table");
            BestTimes::default()
        }
    }
}

pub(crate) fn save_to_path(times: &BestTimes, path: &Path) -> io::Result<()> {
    let json = serde_json::to_vec_pretty(times)
        .map_err(|e| io::Error::new(io::ErrorKind::InvalidData, e))?;
    fs::write(path, json)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn pace_scales_with_distance() {
        let a = leg_pace_s_per_100m(20.0, 100.0);
        let b = leg_pace_s_per_100m(40.0, 200.0);
        assert!((a - b).abs() < 1e-5);
        assert!((a - 20.0).abs() < 1e-5);
    }

    #[test]
    fn record_leg_beats_and_keeps_best() {
        let mut t = BestTimes::default();
        let (b, beat) = record_leg(&mut t, "proc:1", 40.0);
        assert!(beat);
        assert!((b - 40.0).abs() < 1e-5);
        let (b2, beat2) = record_leg(&mut t, "proc:1", 55.0);
        assert!(!beat2);
        assert!((b2 - 40.0).abs() < 1e-5);
        let (b3, beat3) = record_leg(&mut t, "proc:1", 30.0);
        assert!(beat3);
        assert!((b3 - 30.0).abs() < 1e-5);
    }

    #[test]
    fn roundtrip_json() {
        let dir = std::env::temp_dir().join(format!("drive_pb_test_{}", std::process::id()));
        let _ = fs::create_dir_all(&dir);
        let path = dir.join("pb.json");
        let mut t = BestTimes::default();
        record_leg(&mut t, "k", 12.5);
        save_to_path(&t, &path).unwrap();
        let loaded = load_from_path(&path);
        assert!((loaded.get("k").unwrap() - 12.5).abs() < 1e-5);
        let _ = fs::remove_dir_all(&dir);
    }
}
