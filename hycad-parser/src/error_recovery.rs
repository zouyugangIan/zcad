use crate::{
    Entity, GeometryData, Layer, LayerManager, LineStyle, ParseResult, ParserParseError, Point2D,
};
use std::collections::HashMap;
use std::io::{BufRead, BufReader, Read};
use tracing::{debug, info, warn};
use uuid::Uuid;

/// Error recovery system for malformed DXF files
pub struct ErrorRecoverySystem {
    max_recovery_attempts: usize,
    skip_unknown_entities: bool,
    create_default_layers: bool,
    fix_invalid_coordinates: bool,
}

impl ErrorRecoverySystem {
    /// Create a new error recovery system with default settings
    pub fn new() -> Self {
        Self {
            max_recovery_attempts: 10,
            skip_unknown_entities: true,
            create_default_layers: true,
            fix_invalid_coordinates: true,
        }
    }

    /// Create with custom configuration
    pub fn with_config(
        max_recovery_attempts: usize,
        skip_unknown_entities: bool,
        create_default_layers: bool,
        fix_invalid_coordinates: bool,
    ) -> Self {
        Self {
            max_recovery_attempts,
            skip_unknown_entities,
            create_default_layers,
            fix_invalid_coordinates,
        }
    }

    /// Attempt to recover a geometry data structure from parsing errors
    pub fn recover_geometry(
        &self,
        partial_geometry: GeometryData,
        errors: Vec<ParserParseError>,
    ) -> ParseResult<(GeometryData, RecoveryReport)> {
        info!("Starting geometry recovery with {} errors", errors.len());

        let mut recovered_geometry = partial_geometry;
        let mut recovery_report = RecoveryReport::new();

        // Analyze errors and attempt recovery
        for error in &errors {
            match self.recover_from_error(&mut recovered_geometry, error) {
                Ok(recovery_action) => {
                    recovery_report.add_success(recovery_action);
                }
                Err(recovery_error) => {
                    let original_error: ParserParseError = error.to_owned();
                    let recovery_error: ParserParseError = recovery_error;
                    recovery_report.add_failure(original_error, recovery_error);
                }
            }
        }

        // Validate and fix the recovered geometry
        self.validate_and_fix_geometry(&mut recovered_geometry, &mut recovery_report)?;

        info!(
            "Recovery completed: {} successes, {} failures",
            recovery_report.successful_recoveries, recovery_report.failed_recoveries
        );

        Ok((recovered_geometry, recovery_report))
    }

    /// Recover from a specific parsing error
    fn recover_from_error(
        &self,
        geometry: &mut GeometryData,
        error: &ParserParseError,
    ) -> ParseResult<RecoveryAction> {
        match error {
            ParserParseError::InvalidEntity(msg) => {
                if self.skip_unknown_entities {
                    debug!("Skipping invalid entity: {}", msg);
                    Ok(RecoveryAction::SkippedInvalidEntity)
                } else {
                    Err(ParserParseError::InvalidEntity(msg.clone()))
                }
            }
            ParserParseError::LayerError(msg) => {
                if self.create_default_layers {
                    self.create_missing_layer(geometry, msg)
                } else {
                    Err(ParserParseError::LayerError(msg.clone()))
                }
            }
            ParserParseError::MalformedFile { reason } => {
                warn!("Attempting to recover from malformed file: {}", reason);
                Ok(RecoveryAction::ContinuedAfterMalformedSection)
            }
            _ => {
                // Cannot recover from this error type
                Err((*error).clone())
            }
        }
    }

    /// Create a missing layer referenced in the error
    fn create_missing_layer(
        &self,
        geometry: &mut GeometryData,
        error_msg: &str,
    ) -> ParseResult<RecoveryAction> {
        // Try to extract layer name from error message
        let layer_name = self
            .extract_layer_name_from_error(error_msg)
            .unwrap_or_else(|| format!("recovered_layer_{}", geometry.layers.len()));

        let layer = Layer::new(layer_name.clone());
        geometry.layers.insert(layer_name.clone(), layer);

        info!("Created missing layer: {}", layer_name);
        Ok(RecoveryAction::CreatedMissingLayer(layer_name))
    }

    /// Extract layer name from error message
    fn extract_layer_name_from_error(&self, error_msg: &str) -> Option<String> {
        // Simple pattern matching to extract layer names
        if let Some(start) = error_msg.find("Layer '") {
            let start_pos = start + 7; // Length of "Layer '"
            if let Some(end) = error_msg[start_pos..].find('\'') {
                return Some(error_msg[start_pos..start_pos + end].to_string());
            }
        }
        None
    }

    /// Validate and fix the recovered geometry
    fn validate_and_fix_geometry(
        &self,
        geometry: &mut GeometryData,
        report: &mut RecoveryReport,
    ) -> ParseResult<()> {
        // Fix invalid coordinates
        if self.fix_invalid_coordinates {
            self.fix_invalid_coordinates_in_entities(&mut geometry.entities, report);
        }

        // Ensure all entities have valid layers
        self.ensure_valid_layers(geometry, report)?;

        // Update bounding box
        geometry.update_bounds();

        Ok(())
    }

    /// Fix invalid coordinates in entities
    fn fix_invalid_coordinates_in_entities(
        &self,
        entities: &mut Vec<Entity>,
        report: &mut RecoveryReport,
    ) {
        let mut fixed_count = 0;

        for entity in entities.iter_mut() {
            match entity {
                Entity::Line { start, end, .. } => {
                    if self.fix_point_if_invalid(start) | self.fix_point_if_invalid(end) {
                        fixed_count += 1;
                    }
                }
                Entity::Circle { center, radius, .. } => {
                    let mut fixed = self.fix_point_if_invalid(center);
                    if !radius.is_finite() || *radius <= 0.0 {
                        *radius = 1.0;
                        fixed = true;
                    }
                    if fixed {
                        fixed_count += 1;
                    }
                }
                Entity::Arc {
                    center,
                    radius,
                    start_angle,
                    end_angle,
                    ..
                } => {
                    let mut fixed = self.fix_point_if_invalid(center);
                    if !radius.is_finite() || *radius <= 0.0 {
                        *radius = 1.0;
                        fixed = true;
                    }
                    if !start_angle.is_finite() {
                        *start_angle = 0.0;
                        fixed = true;
                    }
                    if !end_angle.is_finite() {
                        *end_angle = std::f64::consts::PI * 2.0;
                        fixed = true;
                    }
                    if fixed {
                        fixed_count += 1;
                    }
                }
                // Handle new entity types (basic validation)
                Entity::Polyline { points, .. } => {
                    let mut fixed = false;
                    for point in points.iter_mut() {
                        fixed |= self.fix_point_if_invalid(point);
                    }
                    if fixed {
                        fixed_count += 1;
                    }
                }
                Entity::Spline { control_points, .. } => {
                    let mut fixed = false;
                    for point in control_points.iter_mut() {
                        fixed |= self.fix_point_if_invalid(point);
                    }
                    if fixed {
                        fixed_count += 1;
                    }
                }
                Entity::Hatch { boundary_paths, .. } => {
                    let mut fixed = false;
                    for path in boundary_paths.iter_mut() {
                        match path {
                            hycad_core_types::HatchBoundaryPath::Polyline { vertices, .. } => {
                                for point in vertices.iter_mut() {
                                    fixed |= self.fix_point_if_invalid(point);
                                }
                            }
                            hycad_core_types::HatchBoundaryPath::Edges(edges) => {
                                for edge in edges.iter_mut() {
                                    match edge {
                                        hycad_core_types::HatchEdge::Line { start, end } => {
                                            fixed |= self.fix_point_if_invalid(start);
                                            fixed |= self.fix_point_if_invalid(end);
                                        }
                                        hycad_core_types::HatchEdge::Arc { center, .. } => {
                                            fixed |= self.fix_point_if_invalid(center);
                                        }
                                        hycad_core_types::HatchEdge::EllipticArc {
                                            center,
                                            major_axis,
                                            ..
                                        } => {
                                            fixed |= self.fix_point_if_invalid(center);
                                            fixed |= self.fix_point_if_invalid(major_axis);
                                        }
                                        hycad_core_types::HatchEdge::Spline {
                                            control_points,
                                            ..
                                        } => {
                                            for point in control_points.iter_mut() {
                                                fixed |= self.fix_point_if_invalid(point);
                                            }
                                        }
                                    }
                                }
                            }
                        }
                    }
                    if fixed {
                        fixed_count += 1;
                    }
                }
                Entity::Dimension {
                    definition_point,
                    text_midpoint,
                    ..
                } => {
                    let mut fixed = self.fix_point_if_invalid(definition_point);
                    fixed |= self.fix_point_if_invalid(text_midpoint);
                    if fixed {
                        fixed_count += 1;
                    }
                }
                Entity::Insert {
                    position, scale, ..
                } => {
                    let mut fixed = self.fix_point_if_invalid(position);
                    fixed |= self.fix_point_if_invalid(scale);
                    if fixed {
                        fixed_count += 1;
                    }
                }
                Entity::Ellipse { center, .. }
                | Entity::Text {
                    position: center, ..
                }
                | Entity::Point {
                    position: center, ..
                }
                | Entity::ConstructionLine {
                    position: center, ..
                }
                | Entity::Ray { start: center, .. } => {
                    if self.fix_point_if_invalid(center) {
                        fixed_count += 1;
                    }
                }
                Entity::Solid {
                    point1,
                    point2,
                    point3,
                    point4,
                    ..
                } => {
                    let mut fixed = self.fix_point_if_invalid(point1);
                    fixed |= self.fix_point_if_invalid(point2);
                    fixed |= self.fix_point_if_invalid(point3);
                    fixed |= self.fix_point_if_invalid(point4);
                    if fixed {
                        fixed_count += 1;
                    }
                }
                Entity::Leader { vertices, .. } => {
                    let mut fixed = false;
                    for point in vertices.iter_mut() {
                        fixed |= self.fix_point_if_invalid(point);
                    }
                    if fixed {
                        fixed_count += 1;
                    }
                }
            }
        }

        if fixed_count > 0 {
            report.add_success(RecoveryAction::FixedInvalidCoordinates(fixed_count));
        }
    }

    /// Fix a point if it has invalid coordinates
    fn fix_point_if_invalid(&self, point: &mut Point2D) -> bool {
        let mut fixed = false;

        if !point.x.is_finite() {
            point.x = 0.0;
            fixed = true;
        }

        if !point.y.is_finite() {
            point.y = 0.0;
            fixed = true;
        }

        fixed
    }

    /// Ensure all entities have valid layers
    fn ensure_valid_layers(
        &self,
        geometry: &mut GeometryData,
        report: &mut RecoveryReport,
    ) -> ParseResult<()> {
        let mut orphaned_entities = 0;
        let default_layer_name = "0".to_string();

        // Ensure default layer exists
        if !geometry.layers.contains_key(&default_layer_name) {
            geometry.layers.insert(
                default_layer_name.clone(),
                Layer::new(default_layer_name.clone()),
            );
        }

        // Check each entity's layer
        for entity in &mut geometry.entities {
            let layer_name = entity.layer();

            if !geometry.layers.contains_key(layer_name) {
                // Move entity to default layer
                match entity {
                    Entity::Line { layer, .. } => *layer = default_layer_name.clone(),
                    Entity::Circle { layer, .. } => *layer = default_layer_name.clone(),
                    Entity::Arc { layer, .. } => *layer = default_layer_name.clone(),
                    Entity::Polyline { layer, .. } => *layer = default_layer_name.clone(),
                    Entity::Ellipse { layer, .. } => *layer = default_layer_name.clone(),
                    Entity::Text { layer, .. } => *layer = default_layer_name.clone(),
                    Entity::Point { layer, .. } => *layer = default_layer_name.clone(),
                    Entity::Spline { layer, .. } => *layer = default_layer_name.clone(),
                    Entity::Hatch { layer, .. } => *layer = default_layer_name.clone(),
                    Entity::Dimension { layer, .. } => *layer = default_layer_name.clone(),
                    Entity::Insert { layer, .. } => *layer = default_layer_name.clone(),
                    Entity::ConstructionLine { layer, .. } => *layer = default_layer_name.clone(),
                    Entity::Ray { layer, .. } => *layer = default_layer_name.clone(),
                    Entity::Solid { layer, .. } => *layer = default_layer_name.clone(),
                    Entity::Leader { layer, .. } => *layer = default_layer_name.clone(),
                }
                orphaned_entities += 1;
            }
        }

        if orphaned_entities > 0 {
            report.add_success(RecoveryAction::MovedOrphanedEntities(orphaned_entities));
        }

        Ok(())
    }

    /// Attempt to parse a malformed DXF file line by line
    pub fn parse_malformed_file<R: Read>(
        &self,
        reader: R,
    ) -> ParseResult<(GeometryData, RecoveryReport)> {
        info!("Attempting line-by-line recovery parsing");

        let mut geometry = GeometryData::new();
        let layer_manager = LayerManager::new();
        let mut report = RecoveryReport::new();
        let mut buf_reader = BufReader::new(reader);
        let mut line_buffer = String::new();
        let mut line_number = 0;
        let mut current_section = String::new();
        let mut recovery_attempts = 0;

        while buf_reader.read_line(&mut line_buffer)? > 0
            && recovery_attempts < self.max_recovery_attempts
        {
            line_number += 1;
            let line = line_buffer.trim().to_string(); // Clone to avoid borrowing issues

            // Track sections
            if line == "SECTION" {
                line_buffer.clear();
                if buf_reader.read_line(&mut line_buffer)? > 0 {
                    current_section = line_buffer.trim().to_string();
                    line_number += 1;
                }
            }

            // Try to parse entities
            if current_section == "ENTITIES" {
                match self.try_parse_simple_entity(&line, &mut buf_reader, &mut line_number) {
                    Ok(Some(entity)) => {
                        let entity_type = Self::entity_kind(&entity).to_string();
                        geometry.add_entity(entity);
                        report.add_success(RecoveryAction::RecoveredEntity);
                        report.add_context(RecoveryContext {
                            line_number,
                            group_code: None,
                            entity_type: Some(entity_type),
                            confidence: 0.8,
                            message: "Recovered entity from malformed input".to_string(),
                        });
                    }
                    Ok(None) => {
                        if matches!(line.as_str(), "LINE" | "CIRCLE" | "ARC") {
                            report.add_success(RecoveryAction::SkippedInvalidEntity);
                            report.add_context(RecoveryContext {
                                line_number,
                                group_code: None,
                                entity_type: Some(line.clone()),
                                confidence: 0.2,
                                message: "Entity marker found but group codes were not recoverable"
                                    .to_string(),
                            });
                        }
                    }
                    Err(e) => {
                        recovery_attempts += 1;
                        let recovery_error: ParserParseError = e;
                        let recovery_msg = recovery_error.to_string();
                        report.add_failure(
                            ParserParseError::MalformedFile {
                                reason: format!("Line {}: {}", line_number, recovery_error),
                            },
                            recovery_error,
                        );
                        report.add_context(RecoveryContext {
                            line_number,
                            group_code: None,
                            entity_type: Some(line.clone()),
                            confidence: 0.0,
                            message: format!("Recovery failure: {}", recovery_msg),
                        });
                    }
                }
            }

            line_buffer.clear();
        }

        // Set up layers
        geometry.layers = layer_manager.into_layers();

        info!(
            "Line-by-line recovery completed: {} entities recovered",
            geometry.entities.len()
        );

        Ok((geometry, report))
    }

    /// Try to parse a simple entity during recovery
    fn try_parse_simple_entity<R: BufRead>(
        &self,
        line: &str,
        reader: &mut R,
        line_number: &mut usize,
    ) -> ParseResult<Option<Entity>> {
        match line {
            "LINE" => self.try_parse_simple_line(reader, line_number),
            "CIRCLE" => self.try_parse_simple_circle(reader, line_number),
            "ARC" => self.try_parse_simple_arc(reader, line_number),
            _ => Ok(None),
        }
    }

    /// Parse a simple LINE entity during recovery
    fn try_parse_simple_line<R: BufRead>(
        &self,
        reader: &mut R,
        line_number: &mut usize,
    ) -> ParseResult<Option<Entity>> {
        debug!("Attempting to recover LINE entity at line {}", line_number);

        let groups = self.read_entity_group_pairs(reader, line_number, &[8, 10, 20, 11, 21], 48)?;
        if !groups.contains_key(&10)
            && !groups.contains_key(&20)
            && !groups.contains_key(&11)
            && !groups.contains_key(&21)
        {
            return Ok(None);
        }

        Ok(Some(Entity::Line {
            id: Uuid::new_v4(),
            start: Point2D::new(
                Self::parse_group_f64(&groups, 10, 0.0),
                Self::parse_group_f64(&groups, 20, 0.0),
            ),
            end: Point2D::new(
                Self::parse_group_f64(&groups, 11, 1.0),
                Self::parse_group_f64(&groups, 21, 1.0),
            ),
            style: LineStyle::default(),
            layer: groups.get(&8).cloned().unwrap_or_else(|| "0".to_string()),
        }))
    }

    /// Parse a simple CIRCLE entity during recovery
    fn try_parse_simple_circle<R: BufRead>(
        &self,
        reader: &mut R,
        line_number: &mut usize,
    ) -> ParseResult<Option<Entity>> {
        debug!(
            "Attempting to recover CIRCLE entity at line {}",
            line_number
        );

        let groups = self.read_entity_group_pairs(reader, line_number, &[8, 10, 20, 40], 40)?;
        if !groups.contains_key(&10) && !groups.contains_key(&20) && !groups.contains_key(&40) {
            return Ok(None);
        }

        Ok(Some(Entity::Circle {
            id: Uuid::new_v4(),
            center: Point2D::new(
                Self::parse_group_f64(&groups, 10, 0.0),
                Self::parse_group_f64(&groups, 20, 0.0),
            ),
            radius: Self::parse_group_f64(&groups, 40, 1.0).max(1e-6),
            style: LineStyle::default(),
            layer: groups.get(&8).cloned().unwrap_or_else(|| "0".to_string()),
        }))
    }

    /// Parse a simple ARC entity during recovery
    fn try_parse_simple_arc<R: BufRead>(
        &self,
        reader: &mut R,
        line_number: &mut usize,
    ) -> ParseResult<Option<Entity>> {
        debug!("Attempting to recover ARC entity at line {}", line_number);

        let groups =
            self.read_entity_group_pairs(reader, line_number, &[8, 10, 20, 40, 50, 51], 48)?;
        if !groups.contains_key(&10)
            && !groups.contains_key(&20)
            && !groups.contains_key(&40)
            && !groups.contains_key(&50)
            && !groups.contains_key(&51)
        {
            return Ok(None);
        }

        Ok(Some(Entity::Arc {
            id: Uuid::new_v4(),
            center: Point2D::new(
                Self::parse_group_f64(&groups, 10, 0.0),
                Self::parse_group_f64(&groups, 20, 0.0),
            ),
            radius: Self::parse_group_f64(&groups, 40, 1.0).max(1e-6),
            start_angle: Self::parse_group_f64(&groups, 50, 0.0).to_radians(),
            end_angle: Self::parse_group_f64(&groups, 51, 180.0).to_radians(),
            style: LineStyle::default(),
            layer: groups.get(&8).cloned().unwrap_or_else(|| "0".to_string()),
        }))
    }

    fn read_entity_group_pairs<R: BufRead>(
        &self,
        reader: &mut R,
        line_number: &mut usize,
        tracked_codes: &[i32],
        max_pairs: usize,
    ) -> ParseResult<HashMap<i32, String>> {
        let mut groups = HashMap::new();
        let mut code_line = String::new();
        let mut value_line = String::new();

        for _ in 0..max_pairs {
            code_line.clear();
            if reader.read_line(&mut code_line)? == 0 {
                break;
            }
            *line_number += 1;

            value_line.clear();
            if reader.read_line(&mut value_line)? == 0 {
                break;
            }
            *line_number += 1;

            let code = code_line.trim().parse::<i32>().unwrap_or(-1);
            if code == 0 {
                break;
            }

            if tracked_codes.contains(&code) {
                groups.insert(code, value_line.trim().to_string());
            }
        }

        Ok(groups)
    }

    fn parse_group_f64(groups: &HashMap<i32, String>, code: i32, default: f64) -> f64 {
        groups
            .get(&code)
            .and_then(|raw| raw.parse::<f64>().ok())
            .unwrap_or(default)
    }

    fn entity_kind(entity: &Entity) -> &'static str {
        match entity {
            Entity::Line { .. } => "LINE",
            Entity::Circle { .. } => "CIRCLE",
            Entity::Arc { .. } => "ARC",
            Entity::Polyline { .. } => "POLYLINE",
            Entity::Ellipse { .. } => "ELLIPSE",
            Entity::Text { .. } => "TEXT",
            Entity::Point { .. } => "POINT",
            Entity::Spline { .. } => "SPLINE",
            Entity::Hatch { .. } => "HATCH",
            Entity::Dimension { .. } => "DIMENSION",
            Entity::Insert { .. } => "INSERT",
            Entity::ConstructionLine { .. } => "XLINE",
            Entity::Ray { .. } => "RAY",
            Entity::Solid { .. } => "SOLID",
            Entity::Leader { .. } => "LEADER",
        }
    }
}

impl Default for ErrorRecoverySystem {
    fn default() -> Self {
        Self::new()
    }
}

/// Recovery action taken during error recovery
#[derive(Debug, Clone)]
pub enum RecoveryAction {
    SkippedInvalidEntity,
    CreatedMissingLayer(String),
    ContinuedAfterMalformedSection,
    FixedInvalidCoordinates(usize),
    MovedOrphanedEntities(usize),
    RecoveredEntity,
}

#[derive(Debug, Clone)]
pub struct RecoveryContext {
    pub line_number: usize,
    pub group_code: Option<i32>,
    pub entity_type: Option<String>,
    pub confidence: f32,
    pub message: String,
}

/// Report of recovery operations performed
#[derive(Debug)]
pub struct RecoveryReport {
    pub successful_recoveries: usize,
    pub failed_recoveries: usize,
    pub recovery_actions: Vec<RecoveryAction>,
    pub unrecoverable_errors: Vec<(ParserParseError, ParserParseError)>,
    pub recovery_contexts: Vec<RecoveryContext>,
}

impl RecoveryReport {
    /// Create a new empty recovery report
    pub fn new() -> Self {
        Self {
            successful_recoveries: 0,
            failed_recoveries: 0,
            recovery_actions: Vec::new(),
            unrecoverable_errors: Vec::new(),
            recovery_contexts: Vec::new(),
        }
    }

    /// Add a successful recovery action
    pub fn add_success(&mut self, action: RecoveryAction) {
        self.successful_recoveries += 1;
        self.recovery_actions.push(action);
    }

    /// Add a failed recovery attempt
    pub fn add_failure(
        &mut self,
        original_error: ParserParseError,
        recovery_error: ParserParseError,
    ) {
        self.failed_recoveries += 1;
        self.unrecoverable_errors
            .push((original_error, recovery_error));
    }

    pub fn add_context(&mut self, context: RecoveryContext) {
        self.recovery_contexts.push(context);
    }

    /// Get the success rate of recovery operations
    pub fn success_rate(&self) -> f64 {
        let total = self.successful_recoveries + self.failed_recoveries;
        if total == 0 {
            0.0
        } else {
            self.successful_recoveries as f64 / total as f64
        }
    }

    /// Check if recovery was mostly successful
    pub fn is_mostly_successful(&self) -> bool {
        self.success_rate() >= 0.8
    }
}

impl Default for RecoveryReport {
    fn default() -> Self {
        Self::new()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::Cursor;

    #[test]
    fn test_error_recovery_system_creation() {
        let recovery = ErrorRecoverySystem::new();
        assert_eq!(recovery.max_recovery_attempts, 10);
        assert!(recovery.skip_unknown_entities);
        assert!(recovery.create_default_layers);
        assert!(recovery.fix_invalid_coordinates);
    }

    #[test]
    fn test_recovery_report() {
        let mut report = RecoveryReport::new();
        assert_eq!(report.success_rate(), 0.0);

        report.add_success(RecoveryAction::SkippedInvalidEntity);
        report.add_success(RecoveryAction::CreatedMissingLayer("test".to_string()));
        report.add_success(RecoveryAction::RecoveredEntity);
        report.add_success(RecoveryAction::RecoveredEntity);
        report.add_failure(
            ParserParseError::InvalidEntity("test".to_string()),
            ParserParseError::InvalidEntity("recovery failed".to_string()),
        );

        assert_eq!(report.successful_recoveries, 4);
        assert_eq!(report.failed_recoveries, 1);
        assert_eq!(report.success_rate(), 0.8);
        assert!(report.is_mostly_successful());
    }

    #[test]
    fn test_layer_name_extraction() {
        let recovery = ErrorRecoverySystem::new();

        let error_msg = "Layer 'TestLayer' not found";
        let extracted = recovery.extract_layer_name_from_error(error_msg);
        assert_eq!(extracted, Some("TestLayer".to_string()));

        let no_layer_msg = "Some other error";
        let no_extracted = recovery.extract_layer_name_from_error(no_layer_msg);
        assert_eq!(no_extracted, None);
    }

    #[test]
    fn test_point_fixing() {
        let recovery = ErrorRecoverySystem::new();

        let mut point = Point2D::new(f64::NAN, f64::INFINITY);
        let fixed = recovery.fix_point_if_invalid(&mut point);

        assert!(fixed);
        assert_eq!(point.x, 0.0);
        assert_eq!(point.y, 0.0);
    }

    #[test]
    fn test_malformed_file_parsing() {
        let recovery = ErrorRecoverySystem::new();

        let malformed_data = "SECTION\nENTITIES\nLINE\nSome invalid data\nENDSEC\nEOF";
        let cursor = Cursor::new(malformed_data.as_bytes());

        let result = recovery.parse_malformed_file(cursor);
        assert!(result.is_ok());

        let (_geometry, report) = result.unwrap();
        assert!(report.successful_recoveries > 0 || report.failed_recoveries > 0);
        assert!(!report.recovery_contexts.is_empty());
    }
}
