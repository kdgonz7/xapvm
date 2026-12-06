//! Context-independent code generation backends.
//!
//! A [`Backend`] operates strictly on a validated [`xap_ir::Module`] with no
//! access to compiler internals (lexer, parser, AST, or macro state).

pub mod xasm;
pub mod xvm;

use std::fmt;

use xap_ir as ir;

pub use xasm::XasmBackend;
pub use xvm::XvmBackend;

/// Error returned by a [`Backend`] during code generation.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct GenError(pub String);

impl fmt::Display for GenError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}", self.0)
    }
}

impl std::error::Error for GenError {}

/// Context-independent code generator interface.
///
/// Implementors receive only `&self` and `&ir::Module`, keeping all per-run
/// state in local variables. Any custom or legacy bytecode format can implement
/// this trait without modifying the frontend.
pub trait Backend {
    type Output;

    /// Human-readable name of this backend target.
    fn name(&self) -> &'static str;

    /// Generate target output from an IR module.
    fn generate(&self, module: &ir::Module) -> Result<Self::Output, GenError>;
}
