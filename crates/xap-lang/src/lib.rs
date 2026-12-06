//! The Xap programming language: lexer, parser, top-of-file & function
//! `#[name(args)]` macros, built-in functions, and lowering to [`xap_ir::Module`].

pub mod ast;
pub mod builtin_macros;
pub mod builtins;
pub mod driver;
pub mod lexer;
pub mod loader;
pub mod lower;
pub mod macros;
pub mod parser;

use std::collections::BTreeSet;
use std::fmt;

use xap_ir as ir;

pub use loader::{FsLoader, MemoryLoader, SourceLoader};
pub use macros::{Macro, MacroContext, MacroFn, MacroRegistry, MacroTarget};

/// 1-based source location.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct Span {
    pub line: usize,
    pub col: usize,
}

impl Span {
    pub fn new(line: usize, col: usize) -> Self {
        Self { line, col }
    }
}

/// Error or warning produced during compilation.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CompileError {
    pub file: Option<String>,
    pub span: Span,
    pub message: String,
}

impl CompileError {
    pub fn new(span: Span, message: impl Into<String>) -> Self {
        Self {
            file: None,
            span,
            message: message.into(),
        }
    }

    /// Attach `file` if no file has already been set on this diagnostic.
    pub fn with_file(mut self, file: Option<String>) -> Self {
        if self.file.is_none() {
            self.file = file;
        }
        self
    }
}

impl fmt::Display for CompileError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match &self.file {
            Some(file) => write!(
                f,
                "{}:{}:{}: {}",
                file, self.span.line, self.span.col, self.message
            ),
            None => write!(f, "{}:{}: {}", self.span.line, self.span.col, self.message),
        }
    }
}

impl std::error::Error for CompileError {}

/// Program-level configuration collected by top-of-file macros.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CompileConfig {
    pub entry: String,
    pub target: Option<String>,
    pub memory: Option<u32>,
    pub stack: Option<u32>,
    pub features: BTreeSet<String>,
    pub(crate) entry_set: bool,
}

impl Default for CompileConfig {
    fn default() -> Self {
        Self {
            entry: "main".to_string(),
            target: None,
            memory: None,
            stack: None,
            features: BTreeSet::new(),
            entry_set: false,
        }
    }
}

/// Result of compiling a Xap program.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CompileOutput {
    pub module: ir::Module,
    pub config: CompileConfig,
    pub warnings: Vec<CompileError>,
}

/// Compiler driver holding a [`MacroRegistry`] and [`SourceLoader`].
pub struct Compiler {
    macros: MacroRegistry,
    loader: Box<dyn SourceLoader>,
}

impl Default for Compiler {
    fn default() -> Self {
        Self::new()
    }
}

impl Compiler {
    /// Create a compiler pre-populated with built-in macros and [`FsLoader`].
    pub fn new() -> Self {
        Self {
            macros: MacroRegistry::with_builtins(),
            loader: Box::new(FsLoader),
        }
    }

    /// Create a compiler with an empty macro registry and [`FsLoader`].
    pub fn without_builtins() -> Self {
        Self {
            macros: MacroRegistry::new(),
            loader: Box::new(FsLoader),
        }
    }

    /// Replace the [`SourceLoader`] used to resolve `#[include("...")]`.
    pub fn with_loader(mut self, loader: Box<dyn SourceLoader>) -> Self {
        self.loader = loader;
        self
    }

    /// Access the macro registry mutably to register custom `#[name(args)]` macros.
    pub fn macros_mut(&mut self) -> &mut MacroRegistry {
        &mut self.macros
    }

    /// Borrow the macro registry.
    pub fn macros(&self) -> &MacroRegistry {
        &self.macros
    }

    /// Compile Xap source text (includes resolve relative to the current working directory).
    pub fn compile(&self, src: &str) -> Result<CompileOutput, CompileError> {
        let (program, config, mut warnings) =
            driver::run_source(&self.macros, self.loader.as_ref(), None, src)?;
        let module = lower::lower(&program, &config, &mut warnings)?;
        module.validate().map_err(|msg| {
            CompileError::new(Span::new(1, 1), format!("IR validation error: {msg}"))
        })?;
        Ok(CompileOutput {
            module,
            config,
            warnings,
        })
    }

    /// Load and compile a Xap source file by path (includes resolve relative to the file's directory).
    pub fn compile_file(&self, path: &str) -> Result<CompileOutput, CompileError> {
        let key = self.loader.resolve(path, None).map_err(|e| {
            CompileError::new(Span::new(1, 1), format!("cannot load `{path}`: {e}"))
        })?;
        let src = self.loader.load(&key).map_err(|e| {
            CompileError::new(Span::new(1, 1), format!("cannot load `{path}`: {e}"))
        })?;
        let (program, config, mut warnings) =
            driver::run_source(&self.macros, self.loader.as_ref(), Some(key), &src)?;
        let module = lower::lower(&program, &config, &mut warnings)?;
        module.validate().map_err(|msg| {
            CompileError::new(Span::new(1, 1), format!("IR validation error: {msg}"))
        })?;
        Ok(CompileOutput {
            module,
            config,
            warnings,
        })
    }
}
