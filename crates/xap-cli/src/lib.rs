//! `xapvm` — umbrella facade library re-exporting all Xap workspace crates
//! (`xap-ir`, `xap-vm`, `xap-asm`, `xap-backend`, `xap-lang`).

pub use xap_asm as asm;
pub use xap_backend as backend;
pub use xap_ir as ir;
pub use xap_lang as lang;
pub use xap_vm as vm;

use std::error::Error;
use std::io::Write;

use backend::{Backend, XvmBackend};
use lang::{CompileError, CompileOutput, Compiler};

/// Compile Xap source text into a [`CompileOutput`] using the default compiler
/// (with built-in macros and [`lang::FsLoader`]).
pub fn compile(src: &str) -> Result<CompileOutput, CompileError> {
    Compiler::new().compile(src)
}

/// Load and compile a Xap source file by path using the default compiler.
pub fn compile_file(path: &str) -> Result<CompileOutput, CompileError> {
    Compiler::new().compile_file(path)
}

/// Compile and execute Xap source text on the default [`vm::Vm`], writing output to `out`.
pub fn run_source(src: &str, out: &mut impl Write) -> Result<(), Box<dyn Error>> {
    let compiled = compile(src)?;
    let program = XvmBackend.generate(&compiled.module)?;
    let mut vm = vm::Vm::new(&program);
    vm.run(out)?;
    Ok(())
}

/// Load, compile, and execute a Xap source file by path on the default [`vm::Vm`].
pub fn run_file(path: &str, out: &mut impl Write) -> Result<(), Box<dyn Error>> {
    let compiled = compile_file(path)?;
    let program = XvmBackend.generate(&compiled.module)?;
    let mut vm = vm::Vm::new(&program);
    vm.run(out)?;
    Ok(())
}
