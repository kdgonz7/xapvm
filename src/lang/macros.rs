//! Macro trait, target classification, registry, and compiler context.

use std::collections::HashMap;

use super::ast::{BinOp, Expr, FnDecl, MacroInvocation, Program, UnOp};
use super::builtin_macros;
use super::driver::DriverState;
use super::loader::SourceLoader;
use super::{CompileConfig, CompileError, Span};

/// Where a `#[name(args)]` macro is permitted to appear.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum MacroTarget {
    /// Allowed only at the top of a file, before the first `fn`.
    File,
    /// Allowed only directly above a `fn` declaration.
    Function,
}

/// Trait implemented by all `#[name(args)]` macros.
///
/// Macros operate on the whole parsed [`Program`] and [`CompileConfig`] before
/// lowering to IR.
pub trait Macro {
    fn name(&self) -> &str;
    fn target(&self) -> MacroTarget;
    fn apply(&self, inv: &MacroInvocation, cx: &mut MacroContext) -> Result<(), CompileError>;
}

/// Function pointer signature accepted by [`MacroRegistry::register_fn`].
pub type MacroFn = fn(&MacroInvocation, &mut MacroContext) -> Result<(), CompileError>;

struct FnMacro {
    name: String,
    target: MacroTarget,
    func: MacroFn,
}

impl Macro for FnMacro {
    fn name(&self) -> &str {
        &self.name
    }

    fn target(&self) -> MacroTarget {
        self.target
    }

    fn apply(&self, inv: &MacroInvocation, cx: &mut MacroContext) -> Result<(), CompileError> {
        (self.func)(inv, cx)
    }
}

/// Registry mapping macro names to their implementations.
#[derive(Default)]
pub struct MacroRegistry {
    map: HashMap<String, Box<dyn Macro>>,
}

impl MacroRegistry {
    /// Create an empty registry.
    pub fn new() -> Self {
        Self {
            map: HashMap::new(),
        }
    }

    /// Create a registry pre-populated with all built-in file and function macros.
    pub fn with_builtins() -> Self {
        let mut reg = Self::new();
        builtin_macros::register_builtins(&mut reg);
        reg
    }

    /// Register a boxed [`Macro`] implementation, replacing any existing macro of the same name.
    pub fn register(&mut self, m: Box<dyn Macro>) {
        self.map.insert(m.name().to_string(), m);
    }

    /// Register a plain function pointer as a named macro with the given [`MacroTarget`].
    pub fn register_fn(&mut self, name: &str, target: MacroTarget, f: MacroFn) {
        self.map.insert(
            name.to_string(),
            Box::new(FnMacro {
                name: name.to_string(),
                target,
                func: f,
            }),
        );
    }

    /// Look up a registered macro by name.
    pub fn get(&self, name: &str) -> Option<&dyn Macro> {
        self.map.get(name).map(|b| b.as_ref())
    }
}

/// Context passed to [`Macro::apply`], granting controlled access to the AST,
/// compile config, warnings, constant evaluation, and file inclusion.
pub struct MacroContext<'a> {
    pub(crate) driver: &'a mut DriverState,
    pub(crate) registry: &'a MacroRegistry,
    pub(crate) loader: &'a dyn SourceLoader,
    pub(crate) function: Option<usize>,
    pub(crate) file: Option<String>,
}

impl<'a> MacroContext<'a> {
    /// Borrow the assembled [`Program`].
    pub fn program(&self) -> &Program {
        &self.driver.program
    }

    /// Mutably borrow the assembled [`Program`].
    pub fn program_mut(&mut self) -> &mut Program {
        &mut self.driver.program
    }

    /// Borrow the [`CompileConfig`].
    pub fn config(&self) -> &CompileConfig {
        &self.driver.config
    }

    /// Mutably borrow the [`CompileConfig`].
    pub fn config_mut(&mut self) -> &mut CompileConfig {
        &mut self.driver.config
    }

    /// Index of the annotated function in `program().functions`, if this is a [`MacroTarget::Function`] macro.
    pub fn function_index(&self) -> Option<usize> {
        self.function
    }

    /// Mutably borrow the annotated [`FnDecl`], if this is a [`MacroTarget::Function`] macro.
    pub fn function_mut(&mut self) -> Option<&mut FnDecl> {
        let idx = self.function?;
        self.driver.program.functions.get_mut(idx)
    }

    /// Emit a compiler warning tagged with the current source file.
    pub fn warn(&mut self, span: Span, message: impl Into<String>) {
        self.driver
            .warnings
            .push(CompileError::new(span, message).with_file(self.file.clone()));
    }

    /// Include and process another Xap source file relative to [`Self::current_file`].
    pub fn include(&mut self, request: &str, span: Span) -> Result<(), CompileError> {
        self.driver.include_file(
            self.registry,
            self.loader,
            request,
            span,
            self.file.clone(),
        )
    }

    /// Evaluate a constant integer expression using already-defined `program.consts`.
    pub fn eval_const(&self, expr: &Expr) -> Result<i64, CompileError> {
        match expr {
            Expr::Int(v, _) => Ok(*v),
            Expr::Var(name, span) => self.driver.program.consts.get(name).copied().ok_or_else(|| {
                CompileError::new(*span, format!("unknown constant `{name}`"))
            }),
            Expr::Un(op, inner, _) => {
                let v = self.eval_const(inner)?;
                Ok(match op {
                    UnOp::Neg => v.wrapping_neg(),
                    UnOp::Not => i64::from(v == 0),
                })
            }
            Expr::Bin(op, l, r, span) => {
                let a = self.eval_const(l)?;
                let b = self.eval_const(r)?;
                match op {
                    BinOp::Add => Ok(a.wrapping_add(b)),
                    BinOp::Sub => Ok(a.wrapping_sub(b)),
                    BinOp::Mul => Ok(a.wrapping_mul(b)),
                    BinOp::Div => {
                        if b == 0 {
                            Err(CompileError::new(*span, "division by zero in constant expression"))
                        } else {
                            Ok(a.wrapping_div(b))
                        }
                    }
                    BinOp::Mod => {
                        if b == 0 {
                            Err(CompileError::new(*span, "remainder by zero in constant expression"))
                        } else {
                            Ok(a.wrapping_rem(b))
                        }
                    }
                    BinOp::Eq => Ok(i64::from(a == b)),
                    BinOp::Ne => Ok(i64::from(a != b)),
                    BinOp::Lt => Ok(i64::from(a < b)),
                    BinOp::Le => Ok(i64::from(a <= b)),
                    BinOp::Gt => Ok(i64::from(a > b)),
                    BinOp::Ge => Ok(i64::from(a >= b)),
                }
            }
            Expr::And(l, r, _) => {
                let a = self.eval_const(l)?;
                if a == 0 {
                    Ok(0)
                } else {
                    Ok(i64::from(self.eval_const(r)? != 0))
                }
            }
            Expr::Or(l, r, _) => {
                let a = self.eval_const(l)?;
                if a != 0 {
                    Ok(1)
                } else {
                    Ok(i64::from(self.eval_const(r)? != 0))
                }
            }
            Expr::Str(_, span) | Expr::Call(_, _, span) => Err(CompileError::new(
                *span,
                "expected a constant integer expression",
            )),
        }
    }

    /// The resolved key of the source file containing this macro invocation, if known.
    pub fn current_file(&self) -> Option<&str> {
        self.file.as_deref()
    }
}
