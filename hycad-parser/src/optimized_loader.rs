use crate::{
    ParseResult, ParseConfig, GeometryData, 
    StreamingDxfParser, DxfParser, FileParser,
};
use std::fs::File;
use std::io::{BufReader, Read};
use std::path::Path;
use std::time::Instant;
use tracing::{debug, error, info, warn};

/// Optimized file loader with intelligent loading strategies
pub struct OptimizedFileLoader {
    config: ParseConfig,
    small_file_threshold: u64,
    large_file_threshold: u64,
}

impl OptimizedFileLoader {
    /// Create a new optimized file loader
    pub fn new() -> Self {
        Self {
            config: ParseConfig::default(),
            small_file_threshold: 10 * 1024 * 1024,  // 10MB
            large_file_threshold: 50 * 1024 * 1024,  // 50MB
        }
    }
    
    /// Create with custom configuration
    pub fn with_config(config: ParseConfig) -> Self {
        Self {
            small_file_threshold: 10 * 1024 * 1024,
            large_file_threshold: 50 * 1024 * 1024,
            config,
        }
    }
    
    /// Load a DXF file with optimal strategy based on file size
    pub fn load_file(&self, path: &Path) -> ParseResult<LoadResult> {
        let start_time = Instant::now();
        info!("Starting optimized file loading: {:?}", path);
        
        // Get file metadata
        let metadata = std::fs::metadata(path)?;
        let file_size = metadata.len();
        
        info!("File size: {} bytes", file_size);
        
        // Choose loading strategy based on file size
        let result = if file_size <= self.small_file_threshold {
            self.load_small_file(path, file_size)
        } else if file_size <= self.large_file_threshold {
            self.load_medium_file(path, file_size)
        } else {
            self.load_large_file(path, file_size)
        };
        
        let duration = start_time.elapsed();
        
        match &result {
            Ok(load_result) => {
                info!("File loaded successfully in {:?}, strategy: {:?}", 
                      duration, load_result.strategy);
            }
            Err(e) => {
                error!("File loading failed after {:?}: {}", duration, e);
            }
        }
        
        result
    }
    
    /// Load small files (< 10MB) using standard parsing
    fn load_small_file(&self, path: &Path, file_size: u64) -> ParseResult<LoadResult> {
        debug!("Using small file strategy for {} bytes", file_size);
        
        let parser = DxfParser::with_config(self.config.clone());
        let geometry = parser.parse_file(path)?;
        
        Ok(LoadResult {
            geometry,
            strategy: LoadStrategy::Standard,
            file_size,
            entities_loaded: 0, // Will be set by caller
            load_time: std::time::Duration::default(),
        })
    }
    
    /// Load medium files (10MB - 50MB) using buffered parsing
    fn load_medium_file(&self, path: &Path, file_size: u64) -> ParseResult<LoadResult> {
        debug!("Using medium file strategy for {} bytes", file_size);
        
        let file = File::open(path)?;
        let buffered_reader = BufReader::with_capacity(
            self.config.buffer_size.max(64 * 1024), // At least 64KB buffer
            file
        );
        
        let parser = DxfParser::with_config(self.config.clone());
        let geometry = parser.parse_stream(Box::new(buffered_reader))?;
        
        Ok(LoadResult {
            geometry,
            strategy: LoadStrategy::Buffered,
            file_size,
            entities_loaded: 0,
            load_time: std::time::Duration::default(),
        })
    }
    
    /// Load large files (> 50MB) using streaming with progressive loading
    fn load_large_file(&self, path: &Path, file_size: u64) -> ParseResult<LoadResult> {
        debug!("Using large file strategy for {} bytes", file_size);
        
        let streaming_parser = StreamingDxfParser::with_config(self.config.clone());
        
        // Try memory-efficient streaming first
        match self.try_streaming_load(path, &streaming_parser) {
            Ok(geometry) => {
                Ok(LoadResult {
                    geometry,
                    strategy: LoadStrategy::Streaming,
                    file_size,
                    entities_loaded: 0,
                    load_time: std::time::Duration::default(),
                })
            }
            Err(e) => {
                warn!("Streaming load failed, attempting recovery: {}", e);
                self.try_recovery_load(path, streaming_parser)
            }
        }
    }
    
    /// Try streaming load for large files
    fn try_streaming_load(
        &self, 
        path: &Path, 
        parser: &StreamingDxfParser
    ) -> ParseResult<GeometryData> {
        let file = File::open(path)?;
        parser.parse_stream_buffered(file)
    }
    
    /// Try recovery load when normal parsing fails
    fn try_recovery_load(
        &self,
        path: &Path,
        parser: StreamingDxfParser,
    ) -> ParseResult<LoadResult> {
        info!("Attempting recovery load for malformed file");
        
        let mut file = File::open(path)?;
        let (geometry, errors) = parser.parse_with_recovery(&mut file)?;
        
        if !errors.is_empty() {
            warn!("Recovery completed with {} errors", errors.len());
            for (i, error) in errors.iter().enumerate().take(5) {
                warn!("Error {}: {}", i + 1, error);
            }
            if errors.len() > 5 {
                warn!("... and {} more errors", errors.len() - 5);
            }
        }
        
        Ok(LoadResult {
            geometry,
            strategy: LoadStrategy::Recovery,
            file_size: std::fs::metadata(path)?.len(),
            entities_loaded: 0,
            load_time: std::time::Duration::default(),
        })
    }
    
    /// Validate file before loading
    pub fn validate_file(&self, path: &Path) -> ParseResult<FileValidation> {
        let metadata = std::fs::metadata(path)?;
        let file_size = metadata.len();
        
        // Check file size limits
        if file_size > self.config.max_file_size {
            return Ok(FileValidation {
                is_valid: false,
                file_size,
                estimated_load_time: None,
                recommended_strategy: LoadStrategy::Recovery,
                warnings: vec!["File exceeds maximum size limit".to_string()],
            });
        }
        
        // Check file extension
        let extension = path.extension()
            .and_then(|ext| ext.to_str())
            .unwrap_or("")
            .to_lowercase();
        
        if extension != "dxf" {
            return Ok(FileValidation {
                is_valid: false,
                file_size,
                estimated_load_time: None,
                recommended_strategy: LoadStrategy::Standard,
                warnings: vec!["File does not have .dxf extension".to_string()],
            });
        }
        
        // Try to read file header to validate format
        let mut file = File::open(path)?;
        let mut header_buffer = [0u8; 1024];
        let bytes_read = file.read(&mut header_buffer)?;
        
        let header_str = String::from_utf8_lossy(&header_buffer[..bytes_read]);
        let is_dxf = header_str.contains("SECTION") && 
                     (header_str.contains("HEADER") || header_str.contains("ENTITIES"));
        
        if !is_dxf {
            return Ok(FileValidation {
                is_valid: false,
                file_size,
                estimated_load_time: None,
                recommended_strategy: LoadStrategy::Recovery,
                warnings: vec!["File does not appear to be a valid DXF file".to_string()],
            });
        }
        
        // Estimate load time based on file size
        let estimated_load_time = self.estimate_load_time(file_size);
        let recommended_strategy = self.recommend_strategy(file_size);
        
        Ok(FileValidation {
            is_valid: true,
            file_size,
            estimated_load_time: Some(estimated_load_time),
            recommended_strategy,
            warnings: Vec::new(),
        })
    }
    
    /// Estimate load time based on file size
    fn estimate_load_time(&self, file_size: u64) -> std::time::Duration {
        // Rough estimates based on typical parsing speeds
        let mb_size = file_size as f64 / (1024.0 * 1024.0);
        let seconds = match file_size {
            0..=10_485_760 => mb_size * 0.1,        // Small files: ~0.1s per MB
            10_485_761..=52_428_800 => mb_size * 0.2, // Medium files: ~0.2s per MB
            _ => mb_size * 0.5,                      // Large files: ~0.5s per MB
        };
        
        std::time::Duration::from_secs_f64(seconds.max(0.1))
    }
    
    /// Recommend loading strategy based on file size
    fn recommend_strategy(&self, file_size: u64) -> LoadStrategy {
        if file_size <= self.small_file_threshold {
            LoadStrategy::Standard
        } else if file_size <= self.large_file_threshold {
            LoadStrategy::Buffered
        } else {
            LoadStrategy::Streaming
        }
    }
    
    /// Get loader statistics
    pub fn get_statistics(&self) -> LoaderStatistics {
        LoaderStatistics {
            small_file_threshold: self.small_file_threshold,
            large_file_threshold: self.large_file_threshold,
            max_file_size: self.config.max_file_size,
            buffer_size: self.config.buffer_size,
            max_entities: self.config.max_entities,
        }
    }
}

impl Default for OptimizedFileLoader {
    fn default() -> Self {
        Self::new()
    }
}

/// Result of file loading operation
#[derive(Debug)]
pub struct LoadResult {
    pub geometry: GeometryData,
    pub strategy: LoadStrategy,
    pub file_size: u64,
    pub entities_loaded: usize,
    pub load_time: std::time::Duration,
}

impl LoadResult {
    /// Get loading speed in MB/s
    pub fn loading_speed_mbps(&self) -> f64 {
        if self.load_time.as_secs_f64() == 0.0 {
            return 0.0;
        }
        
        let mb_size = self.file_size as f64 / (1024.0 * 1024.0);
        mb_size / self.load_time.as_secs_f64()
    }
    
    /// Get entities per second loading rate
    pub fn entities_per_second(&self) -> f64 {
        if self.load_time.as_secs_f64() == 0.0 {
            return 0.0;
        }
        
        self.entities_loaded as f64 / self.load_time.as_secs_f64()
    }
}

/// Loading strategy used for the file
#[derive(Debug, Clone, PartialEq)]
pub enum LoadStrategy {
    /// Standard in-memory loading for small files
    Standard,
    /// Buffered loading for medium files
    Buffered,
    /// Streaming loading for large files
    Streaming,
    /// Recovery loading for malformed files
    Recovery,
}

/// File validation result
#[derive(Debug)]
pub struct FileValidation {
    pub is_valid: bool,
    pub file_size: u64,
    pub estimated_load_time: Option<std::time::Duration>,
    pub recommended_strategy: LoadStrategy,
    pub warnings: Vec<String>,
}

/// Loader configuration statistics
#[derive(Debug)]
pub struct LoaderStatistics {
    pub small_file_threshold: u64,
    pub large_file_threshold: u64,
    pub max_file_size: u64,
    pub buffer_size: usize,
    pub max_entities: usize,
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::Write;
    use tempfile::NamedTempFile;
    
    #[test]
    fn test_optimized_loader_creation() {
        let loader = OptimizedFileLoader::new();
        assert_eq!(loader.small_file_threshold, 10 * 1024 * 1024);
        assert_eq!(loader.large_file_threshold, 50 * 1024 * 1024);
    }
    
    #[test]
    fn test_strategy_recommendation() {
        let loader = OptimizedFileLoader::new();
        
        assert_eq!(loader.recommend_strategy(5 * 1024 * 1024), LoadStrategy::Standard);
        assert_eq!(loader.recommend_strategy(25 * 1024 * 1024), LoadStrategy::Buffered);
        assert_eq!(loader.recommend_strategy(75 * 1024 * 1024), LoadStrategy::Streaming);
    }
    
    #[test]
    fn test_load_time_estimation() {
        let loader = OptimizedFileLoader::new();
        
        let small_time = loader.estimate_load_time(1024 * 1024); // 1MB
        let large_time = loader.estimate_load_time(100 * 1024 * 1024); // 100MB
        
        assert!(large_time > small_time);
        assert!(small_time.as_secs_f64() > 0.0);
    }
    
    #[test]
    fn test_file_validation_invalid_extension() {
        let loader = OptimizedFileLoader::new();
        
        // Create a temporary file with wrong extension
        let mut temp_file = NamedTempFile::with_suffix(".txt").unwrap();
        writeln!(temp_file, "Not a DXF file").unwrap();
        
        let validation = loader.validate_file(temp_file.path()).unwrap();
        assert!(!validation.is_valid);
        assert!(!validation.warnings.is_empty());
    }
    
    #[test]
    fn test_load_result_metrics() {
        let result = LoadResult {
            geometry: GeometryData::new(),
            strategy: LoadStrategy::Standard,
            file_size: 1024 * 1024, // 1MB
            entities_loaded: 1000,
            load_time: std::time::Duration::from_secs(1),
        };
        
        assert_eq!(result.loading_speed_mbps(), 1.0);
        assert_eq!(result.entities_per_second(), 1000.0);
    }
    
    #[test]
    fn test_loader_statistics() {
        let loader = OptimizedFileLoader::new();
        let stats = loader.get_statistics();
        
        assert_eq!(stats.small_file_threshold, 10 * 1024 * 1024);
        assert_eq!(stats.large_file_threshold, 50 * 1024 * 1024);
        assert!(stats.max_file_size > 0);
        assert!(stats.buffer_size > 0);
        assert!(stats.max_entities > 0);
    }
}