# Changelog

All notable changes to this project are documented in this file.

The format is based on [Keep a Changelog](https://keepachangelog.com/en/1.1.0/),
and this project adheres to [Semantic Versioning](https://semver.org/spec/v2.0.0.html).

## [Unreleased]

### Added

- Compass needle toward beacon; checkpoint UI stinger; handbrake scrape SFX
- Local PB pace (`drive_pb.json`, s/100 m) per seed/mode; New PB flash on beat
- Minimap click pin (explorer waypoint); Esc pause overlay with seed/mode
- Named `GameAction` input layer (keyboard bindings unchanged)
- Iconographic beacon (pole + emissive orb) instead of debug cylinder

## [0.1.0] — 2026-11-09

### Added

- Bevy 0.15 + Avian 3D driving sandbox
- Procedural city generation (seeded, finite or infinite streaming)
- GeoJSON map loader (`assets/maps/sample.geojson`)
- Live Overpass fetch for OSM roads, buildings, greenery, and street furniture
- Vehicle controls, multi-camera modes, NPC traffic on roads
- Day/night cycle, weather presets, atmosphere / volumetric look
- Minimap, HUD, headlights / street lamps / lit windows at night
- Unit tests across OSM parse/procgen, mesh, traffic, vehicle, weather

[0.1.0]: https://github.com/JereGrelier/drive/releases/tag/v0.1.0
