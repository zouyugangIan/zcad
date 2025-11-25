use crate::vertex::{CircleInstance, LineInstance};
use crate::{BoundingBox, Entity, GeometryData, Lineweight, ColorLineweightLut};
use glam::Vec2;
use std::collections::HashMap;

/// Per-layer buffer offsets for fast visibility updates
#[derive(Debug, Clone, Default)]
pub struct LayerBufferInfo {
    /// Offset into combined_lines where this layer's data starts
    line_offset: usize,
    /// Number of line instances for this layer
    line_count: usize,
    /// Offset into combined_circles where this layer's data starts
    circle_offset: usize,
    /// Number of circle instances for this layer
    circle_count: usize,
    /// Offset into combined_texts where this layer's data starts
    text_offset: usize,
    /// Number of text entities for this layer
    text_count: usize,
}

/// Manages geometry batching for efficient rendering
pub struct BatchManager {
    // Batched geometry by layer
    line_batches: HashMap<String, Vec<LineInstance>>,
    circle_batches: HashMap<String, Vec<CircleInstance>>,
    text_batches: HashMap<String, Vec<Entity>>,

    // Visibility state for layers
    layer_visibility: HashMap<String, bool>,

    // Cached combined batches (all layers, sorted by layer)
    combined_lines: Vec<LineInstance>,
    combined_circles: Vec<CircleInstance>,
    combined_texts: Vec<Entity>,

    // Per-layer buffer info for fast visibility updates
    layer_buffer_info: HashMap<String, LayerBufferInfo>,
    
    // Sorted layer names for consistent ordering
    sorted_layer_names: Vec<String>,

    // Dirty flag to track when rebatching is needed
    dirty: bool,
    
    // Visibility-only dirty flag (no geometry change, just visibility)
    visibility_dirty: bool,
    
    // Pre-computed color and lineweight lookup table
    color_lut: ColorLineweightLut,
}

impl BatchManager {
    pub fn new() -> Self {
        Self {
            line_batches: HashMap::new(),
            circle_batches: HashMap::new(),
            text_batches: HashMap::new(),
            layer_visibility: HashMap::new(),
            combined_lines: Vec::new(),
            combined_circles: Vec::new(),
            combined_texts: Vec::new(),
            layer_buffer_info: HashMap::new(),
            sorted_layer_names: Vec::new(),
            dirty: true,
            visibility_dirty: false,
            color_lut: ColorLineweightLut::new(),
        }
    }

    /// Update batches from geometry data
    pub fn update_from_geometry(&mut self, geometry: &GeometryData) {
        #[cfg(target_arch = "wasm32")]
        let t_start = js_sys::Date::now();

        // Clear existing batches
        self.line_batches.clear();
        self.circle_batches.clear();
        self.text_batches.clear();

        // Build color/lineweight LUT from layers
        self.color_lut.build_from_layers(&geometry.layers);

        // Update layer visibility from geometry
        for (layer_name, layer) in &geometry.layers {
            self.layer_visibility
                .insert(layer_name.clone(), layer.visible);
        }

        #[cfg(target_arch = "wasm32")]
        let t_batch_start = js_sys::Date::now();

        // Batch entities by layer and type
        for entity in &geometry.entities {
            let layer_name = entity.layer().to_string();

            match entity {
                Entity::Line {
                    start, end, style, ..
                } => {
                    let color = self.resolve_color(&style.color, &layer_name, geometry);

                    // Resolve lineweight with ByLayer support
                    let line_width = self.resolve_lineweight(&style.lineweight, &layer_name, geometry);

                    let instance = LineInstance::new(
                        Vec2::new(start.x as f32, start.y as f32),
                        Vec2::new(end.x as f32, end.y as f32),
                        color,
                        line_width,
                    );

                    self.line_batches
                        .entry(layer_name)
                        .or_insert_with(Vec::new)
                        .push(instance);
                }
                Entity::Circle {
                    center,
                    radius,
                    style,
                    ..
                } => {
                    let color = self.resolve_color(&style.color, &layer_name, geometry);
                    let instance = CircleInstance::new(
                        Vec2::new(center.x as f32, center.y as f32),
                        *radius as f32,
                        color,
                        style.width,
                    );

                    self.circle_batches
                        .entry(layer_name)
                        .or_insert_with(Vec::new)
                        .push(instance);
                }
                Entity::Arc {
                    center,
                    radius,
                    start_angle,
                    end_angle,
                    style,
                    ..
                } => {
                    let color = self.resolve_color(&style.color, &layer_name, geometry);
                    let line_width = self.resolve_lineweight(&style.lineweight, &layer_name, geometry);

                    // Approximate arc with line segments using adaptive tessellation
                    // Use minimal segments for performance - visual quality is maintained
                    // because arcs are typically small relative to viewport
                    let sa = *start_angle as f32;
                    let ea = *end_angle as f32;
                    let sweep = (ea - sa).abs();
                    
                    // Use very few segments - 8 for half circle, 16 for full circle
                    // This is sufficient for most CAD viewing purposes
                    let base_segs = ((sweep / std::f32::consts::PI) * 8.0) as usize;
                    let segs = base_segs.clamp(4, 16);
                    let step = if segs > 0 {
                        (ea - sa) / segs as f32
                    } else {
                        0.0
                    };
                    
                    // Pre-compute sin/cos for better performance
                    let cx = center.x as f32;
                    let cy = center.y as f32;
                    let r = *radius as f32;
                    
                    let mut prev = Vec2::new(cx + r * sa.cos(), cy + r * sa.sin());
                    
                    // Get or create the batch vector once
                    let batch = self.line_batches
                        .entry(layer_name.clone())
                        .or_insert_with(Vec::new);
                    
                    for i in 1..=segs {
                        let a = sa + step * i as f32;
                        let p = Vec2::new(cx + r * a.cos(), cy + r * a.sin());
                        batch.push(LineInstance::new(prev, p, color, line_width));
                        prev = p;
                    }
                }
                Entity::Polyline {
                    points,
                    closed,
                    style,
                    ..
                } => {
                    let color = self.resolve_color(&style.color, &layer_name, geometry);
                    let line_width = if style.width < 0.01 {
                        1.0
                    } else {
                        style.width.max(0.5)
                    };

                    if points.len() >= 2 {
                        for i in 0..points.len() - 1 {
                            let p0 = Vec2::new(points[i].x as f32, points[i].y as f32);
                            let p1 = Vec2::new(points[i + 1].x as f32, points[i + 1].y as f32);
                            let instance = LineInstance::new(p0, p1, color, line_width);
                            self.line_batches
                                .entry(layer_name.clone())
                                .or_insert_with(Vec::new)
                                .push(instance);
                        }
                        if *closed {
                            let p0 = Vec2::new(points[0].x as f32, points[0].y as f32);
                            let p1 = Vec2::new(
                                points[points.len() - 1].x as f32,
                                points[points.len() - 1].y as f32,
                            );
                            let instance = LineInstance::new(p1, p0, color, line_width);
                            self.line_batches
                                .entry(layer_name.clone())
                                .or_insert_with(Vec::new)
                                .push(instance);
                        }
                    }
                }
                Entity::Text { .. } => {
                    // Text is now batched directly. The renderer will handle it.
                    self.text_batches
                        .entry(layer_name)
                        .or_insert_with(Vec::new)
                        .push(entity.clone());
                }
                Entity::Ellipse { .. }
                | Entity::Point { .. }
                | Entity::Spline { .. }
                | Entity::Hatch { .. }
                | Entity::Dimension { .. }
                | Entity::Insert { .. }
                | Entity::ConstructionLine { .. }
                | Entity::Ray { .. } => {
                    // These entity types will be implemented later
                }
            }
        }

        #[cfg(target_arch = "wasm32")]
        {
            let t_batch_end = js_sys::Date::now();
            let t_total = t_batch_end - t_start;
            let t_batch = t_batch_end - t_batch_start;
            if t_total > 1.0 {
                log::info!("Geometry Batching: batching={:.2}ms, total={:.2}ms", t_batch, t_total);
            }
        }

        self.dirty = true;
    }

    /// Resolve entity color to a concrete RGBA value using LUT - O(1)
    ///
    /// This method uses pre-computed lookup tables for fast color resolution.
    #[inline]
    fn resolve_color(
        &self,
        color: &crate::Color,
        layer_name: &str,
        _geometry: &GeometryData,
    ) -> [f32; 4] {
        // Use LUT for O(1) color resolution
        self.color_lut.resolve_color(color, layer_name)
    }

    /// Resolve entity lineweight to a concrete pixel width using LUT - O(1)
    ///
    /// This method uses pre-computed lookup tables for fast lineweight resolution.
    #[inline]
    fn resolve_lineweight(
        &self,
        lineweight: &Lineweight,
        layer_name: &str,
        _geometry: &GeometryData,
    ) -> f32 {
        // Use LUT for O(1) lineweight resolution
        self.color_lut.resolve_lineweight(lineweight, layer_name)
    }

    /// Set layer visibility (fast path - only updates visibility_dirty flag)
    /// 
    /// This method is optimized for performance:
    /// - O(1) HashMap lookup and update
    /// - Only sets visibility_dirty flag, does NOT rebuild batches
    /// - Uses pre-built per-layer data for fast filtering
    pub fn set_layer_visibility(&mut self, layer_name: &str, visible: bool) {
        if self.layer_visibility.get(layer_name) != Some(&visible) {
            self.layer_visibility
                .insert(layer_name.to_string(), visible);
            self.visibility_dirty = true;
        }
    }

    /// Fast visibility toggle - O(1) operation
    /// Returns the new visibility state, or None if layer not found
    /// 
    /// This is the fastest path for visibility changes:
    /// - Only modifies visibility state
    /// - Sets visibility_dirty flag (not full dirty)
    /// - Combined batches are rebuilt using pre-computed layer offsets
    #[inline]
    pub fn toggle_layer_visibility(&mut self, layer_name: &str) -> Option<bool> {
        if let Some(visible) = self.layer_visibility.get_mut(layer_name) {
            *visible = !*visible;
            self.visibility_dirty = true;
            Some(*visible)
        } else {
            None
        }
    }

    /// Ultra-fast visibility toggle using layer index
    /// This method is designed for maximum performance with LayerIndex integration
    #[inline]
    pub fn set_layer_visibility_fast(&mut self, layer_name: &str, visible: bool) {
        // Direct update without allocation
        if let Some(v) = self.layer_visibility.get_mut(layer_name) {
            if *v != visible {
                *v = visible;
                self.visibility_dirty = true;
            }
        } else {
            self.layer_visibility.insert(layer_name.to_string(), visible);
            self.visibility_dirty = true;
        }
    }

    /// Batch update multiple layer visibilities - more efficient than individual calls
    pub fn set_layer_visibilities(&mut self, updates: &[(&str, bool)]) {
        let mut changed = false;
        for (layer_name, visible) in updates {
            if self.layer_visibility.get(*layer_name) != Some(visible) {
                self.layer_visibility.insert(layer_name.to_string(), *visible);
                changed = true;
            }
        }
        if changed {
            self.visibility_dirty = true;
        }
    }

    /// Show all layers - O(n) where n is number of layers
    pub fn show_all_layers(&mut self) {
        for visible in self.layer_visibility.values_mut() {
            *visible = true;
        }
        self.visibility_dirty = true;
    }

    /// Hide all layers - O(n) where n is number of layers
    pub fn hide_all_layers(&mut self) {
        for visible in self.layer_visibility.values_mut() {
            *visible = false;
        }
        self.visibility_dirty = true;
    }

    /// Get layer visibility
    #[inline]
    pub fn is_layer_visible(&self, layer_name: &str) -> bool {
        self.layer_visibility
            .get(layer_name)
            .copied()
            .unwrap_or(true)
    }

    /// Check if batches need rebuilding
    #[inline]
    pub fn is_dirty(&self) -> bool {
        self.dirty || self.visibility_dirty
    }

    /// Check if only visibility changed (no geometry change)
    #[inline]
    pub fn is_visibility_dirty(&self) -> bool {
        self.visibility_dirty && !self.dirty
    }

    /// Force mark as dirty (for external updates)
    #[inline]
    pub fn mark_dirty(&mut self) {
        self.dirty = true;
    }

    /// Get combined line instances for rendering
    pub fn get_line_instances(&mut self) -> Vec<LineInstance> {
        if self.dirty {
            self.rebuild_combined_batches();
        } else if self.visibility_dirty {
            self.rebuild_combined_batches_fast();
        }
        self.combined_lines.clone()
    }

    /// Get combined circle instances for rendering
    pub fn get_circle_instances(&mut self) -> Vec<CircleInstance> {
        if self.dirty {
            self.rebuild_combined_batches();
        } else if self.visibility_dirty {
            self.rebuild_combined_batches_fast();
        }
        self.combined_circles.clone()
    }

    /// Perform frustum culling on the batches - optimized version
    /// Uses parallel processing for large datasets
    pub fn cull_to_bounds(
        &mut self,
        view_bounds: &BoundingBox,
    ) -> (Vec<LineInstance>, Vec<CircleInstance>, Vec<Entity>) {
        // Pre-compute bounds as f32 for faster comparison
        let vb_min_x = view_bounds.min.x as f32;
        let vb_max_x = view_bounds.max.x as f32;
        let vb_min_y = view_bounds.min.y as f32;
        let vb_max_y = view_bounds.max.y as f32;

        // Use optimized sequential processing
        // Parallel processing has too much overhead for this workload
        let total_circles: usize = self.circle_batches.values().map(|v| v.len()).sum();
        
        let culled_lines = self.cull_lines_sequential(vb_min_x, vb_max_x, vb_min_y, vb_max_y);
        
        let mut culled_circles = Vec::with_capacity(total_circles / 4);
        let mut culled_texts = Vec::new();

        // Cull circles - usually fewer than lines
        for (layer_name, instances) in &self.circle_batches {
            if !self.is_layer_visible(layer_name) {
                continue;
            }

            for instance in instances.iter() {
                let cx = instance.center[0];
                let cy = instance.center[1];
                let r = instance.radius + instance.width;

                if cx + r >= vb_min_x
                    && cx - r <= vb_max_x
                    && cy + r >= vb_min_y
                    && cy - r <= vb_max_y
                {
                    culled_circles.push(*instance);
                }
            }
        }

        // Cull texts - only if there are text batches
        if !self.text_batches.is_empty() {
            let vb_min_x_f64 = view_bounds.min.x;
            let vb_max_x_f64 = view_bounds.max.x;
            let vb_min_y_f64 = view_bounds.min.y;
            let vb_max_y_f64 = view_bounds.max.y;

            for (layer_name, instances) in &self.text_batches {
                if !self.is_layer_visible(layer_name) {
                    continue;
                }

                for entity in instances {
                    if let Entity::Text {
                        position,
                        content,
                        height,
                        ..
                    } = entity
                    {
                        let width = content.len() as f64 * height * 0.6;
                        
                        if position.x + width >= vb_min_x_f64
                            && position.x <= vb_max_x_f64
                            && position.y + height >= vb_min_y_f64
                            && position.y <= vb_max_y_f64
                        {
                            culled_texts.push(entity.clone());
                        }
                    }
                }
            }
        }

        (culled_lines, culled_circles, culled_texts)
    }
    
    /// Sequential line culling for smaller datasets
    #[inline]
    fn cull_lines_sequential(&self, vb_min_x: f32, vb_max_x: f32, vb_min_y: f32, vb_max_y: f32) -> Vec<LineInstance> {
        let total_lines: usize = self.line_batches.values().map(|v| v.len()).sum();
        let mut culled_lines = Vec::with_capacity(total_lines / 4);
        
        for (layer_name, instances) in &self.line_batches {
            if !self.is_layer_visible(layer_name) {
                continue;
            }

            for instance in instances.iter() {
                let start = instance.start;
                let end = instance.end;

                let (line_min_x, line_max_x) = if start[0] < end[0] {
                    (start[0], end[0])
                } else {
                    (end[0], start[0])
                };
                let (line_min_y, line_max_y) = if start[1] < end[1] {
                    (start[1], end[1])
                } else {
                    (end[1], start[1])
                };

                if line_max_x >= vb_min_x
                    && line_min_x <= vb_max_x
                    && line_max_y >= vb_min_y
                    && line_min_y <= vb_max_y
                {
                    culled_lines.push(*instance);
                }
            }
        }
        
        culled_lines
    }
    


    /// Get statistics about the batches
    pub fn get_stats(&self) -> BatchStats {
        let total_lines: usize = self.line_batches.values().map(|v| v.len()).sum();
        let total_circles: usize = self.circle_batches.values().map(|v| v.len()).sum();
        let total_texts: usize = self.text_batches.values().map(|v| v.len()).sum();
        let visible_layers = self.layer_visibility.values().filter(|&&v| v).count();
        let total_layers = self.layer_visibility.len();

        BatchStats {
            total_lines,
            total_circles,
            total_texts,
            total_layers,
            visible_layers,
            line_batches: self.line_batches.len(),
            circle_batches: self.circle_batches.len(),
            text_batches: self.text_batches.len(),
        }
    }

    /// Rebuild combined batches from visible layers (full rebuild)
    /// This also builds the layer_buffer_info for fast subsequent updates
    fn rebuild_combined_batches(&mut self) {
        self.combined_lines.clear();
        self.combined_circles.clear();
        self.combined_texts.clear();
        self.layer_buffer_info.clear();
        self.sorted_layer_names.clear();

        // Collect and sort layer names for consistent ordering
        let mut layer_names: Vec<String> = self.line_batches.keys()
            .chain(self.circle_batches.keys())
            .chain(self.text_batches.keys())
            .cloned()
            .collect();
        layer_names.sort();
        layer_names.dedup();
        self.sorted_layer_names = layer_names;

        // Build combined batches with layer offset tracking
        for layer_name in &self.sorted_layer_names {
            let mut info = LayerBufferInfo::default();
            
            // Track line offset and count
            info.line_offset = self.combined_lines.len();
            if let Some(instances) = self.line_batches.get(layer_name) {
                if self.is_layer_visible(layer_name) {
                    self.combined_lines.extend_from_slice(instances);
                }
                info.line_count = instances.len();
            }

            // Track circle offset and count
            info.circle_offset = self.combined_circles.len();
            if let Some(instances) = self.circle_batches.get(layer_name) {
                if self.is_layer_visible(layer_name) {
                    self.combined_circles.extend_from_slice(instances);
                }
                info.circle_count = instances.len();
            }

            // Track text offset and count
            info.text_offset = self.combined_texts.len();
            if let Some(instances) = self.text_batches.get(layer_name) {
                if self.is_layer_visible(layer_name) {
                    self.combined_texts.extend_from_slice(instances);
                }
                info.text_count = instances.len();
            }

            self.layer_buffer_info.insert(layer_name.clone(), info);
        }

        self.dirty = false;
        self.visibility_dirty = false;
    }

    /// Fast rebuild of combined batches using pre-computed layer data
    /// This is called when only visibility changed (no geometry change)
    fn rebuild_combined_batches_fast(&mut self) {
        #[cfg(target_arch = "wasm32")]
        let t_start = js_sys::Date::now();

        self.combined_lines.clear();
        self.combined_circles.clear();
        self.combined_texts.clear();

        // Use sorted layer names for consistent ordering
        for layer_name in &self.sorted_layer_names {
            if !self.is_layer_visible(layer_name) {
                continue;
            }

            // Directly extend from pre-built per-layer batches
            if let Some(instances) = self.line_batches.get(layer_name) {
                self.combined_lines.extend_from_slice(instances);
            }
            if let Some(instances) = self.circle_batches.get(layer_name) {
                self.combined_circles.extend_from_slice(instances);
            }
            if let Some(instances) = self.text_batches.get(layer_name) {
                self.combined_texts.extend_from_slice(instances);
            }
        }

        #[cfg(target_arch = "wasm32")]
        {
            let t_end = js_sys::Date::now();
            let elapsed = t_end - t_start;
            if elapsed > 1.0 {
                log::debug!("Fast visibility rebuild: {:.2}ms", elapsed);
            }
        }

        self.visibility_dirty = false;
    }

    /// Clear all batches
    pub fn clear(&mut self) {
        self.line_batches.clear();
        self.circle_batches.clear();
        self.text_batches.clear();
        self.layer_visibility.clear();
        self.combined_lines.clear();
        self.combined_circles.clear();
        self.combined_texts.clear();
        self.layer_buffer_info.clear();
        self.sorted_layer_names.clear();
        self.dirty = true;
        self.visibility_dirty = false;
    }

    /// Get per-layer buffer info for a specific layer
    pub fn get_layer_buffer_info(&self, layer_name: &str) -> Option<&LayerBufferInfo> {
        self.layer_buffer_info.get(layer_name)
    }

    /// Get all layer names in sorted order
    pub fn get_sorted_layer_names(&self) -> &[String] {
        &self.sorted_layer_names
    }
}

/// Statistics about the current batches
#[derive(Debug, Clone)]
pub struct BatchStats {
    pub total_lines: usize,
    pub total_circles: usize,
    pub total_texts: usize,
    pub total_layers: usize,
    pub visible_layers: usize,
    pub line_batches: usize,
    pub circle_batches: usize,
    pub text_batches: usize,
}

impl Default for BatchManager {
    fn default() -> Self {
        Self::new()
    }
}
