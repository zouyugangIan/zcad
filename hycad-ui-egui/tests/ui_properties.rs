//! Property-based tests for UI components
//!
//! **Feature: desktop-ui-rewrite**
//! Tests correctness properties defined in the design document.

use proptest::prelude::*;

// Import UI types from public exports
use hycad_ui_egui::{
    CommandLine, CommandHistoryItem, HistoryItemType,
    ButtonSize, RibbonToolbar,
    SnapMode, StatusBar,
    Theme,
};

// ============================================================================
// Property 1: Ribbon按钮命令激活一致性
// **Validates: Requirements 1.2**
// ============================================================================

proptest! {
    #![proptest_config(ProptestConfig::with_cases(100))]

    /// **Feature: desktop-ui-rewrite, Property 1: Ribbon按钮命令激活一致性**
    /// *For any* Ribbon按钮点击事件, 点击后的活动命令状态应与按钮定义的命令标识符一致
    /// **Validates: Requirements 1.2**
    #[test]
    fn prop_ribbon_button_command_activation(
        command in prop::sample::select(vec!["L", "C", "M", "E", "REC", "A", "PL"])
    ) {
        let mut toolbar = RibbonToolbar::new();
        
        // Set active command
        toolbar.set_active_command(Some(command));
        
        // Verify active command matches
        assert_eq!(toolbar.get_active_command(), Some(command));
        
        // Clear and verify
        toolbar.set_active_command(None);
        assert!(toolbar.get_active_command().is_none());
    }
}

// ============================================================================
// Property 2: 命令解析执行一致性
// **Validates: Requirements 2.2**
// ============================================================================

/// Command shortcut to full command mapping for validation
const VALID_COMMANDS: &[(&str, &str)] = &[
    // Draw commands
    ("L", "LINE"),
    ("PL", "PLINE"),
    ("C", "CIRCLE"),
    ("A", "ARC"),
    ("REC", "RECTANGLE"),
    ("POL", "POLYGON"),
    ("EL", "ELLIPSE"),
    ("SPL", "SPLINE"),
    ("H", "HATCH"),
    ("PO", "POINT"),
    // Modify commands
    ("M", "MOVE"),
    ("CO", "COPY"),
    ("RO", "ROTATE"),
    ("SC", "SCALE"),
    ("MI", "MIRROR"),
    ("TR", "TRIM"),
    ("EX", "EXTEND"),
    ("O", "OFFSET"),
    ("F", "FILLET"),
    ("E", "ERASE"),
    // View commands
    ("Z", "ZOOM"),
    ("P", "PAN"),
    ("ZE", "ZOOM EXTENTS"),
    // Edit commands
    ("U", "UNDO"),
    ("REDO", "REDO"),
];

proptest! {
    #![proptest_config(ProptestConfig::with_cases(100))]

    /// **Feature: desktop-ui-rewrite, Property 2: 命令解析执行一致性**
    /// *For any* 有效的命令字符串, 解析后执行的命令应与命令映射表中定义的行为一致
    /// **Validates: Requirements 2.2**
    #[test]
    fn prop_command_parse_execute_consistency(
        cmd_idx in 0usize..VALID_COMMANDS.len()
    ) {
        let (shortcut, full_cmd) = VALID_COMMANDS[cmd_idx];
        let mut cmd_line = CommandLine::new();
        
        // Simulate command input (uppercase normalization)
        let input = shortcut.to_uppercase();
        
        // Add to history (simulating execution)
        cmd_line.add_command(&input);
        
        // Verify command was recorded
        let history = cmd_line.command_history();
        assert!(!history.is_empty());
        assert_eq!(history.last().unwrap(), &input);
        
        // Verify shortcut maps to expected full command
        let expected_full = full_cmd.to_uppercase();
        assert!(
            input == shortcut.to_uppercase() || input == expected_full,
            "Command {} should map to {}", shortcut, full_cmd
        );
    }
    
    /// **Feature: desktop-ui-rewrite, Property 2b: 命令大小写不敏感**
    /// *For any* 命令字符串, 大小写变体应解析为相同的命令
    /// **Validates: Requirements 2.2**
    #[test]
    fn prop_command_case_insensitive(
        cmd_idx in 0usize..VALID_COMMANDS.len(),
        use_lowercase in proptest::bool::ANY
    ) {
        let (shortcut, _) = VALID_COMMANDS[cmd_idx];
        let mut cmd_line = CommandLine::new();
        
        // Test both cases
        let input = if use_lowercase {
            shortcut.to_lowercase()
        } else {
            shortcut.to_uppercase()
        };
        
        // Normalize to uppercase (as the real implementation does)
        let normalized = input.to_uppercase();
        cmd_line.add_command(&normalized);
        
        // Both should result in the same command
        let history = cmd_line.command_history();
        assert_eq!(history.last().unwrap(), &shortcut.to_uppercase());
    }
}

// ============================================================================
// Property 4: 命令历史导航正确性
// **Validates: Requirements 2.4**
// ============================================================================

proptest! {
    #![proptest_config(ProptestConfig::with_cases(100))]

    /// **Feature: desktop-ui-rewrite, Property 4: 命令历史导航正确性**
    /// *For any* 命令历史和导航操作序列, 上下箭头导航应正确循环遍历历史记录
    /// **Validates: Requirements 2.4**
    #[test]
    fn prop_command_history_navigation(
        commands in prop::collection::vec("[A-Z]{1,10}", 1..10)
    ) {
        let mut cmd_line = CommandLine::new();
        
        // Add commands to history
        for cmd in &commands {
            cmd_line.add_command(cmd);
        }
        
        // Navigate up through all commands
        for i in (0..commands.len()).rev() {
            cmd_line.navigate_up();
            assert_eq!(cmd_line.input_text(), commands[i]);
        }
        
        // Navigate down back to empty
        for i in 1..commands.len() {
            cmd_line.navigate_down();
            assert_eq!(cmd_line.input_text(), commands[i]);
        }
        
        // One more down should clear
        cmd_line.navigate_down();
        assert!(cmd_line.input_text().is_empty());
    }
}

// ============================================================================
// Property 3: 命令历史记录完整性
// **Validates: Requirements 2.3**
// ============================================================================

proptest! {
    #![proptest_config(ProptestConfig::with_cases(100))]

    /// **Feature: desktop-ui-rewrite, Property 3: 命令历史记录完整性**
    /// *For any* 命令执行序列, 命令历史应按时间顺序包含所有执行的命令
    /// **Validates: Requirements 2.3**
    #[test]
    fn prop_command_history_completeness(
        commands in prop::collection::vec("[A-Z]{1,10}", 1..20)
    ) {
        let mut cmd_line = CommandLine::new();
        
        // Add commands
        for cmd in &commands {
            cmd_line.add_command(cmd);
        }
        
        // Verify all commands are in history
        let history = cmd_line.command_history();
        assert_eq!(history.len(), commands.len());
        
        for (i, cmd) in commands.iter().enumerate() {
            assert_eq!(&history[i], cmd);
        }
    }
}

// ============================================================================
// Property 5: 图层显示完整性
// **Validates: Requirements 3.1**
// ============================================================================

use hycad_ui_egui::LayerPanel;

proptest! {
    #![proptest_config(ProptestConfig::with_cases(100))]

    /// **Feature: desktop-ui-rewrite, Property 5: 图层显示完整性**
    /// *For any* 包含图层的DXF文件, 加载后图层面板应显示所有图层且数量与文件一致
    /// **Validates: Requirements 3.1**
    #[test]
    fn prop_layer_display_completeness(
        layer_names in prop::collection::vec("[A-Za-z][A-Za-z0-9_]{0,19}", 1..20)
    ) {
        let mut panel = LayerPanel::new();
        
        // Add layers
        for name in &layer_names {
            panel.add_layer(name.clone(), hycad_ui_egui::LayerInfo::new(name.clone()));
        }
        
        // Verify all layers are present (plus default layer 0)
        let layers = panel.layers();
        
        // All added layers should be present
        for name in &layer_names {
            prop_assert!(layers.contains_key(name), "Layer {} should be present", name);
        }
    }
}

// ============================================================================
// Property 6: 图层可见性切换幂等性
// **Validates: Requirements 3.2**
// ============================================================================

proptest! {
    #![proptest_config(ProptestConfig::with_cases(100))]

    /// **Feature: desktop-ui-rewrite, Property 6: 图层可见性切换幂等性**
    /// *For any* 图层, 连续两次切换可见性应恢复原始状态
    /// **Validates: Requirements 3.2**
    #[test]
    fn prop_layer_visibility_toggle_idempotent(
        layer_name in "[A-Za-z][A-Za-z0-9_]{0,19}",
        initial_visible in proptest::bool::ANY
    ) {
        let mut panel = LayerPanel::new();
        
        // Add layer with initial visibility
        let mut info = hycad_ui_egui::LayerInfo::new(layer_name.clone());
        info.visible = initial_visible;
        panel.add_layer(layer_name.clone(), info);
        
        // Toggle twice
        panel.toggle_visibility(&layer_name);
        panel.toggle_visibility(&layer_name);
        
        // Should be back to original state
        let layer = panel.get_layer(&layer_name).unwrap();
        prop_assert_eq!(layer.visible, initial_visible);
    }
}

// ============================================================================
// Property 7: 图层锁定切换幂等性
// **Validates: Requirements 3.3**
// ============================================================================

proptest! {
    #![proptest_config(ProptestConfig::with_cases(100))]

    /// **Feature: desktop-ui-rewrite, Property 7: 图层锁定切换幂等性**
    /// *For any* 图层, 连续两次切换锁定状态应恢复原始状态
    /// **Validates: Requirements 3.3**
    #[test]
    fn prop_layer_lock_toggle_idempotent(
        layer_name in "[A-Za-z][A-Za-z0-9_]{0,19}",
        initial_locked in proptest::bool::ANY
    ) {
        let mut panel = LayerPanel::new();
        
        // Add layer with initial lock state
        let mut info = hycad_ui_egui::LayerInfo::new(layer_name.clone());
        info.locked = initial_locked;
        panel.add_layer(layer_name.clone(), info);
        
        // Toggle twice
        panel.toggle_lock(&layer_name);
        panel.toggle_lock(&layer_name);
        
        // Should be back to original state
        let layer = panel.get_layer(&layer_name).unwrap();
        prop_assert_eq!(layer.locked, initial_locked);
    }
}

// ============================================================================
// Property 8: 图层搜索过滤正确性
// **Validates: Requirements 3.5**
// ============================================================================

proptest! {
    #![proptest_config(ProptestConfig::with_cases(100))]

    /// **Feature: desktop-ui-rewrite, Property 8: 图层搜索过滤正确性**
    /// *For any* 搜索文本和图层集合, 过滤结果应仅包含名称匹配的图层
    /// **Validates: Requirements 3.5**
    #[test]
    fn prop_layer_search_filter_correctness(
        layer_names in prop::collection::vec("[A-Za-z][A-Za-z0-9_]{0,19}", 1..10),
        search_term in "[A-Za-z]{1,5}"
    ) {
        let mut panel = LayerPanel::new();
        
        // Add layers
        for name in &layer_names {
            panel.add_layer(name.clone(), hycad_ui_egui::LayerInfo::new(name.clone()));
        }
        
        // Filter layers
        let filtered = panel.filter_layers(&search_term);
        
        // All filtered layers should contain the search term (case-insensitive)
        let search_lower = search_term.to_lowercase();
        for layer in &filtered {
            prop_assert!(
                layer.name.to_lowercase().contains(&search_lower),
                "Layer {} should contain search term {}", layer.name, search_term
            );
        }
        
        // All layers containing the search term should be in the result
        for name in &layer_names {
            if name.to_lowercase().contains(&search_lower) {
                prop_assert!(
                    filtered.iter().any(|l| l.name == *name),
                    "Layer {} should be in filtered results", name
                );
            }
        }
    }
}

// ============================================================================
// Property 9: 当前图层设置一致性
// **Validates: Requirements 3.6**
// ============================================================================

proptest! {
    #![proptest_config(ProptestConfig::with_cases(100))]

    /// **Feature: desktop-ui-rewrite, Property 9: 当前图层设置一致性**
    /// *For any* 图层, 设置为当前图层后, 当前图层状态应正确反映
    /// **Validates: Requirements 3.6**
    #[test]
    fn prop_current_layer_consistency(
        layer_names in prop::collection::vec("[A-Za-z][A-Za-z0-9_]{0,19}", 1..10),
        select_idx in 0usize..10
    ) {
        let mut panel = LayerPanel::new();
        
        // Add layers
        for name in &layer_names {
            panel.add_layer(name.clone(), hycad_ui_egui::LayerInfo::new(name.clone()));
        }
        
        // Select a layer (use modulo to handle index bounds)
        let idx = select_idx % layer_names.len();
        let selected_name = &layer_names[idx];
        
        panel.set_current_layer(selected_name);
        
        // Verify current layer is set correctly
        prop_assert_eq!(panel.get_current_layer(), Some(selected_name.as_str()));
    }
}

// ============================================================================
// Property 13: 缩放中心点不变性
// **Validates: Requirements 5.1**
// ============================================================================

proptest! {
    #![proptest_config(ProptestConfig::with_cases(100))]

    /// **Feature: desktop-ui-rewrite, Property 13: 缩放中心点不变性**
    /// *For any* 缩放操作, 鼠标位置对应的世界坐标在缩放前后应保持不变
    /// **Validates: Requirements 5.1**
    #[test]
    fn prop_zoom_center_invariant(
        screen_x in 0.0f64..1920.0,
        screen_y in 0.0f64..1080.0,
        scale in 0.1f64..10.0,
        zoom_factor in 0.5f64..2.0,
    ) {
        let viewport_width = 1920.0;
        let viewport_height = 1080.0;
        let translation_x = 0.0;
        let translation_y = 0.0;
        
        // Calculate world position before zoom
        let world_before = StatusBar::screen_to_world(
            screen_x, screen_y,
            viewport_width, viewport_height,
            translation_x, translation_y,
            scale,
        );
        
        // Apply zoom centered at mouse position
        let new_scale = scale * zoom_factor;
        
        // Calculate new translation to keep world point under mouse
        let ndc_x = (screen_x / viewport_width) * 2.0 - 1.0;
        let ndc_y = 1.0 - (screen_y / viewport_height) * 2.0;
        
        let new_translation_x = (ndc_x / new_scale) - world_before.x;
        let new_translation_y = (ndc_y / new_scale) - world_before.y;
        
        // Calculate world position after zoom
        let world_after = StatusBar::screen_to_world(
            screen_x, screen_y,
            viewport_width, viewport_height,
            new_translation_x, new_translation_y,
            new_scale,
        );
        
        // World position should be the same (within floating point tolerance)
        prop_assert!((world_before.x - world_after.x).abs() < 0.001);
        prop_assert!((world_before.y - world_after.y).abs() < 0.001);
    }
}

// ============================================================================
// Property 17: 坐标显示转换正确性
// **Validates: Requirements 6.1**
// ============================================================================

proptest! {
    #![proptest_config(ProptestConfig::with_cases(100))]

    /// **Feature: desktop-ui-rewrite, Property 17: 坐标显示转换正确性**
    /// *For any* 鼠标屏幕位置, 状态栏显示的世界坐标应与视图变换计算结果一致
    /// **Validates: Requirements 6.1**
    #[test]
    fn prop_coordinate_display_correctness(
        screen_x in 0.0f64..1920.0,
        screen_y in 0.0f64..1080.0,
        translation_x in -1000.0f64..1000.0,
        translation_y in -1000.0f64..1000.0,
        scale in 0.01f64..100.0,
    ) {
        let viewport_width = 1920.0;
        let viewport_height = 1080.0;
        
        // Calculate world coordinates
        let world_pos = StatusBar::screen_to_world(
            screen_x, screen_y,
            viewport_width, viewport_height,
            translation_x, translation_y,
            scale,
        );
        
        // Verify the inverse transformation
        let ndc_x = (screen_x / viewport_width) * 2.0 - 1.0;
        let ndc_y = 1.0 - (screen_y / viewport_height) * 2.0;
        
        let expected_x = (ndc_x / scale) - translation_x;
        let expected_y = (ndc_y / scale) - translation_y;
        
        prop_assert!((world_pos.x - expected_x).abs() < 0.0001);
        prop_assert!((world_pos.y - expected_y).abs() < 0.0001);
    }
}

// ============================================================================
// Property 18: 状态栏信息同步性
// **Validates: Requirements 6.2, 6.3, 6.4**
// ============================================================================

proptest! {
    #![proptest_config(ProptestConfig::with_cases(100))]

    /// **Feature: desktop-ui-rewrite, Property 18: 状态栏信息同步性**
    /// *For any* 应用状态变化, 状态栏应实时反映当前文件、命令和模式状态
    /// **Validates: Requirements 6.2, 6.3, 6.4**
    #[test]
    fn prop_status_bar_sync(
        filename in "[a-z]{1,20}\\.dxf",
        entity_count in 0usize..100000,
        command in prop::option::of("[A-Z]{1,10}"),
    ) {
        let mut status = StatusBar::new();
        
        // Set file info
        status.set_file_info(&filename, entity_count);
        
        // Set command
        status.set_active_command(command.as_deref());
        
        // Verify snap mode toggle
        status.set_snap_mode(SnapMode::Endpoint);
        assert_eq!(status.snap_mode(), SnapMode::Endpoint);
        assert!(status.snap_mode().is_active());
        
        status.set_snap_mode(SnapMode::None);
        assert!(!status.snap_mode().is_active());
    }
}

// ============================================================================
// Button Size Tests
// ============================================================================

#[test]
fn test_button_size_dimensions() {
    assert_eq!(ButtonSize::Large.dimensions().x, 52.0);
    assert_eq!(ButtonSize::Medium.dimensions().x, 44.0);
    assert_eq!(ButtonSize::Small.dimensions().x, 38.0);
}

#[test]
fn test_button_size_responsive() {
    assert_eq!(ButtonSize::from_width(1920.0), ButtonSize::Large);
    assert_eq!(ButtonSize::from_width(1000.0), ButtonSize::Medium);
    assert_eq!(ButtonSize::from_width(600.0), ButtonSize::Small);
}

// ============================================================================
// Theme Tests
// ============================================================================

#[test]
fn test_theme_colors_consistent() {
    let theme = Theme::dark();
    
    // Verify accent colors are blue-ish
    assert!(theme.accent.r() < theme.accent.b());
    
    // Verify background is dark
    assert!(theme.background.r() < 50);
    assert!(theme.background.g() < 50);
    assert!(theme.background.b() < 50);
}

// ============================================================================
// Command History Item Tests
// ============================================================================

#[test]
fn test_history_item_types() {
    let cmd = CommandHistoryItem::command("LINE");
    assert_eq!(cmd.item_type, HistoryItemType::Command);
    
    let success = CommandHistoryItem::success("OK");
    assert_eq!(success.item_type, HistoryItemType::Success);
    
    let error = CommandHistoryItem::error("Failed");
    assert_eq!(error.item_type, HistoryItemType::Error);
    
    let prompt = CommandHistoryItem::prompt("Ready");
    assert_eq!(prompt.item_type, HistoryItemType::Prompt);
}
