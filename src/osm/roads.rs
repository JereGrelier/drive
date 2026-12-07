//! Road polyline pose helpers for spawn / reset / objectives.
//!
//! Called from: `objective`, `vehicle`.
//! Why here: shared map geometry — breaks vehicle↔objective coupling.
//! Traffic keeps its own path sampling (cruise/lane); this stays pose-only.

use bevy::prelude::Vec2;

use super::parse::{FeatureKind, MapFeature};

/// Sample every N meters along polylines when building waypoint candidates.
const SAMPLE_STEP_M: f32 = 22.0;

/// Road centerline polylines (skip short stubs).
pub fn collect_road_polylines(features: &[MapFeature]) -> Vec<Vec<Vec2>> {
    let mut out = Vec::new();
    for f in features {
        let FeatureKind::Road { .. } = f.kind else {
            continue;
        };
        if f.points.len() < 2 {
            continue;
        }
        let len: f32 = f.points.windows(2).map(|w| (w[1] - w[0]).length()).sum();
        if len < 18.0 {
            continue;
        }
        out.push(f.points.clone());
    }
    out
}

/// Closest point on any road segment + travel yaw (`atan2(dx, dz)`).
pub fn nearest_road_pose(roads: &[Vec<Vec2>], p: Vec2) -> Option<(Vec2, f32)> {
    let mut best: Option<(f32, Vec2, Vec2)> = None;
    for poly in roads {
        for w in poly.windows(2) {
            let a = w[0];
            let b = w[1];
            let ab = b - a;
            let len_sq = ab.length_squared();
            if len_sq < 1e-6 {
                continue;
            }
            let t = ((p - a).dot(ab) / len_sq).clamp(0.0, 1.0);
            let q = a + ab * t;
            let d = q.distance_squared(p);
            if best.is_none_or(|(bd, _, _)| d < bd) {
                best = Some((d, q, ab));
            }
        }
    }
    best.map(|(_, q, tangent)| {
        let dir = tangent.normalize_or_zero();
        let yaw = dir.x.atan2(dir.y);
        (q, yaw)
    })
}

/// Deterministic pick of a road sample in `[min_d, max_d]` from `from`.
pub fn pick_waypoint(
    roads: &[Vec<Vec2>],
    from: Vec2,
    min_d: f32,
    max_d: f32,
    salt: u64,
) -> Option<Vec2> {
    let mut candidates: Vec<Vec2> = Vec::new();
    for poly in roads {
        let mut along = 0.0f32;
        let mut next_sample = 0.0f32;
        for w in poly.windows(2) {
            let a = w[0];
            let b = w[1];
            let seg = (b - a).length().max(1e-4);
            while next_sample <= along + seg {
                let t = ((next_sample - along) / seg).clamp(0.0, 1.0);
                let p = a.lerp(b, t);
                let d = p.distance(from);
                if (min_d..=max_d).contains(&d) {
                    candidates.push(p);
                }
                next_sample += SAMPLE_STEP_M;
            }
            along += seg;
        }
    }
    if candidates.is_empty() {
        return None;
    }
    candidates.sort_by(|a, b| {
        a.x.total_cmp(&b.x)
            .then(a.y.total_cmp(&b.y))
            .then(a.x.to_bits().cmp(&b.x.to_bits()))
    });
    let idx = (salt as usize).wrapping_mul(2654435761) % candidates.len();
    Some(candidates[idx])
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::osm::parse::FeatureKind;

    fn road(points: &[[f32; 2]]) -> Vec<Vec2> {
        points.iter().map(|p| Vec2::new(p[0], p[1])).collect()
    }

    #[test]
    fn nearest_pose_projects_onto_segment() {
        let roads = vec![road(&[[0.0, 0.0], [100.0, 0.0]])];
        let (pos, yaw) = nearest_road_pose(&roads, Vec2::new(40.0, 8.0)).unwrap();
        assert!((pos.x - 40.0).abs() < 1e-3);
        assert!(pos.y.abs() < 1e-3);
        assert!(
            (yaw - std::f32::consts::FRAC_PI_2).abs() < 1e-3,
            "eastbound yaw ~π/2, got {yaw}"
        );
    }

    #[test]
    fn nearest_pose_yaw_follows_tangent() {
        let roads = vec![road(&[[0.0, 0.0], [0.0, 50.0]])];
        let (_, yaw) = nearest_road_pose(&roads, Vec2::new(3.0, 10.0)).unwrap();
        assert!(yaw.abs() < 1e-3);
        let roads_x = vec![road(&[[0.0, 0.0], [50.0, 0.0]])];
        let (_, yaw_x) = nearest_road_pose(&roads_x, Vec2::ZERO).unwrap();
        assert!((yaw_x - std::f32::consts::FRAC_PI_2).abs() < 1e-3);
    }

    #[test]
    fn pick_waypoint_stays_in_band() {
        let roads = vec![road(&[[0.0, 0.0], [300.0, 0.0]])];
        let from = Vec2::ZERO;
        let wp = pick_waypoint(&roads, from, 90.0, 260.0, 7).unwrap();
        let d = wp.distance(from);
        assert!((90.0..=260.0).contains(&d), "dist={d}");
    }

    #[test]
    fn pick_waypoint_is_deterministic() {
        let roads = vec![road(&[[0.0, 0.0], [400.0, 0.0], [400.0, 200.0]])];
        let a = pick_waypoint(&roads, Vec2::ZERO, 90.0, 260.0, 3).unwrap();
        let b = pick_waypoint(&roads, Vec2::ZERO, 90.0, 260.0, 3).unwrap();
        assert_eq!(a, b);
        assert!(pick_waypoint(&roads, Vec2::ZERO, 90.0, 260.0, 9).is_some());
    }

    #[test]
    fn collect_skips_non_roads_and_stubs() {
        let features = vec![
            MapFeature {
                kind: FeatureKind::Building {
                    levels: 2.0,
                    name: None,
                },
                points: vec![Vec2::ZERO, Vec2::ONE, Vec2::X, Vec2::ZERO],
            },
            MapFeature {
                kind: FeatureKind::Road {
                    width: 6.0,
                    highway: "primary".into(),
                    name: None,
                },
                points: vec![Vec2::ZERO, Vec2::new(5.0, 0.0)],
            },
            MapFeature {
                kind: FeatureKind::Road {
                    width: 6.0,
                    highway: "primary".into(),
                    name: None,
                },
                points: vec![Vec2::ZERO, Vec2::new(40.0, 0.0)],
            },
        ];
        let roads = collect_road_polylines(&features);
        assert_eq!(roads.len(), 1);
        assert!((roads[0][1].x - 40.0).abs() < 1e-4);
    }
}
