use crate::{BlockDefinition, CommandError, Entity, GeometryData, Point2D};
use uuid::Uuid;

/// Manager for block operations on GeometryData
pub struct BlockManager;

impl BlockManager {
    /// Create a new block definition from selected entities
    pub fn create_block(
        geometry: &mut GeometryData,
        name: String,
        base_point: Point2D,
        entity_ids: &[Uuid],
    ) -> Result<(), CommandError> {
        // Check if block name already exists
        if geometry.blocks.contains_key(&name) {
            return Err(CommandError::ExecutionFailed(format!(
                "Block '{}' already exists",
                name
            )));
        }

        // Extract entities
        let mut block_entities = Vec::new();
        for entity_id in entity_ids {
            if let Some(entity) = geometry.find_entity(*entity_id) {
                // Clone the entity and adjust coordinates relative to base point
                let adjusted_entity = Self::adjust_entity_to_base_point(entity, base_point);
                block_entities.push(adjusted_entity);
            } else {
                return Err(CommandError::ExecutionFailed(format!(
                    "Entity with ID {} not found",
                    entity_id
                )));
            }
        }

        // Create block definition
        let mut block_def = BlockDefinition::new(name.clone(), base_point);
        block_def.entities = block_entities;

        // Add to geometry
        geometry.add_block(block_def);

        Ok(())
    }

    /// Insert a block instance into the geometry
    pub fn insert_block(
        geometry: &mut GeometryData,
        block_name: &str,
        position: Point2D,
        scale: Point2D,
        rotation: f64,
        layer: String,
        explode: bool,
    ) -> Result<Vec<Uuid>, CommandError> {
        let mut inserted_ids = Vec::new();

        if explode {
            // Clone block definition to avoid borrow checker issues
            let block_def = geometry
                .get_block(block_name)
                .ok_or_else(|| {
                    CommandError::ExecutionFailed(format!("Block '{}' not found", block_name))
                })?
                .clone();

            // Explode on insert: add transformed entities directly
            for entity in &block_def.entities {
                let transformed = Self::transform_entity(
                    entity,
                    block_def.base_point,
                    position,
                    scale,
                    rotation,
                    &layer,
                );
                let entity_id = transformed.id();
                geometry.add_entity(transformed);
                inserted_ids.push(entity_id);
            }
        } else {
            // Create Insert entity (block reference)
            let insert_id = Uuid::new_v4();
            let insert_entity = Entity::Insert {
                id: insert_id,
                block_name: block_name.to_string(),
                position,
                scale,
                rotation,
                style: crate::LineStyle::default(),
                layer,
                attributes: Vec::new(),
            };
            geometry.add_entity(insert_entity);
            inserted_ids.push(insert_id);
        }

        Ok(inserted_ids)
    }

    /// Explode a block instance into individual entities
    pub fn explode_block(
        geometry: &mut GeometryData,
        insert_entity_id: Uuid,
    ) -> Result<Vec<Uuid>, CommandError> {
        // Find the Insert entity and extract parameters
        let insert_entity = geometry.find_entity(insert_entity_id).ok_or_else(|| {
            CommandError::ExecutionFailed(format!(
                "Insert entity with ID {} not found",
                insert_entity_id
            ))
        })?;

        // Extract Insert parameters
        let (block_name, position, scale, rotation, layer) = match insert_entity {
            Entity::Insert {
                block_name,
                position,
                scale,
                rotation,
                layer,
                ..
            } => (
                block_name.clone(),
                *position,
                *scale,
                *rotation,
                layer.clone(),
            ),
            _ => {
                return Err(CommandError::ExecutionFailed(
                    "Entity is not an Insert entity".to_string(),
                ));
            }
        };

        // Clone block definition to avoid borrow checker issues
        let block_def = geometry
            .get_block(&block_name)
            .ok_or_else(|| {
                CommandError::ExecutionFailed(format!("Block '{}' not found", block_name))
            })?
            .clone();

        // Transform and add entities
        let mut exploded_ids = Vec::new();
        for entity in &block_def.entities {
            let transformed = Self::transform_entity(
                entity,
                block_def.base_point,
                position,
                scale,
                rotation,
                &layer,
            );
            let entity_id = transformed.id();
            geometry.add_entity(transformed);
            exploded_ids.push(entity_id);
        }

        // Remove the Insert entity
        geometry.remove_entity(insert_entity_id);

        Ok(exploded_ids)
    }

    /// Redefine a block (updates all instances)
    pub fn redefine_block(
        geometry: &mut GeometryData,
        block_name: &str,
        new_definition: BlockDefinition,
    ) -> Result<(), CommandError> {
        // Check if block exists
        if !geometry.blocks.contains_key(block_name) {
            return Err(CommandError::ExecutionFailed(format!(
                "Block '{}' not found",
                block_name
            )));
        }

        // Update block definition
        geometry
            .blocks
            .insert(block_name.to_string(), new_definition);

        // Note: In a full implementation, we would trigger a re-render
        // of all Insert entities referencing this block

        Ok(())
    }

    /// Get all Insert entities that reference a specific block
    pub fn get_block_instances<'a>(
        geometry: &'a GeometryData,
        block_name: &str,
    ) -> Vec<&'a Entity> {
        geometry
            .entities
            .iter()
            .filter(|e| {
                if let Entity::Insert {
                    block_name: name, ..
                } = e
                {
                    name == block_name
                } else {
                    false
                }
            })
            .collect()
    }

    /// List all block names in the geometry
    pub fn list_blocks(geometry: &GeometryData) -> Vec<String> {
        geometry.blocks.keys().cloned().collect()
    }

    /// Delete a block definition (fails if instances exist)
    pub fn delete_block(
        geometry: &mut GeometryData,
        block_name: &str,
        force: bool,
    ) -> Result<(), CommandError> {
        // Check if block exists
        if !geometry.blocks.contains_key(block_name) {
            return Err(CommandError::ExecutionFailed(format!(
                "Block '{}' not found",
                block_name
            )));
        }

        // Check for instances
        let instances = Self::get_block_instances(geometry, block_name);
        if !instances.is_empty() && !force {
            return Err(CommandError::ExecutionFailed(format!(
                "Block '{}' has {} instances. Use force=true to delete anyway.",
                block_name,
                instances.len()
            )));
        }

        // Remove all instances if force is true
        if force {
            let instance_ids: Vec<Uuid> = instances.iter().map(|e| e.id()).collect();
            for id in instance_ids {
                geometry.remove_entity(id);
            }
        }

        // Remove block definition
        geometry.blocks.remove(block_name);

        Ok(())
    }

    /// Adjust entity coordinates relative to base point
    fn adjust_entity_to_base_point(entity: &Entity, base_point: Point2D) -> Entity {
        match entity {
            Entity::Line {
                id,
                start,
                end,
                style,
                layer,
            } => Entity::Line {
                id: *id,
                start: Point2D::new(start.x - base_point.x, start.y - base_point.y),
                end: Point2D::new(end.x - base_point.x, end.y - base_point.y),
                style: style.clone(),
                layer: layer.clone(),
            },
            Entity::Circle {
                id,
                center,
                radius,
                style,
                layer,
            } => Entity::Circle {
                id: *id,
                center: Point2D::new(center.x - base_point.x, center.y - base_point.y),
                radius: *radius,
                style: style.clone(),
                layer: layer.clone(),
            },
            Entity::Arc {
                id,
                center,
                radius,
                start_angle,
                end_angle,
                style,
                layer,
            } => Entity::Arc {
                id: *id,
                center: Point2D::new(center.x - base_point.x, center.y - base_point.y),
                radius: *radius,
                start_angle: *start_angle,
                end_angle: *end_angle,
                style: style.clone(),
                layer: layer.clone(),
            },
            Entity::Polyline {
                id,
                points,
                bulges,
                closed,
                style,
                layer,
            } => Entity::Polyline {
                id: *id,
                points: points
                    .iter()
                    .map(|p| Point2D::new(p.x - base_point.x, p.y - base_point.y))
                    .collect(),
                bulges: bulges.clone(),
                closed: *closed,
                style: style.clone(),
                layer: layer.clone(),
            },
            Entity::Text {
                id,
                position,
                content,
                height,
                rotation,
                style,
                layer,
                text_style,
            } => Entity::Text {
                id: *id,
                position: Point2D::new(position.x - base_point.x, position.y - base_point.y),
                content: content.clone(),
                height: *height,
                rotation: *rotation,
                style: style.clone(),
                layer: layer.clone(),
                text_style: text_style.clone(),
            },
            Entity::Point {
                id,
                position,
                style,
                layer,
            } => Entity::Point {
                id: *id,
                position: Point2D::new(position.x - base_point.x, position.y - base_point.y),
                style: style.clone(),
                layer: layer.clone(),
            },
            // For other entity types, return a clone
            _ => entity.clone(),
        }
    }

    /// Transform an entity based on block insertion parameters
    fn transform_entity(
        entity: &Entity,
        _block_base_point: Point2D,
        insert_position: Point2D,
        scale: Point2D,
        rotation: f64,
        target_layer: &str,
    ) -> Entity {
        let transform_point = |p: Point2D| -> Point2D {
            // Entity coordinates are relative to block base point
            // Apply scale
            let scaled_x = p.x * scale.x;
            let scaled_y = p.y * scale.y;

            // Apply rotation
            let cos_r = rotation.cos();
            let sin_r = rotation.sin();
            let rotated_x = scaled_x * cos_r - scaled_y * sin_r;
            let rotated_y = scaled_x * sin_r + scaled_y * cos_r;

            // Apply translation to insertion point
            Point2D::new(rotated_x + insert_position.x, rotated_y + insert_position.y)
        };

        match entity {
            Entity::Line {
                start, end, style, ..
            } => Entity::Line {
                id: Uuid::new_v4(),
                start: transform_point(*start),
                end: transform_point(*end),
                style: style.clone(),
                layer: target_layer.to_string(),
            },
            Entity::Circle {
                center,
                radius,
                style,
                ..
            } => Entity::Circle {
                id: Uuid::new_v4(),
                center: transform_point(*center),
                radius: radius * scale.x.max(scale.y),
                style: style.clone(),
                layer: target_layer.to_string(),
            },
            Entity::Arc {
                center,
                radius,
                start_angle,
                end_angle,
                style,
                ..
            } => Entity::Arc {
                id: Uuid::new_v4(),
                center: transform_point(*center),
                radius: radius * scale.x.max(scale.y),
                start_angle: start_angle + rotation,
                end_angle: end_angle + rotation,
                style: style.clone(),
                layer: target_layer.to_string(),
            },
            Entity::Polyline {
                points,
                bulges,
                closed,
                style,
                ..
            } => Entity::Polyline {
                id: Uuid::new_v4(),
                points: points.iter().map(|p| transform_point(*p)).collect(),
                bulges: bulges.clone(),
                closed: *closed,
                style: style.clone(),
                layer: target_layer.to_string(),
            },
            Entity::Ellipse {
                center,
                major_axis,
                minor_axis_ratio,
                start_angle,
                end_angle,
                style,
                ..
            } => {
                // Transform center and major axis
                let transformed_center = transform_point(*center);
                let major_axis_end = Point2D::new(center.x + major_axis.x, center.y + major_axis.y);
                let transformed_major_end = transform_point(major_axis_end);
                let transformed_major_axis = Point2D::new(
                    transformed_major_end.x - transformed_center.x,
                    transformed_major_end.y - transformed_center.y,
                );

                Entity::Ellipse {
                    id: Uuid::new_v4(),
                    center: transformed_center,
                    major_axis: transformed_major_axis,
                    minor_axis_ratio: *minor_axis_ratio,
                    start_angle: start_angle + rotation,
                    end_angle: end_angle + rotation,
                    style: style.clone(),
                    layer: target_layer.to_string(),
                }
            }
            Entity::Text {
                position,
                content,
                height,
                rotation: text_rotation,
                style,
                text_style,
                ..
            } => Entity::Text {
                id: Uuid::new_v4(),
                position: transform_point(*position),
                content: content.clone(),
                height: height * scale.y,
                rotation: text_rotation + rotation,
                style: style.clone(),
                layer: target_layer.to_string(),
                text_style: text_style.clone(),
            },
            Entity::Point {
                position, style, ..
            } => Entity::Point {
                id: Uuid::new_v4(),
                position: transform_point(*position),
                style: style.clone(),
                layer: target_layer.to_string(),
            },
            Entity::Spline {
                control_points,
                degree,
                closed,
                knots,
                weights,
                style,
                ..
            } => Entity::Spline {
                id: Uuid::new_v4(),
                control_points: control_points.iter().map(|p| transform_point(*p)).collect(),
                degree: *degree,
                closed: *closed,
                knots: knots.clone(),
                weights: weights.clone(),
                style: style.clone(),
                layer: target_layer.to_string(),
            },
            Entity::Hatch {
                boundary_paths,
                boundary_semantics,
                fill_rule,
                pattern_name,
                solid_fill,
                associative,
                pattern_type,
                pattern_angle,
                pattern_scale,
                pattern_double,
                style,
                ..
            } => {
                // Transform boundary paths
                let transformed_paths: Vec<hycad_core_types::HatchBoundaryPath> = boundary_paths
                    .iter()
                    .map(|path| match path {
                        hycad_core_types::HatchBoundaryPath::Polyline {
                            vertices,
                            bulges,
                            closed,
                        } => hycad_core_types::HatchBoundaryPath::Polyline {
                            vertices: vertices.iter().map(|p| transform_point(*p)).collect(),
                            bulges: bulges.clone(),
                            closed: *closed,
                        },
                        hycad_core_types::HatchBoundaryPath::Edges(edges) => {
                            hycad_core_types::HatchBoundaryPath::Edges(
                                edges
                                    .iter()
                                    .map(|edge| match edge {
                                        hycad_core_types::HatchEdge::Line { start, end } => {
                                            hycad_core_types::HatchEdge::Line {
                                                start: transform_point(*start),
                                                end: transform_point(*end),
                                            }
                                        }
                                        hycad_core_types::HatchEdge::Arc {
                                            center,
                                            radius,
                                            start_angle,
                                            end_angle,
                                            ccw,
                                        } => hycad_core_types::HatchEdge::Arc {
                                            center: transform_point(*center),
                                            radius: radius * scale.x.max(scale.y),
                                            start_angle: start_angle + rotation,
                                            end_angle: end_angle + rotation,
                                            ccw: *ccw,
                                        },
                                        other => other.clone(),
                                    })
                                    .collect(),
                            )
                        }
                    })
                    .collect();

                Entity::Hatch {
                    id: Uuid::new_v4(),
                    boundary_paths: transformed_paths,
                    boundary_semantics: boundary_semantics.clone(),
                    fill_rule: *fill_rule,
                    pattern_name: pattern_name.clone(),
                    solid_fill: *solid_fill,
                    associative: *associative,
                    pattern_type: *pattern_type,
                    pattern_angle: pattern_angle + rotation,
                    pattern_scale: pattern_scale * scale.x.max(scale.y),
                    pattern_double: *pattern_double,
                    style: style.clone(),
                    layer: target_layer.to_string(),
                }
            }
            Entity::Dimension {
                dimension_type,
                definition_point,
                text_midpoint,
                definition_point_1,
                definition_point_2,
                definition_point_3,
                text,
                text_rotation,
                dimension_style,
                measurement,
                style,
                ..
            } => Entity::Dimension {
                id: Uuid::new_v4(),
                dimension_type: *dimension_type,
                geometry_block: None,
                definition_point: transform_point(*definition_point),
                text_midpoint: transform_point(*text_midpoint),
                definition_point_1: definition_point_1.map(|p| transform_point(p)),
                definition_point_2: definition_point_2.map(|p| transform_point(p)),
                definition_point_3: definition_point_3.map(|p| transform_point(p)),
                text: text.clone(),
                text_rotation: text_rotation + rotation,
                dimension_style: dimension_style.clone(),
                measurement: *measurement,
                style: style.clone(),
                layer: target_layer.to_string(),
            },
            Entity::Insert {
                block_name,
                position,
                scale: block_scale,
                rotation: block_rotation,
                style,
                attributes,
                ..
            } => {
                // Nested block insert - transform the insertion point and combine transformations
                Entity::Insert {
                    id: Uuid::new_v4(),
                    block_name: block_name.clone(),
                    position: transform_point(*position),
                    scale: Point2D::new(block_scale.x * scale.x, block_scale.y * scale.y),
                    rotation: block_rotation + rotation,
                    style: style.clone(),
                    layer: target_layer.to_string(),
                    attributes: attributes.clone(),
                }
            }
            Entity::ConstructionLine {
                position,
                direction,
                style,
                ..
            } => {
                Entity::ConstructionLine {
                    id: Uuid::new_v4(),
                    position: transform_point(*position),
                    direction: *direction, // Direction doesn't scale, but rotates
                    style: style.clone(),
                    layer: target_layer.to_string(),
                }
            }
            Entity::Ray {
                start,
                direction,
                style,
                ..
            } => {
                Entity::Ray {
                    id: Uuid::new_v4(),
                    start: transform_point(*start),
                    direction: *direction, // Direction doesn't scale, but rotates
                    style: style.clone(),
                    layer: target_layer.to_string(),
                }
            }
            Entity::Solid {
                point1,
                point2,
                point3,
                point4,
                style,
                ..
            } => Entity::Solid {
                id: Uuid::new_v4(),
                point1: transform_point(*point1),
                point2: transform_point(*point2),
                point3: transform_point(*point3),
                point4: transform_point(*point4),
                style: style.clone(),
                layer: target_layer.to_string(),
            },
            Entity::Leader {
                vertices,
                arrow_type,
                arrow_size,
                annotation_text,
                annotation_position,
                style,
                ..
            } => Entity::Leader {
                id: Uuid::new_v4(),
                vertices: vertices.iter().map(|p| transform_point(*p)).collect(),
                arrow_type: *arrow_type,
                arrow_size: arrow_size * scale.x.max(scale.y),
                annotation_text: annotation_text.clone(),
                annotation_position: annotation_position.map(|p| transform_point(p)),
                style: style.clone(),
                layer: target_layer.to_string(),
            },
        }
    }

    /// Add an attribute to a block definition
    pub fn add_block_attribute(
        geometry: &mut GeometryData,
        block_name: &str,
        attribute: crate::BlockAttribute,
    ) -> Result<(), CommandError> {
        // Get mutable block definition
        let block = geometry.blocks.get_mut(block_name).ok_or_else(|| {
            CommandError::ExecutionFailed(format!("Block '{}' not found", block_name))
        })?;

        // Check if attribute tag already exists
        if block.attributes.iter().any(|a| a.tag == attribute.tag) {
            return Err(CommandError::ExecutionFailed(format!(
                "Attribute with tag '{}' already exists in block '{}'",
                attribute.tag, block_name
            )));
        }

        block.add_attribute(attribute);
        Ok(())
    }

    /// Remove an attribute from a block definition
    pub fn remove_block_attribute(
        geometry: &mut GeometryData,
        block_name: &str,
        attribute_tag: &str,
    ) -> Result<(), CommandError> {
        let block = geometry.blocks.get_mut(block_name).ok_or_else(|| {
            CommandError::ExecutionFailed(format!("Block '{}' not found", block_name))
        })?;

        let original_len = block.attributes.len();
        block.attributes.retain(|a| a.tag != attribute_tag);

        if block.attributes.len() == original_len {
            return Err(CommandError::ExecutionFailed(format!(
                "Attribute '{}' not found in block '{}'",
                attribute_tag, block_name
            )));
        }

        Ok(())
    }

    /// Set attribute values on a block insert
    pub fn set_insert_attribute_values(
        geometry: &mut GeometryData,
        insert_entity_id: Uuid,
        attribute_values: Vec<crate::BlockAttributeInstance>,
    ) -> Result<(), CommandError> {
        let entity = geometry.find_entity_mut(insert_entity_id).ok_or_else(|| {
            CommandError::ExecutionFailed(format!(
                "Insert entity with ID {} not found",
                insert_entity_id
            ))
        })?;

        match entity {
            Entity::Insert { attributes, .. } => {
                *attributes = attribute_values;
                Ok(())
            }
            _ => Err(CommandError::ExecutionFailed(
                "Entity is not an Insert entity".to_string(),
            )),
        }
    }

    /// Get attribute values from a block insert
    pub fn get_insert_attribute_values(
        geometry: &GeometryData,
        insert_entity_id: Uuid,
    ) -> Result<Vec<crate::BlockAttributeInstance>, CommandError> {
        let entity = geometry.find_entity(insert_entity_id).ok_or_else(|| {
            CommandError::ExecutionFailed(format!(
                "Insert entity with ID {} not found",
                insert_entity_id
            ))
        })?;

        match entity {
            Entity::Insert { attributes, .. } => Ok(attributes.clone()),
            _ => Err(CommandError::ExecutionFailed(
                "Entity is not an Insert entity".to_string(),
            )),
        }
    }

    /// Get attribute definitions from a block
    pub fn get_block_attributes(
        geometry: &GeometryData,
        block_name: &str,
    ) -> Result<Vec<crate::BlockAttribute>, CommandError> {
        let block = geometry.get_block(block_name).ok_or_else(|| {
            CommandError::ExecutionFailed(format!("Block '{}' not found", block_name))
        })?;

        Ok(block.attributes.clone())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::LineStyle;

    #[test]
    fn test_create_block() {
        let mut geometry = GeometryData::new();

        // Add some entities
        let line_id = Uuid::new_v4();
        geometry.add_entity(Entity::Line {
            id: line_id,
            start: Point2D::new(0.0, 0.0),
            end: Point2D::new(10.0, 10.0),
            style: LineStyle::default(),
            layer: "0".to_string(),
        });

        let circle_id = Uuid::new_v4();
        geometry.add_entity(Entity::Circle {
            id: circle_id,
            center: Point2D::new(5.0, 5.0),
            radius: 2.0,
            style: LineStyle::default(),
            layer: "0".to_string(),
        });

        // Create block
        let result = BlockManager::create_block(
            &mut geometry,
            "TestBlock".to_string(),
            Point2D::new(0.0, 0.0),
            &[line_id, circle_id],
        );

        assert!(result.is_ok());
        assert!(geometry.blocks.contains_key("TestBlock"));

        let block = geometry.get_block("TestBlock").unwrap();
        assert_eq!(block.entities.len(), 2);
    }

    #[test]
    fn test_insert_block() {
        let mut geometry = GeometryData::new();

        // Create a block
        let mut block_def = BlockDefinition::new("TestBlock".to_string(), Point2D::new(0.0, 0.0));
        block_def.entities.push(Entity::Line {
            id: Uuid::new_v4(),
            start: Point2D::new(0.0, 0.0),
            end: Point2D::new(10.0, 0.0),
            style: LineStyle::default(),
            layer: "0".to_string(),
        });
        geometry.add_block(block_def);

        // Insert block
        let result = BlockManager::insert_block(
            &mut geometry,
            "TestBlock",
            Point2D::new(20.0, 30.0),
            Point2D::new(1.0, 1.0),
            0.0,
            "0".to_string(),
            false,
        );

        assert!(result.is_ok());
        let inserted_ids = result.unwrap();
        assert_eq!(inserted_ids.len(), 1);

        // Verify Insert entity was created
        let insert_entity = geometry.find_entity(inserted_ids[0]).unwrap();
        match insert_entity {
            Entity::Insert {
                block_name,
                position,
                ..
            } => {
                assert_eq!(block_name, "TestBlock");
                assert_eq!(position.x, 20.0);
                assert_eq!(position.y, 30.0);
            }
            _ => panic!("Expected Insert entity"),
        }
    }

    #[test]
    fn test_explode_block() {
        let mut geometry = GeometryData::new();

        // Create a block with one line
        let mut block_def = BlockDefinition::new("TestBlock".to_string(), Point2D::new(0.0, 0.0));
        block_def.entities.push(Entity::Line {
            id: Uuid::new_v4(),
            start: Point2D::new(0.0, 0.0),
            end: Point2D::new(10.0, 0.0),
            style: LineStyle::default(),
            layer: "0".to_string(),
        });
        geometry.add_block(block_def);

        // Insert block
        let insert_ids = BlockManager::insert_block(
            &mut geometry,
            "TestBlock",
            Point2D::new(20.0, 30.0),
            Point2D::new(1.0, 1.0),
            0.0,
            "0".to_string(),
            false,
        )
        .unwrap();

        let insert_id = insert_ids[0];
        let initial_entity_count = geometry.entities.len();

        // Explode block
        let result = BlockManager::explode_block(&mut geometry, insert_id);
        assert!(result.is_ok());

        let exploded_ids = result.unwrap();
        assert_eq!(exploded_ids.len(), 1);

        // Verify Insert entity was removed and line was added
        assert!(geometry.find_entity(insert_id).is_none());
        assert_eq!(geometry.entities.len(), initial_entity_count); // Same count (1 removed, 1 added)

        // Verify the exploded line has correct position
        let exploded_line = geometry.find_entity(exploded_ids[0]).unwrap();
        match exploded_line {
            Entity::Line { start, end, .. } => {
                assert_eq!(start.x, 20.0);
                assert_eq!(start.y, 30.0);
                assert_eq!(end.x, 30.0);
                assert_eq!(end.y, 30.0);
            }
            _ => panic!("Expected Line entity"),
        }
    }

    #[test]
    fn test_list_blocks() {
        let mut geometry = GeometryData::new();

        geometry.add_block(BlockDefinition::new(
            "Block1".to_string(),
            Point2D::origin(),
        ));
        geometry.add_block(BlockDefinition::new(
            "Block2".to_string(),
            Point2D::origin(),
        ));

        let blocks = BlockManager::list_blocks(&geometry);
        assert_eq!(blocks.len(), 2);
        assert!(blocks.contains(&"Block1".to_string()));
        assert!(blocks.contains(&"Block2".to_string()));
    }

    #[test]
    fn test_delete_block_with_instances() {
        let mut geometry = GeometryData::new();

        // Create and insert a block
        let mut block_def = BlockDefinition::new("TestBlock".to_string(), Point2D::origin());
        block_def.entities.push(Entity::Line {
            id: Uuid::new_v4(),
            start: Point2D::origin(),
            end: Point2D::new(10.0, 0.0),
            style: LineStyle::default(),
            layer: "0".to_string(),
        });
        geometry.add_block(block_def);

        BlockManager::insert_block(
            &mut geometry,
            "TestBlock",
            Point2D::origin(),
            Point2D::new(1.0, 1.0),
            0.0,
            "0".to_string(),
            false,
        )
        .unwrap();

        // Try to delete without force - should fail
        let result = BlockManager::delete_block(&mut geometry, "TestBlock", false);
        assert!(result.is_err());

        // Delete with force - should succeed
        let result = BlockManager::delete_block(&mut geometry, "TestBlock", true);
        assert!(result.is_ok());
        assert!(!geometry.blocks.contains_key("TestBlock"));
        assert_eq!(geometry.entities.len(), 0);
    }
}
