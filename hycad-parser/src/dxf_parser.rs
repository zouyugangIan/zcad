use crate::{
    FileParser, FileFormat, ParseError, ParseResult, ParseConfig,
    GeometryData, Entity, Point2D, LineStyle, Color, LineType, Layer,
};
use hycad_core_types::{FontMapper, TextStyle, TextAlignment};
use std::collections::HashMap;
use std::io::Read;
use std::path::Path;
use uuid::Uuid;
use tracing::{debug, error, info, warn};

/// DXF file parser implementation with streaming support
pub struct DxfParser {
    config: ParseConfig,
    font_mapper: FontMapper,
}

impl DxfParser {
    /// Create a new DXF parser with default configuration
    pub fn new() -> Self {
        Self {
            config: ParseConfig::default(),
            font_mapper: FontMapper::new(),
        }
    }
    
    /// Create a new DXF parser with custom configuration
    pub fn with_config(config: ParseConfig) -> Self {
        Self { 
            config,
            font_mapper: FontMapper::new(),
        }
    }
    
    /// Parse DXF entities from the drawing
    fn parse_entities(&self, drawing: &dxf::Drawing) -> ParseResult<Vec<Entity>> {
        let mut entities = Vec::new();
        let mut entity_count = 0;
        
        info!("Starting entity parsing");
        
        for entity in drawing.entities() {
            if entity_count >= self.config.max_entities {
                warn!("Reached maximum entity limit of {}", self.config.max_entities);
                break;
            }
            
            match self.convert_dxf_entity(entity) {
                Ok(Some(cad_entity)) => {
                    entities.push(cad_entity);
                    entity_count += 1;
                }
                Ok(None) => {
                    // Entity type not supported, skip silently
                    debug!("Skipping unsupported entity type");
                }
                Err(e) => {
                    if self.config.error_recovery {
                        warn!("Failed to parse entity, skipping: {}", e);
                        continue;
                    } else {
                        return Err(e);
                    }
                }
            }
        }
        
        info!("Successfully parsed {} entities", entities.len());
        Ok(entities)
    }
    
    /// Convert a DXF entity to our internal entity representation
    fn convert_dxf_entity(&self, entity: &dxf::entities::Entity) -> ParseResult<Option<Entity>> {
        let layer_name = entity.common.layer.clone();
        let style = self.create_line_style(&entity.common);
        
        match &entity.specific {
            dxf::entities::EntityType::Line(line) => {
                Ok(Some(Entity::Line {
                    id: Uuid::new_v4(),
                    start: Point2D::new(line.p1.x, line.p1.y),
                    end: Point2D::new(line.p2.x, line.p2.y),
                    style,
                    layer: layer_name,
                }))
            }
            dxf::entities::EntityType::Circle(circle) => {
                Ok(Some(Entity::Circle {
                    id: Uuid::new_v4(),
                    center: Point2D::new(circle.center.x, circle.center.y),
                    radius: circle.radius,
                    style,
                    layer: layer_name,
                }))
            }
            dxf::entities::EntityType::Arc(arc) => {
                Ok(Some(Entity::Arc {
                    id: Uuid::new_v4(),
                    center: Point2D::new(arc.center.x, arc.center.y),
                    radius: arc.radius,
                    start_angle: arc.start_angle.to_radians(),
                    end_angle: arc.end_angle.to_radians(),
                    style,
                    layer: layer_name,
                }))
            }
            dxf::entities::EntityType::Polyline(polyline) => {
                let mut points = Vec::new();
                for vertex in polyline.vertices() {
                    points.push(Point2D::new(vertex.location.x, vertex.location.y));
                }
                if !points.is_empty() {
                    Ok(Some(Entity::Polyline {
                        id: Uuid::new_v4(),
                        points,
                        closed: polyline.is_closed(),
                        style,
                        layer: layer_name,
                    }))
                } else {
                    Ok(None)
                }
            }
            dxf::entities::EntityType::LwPolyline(lwpolyline) => {
                let mut points = Vec::new();
                for vertex in &lwpolyline.vertices {
                    points.push(Point2D::new(vertex.x, vertex.y));
                }
                if !points.is_empty() {
                    Ok(Some(Entity::Polyline {
                        id: Uuid::new_v4(),
                        points,
                        closed: lwpolyline.is_closed(),
                        style,
                        layer: layer_name,
                    }))
                } else {
                    Ok(None)
                }
            }
            dxf::entities::EntityType::Ellipse(ellipse) => {
                Ok(Some(Entity::Ellipse {
                    id: Uuid::new_v4(),
                    center: Point2D::new(ellipse.center.x, ellipse.center.y),
                    major_axis: Point2D::new(ellipse.major_axis.x, ellipse.major_axis.y),
                    minor_axis_ratio: ellipse.minor_axis_ratio,
                    start_angle: ellipse.start_parameter,
                    end_angle: ellipse.end_parameter,
                    style,
                    layer: layer_name,
                }))
            }
            dxf::entities::EntityType::Text(text) => {
                let text_style = self.extract_text_style(&text.text_style_name);
                let content = self.decode_text(&text.value);
                Ok(Some(Entity::Text {
                    id: Uuid::new_v4(),
                    position: Point2D::new(text.location.x, text.location.y),
                    content,
                    height: text.text_height,
                    rotation: text.rotation.to_radians(),
                    style,
                    layer: layer_name,
                    text_style: Some(text_style),
                }))
            }
            dxf::entities::EntityType::MText(mtext) => {
                let text_style = self.extract_text_style(&mtext.text_style_name);
                let content = self.decode_text(&mtext.text);
                Ok(Some(Entity::Text {
                    id: Uuid::new_v4(),
                    position: Point2D::new(mtext.insertion_point.x, mtext.insertion_point.y),
                    content,
                    height: mtext.initial_text_height,
                    rotation: 0.0,
                    style,
                    layer: layer_name,
                    text_style: Some(text_style),
                }))
            }
            // Point entity not available in dxf 0.6, skip for now
            _ => {
                // Unsupported entity type
                debug!("Unsupported entity type encountered: {:?}", entity.specific);
                Ok(None)
            }
        }
    }
    
    /// Extract text style from DXF text style name
    fn extract_text_style(&self, style_name: &str) -> TextStyle {
        // Map DXF font name to modern web font
        let web_font = self.font_mapper.map_font(style_name);
        
        // Create TextStyle with mapped font
        let mut text_style = TextStyle::new(web_font.to_string());
        
        // Set default properties (can be extended to parse more from DXF)
        text_style = text_style
            .with_weight(400) // Normal weight
            .with_alignment(TextAlignment::Left);
        
        // Try to infer properties from style name
        let style_lower = style_name.to_lowercase();
        
        // Check for bold
        if style_lower.contains("bold") {
            text_style = text_style.with_weight(700);
        }
        
        // Check for italic
        if style_lower.contains("italic") || style_lower.contains("oblique") {
            text_style = text_style.with_italic(true);
        }
        
        text_style
    }
    
    /// Create line style from DXF entity common properties
    fn create_line_style(&self, common: &dxf::entities::EntityCommon) -> LineStyle {
        let color = self.convert_dxf_color(&common.color);
        let line_type = self.convert_dxf_line_type(&common.line_type_name);
        
        LineStyle {
            color,
            width: 1.0, // DXF doesn't always have line width, use default
            line_type,
        }
    }
    
    /// Convert DXF color to our color representation
    fn convert_dxf_color(&self, dxf_color: &dxf::Color) -> Color {
        if let Some(index) = dxf_color.index() {
            self.autocad_color_to_rgb(index as i16)
        } else {
            Color::black() // Default color for other cases
        }
    }
    
    /// Convert AutoCAD color index to RGB color
    fn autocad_color_to_rgb(&self, index: i16) -> Color {
        // Basic AutoCAD color palette mapping
        match index {
            1 => Color::red(),
            2 => Color::new(1.0, 1.0, 0.0, 1.0), // Yellow
            3 => Color::new(0.0, 1.0, 0.0, 1.0), // Green
            4 => Color::new(0.0, 1.0, 1.0, 1.0), // Cyan
            5 => Color::new(0.0, 0.0, 1.0, 1.0), // Blue
            6 => Color::new(1.0, 0.0, 1.0, 1.0), // Magenta
            7 => Color::white(),
            _ => Color::black(), // Default for unknown indices
        }
    }
    
    /// Convert DXF line type to our line type representation
    fn convert_dxf_line_type(&self, line_type_name: &str) -> LineType {
        match line_type_name.to_uppercase().as_str() {
            "CONTINUOUS" | "BYLAYER" | "BYBLOCK" => LineType::Solid,
            "DASHED" => LineType::Dashed,
            "DOTTED" => LineType::Dotted,
            "DASHDOT" => LineType::DashDot,
            _ => LineType::Solid, // Default to solid for unknown types
        }
    }
    
    /// Parse layers from the DXF drawing
    fn parse_layers(&self, drawing: &dxf::Drawing) -> ParseResult<HashMap<String, Layer>> {
        let mut layers = HashMap::new();
        
        // Add default layer
        layers.insert("0".to_string(), Layer::new("0".to_string()));
        
        for layer in drawing.layers() {
            let mut cad_layer = Layer::new(layer.name.clone());
            cad_layer.visible = layer.is_layer_on;
            cad_layer.locked = false; // DXF 0.6 doesn't expose lock status directly
            cad_layer.color = self.convert_dxf_color(&layer.color);
            
            layers.insert(layer.name.clone(), cad_layer);
        }
        
        info!("Parsed {} layers", layers.len());
        Ok(layers)
    }
    
    /// Check file size before parsing
    fn check_file_size(&self, path: &Path) -> ParseResult<()> {
        let metadata = std::fs::metadata(path)?;
        let size = metadata.len();
        
        if size > self.config.max_file_size {
            return Err(ParseError::FileTooLarge { size });
        }
        
        info!("File size: {} bytes", size);
        Ok(())
    }
    
    /// Decode text - DXF library already handles encoding, just return as-is
    fn decode_text(&self, text: &str) -> String {
        text.to_string()
    }
}

impl Default for DxfParser {
    fn default() -> Self {
        Self::new()
    }
}

impl DxfParser {
    /// Parse DXF data from a byte array
    pub fn parse_bytes(&self, data: &[u8]) -> ParseResult<GeometryData> {
        info!("Starting DXF byte array parsing");
        
        // Create a cursor from the byte data
        let mut cursor = std::io::Cursor::new(data);
        
        // Parse the DXF from the cursor
        let drawing = match dxf::Drawing::load(&mut cursor) {
            Ok(drawing) => drawing,
            Err(e) => {
                error!("Failed to load DXF from bytes: {}", e);
                return Err(ParseError::DxfError(e));
            }
        };
        
        info!("DXF bytes loaded successfully, version: {:?}", drawing.header.version);
        
        // Parse layers
        let layers = self.parse_layers(&drawing)?;
        
        // Parse entities
        let entities = self.parse_entities(&drawing)?;
        
        // Create geometry data
        let mut geometry = GeometryData::new();
        geometry.layers = layers;
        
        // Add entities and update bounds
        for entity in entities {
            geometry.add_entity(entity);
        }
        
        info!("DXF byte parsing completed successfully. Entities: {}, Layers: {}", 
               geometry.entities.len(), geometry.layers.len());
        
        Ok(geometry)
    }
}

impl FileParser for DxfParser {
    fn parse_file(&self, path: &Path) -> ParseResult<GeometryData> {
        info!("Starting DXF file parsing: {:?}", path);
        
        // Check file size
        self.check_file_size(path)?;
        
        // Parse the DXF file
        let drawing = match dxf::Drawing::load_file(path) {
            Ok(drawing) => drawing,
            Err(e) => {
                error!("Failed to load DXF file: {}", e);
                return Err(ParseError::DxfError(e));
            }
        };
        
        info!("DXF file loaded successfully, version: {:?}", drawing.header.version);
        
        // Parse layers
        let layers = self.parse_layers(&drawing)?;
        
        // Parse entities
        let entities = self.parse_entities(&drawing)?;
        
        // Create geometry data
        let mut geometry = GeometryData::new();
        geometry.layers = layers;
        
        // Add entities and update bounds
        for entity in entities {
            geometry.add_entity(entity);
        }
        
        info!("DXF parsing completed successfully. Entities: {}, Layers: {}", 
               geometry.entities.len(), geometry.layers.len());
        
        Ok(geometry)
    }
    
    fn parse_stream(&self, reader: Box<dyn Read + Send>) -> ParseResult<GeometryData> {
        info!("Starting DXF stream parsing");
        
        // Parse the DXF from stream
        let mut reader = reader;
        let drawing = match dxf::Drawing::load(&mut reader) {
            Ok(drawing) => drawing,
            Err(e) => {
                error!("Failed to load DXF from stream: {}", e);
                return Err(ParseError::DxfError(e));
            }
        };
        
        info!("DXF stream loaded successfully, version: {:?}", drawing.header.version);
        
        // Parse layers
        let layers = self.parse_layers(&drawing)?;
        
        // Parse entities
        let entities = self.parse_entities(&drawing)?;
        
        // Create geometry data
        let mut geometry = GeometryData::new();
        geometry.layers = layers;
        
        // Add entities and update bounds
        for entity in entities {
            geometry.add_entity(entity);
        }
        
        info!("DXF stream parsing completed successfully. Entities: {}, Layers: {}", 
               geometry.entities.len(), geometry.layers.len());
        
        Ok(geometry)
    }
    
    fn supported_formats(&self) -> Vec<FileFormat> {
        vec![FileFormat::Dxf]
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    
    #[test]
    fn test_dxf_parser_creation() {
        let parser = DxfParser::new();
        assert!(parser.supports_format(&FileFormat::Dxf));
        assert!(!parser.supports_format(&FileFormat::Dwg));
    }
    
    #[test]
    fn test_color_conversion() {
        let parser = DxfParser::new();
        
        // Test index color conversion
        let red_color = parser.convert_dxf_color(&dxf::Color::from_index(1));
        assert_eq!(red_color, Color::red());
        
        // Test default color
        let default_color = parser.convert_dxf_color(&dxf::Color::by_layer());
        assert_eq!(default_color, Color::black());
    }
    
    #[test]
    fn test_line_type_conversion() {
        let parser = DxfParser::new();
        
        assert_eq!(parser.convert_dxf_line_type("CONTINUOUS"), LineType::Solid);
        assert_eq!(parser.convert_dxf_line_type("DASHED"), LineType::Dashed);
        assert_eq!(parser.convert_dxf_line_type("DOTTED"), LineType::Dotted);
        assert_eq!(parser.convert_dxf_line_type("DASHDOT"), LineType::DashDot);
        assert_eq!(parser.convert_dxf_line_type("UNKNOWN"), LineType::Solid);
    }
    
    #[test]
    fn test_parse_config() {
        let config = ParseConfig {
            max_file_size: 50 * 1024 * 1024, // 50MB
            max_entities: 500_000,
            progressive_loading: false,
            buffer_size: 4096,
            error_recovery: false,
        };
        
        let parser = DxfParser::with_config(config.clone());
        assert_eq!(parser.config.max_file_size, config.max_file_size);
        assert_eq!(parser.config.max_entities, config.max_entities);
    }
    
    #[test]
    fn test_autocad_color_palette() {
        let parser = DxfParser::new();
        
        // Test basic AutoCAD colors
        assert_eq!(parser.autocad_color_to_rgb(1), Color::red());
        assert_eq!(parser.autocad_color_to_rgb(7), Color::white());
        assert_eq!(parser.autocad_color_to_rgb(999), Color::black()); // Unknown index
    }
}