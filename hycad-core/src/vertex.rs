use bytemuck::{Pod, Zeroable};
use glam::{Vec2, Vec3};

/// Vertex data for 2D CAD geometry rendering
#[repr(C)]
#[derive(Copy, Clone, Debug, Pod, Zeroable)]
pub struct Vertex {
    pub position: [f32; 3],
    pub color: [f32; 4],
}

impl Vertex {
    /// Create a new vertex with position and color
    pub fn new(position: Vec3, color: [f32; 4]) -> Self {
        Self {
            position: position.to_array(),
            color,
        }
    }

    /// Create a 2D vertex (z = 0.0)
    pub fn new_2d(position: Vec2, color: [f32; 4]) -> Self {
        Self::new(Vec3::new(position.x, position.y, 0.0), color)
    }

    /// Get the vertex buffer layout for WGPU
    pub fn desc() -> wgpu::VertexBufferLayout<'static> {
        wgpu::VertexBufferLayout {
            array_stride: std::mem::size_of::<Vertex>() as wgpu::BufferAddress,
            step_mode: wgpu::VertexStepMode::Vertex,
            attributes: &[
                // Position attribute
                wgpu::VertexAttribute {
                    offset: 0,
                    shader_location: 0,
                    format: wgpu::VertexFormat::Float32x3,
                },
                // Color attribute
                wgpu::VertexAttribute {
                    offset: std::mem::size_of::<[f32; 3]>() as wgpu::BufferAddress,
                    shader_location: 1,
                    format: wgpu::VertexFormat::Float32x4,
                },
            ],
        }
    }
}

/// Quad vertex for instanced rendering
#[repr(C)]
#[derive(Copy, Clone, Debug, Pod, Zeroable)]
pub struct QuadVertex {
    pub position: [f32; 2],
}

impl QuadVertex {
    pub fn new(position: Vec2) -> Self {
        Self {
            position: position.to_array(),
        }
    }

    pub fn desc() -> wgpu::VertexBufferLayout<'static> {
        wgpu::VertexBufferLayout {
            array_stride: std::mem::size_of::<QuadVertex>() as wgpu::BufferAddress,
            step_mode: wgpu::VertexStepMode::Vertex,
            attributes: &[wgpu::VertexAttribute {
                offset: 0,
                shader_location: 0,
                format: wgpu::VertexFormat::Float32x2,
            }],
        }
    }

    /// Create quad vertices for a unit square (-1 to 1)
    pub fn quad_vertices() -> [QuadVertex; 4] {
        [
            QuadVertex::new(Vec2::new(-1.0, -1.0)), // Bottom-left
            QuadVertex::new(Vec2::new(1.0, -1.0)),  // Bottom-right
            QuadVertex::new(Vec2::new(-1.0, 1.0)),  // Top-left
            QuadVertex::new(Vec2::new(1.0, 1.0)),   // Top-right
        ]
    }

    /// Create indices for quad triangles
    pub fn quad_indices() -> [u16; 6] {
        [0, 1, 2, 1, 3, 2]
    }
}

/// Line instance data for instanced rendering
#[repr(C)]
#[derive(Copy, Clone, Debug, Pod, Zeroable)]
pub struct LineInstance {
    pub start: [f32; 2],
    pub end: [f32; 2],
    pub color: [f32; 4],
    pub width: f32,
}

impl LineInstance {
    pub fn new(start: Vec2, end: Vec2, color: [f32; 4], width: f32) -> Self {
        // Width is provided in screen-space pixels by the batcher.
        let pixel_width = if width <= 0.0 { 1.0 } else { width };

        Self {
            start: start.to_array(),
            end: end.to_array(),
            color,
            width: pixel_width,
        }
    }

    pub fn desc() -> wgpu::VertexBufferLayout<'static> {
        wgpu::VertexBufferLayout {
            array_stride: std::mem::size_of::<LineInstance>() as wgpu::BufferAddress,
            step_mode: wgpu::VertexStepMode::Instance,
            attributes: &[
                // Start position
                wgpu::VertexAttribute {
                    offset: 0,
                    shader_location: 1,
                    format: wgpu::VertexFormat::Float32x2,
                },
                // End position
                wgpu::VertexAttribute {
                    offset: std::mem::size_of::<[f32; 2]>() as wgpu::BufferAddress,
                    shader_location: 2,
                    format: wgpu::VertexFormat::Float32x2,
                },
                // Color
                wgpu::VertexAttribute {
                    offset: (std::mem::size_of::<[f32; 2]>() * 2) as wgpu::BufferAddress,
                    shader_location: 3,
                    format: wgpu::VertexFormat::Float32x4,
                },
                // Width
                wgpu::VertexAttribute {
                    offset: (std::mem::size_of::<[f32; 2]>() * 2 + std::mem::size_of::<[f32; 4]>())
                        as wgpu::BufferAddress,
                    shader_location: 4,
                    format: wgpu::VertexFormat::Float32,
                },
            ],
        }
    }
}

/// Circle instance data for instanced rendering
#[repr(C)]
#[derive(Copy, Clone, Debug, Pod, Zeroable)]
pub struct CircleInstance {
    pub center: [f32; 2],
    pub radius: f32,
    pub color: [f32; 4],
    pub width: f32,
}

impl CircleInstance {
    pub fn new(center: Vec2, radius: f32, color: [f32; 4], width: f32) -> Self {
        Self {
            center: center.to_array(),
            radius,
            color,
            width,
        }
    }

    pub fn desc() -> wgpu::VertexBufferLayout<'static> {
        wgpu::VertexBufferLayout {
            array_stride: std::mem::size_of::<CircleInstance>() as wgpu::BufferAddress,
            step_mode: wgpu::VertexStepMode::Instance,
            attributes: &[
                // Center
                wgpu::VertexAttribute {
                    offset: 0,
                    shader_location: 1,
                    format: wgpu::VertexFormat::Float32x2,
                },
                // Radius
                wgpu::VertexAttribute {
                    offset: std::mem::size_of::<[f32; 2]>() as wgpu::BufferAddress,
                    shader_location: 2,
                    format: wgpu::VertexFormat::Float32,
                },
                // Color
                wgpu::VertexAttribute {
                    offset: (std::mem::size_of::<[f32; 2]>() + std::mem::size_of::<f32>())
                        as wgpu::BufferAddress,
                    shader_location: 3,
                    format: wgpu::VertexFormat::Float32x4,
                },
                // Width
                wgpu::VertexAttribute {
                    offset: (std::mem::size_of::<[f32; 2]>()
                        + std::mem::size_of::<f32>()
                        + std::mem::size_of::<[f32; 4]>())
                        as wgpu::BufferAddress,
                    shader_location: 4,
                    format: wgpu::VertexFormat::Float32,
                },
            ],
        }
    }
}

/// Ellipse instance data for GPU-native parametric rendering
#[repr(C)]
#[derive(Copy, Clone, Debug, Pod, Zeroable)]
pub struct EllipseInstance {
    pub center: [f32; 2],
    pub major_axis: [f32; 2], // Vector defining rotation and length
    pub minor_axis_ratio: f32,
    pub color: [f32; 4],
    pub width: f32,
    pub start_angle: f32,
    pub end_angle: f32,
    pub _padding: f32,
}

impl EllipseInstance {
    pub fn new(
        center: Vec2,
        major_axis: Vec2,
        minor_axis_ratio: f32,
        color: [f32; 4],
        width: f32,
        start_angle: f32,
        end_angle: f32,
    ) -> Self {
        Self {
            center: center.to_array(),
            major_axis: major_axis.to_array(),
            minor_axis_ratio,
            color,
            width,
            start_angle,
            end_angle,
            _padding: 0.0,
        }
    }

    pub fn desc() -> wgpu::VertexBufferLayout<'static> {
        wgpu::VertexBufferLayout {
            array_stride: std::mem::size_of::<EllipseInstance>() as wgpu::BufferAddress,
            step_mode: wgpu::VertexStepMode::Instance,
            attributes: &[
                // Center
                wgpu::VertexAttribute {
                    offset: 0,
                    shader_location: 1,
                    format: wgpu::VertexFormat::Float32x2,
                },
                // Major axis
                wgpu::VertexAttribute {
                    offset: std::mem::size_of::<[f32; 2]>() as wgpu::BufferAddress,
                    shader_location: 2,
                    format: wgpu::VertexFormat::Float32x2,
                },
                // Minor axis ratio
                wgpu::VertexAttribute {
                    offset: (std::mem::size_of::<[f32; 2]>() * 2) as wgpu::BufferAddress,
                    shader_location: 3,
                    format: wgpu::VertexFormat::Float32,
                },
                // Color
                wgpu::VertexAttribute {
                    offset: (std::mem::size_of::<[f32; 2]>() * 2 + std::mem::size_of::<f32>())
                        as wgpu::BufferAddress,
                    shader_location: 4,
                    format: wgpu::VertexFormat::Float32x4,
                },
                // Width
                wgpu::VertexAttribute {
                    offset: (std::mem::size_of::<[f32; 2]>() * 2
                        + std::mem::size_of::<f32>()
                        + std::mem::size_of::<[f32; 4]>())
                        as wgpu::BufferAddress,
                    shader_location: 5,
                    format: wgpu::VertexFormat::Float32,
                },
                // Start angle
                wgpu::VertexAttribute {
                    offset: (std::mem::size_of::<[f32; 2]>() * 2
                        + std::mem::size_of::<f32>() * 2
                        + std::mem::size_of::<[f32; 4]>())
                        as wgpu::BufferAddress,
                    shader_location: 6,
                    format: wgpu::VertexFormat::Float32,
                },
                // End angle
                wgpu::VertexAttribute {
                    offset: (std::mem::size_of::<[f32; 2]>() * 2
                        + std::mem::size_of::<f32>() * 3
                        + std::mem::size_of::<[f32; 4]>())
                        as wgpu::BufferAddress,
                    shader_location: 7,
                    format: wgpu::VertexFormat::Float32,
                },
            ],
        }
    }
}

/// Bézier curve instance data for GPU-native parametric rendering
#[repr(C)]
#[derive(Copy, Clone, Debug, Pod, Zeroable)]
pub struct BezierInstance {
    pub p0: [f32; 2], // Start point
    pub p1: [f32; 2], // First control point
    pub p2: [f32; 2], // Second control point (or end for quadratic)
    pub p3: [f32; 2], // End point (for cubic)
    pub color: [f32; 4],
    pub width: f32,
    pub curve_type: f32, // 2.0 for quadratic, 3.0 for cubic
    pub _padding: [f32; 2],
}

impl BezierInstance {
    pub fn new_quadratic(p0: Vec2, p1: Vec2, p2: Vec2, color: [f32; 4], width: f32) -> Self {
        Self {
            p0: p0.to_array(),
            p1: p1.to_array(),
            p2: p2.to_array(),
            p3: [0.0, 0.0], // Unused for quadratic
            color,
            width,
            curve_type: 2.0,
            _padding: [0.0, 0.0],
        }
    }

    pub fn new_cubic(p0: Vec2, p1: Vec2, p2: Vec2, p3: Vec2, color: [f32; 4], width: f32) -> Self {
        Self {
            p0: p0.to_array(),
            p1: p1.to_array(),
            p2: p2.to_array(),
            p3: p3.to_array(),
            color,
            width,
            curve_type: 3.0,
            _padding: [0.0, 0.0],
        }
    }

    pub fn desc() -> wgpu::VertexBufferLayout<'static> {
        wgpu::VertexBufferLayout {
            array_stride: std::mem::size_of::<BezierInstance>() as wgpu::BufferAddress,
            step_mode: wgpu::VertexStepMode::Instance,
            attributes: &[
                // P0
                wgpu::VertexAttribute {
                    offset: 0,
                    shader_location: 1,
                    format: wgpu::VertexFormat::Float32x2,
                },
                // P1
                wgpu::VertexAttribute {
                    offset: std::mem::size_of::<[f32; 2]>() as wgpu::BufferAddress,
                    shader_location: 2,
                    format: wgpu::VertexFormat::Float32x2,
                },
                // P2
                wgpu::VertexAttribute {
                    offset: (std::mem::size_of::<[f32; 2]>() * 2) as wgpu::BufferAddress,
                    shader_location: 3,
                    format: wgpu::VertexFormat::Float32x2,
                },
                // P3
                wgpu::VertexAttribute {
                    offset: (std::mem::size_of::<[f32; 2]>() * 3) as wgpu::BufferAddress,
                    shader_location: 4,
                    format: wgpu::VertexFormat::Float32x2,
                },
                // Color
                wgpu::VertexAttribute {
                    offset: (std::mem::size_of::<[f32; 2]>() * 4) as wgpu::BufferAddress,
                    shader_location: 5,
                    format: wgpu::VertexFormat::Float32x4,
                },
                // Width
                wgpu::VertexAttribute {
                    offset: (std::mem::size_of::<[f32; 2]>() * 4 + std::mem::size_of::<[f32; 4]>())
                        as wgpu::BufferAddress,
                    shader_location: 6,
                    format: wgpu::VertexFormat::Float32,
                },
                // Curve type
                wgpu::VertexAttribute {
                    offset: (std::mem::size_of::<[f32; 2]>() * 4
                        + std::mem::size_of::<[f32; 4]>()
                        + std::mem::size_of::<f32>())
                        as wgpu::BufferAddress,
                    shader_location: 7,
                    format: wgpu::VertexFormat::Float32,
                },
            ],
        }
    }
}

/// Tessellated line vertex for high-quality rendering
///
/// Used with Lyon tessellation output for accurate lineweights.
/// Each vertex contains position and color (no instancing).
#[repr(C)]
#[derive(Copy, Clone, Debug, Pod, Zeroable)]
pub struct TessellatedLineVertex {
    pub position: [f32; 2],
    pub color: [f32; 4],
}

impl TessellatedLineVertex {
    pub fn new(position: Vec2, color: [f32; 4]) -> Self {
        Self {
            position: position.to_array(),
            color,
        }
    }

    pub fn desc() -> wgpu::VertexBufferLayout<'static> {
        wgpu::VertexBufferLayout {
            array_stride: std::mem::size_of::<TessellatedLineVertex>() as wgpu::BufferAddress,
            step_mode: wgpu::VertexStepMode::Vertex,
            attributes: &[
                // Position
                wgpu::VertexAttribute {
                    offset: 0,
                    shader_location: 0,
                    format: wgpu::VertexFormat::Float32x2,
                },
                // Color
                wgpu::VertexAttribute {
                    offset: std::mem::size_of::<[f32; 2]>() as wgpu::BufferAddress,
                    shader_location: 1,
                    format: wgpu::VertexFormat::Float32x4,
                },
            ],
        }
    }
}

/// Fill vertex for solid fill rendering (hatches, arrows, etc.)
///
/// Used for rendering filled triangles with per-vertex color.
/// Supports anti-aliased edges via edge distance field.
#[repr(C)]
#[derive(Copy, Clone, Debug, Pod, Zeroable)]
pub struct FillVertex {
    pub position: [f32; 2],
    pub color: [f32; 4],
    /// Edge distance for anti-aliasing (0 = on edge, 1 = interior)
    pub edge_dist: f32,
    pub _padding: f32,
}

impl FillVertex {
    pub fn new(position: Vec2, color: [f32; 4], edge_dist: f32) -> Self {
        Self {
            position: position.to_array(),
            color,
            edge_dist,
            _padding: 0.0,
        }
    }

    /// Create an interior vertex (fully opaque)
    pub fn interior(position: Vec2, color: [f32; 4]) -> Self {
        Self::new(position, color, 1.0)
    }

    /// Create an edge vertex (for anti-aliasing)
    pub fn edge(position: Vec2, color: [f32; 4]) -> Self {
        Self::new(position, color, 0.0)
    }

    pub fn desc() -> wgpu::VertexBufferLayout<'static> {
        wgpu::VertexBufferLayout {
            array_stride: std::mem::size_of::<FillVertex>() as wgpu::BufferAddress,
            step_mode: wgpu::VertexStepMode::Vertex,
            attributes: &[
                // Position
                wgpu::VertexAttribute {
                    offset: 0,
                    shader_location: 0,
                    format: wgpu::VertexFormat::Float32x2,
                },
                // Color
                wgpu::VertexAttribute {
                    offset: std::mem::size_of::<[f32; 2]>() as wgpu::BufferAddress,
                    shader_location: 1,
                    format: wgpu::VertexFormat::Float32x4,
                },
                // Edge distance
                wgpu::VertexAttribute {
                    offset: (std::mem::size_of::<[f32; 2]>() + std::mem::size_of::<[f32; 4]>())
                        as wgpu::BufferAddress,
                    shader_location: 2,
                    format: wgpu::VertexFormat::Float32,
                },
            ],
        }
    }
}

/// Triangle instance for filled geometry (hatches, solid arrows)
///
/// Each instance represents a single filled triangle.
#[repr(C)]
#[derive(Copy, Clone, Debug, Pod, Zeroable)]
pub struct TriangleInstance {
    pub v0: [f32; 2],
    pub v1: [f32; 2],
    pub v2: [f32; 2],
    pub color: [f32; 4],
}

impl TriangleInstance {
    pub fn new(v0: Vec2, v1: Vec2, v2: Vec2, color: [f32; 4]) -> Self {
        Self {
            v0: v0.to_array(),
            v1: v1.to_array(),
            v2: v2.to_array(),
            color,
        }
    }

    pub fn desc() -> wgpu::VertexBufferLayout<'static> {
        wgpu::VertexBufferLayout {
            array_stride: std::mem::size_of::<TriangleInstance>() as wgpu::BufferAddress,
            step_mode: wgpu::VertexStepMode::Instance,
            attributes: &[
                // V0
                wgpu::VertexAttribute {
                    offset: 0,
                    shader_location: 1,
                    format: wgpu::VertexFormat::Float32x2,
                },
                // V1
                wgpu::VertexAttribute {
                    offset: std::mem::size_of::<[f32; 2]>() as wgpu::BufferAddress,
                    shader_location: 2,
                    format: wgpu::VertexFormat::Float32x2,
                },
                // V2
                wgpu::VertexAttribute {
                    offset: (std::mem::size_of::<[f32; 2]>() * 2) as wgpu::BufferAddress,
                    shader_location: 3,
                    format: wgpu::VertexFormat::Float32x2,
                },
                // Color
                wgpu::VertexAttribute {
                    offset: (std::mem::size_of::<[f32; 2]>() * 3) as wgpu::BufferAddress,
                    shader_location: 4,
                    format: wgpu::VertexFormat::Float32x4,
                },
            ],
        }
    }
}
