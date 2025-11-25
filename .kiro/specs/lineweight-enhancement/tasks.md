# Implementation Plan

## 1. Core Data Types

- [x] 1.1 Implement Lineweight enum in hycad-core-types
  - Add `Lineweight` enum with `ByLayer`, `ByBlock`, `Default`, `Millimeters(f32)` variants
  - Implement `STANDARD_VALUES` constant array with 24 AutoCAD standard lineweight values
  - Implement `from_dxf_enum()` for DXF group code 370 conversion
  - Implement `to_dxf_enum()` for reverse conversion
  - Implement `to_millimeters()` method
  - _Requirements: 1.1, 1.2_

- [x] 1.2 Write property test for DXF lineweight conversion
  - **Property 1: DXF Lineweight Conversion Round-Trip**
  - **Validates: Requirements 1.1**

- [x] 1.3 Update LineStyle struct to use Lineweight enum
  - Replace `width: f32` with `lineweight: Lineweight`
  - Update `Default` implementation
  - Add backward compatibility helper methods
  - _Requirements: 1.1_

- [x] 1.4 Update Layer struct to use Lineweight enum
  - Replace `line_weight: f32` with `lineweight: Lineweight`
  - Update `Default` implementation
  - Update setter methods
  - _Requirements: 4.1_

## 2. Lineweight Resolution

- [x] 2.1 Implement LineweightResolver in hycad-core
  - Create `LineweightResolver` struct with `default_lineweight`, `display_enabled`, `display_scale` fields
  - Implement `resolve()` method for ByLayer/ByBlock/Default resolution
  - Implement `to_pixel_width()` method for screen display calculation
  - Implement `set_display_enabled()` and `set_display_scale()` methods
  - _Requirements: 1.3, 1.4, 1.5, 2.2, 2.3, 3.2_

- [x] 2.2 Write property test for lineweight resolution
  - **Property 2: Lineweight Resolution Consistency**
  - **Validates: Requirements 1.3, 1.4, 1.5**

- [x] 2.3 Write property test for display mode width calculation
  - **Property 3: Display Mode Width Calculation**
  - **Validates: Requirements 2.2, 2.3, 3.2**

- [x] 2.4 Write property test for scale factor invariant
  - **Property 4: Scale Factor Invariant**
  - **Validates: Requirements 3.3**

## 3. DXF Parser Update

- [x] 3.1 Update DXF parser to use Lineweight enum
  - Modify `create_line_style()` to use `Lineweight::from_dxf_enum()`
  - Update layer parsing to use `Lineweight` enum
  - Handle edge cases for invalid lineweight values
  - _Requirements: 1.1_

- [x] 3.2 Checkpoint - Ensure all tests pass
  - Ensure all tests pass, ask the user if questions arise.

## 4. Renderer Integration

- [x] 4.1 Integrate LineweightResolver into CadRenderer
  - Add `LineweightResolver` field to `CadRenderer`
  - Update vertex buffer generation to use resolved lineweight
  - Implement lineweight-based batching optimization
  - _Requirements: 1.6, 5.1_

- [x] 4.2 Update line shader for lineweight display
  - Modify `line.wgsl` to support dynamic lineweight from uniform
  - Add display mode uniform for toggling lineweight display
  - Ensure minimum 1px width when display disabled
  - _Requirements: 2.2, 2.3, 5.4_

- [x] 4.3 Implement display mode toggle in renderer
  - Add `set_lineweight_display_enabled()` method
  - Update uniform buffer without geometry rebuild
  - Trigger re-render on mode change
  - _Requirements: 2.4, 5.3_

- [x] 4.4 Implement lineweight scale in renderer
  - Add `set_lineweight_scale()` method
  - Update uniform buffer with scale factor
  - Clamp scale to 0.5-3.0 range
  - _Requirements: 3.1, 3.2_

## 5. Cloud App State Management

- [x] 5.1 Add LineweightDisplaySettings to WebAppState
  - Create `LineweightDisplaySettings` struct
  - Add to `WebAppState` with default values
  - Implement localStorage persistence
  - _Requirements: 2.5_

- [x] 5.2 Write property test for settings persistence
  - **Property 5: Lineweight Display Preference Persistence**
  - **Validates: Requirements 2.5**

- [x] 5.3 Implement WASM bindings for lineweight control
  - Add `toggle_lineweight_display()` method
  - Add `set_lineweight_scale()` method
  - Add `get_lineweight_settings()` method
  - _Requirements: 2.1, 3.1_

## 6. UI Implementation

- [x] 6.1 Add lineweight toggle button to toolbar
  - Add button HTML with lineweight icon
  - Implement click handler to call WASM toggle
  - Update button visual state based on mode
  - _Requirements: 2.1_

- [x] 6.2 Add lineweight scale slider
  - Add slider HTML with 0.5-3.0 range
  - Implement input handler to call WASM set_scale
  - Display current scale value
  - _Requirements: 3.1_

- [x] 6.3 Update layer panel with lineweight dropdown
  - Add lineweight dropdown to layer row
  - Populate with 24 standard values + ByLayer/ByBlock/Default
  - Implement change handler to update layer lineweight
  - _Requirements: 4.1, 4.2, 4.3_

- [x] 6.4 Write property test for lineweight format display
  - **Property 6: Lineweight Format Display**
  - **Validates: Requirements 4.4**

## 7. Final Integration

- [x] 7.1 Wire up all components
  - Connect UI events to WASM methods
  - Connect WASM methods to renderer
  - Ensure state synchronization
  - _Requirements: 2.4, 4.2_

- [x] 7.2 Load settings on app initialization
  - Load lineweight settings from localStorage
  - Apply to renderer on startup
  - Handle missing/invalid stored values
  - _Requirements: 2.5_

- [x] 7.3 Checkpoint - Final testing
  - Ensure all tests pass, ask the user if questions arise.

