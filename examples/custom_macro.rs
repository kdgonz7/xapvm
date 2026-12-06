//! Demonstrates registering custom file-level and function-level `#[name(args)]`
//! macros using both `impl Macro` (`#[version(n)]`) and `register_fn` (`#[banner("text")]`).

use xapvm::backend::{Backend, XvmBackend};
use xapvm::lang::ast::{Expr, FnDecl, MacroInvocation, Stmt};
use xapvm::lang::{CompileError, Compiler, Macro, MacroContext, MacroTarget};
use xapvm::vm::Vm;

/// File-level struct macro: `#[version(N)]` injects `fn version() { return N; }`.
struct VersionMacro;

impl Macro for VersionMacro {
    fn name(&self) -> &str {
        "version"
    }

    fn target(&self) -> MacroTarget {
        MacroTarget::File
    }

    fn apply(&self, inv: &MacroInvocation, cx: &mut MacroContext) -> Result<(), CompileError> {
        if inv.args.len() != 1 {
            return Err(CompileError::new(
                inv.span,
                format!("`version` expects 1 integer argument, got {}", inv.args.len()),
            ));
        }
        let ver = cx.eval_const(&inv.args[0])?;
        let decl = FnDecl {
            name: "version".to_string(),
            params: Vec::new(),
            body: vec![Stmt::Return(Some(Expr::Int(ver, inv.span)), inv.span)],
            span: inv.span,
            file: cx.current_file().map(|s| s.to_string()),
        };
        cx.program_mut().functions.push(decl);
        Ok(())
    }
}

/// Function-level fn-pointer macro: `#[banner("text")]` inserts
/// `println("== text ==");` at the start of the annotated function.
fn macro_banner(inv: &MacroInvocation, cx: &mut MacroContext) -> Result<(), CompileError> {
    if inv.args.len() != 1 {
        return Err(CompileError::new(
            inv.span,
            format!("`banner` expects 1 string argument, got {}", inv.args.len()),
        ));
    }
    let text = match &inv.args[0] {
        Expr::Str(s, _) => s.clone(),
        other => {
            return Err(CompileError::new(
                other.span(),
                "`banner` argument must be a string literal",
            ));
        }
    };
    let func = cx
        .function_mut()
        .ok_or_else(|| CompileError::new(inv.span, "`banner` must annotate a function"))?;
    let stmt = Stmt::Expr(
        Expr::Call(
            "println".to_string(),
            vec![Expr::Str(format!("== {text} =="), inv.span)],
            inv.span,
        ),
        inv.span,
    );
    func.body.insert(0, stmt);
    Ok(())
}

fn main() {
    let mut compiler = Compiler::new();
    compiler.macros_mut().register(Box::new(VersionMacro));
    compiler
        .macros_mut()
        .register_fn("banner", MacroTarget::Function, macro_banner);

    let src = r#"
        #[version(3)]

        #[banner("starting custom_macro example")]
        fn main() {
            println("version() = ", version());
        }
    "#;

    let compiled = compiler.compile(src).expect("compile failed");
    for w in &compiled.warnings {
        eprintln!("warning: {w}");
    }
    let program = XvmBackend.generate(&compiled.module).expect("codegen failed");
    let mut vm = Vm::new(&program);
    let mut stdout = std::io::stdout();
    vm.run(&mut stdout).expect("vm run failed");
}
