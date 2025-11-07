use crate::{
    ParseError, ParseResult, ParseConfig, GeometryData, Entity, 
    DxfParser, FileParser, LayerManager,
};
use std::io::{BufRead, BufReader, Read, Seek, SeekFrom};
use std::path::Path;
use std::sync::mpsc::{self, Receiver, Sender};
use std::thread;
use tracing::{debug, error, info, warn};

/// Streaming DXF parser for large files with progressive loading
pub struct StreamingDxfParser {
    config: ParseConfig,
    chunk_size: usize,
}

impl StreamingDxfParser {
    /// Create a new streaming parser with default configuration
    pub fn new() -> Self {
        Self {
            config: ParseConfig::default(),
            chunk_size: 1024 * 1024, // 1MB chunks
        }
    }
    
    /// Create a new streaming parser with custom configuration
    pub fn with_config(config: ParseConfig) -> Self {
        let chunk_size = config.buffer_size.max(1024 * 1024); // At least 1MB
        Self { config, chunk_size }
    }
    
    /// Parse a large DXF file progressively
    pub fn parse_file_progressive(&self, path: &Path) -> ParseResult<ProgressiveParseResult> {
        info!("Starting progressive DXF parsing: {:?}", path);
        
        // Check file size
        let metadata = std::fs::metadata(path)?;
        let file_size = metadata.len();
        
        if file_size <= self.chunk_size as u64 {
            // File is small enough to parse normally
            let parser = DxfParser::with_config(self.config.clone());
            let geometry = parser.parse_file(path)?;
            return Ok(ProgressiveParseResult::Complete(geometry));
        }
        
        info!("File size {} bytes, using progressive parsing", file_size);
        
        // Set up progressive parsing
        let (sender, receiver) = mpsc::channel();
        let path_clone = path.to_path_buf();
        let config_clone = self.config.clone();
        let chunk_size = self.chunk_size;
        
        // Spawn parsing thread
        thread::spawn(move || {
            if let Err(e) = Self::parse_file_chunks(path_clone, config_clone, chunk_size, sender) {
                error!("Progressive parsing failed: {}", e);
            }
        });
        
        Ok(ProgressiveParseResult::Progressive(receiver))
    }
    
    /// Parse file in chunks (internal method)
    fn parse_file_chunks(
        path: std::path::PathBuf,
        _config: ParseConfig,
        chunk_size: usize,
        sender: Sender<ParseChunk>,
    ) -> ParseResult<()> {
        let file = std::fs::File::open(&path)?;
        let mut reader = BufReader::with_capacity(chunk_size, file);
        let mut buffer = Vec::with_capacity(chunk_size);
        let mut total_bytes_read = 0u64;
        let mut chunk_number = 0;
        
        // For DXF files, we need to be careful about splitting at entity boundaries
        // This is a simplified approach - in practice, you'd need more sophisticated parsing
        loop {
            buffer.clear();
            let bytes_read = reader.by_ref().take(chunk_size as u64).read_to_end(&mut buffer)?;
            
            if bytes_read == 0 {
                break; // End of file
            }
            
            total_bytes_read += bytes_read as u64;
            chunk_number += 1;
            
            // Create chunk info
            let chunk = ParseChunk {
                chunk_number,
                data: buffer.clone(),
                total_bytes_processed: total_bytes_read,
                is_final: bytes_read < chunk_size,
            };
            
            // Send chunk to receiver
            if sender.send(chunk).is_err() {
                warn!("Receiver disconnected, stopping progressive parsing");
                break;
            }
            
            if bytes_read < chunk_size {
                break; // End of file
            }
        }
        
        info!("Progressive parsing completed: {} chunks, {} bytes", chunk_number, total_bytes_read);
        Ok(())
    }
    
    /// Parse a stream with memory-efficient buffering
    pub fn parse_stream_buffered<R: Read + Send + 'static>(
        &self,
        reader: R,
    ) -> ParseResult<GeometryData> {
        info!("Starting buffered stream parsing");
        
        let mut buffered_reader = BufReader::with_capacity(self.config.buffer_size, reader);
        let mut temp_buffer = Vec::new();
        
        // Read the entire stream into memory in chunks to avoid memory spikes
        loop {
            let mut chunk = vec![0u8; self.config.buffer_size];
            let bytes_read = buffered_reader.read(&mut chunk)?;
            
            if bytes_read == 0 {
                break;
            }
            
            chunk.truncate(bytes_read);
            temp_buffer.extend_from_slice(&chunk);
            
            // Check if we're exceeding memory limits
            if temp_buffer.len() > self.config.max_file_size as usize {
                return Err(ParseError::FileTooLarge { 
                    size: temp_buffer.len() as u64 
                });
            }
        }
        
        info!("Stream buffered: {} bytes", temp_buffer.len());
        
        // Parse the buffered data
        let cursor = std::io::Cursor::new(temp_buffer);
        let parser = DxfParser::with_config(self.config.clone());
        parser.parse_stream(Box::new(cursor))
    }
    
    /// Recover from parsing errors by skipping malformed sections
    pub fn parse_with_recovery<R: Read + Seek>(
        &self,
        mut reader: R,
    ) -> ParseResult<(GeometryData, Vec<ParseError>)> {
        info!("Starting DXF parsing with error recovery");
        
        let mut errors = Vec::new();
        let mut geometry = GeometryData::new();
        let layer_manager = LayerManager::new();
        
        // Try to parse the file normally first
        reader.seek(SeekFrom::Start(0))?;
        match dxf::Drawing::load(&mut reader) {
            Ok(_drawing) => {
                // Normal parsing succeeded
                let parser = DxfParser::with_config(self.config.clone());
                match parser.parse_stream(Box::new(std::io::Cursor::new(Vec::new()))) {
                    Ok(parsed_geometry) => return Ok((parsed_geometry, errors)),
                    Err(e) => {
                        errors.push(e);
                        warn!("Normal parsing failed, attempting recovery");
                    }
                }
            }
            Err(e) => {
                errors.push(ParseError::DxfError(e));
                warn!("Initial DXF loading failed, attempting recovery");
            }
        }
        
        // If normal parsing fails, try recovery parsing
        reader.seek(SeekFrom::Start(0))?;
        let mut buf_reader = BufReader::new(reader);
        let mut line_buffer = String::new();
        let mut current_section = String::new();
        let mut entity_count = 0;
        
        while buf_reader.read_line(&mut line_buffer)? > 0 {
            let line = line_buffer.trim().to_string(); // Clone to avoid borrowing issues
            
            // Track sections
            if line == "SECTION" {
                line_buffer.clear();
                if buf_reader.read_line(&mut line_buffer)? > 0 {
                    current_section = line_buffer.trim().to_string();
                }
            }
            
            // Try to recover entities from ENTITIES section
            if current_section == "ENTITIES" && self.is_entity_start(&line) {
                match self.try_parse_entity(&mut buf_reader, &line) {
                    Ok(Some(entity)) => {
                        geometry.add_entity(entity);
                        entity_count += 1;
                        
                        if entity_count >= self.config.max_entities {
                            warn!("Reached maximum entity limit during recovery");
                            break;
                        }
                    }
                    Ok(None) => {
                        // Entity type not supported, continue
                    }
                    Err(e) => {
                        errors.push(e);
                        // Continue with recovery
                    }
                }
            }
            
            line_buffer.clear();
        }
        
        // Set up basic layer structure
        geometry.layers = layer_manager.into_layers();
        
        info!("Recovery parsing completed: {} entities recovered, {} errors", 
               entity_count, errors.len());
        
        Ok((geometry, errors))
    }
    
    /// Check if a line indicates the start of an entity
    fn is_entity_start(&self, line: &str) -> bool {
        matches!(line, "LINE" | "CIRCLE" | "ARC" | "POLYLINE" | "LWPOLYLINE")
    }
    
    /// Try to parse a single entity during recovery
    fn try_parse_entity<R: BufRead>(
        &self,
        reader: &mut R,
        entity_type: &str,
    ) -> ParseResult<Option<Entity>> {
        // This is a simplified recovery parser
        // In a real implementation, you'd need to handle DXF group codes properly
        
        match entity_type {
            "LINE" => self.try_parse_line_entity(reader),
            "CIRCLE" => self.try_parse_circle_entity(reader),
            "ARC" => self.try_parse_arc_entity(reader),
            _ => {
                debug!("Unsupported entity type in recovery: {}", entity_type);
                Ok(None)
            }
        }
    }
    
    /// Try to parse a LINE entity during recovery
    fn try_parse_line_entity<R: BufRead>(&self, reader: &mut R) -> ParseResult<Option<Entity>> {
        // Simplified line parsing for recovery
        // This would need to be much more sophisticated in practice
        debug!("Attempting to recover LINE entity");
        
        // For now, return None to indicate we couldn't recover this entity
        // A full implementation would parse DXF group codes
        Ok(None)
    }
    
    /// Try to parse a CIRCLE entity during recovery
    fn try_parse_circle_entity<R: BufRead>(&self, reader: &mut R) -> ParseResult<Option<Entity>> {
        debug!("Attempting to recover CIRCLE entity");
        Ok(None)
    }
    
    /// Try to parse an ARC entity during recovery
    fn try_parse_arc_entity<R: BufRead>(&self, reader: &mut R) -> ParseResult<Option<Entity>> {
        debug!("Attempting to recover ARC entity");
        Ok(None)
    }
}

impl Default for StreamingDxfParser {
    fn default() -> Self {
        Self::new()
    }
}

/// Result of progressive parsing operation
pub enum ProgressiveParseResult {
    /// File was small enough to parse completely
    Complete(GeometryData),
    /// Progressive parsing with chunks
    Progressive(Receiver<ParseChunk>),
}

/// A chunk of data from progressive parsing
#[derive(Debug, Clone)]
pub struct ParseChunk {
    pub chunk_number: usize,
    pub data: Vec<u8>,
    pub total_bytes_processed: u64,
    pub is_final: bool,
}

impl ParseChunk {
    /// Get the size of this chunk in bytes
    pub fn size(&self) -> usize {
        self.data.len()
    }
    
    /// Check if this is the final chunk
    pub fn is_complete(&self) -> bool {
        self.is_final
    }
}

/// Memory-efficient file reader for large DXF files
pub struct MemoryEfficientReader<R: Read> {
    inner: BufReader<R>,
    buffer_size: usize,
    bytes_read: u64,
    max_memory: u64,
}

impl<R: Read> MemoryEfficientReader<R> {
    /// Create a new memory-efficient reader
    pub fn new(reader: R, buffer_size: usize, max_memory: u64) -> Self {
        Self {
            inner: BufReader::with_capacity(buffer_size, reader),
            buffer_size,
            bytes_read: 0,
            max_memory,
        }
    }
    
    /// Read data with memory limit checking
    pub fn read_checked(&mut self, buf: &mut [u8]) -> ParseResult<usize> {
        let bytes_read = self.inner.read(buf)?;
        self.bytes_read += bytes_read as u64;
        
        if self.bytes_read > self.max_memory {
            return Err(ParseError::FileTooLarge { size: self.bytes_read });
        }
        
        Ok(bytes_read)
    }
    
    /// Get total bytes read so far
    pub fn bytes_read(&self) -> u64 {
        self.bytes_read
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::Cursor;
    
    #[test]
    fn test_streaming_parser_creation() {
        let parser = StreamingDxfParser::new();
        assert_eq!(parser.chunk_size, 1024 * 1024);
        
        let config = ParseConfig {
            buffer_size: 2048,
            ..Default::default()
        };
        let parser_with_config = StreamingDxfParser::with_config(config);
        assert_eq!(parser_with_config.chunk_size, 1024 * 1024); // Should be at least 1MB
    }
    
    #[test]
    fn test_parse_chunk() {
        let chunk = ParseChunk {
            chunk_number: 1,
            data: vec![1, 2, 3, 4, 5],
            total_bytes_processed: 5,
            is_final: true,
        };
        
        assert_eq!(chunk.size(), 5);
        assert!(chunk.is_complete());
    }
    
    #[test]
    fn test_memory_efficient_reader() {
        let data = vec![1, 2, 3, 4, 5, 6, 7, 8, 9, 10];
        let cursor = Cursor::new(data);
        let mut reader = MemoryEfficientReader::new(cursor, 4, 100);
        
        let mut buffer = [0u8; 5];
        let bytes_read = reader.read_checked(&mut buffer).unwrap();
        assert_eq!(bytes_read, 5);
        assert_eq!(reader.bytes_read(), 5);
    }
    
    #[test]
    fn test_memory_efficient_reader_limit() {
        let data = vec![1; 200]; // 200 bytes
        let cursor = Cursor::new(data);
        let mut reader = MemoryEfficientReader::new(cursor, 4, 100); // Limit to 100 bytes
        
        let mut buffer = [0u8; 150];
        let result = reader.read_checked(&mut buffer);
        assert!(result.is_err());
        
        if let Err(ParseError::FileTooLarge { size }) = result {
            assert!(size > 100);
        } else {
            panic!("Expected FileTooLarge error");
        }
    }
    
    #[test]
    fn test_entity_start_detection() {
        let parser = StreamingDxfParser::new();
        
        assert!(parser.is_entity_start("LINE"));
        assert!(parser.is_entity_start("CIRCLE"));
        assert!(parser.is_entity_start("ARC"));
        assert!(!parser.is_entity_start("SECTION"));
        assert!(!parser.is_entity_start("HEADER"));
    }
}