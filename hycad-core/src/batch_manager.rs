use crate::vertex::{CircleInstance, LineInstance};
use crate::{BoundingBox, Entity, GeometryData, Lineweight};
use glam::Vec2;
use std::collections::HashMap;

/// Manages geometry batching for efficient rendering
pub struct BatchManager {
    // Batched geometry by layer
    line_batches: HashMap<String, Vec<LineInstance>>,
    circle_batches: HashMap<String, Vec<CircleInstance>>,
    text_batches: HashMap<String, Vec<Entity>>,

    // Visibility state for layers
    layer_visibility: HashMap<String, bool>,

    // Cached combined batches
    combined_lines: Vec<LineInstance>,
    combined_circles: Vec<CircleInstance>,
    combined_texts: Vec<Entity>,

    // Dirty flag to track when rebatching is needed
    dirty: bool,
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
            dirty: true,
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

                    // Approximate arc with line segments (conservative tesselation)
                    let sa = *start_angle as f32;
                    let ea = *end_angle as f32;
                    let sweep = (ea - sa).abs();
                    let segs = ((sweep * 180.0 / std::f32::consts::PI) as usize).clamp(16, 360);
                    let step = if segs > 0 {
                        (ea - sa) / segs as f32
                    } else {
                        0.0
                    };
                    let mut prev = Vec2::new(
                        center.x as f32 + (*radius as f32) * sa.cos(),
                        center.y as f32 + (*radius as f32) * sa.sin(),
                    );
                    for i in 1..=segs {
                        let a = sa + step * i as f32;
                        let p = Vec2::new(
                            center.x as f32 + (*radius as f32) * a.cos(),
                            center.y as f32 + (*radius as f32) * a.sin(),
                        );
                        let instance = LineInstance::new(prev, p, color, line_width);
                        self.line_batches
                            .entry(layer_name.clone())
                            .or_insert_with(Vec::new)
                            .push(instance);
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

    /// Resolve entity color to a concrete RGBA value
    ///
    /// This method resolves colors with background awareness.
    /// The background is assumed to be dark (0.1, 0.1, 0.1) by default.
    fn resolve_color(
        &self,
        color: &crate::Color,
        layer_name: &str,
        geometry: &GeometryData,
    ) -> [f32; 4] {
        let layer = geometry.layers.get(layer_name);

        // Background is dark (luminance = 0.1)
        let background_is_dark = true;

        let (r, g, b, a) = color.resolve_with_background(layer, background_is_dark);

        // Debug: Log color resolution for first few entities
        {
            use log::info;
            use std::sync::atomic::{AtomicUsize, Ordering};
            static COUNTER: AtomicUsize = AtomicUsize::new(0);

            let count = COUNTER.fetch_add(1, Ordering::Relaxed);
            if count < 10 {
                info!(
                    "Color #{}: {:?} on layer '{}' -> RGBA({}, {}, {}, {})",
                    count, color, layer_name, r, g, b, a
                );
            }
        }

        [
            r as f32 / 255.0,
            g as f32 / 255.0,
            b as f32 / 255.0,
            a as f32 / 255.0,
        ]
    }

    /// Resolve entity lineweight to a concrete pixel width
    ///
    /// This method resolves ByLayer/ByBlock/Default lineweights.
    fn resolve_lineweight(
        &self,
        lineweight: &Lineweight,
        layer_name: &str,
        geometry: &GeometryData,
    ) -> f32 {
        let resolved_mm = match lineweight {
            Lineweight::Millimeters(mm) => *mm,
            Lineweight::ByLayer => {
                // Get lineweight from layer
                if let Some(layer) = geometry.layers.get(layer_name) {
                    let lw = layer.effective_lineweight();
                    // Debug log for ByLayer resolution
                    #[cfg(target_arch = "wasm32")]
                    {
                        use std::sync::atomic::{AtomicUsize, Ordering};
                        static LOG_COUNT: AtomicUsize = AtomicUsize::new(0);
                        let count = LOG_COUNT.fetch_add(1, Ordering::Relaxed);
                        if count < 20 {
                            log::info!("[LINEWEIGHT] ByLayer on '{}' resolved to {:.2}mm", layer_name, lw);
                        }
                    }
                    lw
                } else {
                    0.25 // Default
                }
            }
            Lineweight::ByBlock => {
                // For now, use default (block lineweight not yet implemented)
                0.25
            }
            Lineweight::Default => 0.25,
        };
        
        // Debug: Log non-ByLayer lineweights
        #[cfg(target_arch = "wasm32")]
        {
            use std::sync::atomic::{AtomicUsize, Ordering};
            static LOG_COUNT2: AtomicUsize = AtomicUsize::new(0);
            let count = LOG_COUNT2.fetch_add(1, Ordering::Relaxed);
            if count < 20 && !matches!(lineweight, Lineweight::ByLayer) {
                log::info!("[LINEWEIGHT] Entity has {:?} = {:.2}mm on layer '{}'", lineweight, resolved_mm, layer_name);
            }
        }
        
        // Convert mm to a reasonable pixel width
        // Use a simple scaling: 1mm ≈ 4 pixels at default zoom
        // This will be further adjusted by the renderer's lineweight_resolver
        let pixel_width = if resolved_mm < 0.01 {
            1.0 // Minimum 1 pixel
        } else {
            (resolved_mm * 4.0).max(0.5) // Scale mm to pixels
        };
        
        pixel_width
    }

    /// Set layer visibility
    pub fn set_layer_visibility(&mut self, layer_name: &str, visible: bool) {
        if self.layer_visibility.get(layer_name) != Some(&visible) {
            self.layer_visibility
                .insert(layer_name.to_string(), visible);
            self.dirty = true;
        }
    }

    /// Get layer visibility
    pub fn is_layer_visible(&self, layer_name: &str) -> bool {
        self.layer_visibility
            .get(layer_name)
            .copied()
            .unwrap_or(true)
    }

    /// Get combined line instances for rendering
    pub fn get_line_instances(&mut self) -> Vec<LineInstance> {
        if self.dirty {
            self.rebuild_combined_batches();
        }
        self.combined_lines.clone()
    }

    /// Get combined circle instances for rendering
    pub fn get_circle_instances(&mut self) -> Vec<CircleInstance> {
        if self.dirty {
            self.rebuild_combined_batches();
        }
        self.combined_circles.clone()
    }

    /// Perform frustum culling on the batches
    pub fn cull_to_bounds(
        &mut self,
        view_bounds: &BoundingBox,
    ) -> (Vec<LineInstance>, Vec<CircleInstance>, Vec<Entity>) {
        let mut culled_lines = Vec::new();
        let mut culled_circles = Vec::new();
        let mut culled_texts = Vec::new();

        // Cull lines
        for (layer_name, instances) in &self.line_batches {
            if !self.is_layer_visible(layer_name) {
                continue;
            }

            for instance in instances {
                // Simple bounding box check for lines
                let start = Vec2::from_array(instance.start);
                let end = Vec2::from_array(instance.end);

                let line_min_x = start.x.min(end.x);
                let line_max_x = start.x.max(end.x);
                let line_min_y = start.y.min(end.y);
                let line_max_y = start.y.max(end.y);

                // Check if line intersects view bounds
                if line_max_x >= view_bounds.min.x as f32
                    && line_min_x <= view_bounds.max.x as f32
                    && line_max_y >= view_bounds.min.y as f32
                    && line_min_y <= view_bounds.max.y as f32
                {
                    culled_lines.push(*instance);
                }
            }
        }

        // Cull circles
        for (layer_name, instances) in &self.circle_batches {
            if !self.is_layer_visible(layer_name) {
                continue;
            }

            for instance in instances {
                let center = Vec2::from_array(instance.center);
                let radius = instance.radius + instance.width;

                // Check if circle intersects view bounds
                if center.x + radius >= view_bounds.min.x as f32
                    && center.x - radius <= view_bounds.max.x as f32
                    && center.y + radius >= view_bounds.min.y as f32
                    && center.y - radius <= view_bounds.max.y as f32
                {
                    culled_circles.push(*instance);
                }
            }
        }

        // Cull texts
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
                    // Simple bounding box check for text
                    let width = content.len() as f64 * height * 0.6; // Approximate
                    let text_min_x = position.x;
                    let text_max_x = position.x + width;
                    let text_min_y = position.y;
                    let text_max_y = position.y + height;

                    if text_max_x >= view_bounds.min.x
                        && text_min_x <= view_bounds.max.x
                        && text_max_y >= view_bounds.min.y
                        && text_min_y <= view_bounds.max.y
                    {
                        culled_texts.push(entity.clone());
                    }
                }
            }
        }

        (culled_lines, culled_circles, culled_texts)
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

    /// Rebuild combined batches from visible layers
    fn rebuild_combined_batches(&mut self) {
        self.combined_lines.clear();
        self.combined_circles.clear();
        self.combined_texts.clear();

        // Combine visible line batches
        for (layer_name, instances) in &self.line_batches {
            if self.is_layer_visible(layer_name) {
                self.combined_lines.extend_from_slice(instances);
            }
        }

        // Combine visible circle batches
        for (layer_name, instances) in &self.circle_batches {
            if self.is_layer_visible(layer_name) {
                self.combined_circles.extend_from_slice(instances);
            }
        }

        // Combine visible text batches
        for (layer_name, instances) in &self.text_batches {
            if self.is_layer_visible(layer_name) {
                self.combined_texts.extend_from_slice(instances);
            }
        }

        self.dirty = false;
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
        self.dirty = true;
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
