# Changelog

## [2024-11-16] - Performance & Bug Fixes

### Fixed
- ✅ **Bounding box calculation**: Geometry bounds now correctly calculated (was (0,0), now proper values)
- ✅ **Invisible graphics**: Fixed by ensuring bounds are updated after entity assignment
- ✅ **Excessive logging**: Removed 1000+ log messages per second from hot paths

### Performance
- ⚡ **Load time**: 37s → 1.4s (26x faster!)
- ⚡ **Console spam**: Reduced to essential logs only
- ⚡ **User experience**: Smooth and responsive

### Added
- ✅ **Unit tests**: 6 new tests for bounds calculation
- ✅ **Debug logging**: Added bounds verification in DXF parser
- ✅ **Documentation**: PERFORMANCE_FIX_SUMMARY.md and updated FIX_SUMMARY.md

### Test Results
- File: 桥面板荷载测试.dxf (33MB, 39,915 entities)
- Load time: 1.4s
- Bounds: min=(10278.94, -137707.08), max=(932938.23, 648.21)
- All 12 geometry tests passing ✅

### Files Modified
- `hycad-parser/src/dxf_parser.rs` - Added bounds debug logging
- `hycad-app-cloud/src/lib.rs` - Simplified load flow, removed verbose logs
- `hycad-app-cloud/src/text_renderer.rs` - Removed per-frame logs
- `hycad-core/src/buffer_manager.rs` - Removed buffer update logs
- `hycad-core/src/batch_manager.rs` - Removed batch processing logs
- `hycad-core/src/renderer.rs` - Removed spatial index logs
- `hycad-core-types/src/geometry.rs` - Added 6 new unit tests

### Technical Details
- Bounds calculation uses `update_bounds()` method which iterates all entities
- Direct entity array assignment is much faster than repeated `add_entity()` calls
- Conditional compilation (`#[cfg(target_arch = "wasm32")]`) used for debug logs
- Text width estimation: `char_count * 0.6 * height * weight_factor`

---

## Previous Fixes

### Text Rendering
- Fixed coordinate transformation to match WebGPU shader
- Fixed Chinese font rendering with system fonts
- Fixed CSS font shorthand syntax

### Initialization
- Fixed buffer initialization to avoid "resources not available" warnings
- Ensured buffers exist even with empty geometry
