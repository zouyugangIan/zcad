//! Lyon-based line tessellator for high-quality rendering
//!
//! This module provides tessellation of lines, arcs, and curves into triangle meshes
//! for GPU rendering with proper lineweights, caps, and joins.

use hycad_core_types::Point2D;
use lyon::geom::point;
use lyon::path::Path;
use lyon::tessellation::{
    BuffersBuilder, StrokeOptions, StrokeTessellator, StrokeVertex, VertexBuffers,
};

/// Render quality mode
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum RenderQuality {
    /// Fast mode using LineList (1px lines)
    #[default]
    Draft,
    /// High quality mode using tessellated triangles
    High,
}

/// Line cap style
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum CapStyle {
    /// Flat cap at line end
    #[default]
    Butt,
    /// Square cap extending beyond line end
    Square,
    /// Rounded cap
    Round,
}

impl From<CapStyle> for lyon::tessellation::LineCap {
    fn from(cap: CapStyle) -> Self {
        match cap {
            CapStyle::Butt => lyon::tessellation::LineCap::Butt,
            CapStyle::Square => lyon::tessellation::LineCap::Square,
            CapStyle::Round => lyon::tessellation::LineCap::Round,
        }
    }
}

/// Line join style
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum JoinStyle {
    /// Sharp corner (with miter limit)
    #[default]
    Miter,
    /// Beveled corner
    Bevel,
    /// Rounded corner
    Round,
}


impl From<JoinStyle> for lyon::tessellation::LineJoin {
    fn from(join: JoinStyle) -> Self {
        match join {
            JoinStyle::Miter => lyon::tessellation::LineJoin::Miter,
            JoinStyle::Bevel => lyon::tessellation::LineJoin::Bevel,
            JoinStyle::Round => lyon::tessellation::LineJoin::Round,
        }
    }
}

/// Tessellated mesh output
#[derive(Debug, Clone, Default)]
pub struct TessellatedMesh {
    /// Vertex positions [x, y]
    pub vertices: Vec<[f32; 2]>,
    /// Triangle indices
    pub indices: Vec<u32>,
    /// UV coordinates for dash patterns (optional)
    pub uvs: Option<Vec<[f32; 2]>>,
}

/// Lyon-based line tessellator for high-quality rendering
#[derive(Debug, Clone)]
pub struct LyonTessellator {
    /// Current render quality mode
    quality: RenderQuality,
    /// Default line cap style
    default_cap: CapStyle,
    /// Default line join style
    default_join: JoinStyle,
    /// Miter limit for sharp corners
    miter_limit: f32,
}

impl Default for LyonTessellator {
    fn default() -> Self {
        Self {
            quality: RenderQuality::High,
            default_cap: CapStyle::Butt,
            default_join: JoinStyle::Miter,
            miter_limit: 4.0,
        }
    }
}

impl LyonTessellator {
    /// Create a new tessellator with default settings
    pub fn new() -> Self {
        Self::default()
    }

    /// Set the render quality mode
    pub fn with_quality(mut self, quality: RenderQuality) -> Self {
        self.quality = quality;
        self
    }

    /// Set the default cap style
    pub fn with_cap(mut self, cap: CapStyle) -> Self {
        self.default_cap = cap;
        self
    }

    /// Set the default join style
    pub fn with_join(mut self, join: JoinStyle) -> Self {
        self.default_join = join;
        self
    }

    /// Get the current quality mode
    pub fn quality(&self) -> RenderQuality {
        self.quality
    }

    /// Tessellate a polyline path into triangle mesh
    pub fn tessellate_path(
        &self,
        points: &[Point2D],
        closed: bool,
        lineweight: f64,
    ) -> TessellatedMesh {
        if points.len() < 2 {
            return TessellatedMesh::default();
        }

        // Build Lyon path
        let mut builder = Path::builder();
        builder.begin(point(points[0].x as f32, points[0].y as f32));
        
        for p in points.iter().skip(1) {
            builder.line_to(point(p.x as f32, p.y as f32));
        }
        
        if closed {
            builder.close();
        } else {
            builder.end(false);
        }
        
        let path = builder.build();

        // Configure stroke options
        let options = StrokeOptions::default()
            .with_line_width(lineweight as f32)
            .with_line_cap(self.default_cap.into())
            .with_line_join(self.default_join.into())
            .with_miter_limit(self.miter_limit);

        // Tessellate
        let mut geometry: VertexBuffers<[f32; 2], u32> = VertexBuffers::new();
        let mut tessellator = StrokeTessellator::new();

        let result = tessellator.tessellate_path(
            &path,
            &options,
            &mut BuffersBuilder::new(&mut geometry, |vertex: StrokeVertex| {
                [vertex.position().x, vertex.position().y]
            }),
        );

        if result.is_err() {
            return TessellatedMesh::default();
        }

        TessellatedMesh {
            vertices: geometry.vertices,
            indices: geometry.indices,
            uvs: None,
        }
    }


    /// Tessellate an arc into triangle mesh
    pub fn tessellate_arc(
        &self,
        center: Point2D,
        radius: f64,
        start_angle: f64,
        end_angle: f64,
        lineweight: f64,
    ) -> TessellatedMesh {
        // Generate arc points
        let angle_span = end_angle - start_angle;
        let num_segments = ((angle_span.abs() * radius / 0.5).ceil() as usize).max(8).min(360);
        
        let points: Vec<Point2D> = (0..=num_segments)
            .map(|i| {
                let t = i as f64 / num_segments as f64;
                let angle = start_angle + t * angle_span;
                Point2D::new(
                    center.x + radius * angle.cos(),
                    center.y + radius * angle.sin(),
                )
            })
            .collect();

        self.tessellate_path(&points, false, lineweight)
    }

    /// Tessellate a circle into triangle mesh
    pub fn tessellate_circle(
        &self,
        center: Point2D,
        radius: f64,
        lineweight: f64,
    ) -> TessellatedMesh {
        self.tessellate_arc(center, radius, 0.0, std::f64::consts::TAU, lineweight)
    }

    /// Apply dash pattern to a path, returning segments
    pub fn apply_dash_pattern(
        &self,
        points: &[Point2D],
        pattern: &[f64],
    ) -> Vec<Vec<Point2D>> {
        if points.len() < 2 || pattern.is_empty() {
            return vec![points.to_vec()];
        }

        let mut segments = Vec::new();
        let mut current_segment = Vec::new();
        let mut pattern_idx = 0;
        let mut pattern_remaining = pattern[0];
        let mut is_dash = true; // Start with dash (visible)

        let mut prev = points[0];
        current_segment.push(prev);

        for &curr in points.iter().skip(1) {
            let dx = curr.x - prev.x;
            let dy = curr.y - prev.y;
            let segment_length = (dx * dx + dy * dy).sqrt();
            
            if segment_length < 1e-10 {
                continue;
            }

            let dir_x = dx / segment_length;
            let dir_y = dy / segment_length;
            let mut remaining = segment_length;
            let mut pos = prev;

            while remaining > 1e-10 {
                if pattern_remaining <= remaining {
                    // Move to end of current pattern element
                    pos = Point2D::new(
                        pos.x + dir_x * pattern_remaining,
                        pos.y + dir_y * pattern_remaining,
                    );
                    remaining -= pattern_remaining;

                    if is_dash {
                        current_segment.push(pos);
                        if current_segment.len() >= 2 {
                            segments.push(current_segment);
                        }
                        current_segment = Vec::new();
                    }

                    // Move to next pattern element
                    pattern_idx = (pattern_idx + 1) % pattern.len();
                    pattern_remaining = pattern[pattern_idx];
                    is_dash = !is_dash;

                    if is_dash {
                        current_segment.push(pos);
                    }
                } else {
                    // Consume part of current pattern element
                    pattern_remaining -= remaining;
                    if is_dash {
                        current_segment.push(curr);
                    }
                    remaining = 0.0;
                }
            }

            prev = curr;
        }

        // Add final segment if it's a dash
        if is_dash && current_segment.len() >= 2 {
            segments.push(current_segment);
        }

        segments
    }

    /// Tessellate a dashed path
    pub fn tessellate_dashed_path(
        &self,
        points: &[Point2D],
        pattern: &[f64],
        lineweight: f64,
    ) -> TessellatedMesh {
        let segments = self.apply_dash_pattern(points, pattern);
        
        let mut combined = TessellatedMesh::default();
        
        for segment in segments {
            let mesh = self.tessellate_path(&segment, false, lineweight);
            let vertex_offset = combined.vertices.len() as u32;
            
            combined.vertices.extend(mesh.vertices);
            combined.indices.extend(mesh.indices.iter().map(|i| i + vertex_offset));
        }
        
        combined
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_tessellate_line() {
        let tessellator = LyonTessellator::new();
        let points = vec![
            Point2D::new(0.0, 0.0),
            Point2D::new(100.0, 0.0),
        ];
        
        let mesh = tessellator.tessellate_path(&points, false, 2.0);
        
        assert!(!mesh.vertices.is_empty());
        assert!(!mesh.indices.is_empty());
        assert_eq!(mesh.indices.len() % 3, 0); // Must be triangles
    }

    #[test]
    fn test_tessellate_polyline() {
        let tessellator = LyonTessellator::new();
        let points = vec![
            Point2D::new(0.0, 0.0),
            Point2D::new(50.0, 50.0),
            Point2D::new(100.0, 0.0),
        ];
        
        let mesh = tessellator.tessellate_path(&points, false, 2.0);
        
        assert!(!mesh.vertices.is_empty());
        assert!(!mesh.indices.is_empty());
    }

    #[test]
    fn test_tessellate_closed_polygon() {
        let tessellator = LyonTessellator::new();
        let points = vec![
            Point2D::new(0.0, 0.0),
            Point2D::new(100.0, 0.0),
            Point2D::new(100.0, 100.0),
            Point2D::new(0.0, 100.0),
        ];
        
        let mesh = tessellator.tessellate_path(&points, true, 2.0);
        
        assert!(!mesh.vertices.is_empty());
        assert!(!mesh.indices.is_empty());
    }

    #[test]
    fn test_tessellate_arc() {
        let tessellator = LyonTessellator::new();
        let mesh = tessellator.tessellate_arc(
            Point2D::new(50.0, 50.0),
            25.0,
            0.0,
            std::f64::consts::PI,
            2.0,
        );
        
        assert!(!mesh.vertices.is_empty());
        assert!(!mesh.indices.is_empty());
    }

    #[test]
    fn test_dash_pattern() {
        let tessellator = LyonTessellator::new();
        let points = vec![
            Point2D::new(0.0, 0.0),
            Point2D::new(100.0, 0.0),
        ];
        let pattern = vec![10.0, 5.0]; // 10 units dash, 5 units gap
        
        let segments = tessellator.apply_dash_pattern(&points, &pattern);
        
        // Should have multiple segments
        assert!(segments.len() > 1);
    }

    #[test]
    fn test_line_width_accuracy() {
        let tessellator = LyonTessellator::new();
        let points = vec![
            Point2D::new(0.0, 0.0),
            Point2D::new(100.0, 0.0),
        ];
        let lineweight = 10.0;
        
        let mesh = tessellator.tessellate_path(&points, false, lineweight);
        
        // Find min and max y coordinates to verify width
        let min_y = mesh.vertices.iter().map(|v| v[1]).fold(f32::INFINITY, f32::min);
        let max_y = mesh.vertices.iter().map(|v| v[1]).fold(f32::NEG_INFINITY, f32::max);
        let actual_width = max_y - min_y;
        
        // Width should be approximately equal to lineweight (within 10%)
        assert!((actual_width - lineweight as f32).abs() < lineweight as f32 * 0.1,
            "Expected width ~{}, got {}", lineweight, actual_width);
    }
}


impl LyonTessellator {
    /// Tessellate a path with UV coordinates for shader-based dashing
    /// 
    /// UV coordinates encode:
    /// - u: distance along the path (for dash pattern lookup)
    /// - v: perpendicular offset from center (-0.5 to 0.5)
    pub fn tessellate_path_with_uvs(
        &self,
        points: &[Point2D],
        closed: bool,
        lineweight: f64,
    ) -> TessellatedMesh {
        if points.len() < 2 {
            return TessellatedMesh::default();
        }

        // Calculate cumulative distances along path
        let mut distances = vec![0.0f64];
        for i in 1..points.len() {
            let dx = points[i].x - points[i-1].x;
            let dy = points[i].y - points[i-1].y;
            let dist = (dx * dx + dy * dy).sqrt();
            distances.push(distances[i-1] + dist);
        }
        let total_length = *distances.last().unwrap();

        // Build Lyon path
        let mut builder = Path::builder();
        builder.begin(point(points[0].x as f32, points[0].y as f32));
        
        for p in points.iter().skip(1) {
            builder.line_to(point(p.x as f32, p.y as f32));
        }
        
        if closed {
            builder.close();
        } else {
            builder.end(false);
        }
        
        let path = builder.build();

        // Configure stroke options
        let options = StrokeOptions::default()
            .with_line_width(lineweight as f32)
            .with_line_cap(self.default_cap.into())
            .with_line_join(self.default_join.into())
            .with_miter_limit(self.miter_limit);

        // Tessellate with custom vertex format including UVs
        #[derive(Clone, Copy)]
        struct VertexWithUV {
            position: [f32; 2],
            uv: [f32; 2],
        }

        let mut geometry: VertexBuffers<VertexWithUV, u32> = VertexBuffers::new();
        let mut tessellator = StrokeTessellator::new();

        // We need to track path distance for UV generation
        let half_width = (lineweight / 2.0) as f32;
        let total_len_f32 = total_length as f32;

        let result = tessellator.tessellate_path(
            &path,
            &options,
            &mut BuffersBuilder::new(&mut geometry, |vertex: StrokeVertex| {
                let pos = vertex.position();
                
                // Estimate distance along path based on position
                // This is an approximation - for accurate UVs we'd need more info
                let u = if total_len_f32 > 0.0 {
                    // Find closest point on original path
                    let mut min_dist = f32::INFINITY;
                    let mut best_u = 0.0f32;
                    
                    for (i, p) in points.iter().enumerate() {
                        let dx = pos.x - p.x as f32;
                        let dy = pos.y - p.y as f32;
                        let dist = dx * dx + dy * dy;
                        if dist < min_dist {
                            min_dist = dist;
                            best_u = distances[i] as f32 / total_len_f32;
                        }
                    }
                    best_u
                } else {
                    0.0
                };
                
                // v coordinate: perpendicular offset normalized to [-0.5, 0.5]
                // This is approximated based on the stroke vertex normal
                let v = 0.0; // Would need normal info for accurate v
                
                VertexWithUV {
                    position: [pos.x, pos.y],
                    uv: [u, v],
                }
            }),
        );

        if result.is_err() {
            return TessellatedMesh::default();
        }

        TessellatedMesh {
            vertices: geometry.vertices.iter().map(|v| v.position).collect(),
            indices: geometry.indices,
            uvs: Some(geometry.vertices.iter().map(|v| v.uv).collect()),
        }
    }
}
