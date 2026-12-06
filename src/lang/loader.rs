//! Source file resolution and loading for `#[include("...")]`.

use std::collections::HashMap;
use std::fs;
use std::path::{Path, PathBuf};

/// Abstraction over resolving and loading Xap source files.
pub trait SourceLoader {
    /// Resolve an include request relative to the including file key (`None` = root/cwd)
    /// into a stable key suitable for deduplicating includes.
    fn resolve(&self, request: &str, from: Option<&str>) -> Result<String, String>;

    /// Load the source text for a resolved key.
    fn load(&self, key: &str) -> Result<String, String>;
}

/// Filesystem loader resolving includes relative to the including file's directory.
#[derive(Debug, Default, Clone, Copy)]
pub struct FsLoader;

impl SourceLoader for FsLoader {
    fn resolve(&self, request: &str, from: Option<&str>) -> Result<String, String> {
        let base_dir: PathBuf = match from {
            Some(f) => match Path::new(f).parent() {
                Some(p) if !p.as_os_str().is_empty() => p.to_path_buf(),
                _ => PathBuf::from("."),
            },
            None => std::env::current_dir().map_err(|e| e.to_string())?,
        };
        let joined = base_dir.join(request);
        let canon = fs::canonicalize(&joined).map_err(|e| e.to_string())?;
        let s = canon.to_string_lossy();
        let stripped = s.strip_prefix(r"\\?\").unwrap_or(&s);
        Ok(stripped.to_string())
    }

    fn load(&self, key: &str) -> Result<String, String> {
        fs::read_to_string(key).map_err(|e| e.to_string())
    }
}

/// In-memory loader useful for testing `#[include("...")]` without touching disk.
#[derive(Debug, Default, Clone)]
pub struct MemoryLoader {
    pub files: HashMap<String, String>,
}

impl MemoryLoader {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn with_file(mut self, name: impl Into<String>, src: impl Into<String>) -> Self {
        self.files.insert(name.into(), src.into());
        self
    }
}

impl SourceLoader for MemoryLoader {
    fn resolve(&self, request: &str, _from: Option<&str>) -> Result<String, String> {
        if self.files.contains_key(request) {
            Ok(request.to_string())
        } else {
            Err(format!("file `{request}` not found"))
        }
    }

    fn load(&self, key: &str) -> Result<String, String> {
        self.files
            .get(key)
            .cloned()
            .ok_or_else(|| format!("file `{key}` not found"))
    }
}
