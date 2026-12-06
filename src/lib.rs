//! `xapvm` — a small stack-based VM, assembler, target-independent IR,
//! context-independent backend trait, and the Xap language with top-of-file
//! and function `#[name(args)]` macros.

pub mod asm;
pub mod backend;
pub mod ir;
pub mod lang;
pub mod vm;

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
