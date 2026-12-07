# Drive — Game Design Document

Living GDD. Update when pillars, loop, or anti-goals change.  
Skills: `skills/skills/game-development/` → `game-design` (+ `3d-games`, `pc-games`, `game-audio`, `game-art`).

**Status:** post-sprint (compass, PB, minimap pin, pause/actions, beacon icono, stingers)  
**Last frozen:** 2026-12-07

---

## Pitch

Arcade driving in a stylized city you can believe is real — procedural or OpenStreetMap — chase beacons, feel the road, no sim homework.

One line: *Drive a living stylized city; hit the next orange beacon.*

---

## Pillars

| # | Pillar | Means |
|---|--------|--------|
| 1 | **Arcade feel** | Pitch-locked car, handbrake, shake, readable speed — not tire model |
| 2 | **Place identity** | Proc biomes + OSM/GeoJSON; weather / day-night as atmosphere |
| 3 | **Light objective** | Always a beacon; soft fail (reset R), optional mastery later |

**Default hybrid:** Explorer-first (roam) with Achiever hooks (checkpoints → PB).  
Not Burnout. Not BeamNG. Not open-world RPG.

---

## Core loop (30 s)

```
ACTION   → Steer / throttle / Space handbrake
FEEDBACK → Motion, cam shake, engine hum, hit blip, traffic yield
REWARD   → Checkpoint flash + ✓ count + leg timer (PB = next)
REPEAT   → New road beacon 90–260 m away
```

Ambient side-loop (non-blocking): change cam · weather · time of day · explore.

---

## Player fantasy & motivations

| Bartle | Target | In-game |
|--------|--------|---------|
| Explorer | Primary | Infinite chunks, biomes, OSM places, night drives |
| Achiever | Secondary | Beacon chain; **PB / best time** (planned) |
| Killer | Out of scope for now | No PvP; traffic is pace, not prey |
| Socializer | Out | Solo |

---

## Mechanics (shipped)

| System | Behavior |
|--------|----------|
| Vehicle | Arcade accel/brake/drag; Space = speed cap + steer boost + scrape SFX; R = snap to nearest road + yaw |
| Camera | Chase → Hood → Cockpit → Top-down → Cinematic (`C`) |
| Objective | Orange beacon (pole+orb) + compass ^ + HUD distance/time/PB pace/✓; arrive ≈14 m → stinger + next |
| Traffic | ≤20 NPCs; polyline follow; junction hop; yield to player cone |
| World | Proc stream / finite / GeoJSON / Overpass; urban flat box colliders |
| Atmosphere | Weather presets, day-night, lamps, headlights, minimap |
| Input / pause | Named `GameAction`s; Esc pause overlay shows seed/mode |
| Explorer pin | Left-click minimap → cyan waypoint; right-click clear |

### Planned (next — mastery / ship readiness)

1. Optional **ghost** on PB route  
2. Soft exploration **music** (duckable) + distant city bed  
3. Pad / rebind via action map (Steam later)  
4. Named POIs / districts

### Difficulty / flow

- Soft fail only (`R`); no hard game-over in default mode  
- Optional **timed run** later = *Selection* difficulty, not dynamic AI  
- Early win: first ✓ under ~60–90 s for a new player

---

## Progression

| Type | Now | Next |
|------|-----|------|
| Skill | Learn streets / handbrake | PB + optional ghost |
| Power | — | Deferred (no garage/cash yet) |
| Content | Infinite / OSM variety | Named POIs / districts later |
| Story | — | Out of scope |

**Session arc:** drop-in → first beacon → chain ✓ → roam / PB chase → quit.

**Success proxies (solo):** first ✓ < 90 s · ≥5 ✓ / 10 min · R < 3× / 5 min · return to beat PB.

---

## Art direction (`game-art`)

- **Style:** Stylized 3D, procedural facades/ground — not photoreal PBR showcase  
- **Readability > fidelity:** roads, beacon, traffic must pop on minimap and chase cam  
- **Beacon:** treat as iconography (emissive marker), not a debug cylinder forever  
- **Palette:** cohesive day/dusk/night via atmosphere + emissives; avoid UI tofu (Noto only)

---

## Audio direction (`game-audio`)

| Category | Now | Target |
|----------|-----|--------|
| Music | None | Soft exploration loop, duckable |
| SFX | Engine · hit · handbrake scrape | Richer tire / scrape bank |
| Ambient | None | Distant city bed (low priority under SFX) |
| UI | Checkpoint stinger | Confirm variants / UI ticks |
| Voice | — | None |

Priority hierarchy when channels fight: Player SFX → UI → Ambient → Music.

Synthesis / procedural OK until real banks exist (no new heavy deps required).

---

## 3D / PC notes (constraints)

- **Physics:** avian3d; flat urban **box** colliders — never heightfield-everywhere  
- **Cameras:** lerp + trauma shake; future: speed look-ahead / FOV on handbrake  
- **Input:** map to actions before Steam/pad ship (`pc-games`)  
- **Perf:** chunk stream already; LOD/batching when profiling hurts 60 FPS budget

---

## Anti-goals

- Realistic tire / weight-transfer sim  
- Heightfield colliders on near-flat / urban chunks  
- Garage / economy / RPG progression (until loop+PB proven)  
- Multiplayer  
- Punishing fail that deletes progress  
- Default Bevy UI font for HUD

---

## Open decisions

| ID | Question | Default until decided |
|----|----------|------------------------|
| D1 | Pure chill vs arcade pressure? | Hybrid: roam + optional timed later |
| D2 | Persist PB how? | Local file / `LocalStorage`-style path TBD |
| D3 | Ship Steam? | Not until actions + pause + PB exist |

---

## Changelog (design)

| Date | Change |
|------|--------|
| 2026-12-07 | Sprint: compass, PB file, minimap pin, pause+actions, beacon icono, stingers |
| 2026-12-07 | Initial freeze from game-design skill review post-P0/P1 |
