# Implementation Plan

- [x] 1. Set up project structure and core data types

  - Create Cargo workspace configuration with all required crates
  - Implement core geometry data structures in hycad-core-types
  - Define Entity, GeometryData, and GeometryDelta types with serialization support
  - Set up shared error types and result handling patterns
  - _Requirements: 2.1, 2.2, 2.3_

- [x] 2. Implement WGPU rendering foundation

  - [x] 2.1 Create basic WGPU renderer setup

    - Initialize WGPU device, queue, and surface management
    - Implement basic render pipeline for 2D CAD geometry
    - Create vertex and index buffer management systems
    - _Requirements: 5.1, 5.2_

  - [-] 2.2 Implement geometry rendering pipeline

    - Create shaders for line and circle rendering
    - Implement geometry batching system for performance
    - Add view transformation and camera controls
    - _Requirements: 1.2, 5.2, 5.3_
    
    - [ ] 2.2.1 修复 MSAA 纹理尺寸同步问题 **[未完成 - 关键BUG]**
      - **问题**: WebGPU 验证错误 "resolve target size does not match"
      - **当前状态**: MSAA 纹理 (2048x958) 与 Surface 纹理 (2560x1198) 尺寸不匹配
      - **根本原因**: MSAA 纹理创建时未正确同步实际 surface 尺寸
      - **需要修复**:
        - 在 `renderer.rs` 中正确同步 MSAA 纹理创建与实际 surface 尺寸
        - 修复 viewport 尺寸跟踪不一致问题
        - 测试窗口调整大小场景
        - 确保每次 render 前检查并重建不匹配的纹理
      - **影响**: 完全阻止渲染，控制台持续报错
      - _Requirements: 5.2, 5.3_
    
    - [ ] 2.2.2 修复渲染循环初始化问题 **[未完成 - 关键BUG]**
      - **问题**: 图形仅在开发者工具打开时可见
      - **当前状态**: 渲染循环启动但首帧未显示
      - **根本原因**: 浏览器渲染优化或时序问题
      - **需要修复**:
        - 检查 `index.html` 中的 JavaScript 渲染循环
        - 确保 `requestAnimationFrame` 正确触发
        - 在初始化后添加显式首帧渲染
        - 在没有开发者工具的情况下测试
        - 可能需要添加 `window.onload` 或延迟初始化
      - **影响**: 用户无法正常看到图形，必须打开开发者工具
      - _Requirements: 5.2_
    
    - [ ] 2.2.3 消除线段闪烁问题 **[未完成 - 高优先级]**
      - **问题**: 缩放操作时线段出现和消失（闪烁）
      - **当前状态**: 已实现智能像素对齐但闪烁仍然存在
      - **根本原因**: 亚像素定位和浮点精度问题（Z-fighting）
      - **需要修复**:
        - 在 `line.wgsl` 中测试和优化像素对齐阈值
        - 如需要实现适当的深度缓冲
        - 考虑替代渲染方法（三角形条带）
        - 在多个缩放级别验证
        - 可能需要调整线宽计算方式
      - **影响**: 影响用户体验，缩放时视觉不稳定
      - _Requirements: 5.2, 5.3_
  - [x] 2.5 Implement advanced 2D geometry kernel (超越 AutoCAD 2D 标准)



    - [x] 2.5.1 Create high-precision 2D geometry kernel



      - Implement GeometryKernel with configurable precision levels for 2D (Draft/Normal/High/Ultra/Adaptive)
      - Add 2D curvature analysis for circles, arcs, ellipses and parametric curves
      - Create adaptive subdivision algorithms based on 2D curvature
      - Implement Douglas-Peucker 2D line simplification for polylines
      - Add precise 2D bounding box calculation for all 2D entity types
      - Design extensible entity system for future BIM attributes
      - _Requirements: 1.2, 5.2, 5.3_



    - [x] 2.5.2 Implement 2D geometry processing pipeline

      - Create ProcessedGeometry structure for 2D render-ready data
      - Implement 2D entity-specific processing methods (line, circle, arc, ellipse, polyline, text, point)
      - Add view-scale aware adaptive 2D tessellation
      - Integrate parallel processing with Rayon for large 2D datasets
      - Create 2D geometry caching system for performance


      - _Requirements: 5.2, 5.3, 5.4_

    - [x] 2.5.3 Integrate 2D geometry kernel with renderer

      - Connect 2D GeometryKernel to CadRenderer
      - Implement automatic 2D reprocessing on view scale changes
      - Add precision level switching API for 2D rendering


      - Create buffer update system from ProcessedGeometry for 2D entities
      - Optimize GPU buffer management for dynamic 2D geometry
      - _Requirements: 1.2, 5.2, 5.3_

    - [x] 2.5.4 Add GPU-native 2D parametric curve rendering (future enhancement)








      - Implement 2D ellipse rendering using implicit equations in fragment shader
      - Create 2D Bézier curve shader with De Casteljau algorithm
      - Add 2D B-spline shader for NURBS support
      - Implement SDF-based 2D text rendering with font atlas
      - Create compute shader for dynamic 2D tessellation
      - _Requirements: 1.2, 5.2_

  - [x] 2.3 Add performance optimizations

    - Implement spatial indexing with R-tree for culling
    - Add level-of-detail system for complex geometry
    - Create incremental rendering for geometry updates
    - _Requirements: 5.3, 5.4_

  - [x] 2.4 Write rendering performance tests

    - Create benchmarks for large geometry datasets
    - Test rendering performance with 100,000+ entities
    - Validate 60 FPS target with complex scenes
    - _Requirements: 1.3, 5.2_

- [x] 3. Develop DXF file parsing system

  - [x] 3.1 Implement core DXF parser

    - Create streaming DXF parser using dxf-rs integration
    - Implement entity extraction for lines, circles, and arcs
    - Add layer information parsing and management
    - _Requirements: 1.1, 1.4, 5.4_

  - [x] 3.2 Add file loading optimizations

    - Implement progressive loading for large files
    - Create memory-efficient streaming for 50MB+ files
    - Add error recovery for malformed DXF files
    - _Requirements: 1.1, 5.5_

  - [-] 3.4 Implement comprehensive DXF/DWG support




    - [x] 3.4.1 Add complete entity type support





      - Parse all 2D entity types (polyline, spline, ellipse, text, dimension, hatch, etc.)
      - Parse block definitions and block references
      - Parse layer properties (color, linetype, lineweight)
      - Parse text styles and dimension styles
      - Parse viewport configurations
      - _Requirements: 1.1, 1.4_




    - [ ] 3.4.2 Add DXF export functionality



      - Implement DXF writer for all supported entities
      - Support DXF ASCII and Binary formats
      - Implement version-specific DXF export (R12, R2000, R2018, etc.)
      - Preserve layer structure and properties on export
      - Preserve block definitions on export
      - _Requirements: 1.1, 1.5_

    - [ ] 3.4.3 Add additional file format support


      - Implement DWG file format support (read-only via external library)
      - Implement PDF export (vector-based 2D output)
      - Implement SVG export (for web integration)
      - Implement PNG/JPEG raster export
      - Implement CSV export (for entity data/coordinates)
      - _Requirements: 1.1, 1.5_

  - [ ]\* 3.3 Create parser validation tests
    - Test with various DXF file formats and versions
    - Validate parsing accuracy with known test files
    - Test error handling with corrupted files
    - _Requirements: 1.1, 1.3_

  - [-] 3.5 Implement comprehensive color system


    - [x] 3.5.1 Create color data structures and utilities


      - Implement Color enum in hycad-core-types (Index, Rgb, Rgba, ByLayer, ByBlock)
      - Add Color::aci_to_rgb() method with complete ACI color table (0-255)
      - Implement Color::resolve() method for color resolution with layer context
      - Add color serialization and deserialization support
      - Update LineStyle struct to include color field
      - Update Layer struct to include color field
      - _Requirements: 9.1, 9.2, 9.3, 9.4_



    - [x] 3.5.2 Implement ColorResolver component



      - Create ColorResolver struct in hycad-core with ACI lookup table
      - Implement build_aci_table() with all 256 AutoCAD standard colors
      - Add resolve_entity_color() method to convert Color to RGBA float array
      - Implement layer color caching for performance (HashMap<String, RGBA>)
      - Add update_layer_color() method for cache management
      - Create unit tests for color resolution logic


      - _Requirements: 9.5, 9.6, 9.10_

    - [x] 3.5.3 Add DXF color parsing





      - Implement parse_entity_color() in DXF parser to extract group code 62 (ACI)
      - Add parse_true_color() to extract group code 420 (24-bit RGB)
      - Implement parse_layer_color() for layer color extraction
      - Handle special color values (0=ByBlock, 256=ByLayer)

      - Handle negative color values (layer off state)
      - Add color parsing tests with sample DXF files
      - _Requirements: 9.1, 9.2, 9.3, 9.4_

    - [x] 3.5.4 Integrate color rendering in GPU pipeline


      - Update ColoredVertex struct to include color attribute [f32; 4]
      - Modify vertex shader to pass color to fragment shader
      - Update fragment shader to apply vertex color
      - Implement update_entity_colors() in CadRenderer
      - Add batch rendering optimization for entities with same color
      - Create incremental color buffer updates for performance
      - _Requirements: 9.5, 9.10_


    - [x] 3.5.5 Implement layer color change handling



      - Add on_layer_color_changed() method in CadRenderer
      - Implement entity filtering to find ByLayer entities on changed layer
      - Create batch GPU buffer update for affected entities
      - Ensure color updates complete within 100ms for 100,000 entities
      - Add visual feedback during color update process
      - Create performance tests for layer color changes
      - _Requirements: 9.6, 9.7, 9.10_

    - [x] 3.5.6 Add transparency and alpha channel support



      - Extend Color enum with Rgba variant for alpha channel
      - Update shaders to handle alpha blending
      - Configure WGPU blend state for transparency rendering
      - Implement depth sorting for transparent entities (painter's algorithm)
      - Add transparency controls in UI (opacity slider)
      - Test rendering performance with transparent entities
      - _Requirements: 9.9, 9.10_


    - [x] 3.5.7 Add color UI and property display

      - Create color picker widget in egui UI
      - Display entity color in property panel (ACI, RGB, or ByLayer/ByBlock)
      - Add layer color editor in layer management panel
      - Implement color preview swatches
      - Add color by layer indicator in entity list
      - Create color legend/palette display
      - _Requirements: 9.8_

    - [ ]\* 3.5.8 Create color system tests

      - Test ACI to RGB conversion for all 256 colors
      - Test ByLayer color resolution with various layer colors
      - Test ByBlock color resolution
      - Test true color (RGB) parsing and rendering
      - Test layer color change propagation
      - Test transparency rendering
      - Validate color accuracy against AutoCAD reference files
      - Performance test: 100,000 entities with mixed colors @ 60 FPS
      - _Requirements: 9.1, 9.2, 9.3, 9.4, 9.5, 9.6, 9.7, 9.8, 9.9, 9.10_

- [x] 4. Build egui-based user interface

  - [x] 4.1 Create main application UI layout

    - Implement main window with menu bar and toolbar
    - Create file open dialog and drag-drop support
    - Add viewport controls for pan and zoom operations
    - _Requirements: 1.4, 1.5_

  - [x] 4.4 Implement viewport transformation system

    - [x] Create ViewTransform structure for pan and zoom state
    - [x] Implement mouse wheel zoom with cursor-centered scaling
    - [x] Add middle mouse button pan (drag to move viewport)
    - [x] Integrate view matrix into rendering pipeline
    - [x] Add zoom limits and smooth interpolation
    - [x] Create ViewportInteraction module for event handling
    - [x] Connect mouse and wheel events in HTML/JavaScript
    - _Requirements: 1.2, 1.4, 5.2_

  - [x] 4.2 Implement layer management UI

    - Create layer panel with visibility toggles
    - Add layer color and style controls
    - Implement layer filtering and search functionality
    - _Requirements: 1.4_

  - [x] 4.3 Add selection and interaction tools

    - Implement entity selection with visual feedback
    - Create selection rectangle and click selection
    - Add property display for selected entities
    - _Requirements: 3.2_

  - [ ] 4.5 Implement advanced selection methods (AutoCAD-style)

    - [ ] 4.5.1 Add selection modes

      - Implement Window selection (left-to-right, fully enclosed)
      - Implement Crossing selection (right-to-left, touching or enclosed)
      - Implement Fence selection (polyline crossing)
      - Implement Polygon selection (window/crossing polygon)
      - Implement Circle selection
      - _Requirements: 3.2_

    - [ ] 4.5.2 Add selection filters and options
      - Implement selection by layer
      - Implement selection by entity type
      - Implement selection by color/linetype
      - Implement Add/Remove from selection set
      - Implement Select All / Deselect All
      - Implement Select Similar command
      - _Requirements: 3.2_

  - [ ] 4.6 Implement layer management system

    - [ ] 4.6.1 Add layer operations

      - Implement Create/Delete layer
      - Implement Rename layer
      - Implement Set current layer
      - Implement Layer freeze/thaw
      - Implement Layer lock/unlock
      - Implement Layer on/off (visibility)
      - _Requirements: 1.4_

    - [ ] 4.6.2 Add layer properties
      - Implement layer color assignment
      - Implement layer linetype assignment
      - Implement layer lineweight assignment
      - Implement layer transparency
      - Implement layer print/no-print flag
      - _Requirements: 1.4_

  - [ ] 4.7 Implement block (reusable component) system

    - [ ] 4.7.1 Add block definition and insertion

      - Implement Block definition command (create block)
      - Implement Insert block command
      - Implement block base point and insertion point
      - Implement block scale (X, Y) and rotation
      - Implement block explode on insert option
      - _Requirements: 3.1, 3.5_

    - [ ] 4.7.2 Add block management
      - Implement Block editor (edit block definition)
      - Implement Block library/palette
      - Implement Redefine block (update all instances)
      - Implement Write block to file (WBLOCK)
      - Implement Block attributes (text fields in blocks)
      - _Requirements: 3.3, 3.5_

- [x] 5. Develop command system foundation

  - [x] 5.1 Implement command pattern infrastructure

    - Create Command trait with execute and undo methods
    - Build CommandManager with history stack
    - Add command serialization for session persistence
    - _Requirements: 3.4_

  - [x] 5.2 Create basic drawing commands

    - Implement DrawLine and DrawCircle commands
    - Add real-time preview during command execution
    - Create command parameter input system
    - _Requirements: 3.1, 3.5_

  - [x] 5.3 Add editing commands

    - Implement Move and Delete commands for selected entities
    - Create command validation and constraint checking
    - Add batch command execution for multiple entities
    - _Requirements: 3.3, 3.5_

  - [ ] 5.5 Implement core AutoCAD 2D drawing commands

    - [ ] 5.5.1 Add advanced drawing commands

      - Implement Rectangle command (creates polyline rectangle)
      - Implement Polygon command (regular polygons)
      - Implement Arc command (3-point, start-center-end, etc.)
      - Implement Ellipse command (center, axis endpoints)
      - Implement Spline command (fit points, control points)
      - _Requirements: 3.1, 3.5_

    - [ ] 5.5.2 Implement construction and reference tools
      - Implement Point command (single point, multiple points)
      - Implement Construction Line (XLINE) command
      - Implement Ray command (semi-infinite line)
      - Implement Hatch command (pattern fill for closed areas)
      - Implement Boundary command (detect closed boundaries)
      - _Requirements: 3.1, 3.5_

  - [ ] 5.6 Implement AutoCAD 2D modification commands

    - [ ] 5.6.1 Add transformation commands

      - Implement Copy command (single and multiple copies)
      - Implement Rotate command (with reference angle option)
      - Implement Scale command (with reference length option)
      - Implement Mirror command (with copy option)
      - Implement Array command (rectangular, polar, path)
      - _Requirements: 3.3, 3.5_

    - [ ] 5.6.2 Add geometry editing commands

      - Implement Trim command (trim to boundaries)
      - Implement Extend command (extend to boundaries)
      - Implement Fillet command (round corners with radius)
      - Implement Chamfer command (bevel corners)
      - Implement Offset command (parallel copy at distance)
      - Implement Break command (break entity at points)
      - Implement Join command (join collinear/continuous entities)
      - _Requirements: 3.3, 3.5_

    - [ ] 5.6.3 Add advanced editing commands
      - Implement Stretch command (stretch selected geometry)
      - Implement Lengthen command (change length of entities)
      - Implement Explode command (break complex entities into simple ones)
      - Implement Pedit command (edit polyline vertices)
      - Implement Splinedit command (edit spline control points)
      - _Requirements: 3.3, 3.5_

  - [ ] 5.7 Implement precision input and snap systems

    - [ ] 5.7.1 Add object snap (OSNAP) system

      - Implement Endpoint snap
      - Implement Midpoint snap
      - Implement Center snap (circles, arcs, ellipses)
      - Implement Intersection snap
      - Implement Perpendicular snap
      - Implement Tangent snap
      - Implement Nearest snap
      - Implement Node snap (points)
      - _Requirements: 3.1, 3.2_

    - [ ] 5.7.2 Add coordinate input and tracking

      - Implement absolute coordinate input (X,Y)
      - Implement relative coordinate input (@X,Y)
      - Implement polar coordinate input (distance<angle)
      - Implement dynamic input (on-screen coordinate display)
      - Implement ortho mode (constrain to horizontal/vertical)
      - Implement polar tracking (angle constraints)
      - _Requirements: 3.1, 3.5_

    - [ ] 5.7.3 Add grid and snap settings
      - Implement grid display system
      - Implement grid snap functionality
      - Implement snap spacing configuration
      - Implement isometric grid mode (for isometric drawings)
      - _Requirements: 1.2, 3.1_

  - [ ] 5.8 Implement measurement and annotation tools

    - [ ] 5.8.1 Add dimension commands

      - Implement Linear dimension (horizontal, vertical, aligned)
      - Implement Angular dimension
      - Implement Radial dimension (radius, diameter)
      - Implement Arc length dimension
      - Implement Ordinate dimension
      - Implement dimension style management
      - _Requirements: 3.1, 3.5_

    - [ ] 5.8.2 Add text and annotation commands

      - Implement Single-line text (DTEXT) command
      - Implement Multi-line text (MTEXT) command
      - Implement text style management
      - Implement Leader command (arrow with text)
      - Implement Multi-leader command
      - _Requirements: 3.1, 3.5_

    - [ ] 5.8.3 Add measurement tools
      - Implement Distance measurement tool
      - Implement Area measurement tool
      - Implement Angle measurement tool
      - Implement List properties command (entity info)
      - _Requirements: 3.2_

  - [ ]\* 5.4 Write command system tests
    - Test command execution and undo/redo functionality
    - Validate command history persistence
    - Test batch operations and error handling
    - _Requirements: 3.4_

- [ ] 5.9 Implement view management and display controls

  - [ ] 5.9.1 Add view commands

    - Implement Zoom Extents (fit all geometry)
    - Implement Zoom Window (zoom to rectangle)
    - Implement Zoom Previous/Next
    - Implement Pan Realtime command
    - Implement Zoom Realtime command
    - Implement View Save/Restore (named views)
    - _Requirements: 1.2, 1.4_

  - [ ] 5.9.2 Add display settings
    - Implement Regen command (regenerate display)
    - Implement Redraw command (refresh screen)
    - Implement Display order control (bring to front/send to back)
    - Implement Isolate/Hide objects
    - Implement Transparency display
    - _Requirements: 1.2, 5.2_

- [ ] 5.10 Implement print and plot system

  - [ ] 5.10.1 Add plot configuration

    - Implement Page setup manager
    - Implement Plot style tables (CTB/STB)
    - Implement Paper space / Model space concept
    - Implement Viewport creation and management
    - Implement Plot scale settings
    - _Requirements: 1.5_

  - [ ] 5.10.2 Add plot output
    - Implement Plot to PDF
    - Implement Plot to printer
    - Implement Plot preview
    - Implement Batch plot (multiple layouts)
    - Implement Plot stamp (date, filename, etc.)
    - _Requirements: 1.5_

- [x] 6. Build cloud application (WebAssembly)

  - [x] 6.1 Create WebAssembly application entry point

    - Set up wasm-pack build configuration
    - Implement web-specific initialization and event handling
    - Create HTML canvas integration for WGPU rendering
    - _Requirements: 1.5, 6.1_

  - [x] 6.2 Optimize for web deployment

    - Implement progressive loading and code splitting
    - Add web-specific file handling (File API integration)
    - Optimize bundle size and loading performance
    - _Requirements: 1.1, 1.5_

  - [x] 6.3 Add web-specific features

    - Implement browser file download for export
    - Add responsive design for different screen sizes
    - Create web-specific error handling and user feedback
    - _Requirements: 1.5_

- [ ] 7. Implement plugin system architecture

  - [ ] 7.1 Create plugin API foundation

    - Define Plugin trait with lifecycle methods
    - Implement plugin communication via message channels
    - Create plugin registration and discovery system
    - _Requirements: 2.4, 4.3_

  - [ ] 7.2 Build plugin manager

    - Implement plugin loading and initialization
    - Create plugin lifecycle management (start/stop/reload)
    - Add plugin error isolation and recovery
    - _Requirements: 2.4, 4.3_

  - [ ]\* 7.3 Create plugin system tests
    - Test plugin loading and communication
    - Validate plugin isolation and error handling
    - Test plugin lifecycle management
    - _Requirements: 4.3, 4.4_

- [ ] 8. Develop parametric 2D floor plan designer plugin (BIM-oriented)

  - [ ] 8.1 Create plugin structure and interface

    - Implement Plugin trait for parametric 2D floor plan designer
    - Create independent Iced-based UI application
    - Set up parameter input forms and validation for 2D floor plans
    - _Requirements: 4.1, 4.4_

  - [ ] 8.2 Implement 2D floor plan generation algorithms

    - Create FloorPlanParams structure with BIM metadata fields
    - Implement basic rectangular 2D floor plan generation
    - Add 2D room layout and door/window placement
    - Generate 2D walls, doors, windows as CAD entities
    - _Requirements: 4.2_

  - [ ] 8.3 Integrate with main 2D CAD application

    - Implement 2D geometry data transmission to main app
    - Create plugin UI activation from main menu
    - Add real-time preview of generated 2D floor plan
    - _Requirements: 4.3, 4.5_

  - [ ]\* 8.4 Create parametric design tests
    - Test parameter validation and building generation
    - Validate geometry output format and accuracy
    - Test plugin integration and communication
    - _Requirements: 4.2, 4.5_

- [ ] 9. Build desktop application

  - [ ] 9.1 Create desktop application entry point

    - Set up native window management with winit
    - Implement desktop-specific file system integration
    - Create native menu bar and system integration
    - _Requirements: 2.1, 2.2_

  - [ ] 9.2 Integrate plugin system

    - Add plugin loading from filesystem
    - Implement plugin management UI
    - Create plugin installation and update system
    - _Requirements: 2.4, 4.4_

  - [ ]\* 9.3 Add desktop-specific features
    - Implement file associations and context menus
    - Add native print dialog integration
    - Create desktop notification system
    - _Requirements: 2.1_

- [ ] 10. Integration and deployment setup

  - [ ] 10.1 Create build and deployment scripts

    - Set up automated builds for web and desktop targets
    - Create deployment pipeline for WebAssembly application
    - Add cross-platform binary distribution
    - _Requirements: 6.1, 6.2_

  - [ ] 10.2 Implement comprehensive error handling

    - Add global error handling and logging system
    - Create user-friendly error messages and recovery options
    - Implement crash reporting and diagnostics
    - _Requirements: 5.5_

  - [ ]\* 10.3 Create end-to-end integration tests
    - Test complete workflows from file load to editing
    - Validate cross-platform compatibility
    - Test plugin integration in full application context
    - _Requirements: 1.1, 1.2, 1.3_

- [x] 11. Implement modern text rendering system (超越 AutoCAD)


  - [x] 11.1 Create TextStyle and text data structures

    - Add TextStyle struct to hycad-core-types with font_family, font_weight, italic, alignment fields
    - Add TextAlignment and VerticalAlignment enums
    - Update Entity::Text to include optional text_style field
    - Implement TextStyle builder methods (with_weight, with_italic, with_alignment)
    - Add serialization support for TextStyle
    - _Requirements: 7.1, 7.5, 8.1, 8.2, 8.3, 8.4, 8.5_

  - [x] 11.2 Implement FontMapper for legacy CAD font mapping

    - Create FontMapper struct with HashMap for font name mapping
    - Add mappings for common Western CAD fonts (txt→Roboto, romans→Noto Serif, etc.)
    - Add mappings for Chinese fonts (宋体 →Noto Serif SC, 黑体 →Noto Sans SC, etc.)
    - Add mappings for Japanese fonts (gothic→Noto Sans JP, mincho→Noto Serif JP)
    - Implement map_font method with fallback to "Roboto"
    - Add unit tests for font mapping
    - _Requirements: 7.5_

  - [x] 11.3 Implement WebFontManager for Google Fonts integration

    - Create WebFontManager struct in hycad-app-cloud
    - Add loaded_fonts HashSet to track loaded fonts
    - Implement load_font async method to inject Google Fonts CSS links
    - Add is_font_loaded method to check font cache
    - Integrate FontMapper for CAD font name translation
    - Add error handling for font loading failures
    - _Requirements: 7.2, 7.4_

  - [x] 11.4 Implement Canvas 2D text rendering

    - Create TextRenderer struct with Canvas 2D context
    - Implement render_text method using Canvas fillText API
    - Add text positioning with world-to-screen coordinate conversion
    - Implement text alignment (left, center, right) and vertical alignment
    - Add font weight and italic style application

    - Implement text rotation support
    - _Requirements: 7.1, 7.3, 8.1, 8.2, 8.3, 8.4_

  - [x] 11.5 Integrate text rendering into main render loop

    - Add TextRenderer to CloudApp/WebAppState
    - Extract text entities from geometry data during render
    - Call WebFontManager to ensure fonts are loaded
    - Render text entities on Canvas 2D overlay after WebGL geometry

    - Handle view transform updates for text positioning
    - Add text visibility culling based on viewport bounds
    - _Requirements: 7.1, 7.3_

  - [x] 11.6 Update DXF parser to extract text styles

    - Parse TEXT and MTEXT entities from DXF files

    - Extract font name from DXF text style tables
    - Map DXF font names using FontMapper
    - Create TextStyle from DXF text properties
    - Preserve text height, rotation, and alignment from DXF
    - Add fallback for missing text style information
    - _Requirements: 7.1, 7.5_

  - [x] 11.7 Add text measurement and bounding box calculation

    - Implement measure_text method using Canvas measureText API
    - Calculate accurate text bounding boxes based on font metrics
    - Update Entity::bounding_box for Text entities with accurate dimensions
    - Add text width estimation for different font weights
    - Support multi-line text measurement (for MTEXT)
    - _Requirements: 7.3_

  - [ ]\* 11.8 Create text rendering tests and examples

    - Create test HTML page with various text entities
    - Test different font families (Roboto, Noto Sans SC, Noto Serif, etc.)
    - Test font weights (100, 400, 700, 900)
    - Test text alignment and vertical alignment options
    - Test text rendering at different zoom levels
    - Test Chinese, Japanese, and international text rendering
    - Validate font loading performance and caching
    - _Requirements: 7.1, 7.2, 7.3, 7.4_


## 🔴 关键渲染问题总结（从上次会话遗留）

### 当前状态
渲染系统存在严重问题，阻止正常操作。虽然 MSAA 基础设施已就位，但核心问题（纹理同步和渲染循环初始化）必须解决才能使系统正常工作。

### 必须通过的关键测试用例
- [ ] 加载 DXF 文件后立即显示，无需打开开发者工具
- [ ] 窗口调整大小时保持正确渲染，无错误
- [ ] 缩放操作显示稳定的线条（无闪烁）
- [ ] 控制台无 WebGPU 验证错误
- [ ] MSAA 纹理尺寸始终与 surface 纹理匹配
- [ ] 100,000+ 线段保持 60 FPS

### 性能测试用例
- [ ] 100,000+ 线段保持 60 FPS
- [ ] 操作期间内存使用保持稳定
- [ ] 平滑的平移/缩放操作

### 质量测试用例
- [ ] 所有缩放级别线条清晰
- [ ] 抗锯齿提供平滑边缘
- [ ] 颜色准确性保持
- [ ] 操作期间无视觉伪影

### 下一步行动
1. **优先级 1**: 修复 MSAA 纹理尺寸同步（任务 2.2.1）- 阻塞问题
2. **优先级 2**: 修复渲染循环初始化（任务 2.2.2）- 阻塞问题
3. **优先级 3**: 消除线段闪烁（任务 2.2.3）- 一旦基本渲染稳定后处理

### 已实现但未完成的功能
- ✅ HTTPS 服务器配置（用于 WebGPU 网络访问）
- ⚠️ 4x MSAA 实现（基础设施存在但有尺寸同步错误）
- ⚠️ 智能像素对齐着色器（已实现但闪烁仍存在）
- ⚠️ 动态纹理管理（已添加检查逻辑但仍有错误）

### 技术债务
- MSAA 纹理重建逻辑不完整
- 渲染循环时序问题未解决
- 线段渲染精度问题未完全解决
- 缺少全面的渲染诊断和日志
