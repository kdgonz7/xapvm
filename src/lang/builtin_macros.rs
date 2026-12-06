//! Built-in file-level and function-level `#[name(args)]` macros.

use super::ast::{Expr, MacroInvocation, Stmt};
use super::macros::{MacroContext, MacroRegistry, MacroTarget};
use super::CompileError;

/// Register all nine built-in macros on `reg`.
pub fn register_builtins(reg: &mut MacroRegistry) {
    reg.register_fn("include", MacroTarget::File, macro_include);
    reg.register_fn("const", MacroTarget::File, macro_const);
    reg.register_fn("entry", MacroTarget::File, macro_entry);
    reg.register_fn("target", MacroTarget::File, macro_target);
    reg.register_fn("memory", MacroTarget::File, macro_memory);
    reg.register_fn("stack", MacroTarget::File, macro_stack);
    reg.register_fn("feature", MacroTarget::File, macro_feature);
    reg.register_fn("trace", MacroTarget::Function, macro_trace);
    reg.register_fn("deprecated", MacroTarget::Function, macro_deprecated);
}

fn expect_ident_or_str(expr: &Expr, what: &str) -> Result<String, CompileError> {
    match expr {
        Expr::Var(name, _) | Expr::Str(name, _) => Ok(name.clone()),
        other => Err(CompileError::new(
            other.span(),
            format!("expected {what} (identifier or string literal)"),
        )),
    }
}

/// Built-in `#[include("path")]` file macro.
///
/// Resolves and loads another `.xap` file relative to the current file,
/// deduplicating repeated includes of the same resolved path.
pub fn macro_include(inv: &MacroInvocation, cx: &mut MacroContext) -> Result<(), CompileError> {
    if inv.args.len() != 1 {
        return Err(CompileError::new(
            inv.span,
            format!(
                "`include` expects 1 string argument, got {}",
                inv.args.len()
            ),
        ));
    }
    match &inv.args[0] {
        Expr::Str(path, span) => cx.include(path, *span),
        other => Err(CompileError::new(
            other.span(),
            "`include` argument must be a string literal",
        )),
    }
}

/// Built-in `#[const(NAME, expr)]` file macro.
///
/// Evaluates `expr` at compile time (referencing earlier `const`s) and binds
/// the resulting `i64` constant in `program.consts`.
pub fn macro_const(inv: &MacroInvocation, cx: &mut MacroContext) -> Result<(), CompileError> {
    if inv.args.len() != 2 {
        return Err(CompileError::new(
            inv.span,
            format!("`const` expects 2 arguments, got {}", inv.args.len()),
        ));
    }
    let name = match &inv.args[0] {
        Expr::Var(name, _) => name.clone(),
        other => {
            return Err(CompileError::new(
                other.span(),
                "`const` first argument must be an identifier",
            ));
        }
    };
    if cx.program().consts.contains_key(&name) {
        return Err(CompileError::new(
            inv.span,
            format!("constant `{name}` already defined"),
        ));
    }
    let val = cx.eval_const(&inv.args[1])?;
    cx.program_mut().consts.insert(name, val);
    Ok(())
}

/// Built-in `#[entry(fname)]` file macro.
///
/// Overrides the default `"main"` entry function name. Specifying `#[entry]`
/// more than once is an error.
pub fn macro_entry(inv: &MacroInvocation, cx: &mut MacroContext) -> Result<(), CompileError> {
    if inv.args.len() != 1 {
        return Err(CompileError::new(
            inv.span,
            format!("`entry` expects 1 argument, got {}", inv.args.len()),
        ));
    }
    if cx.config().entry_set {
        return Err(CompileError::new(inv.span, "`entry` already set"));
    }
    let name = expect_ident_or_str(&inv.args[0], "function name")?;
    let cfg = cx.config_mut();
    cfg.entry = name;
    cfg.entry_set = true;
    Ok(())
}

/// Built-in `#[target(name)]` file macro.
///
/// Records the preferred backend target name (`xvm` or `xasm`) in `CompileConfig`.
pub fn macro_target(inv: &MacroInvocation, cx: &mut MacroContext) -> Result<(), CompileError> {
    if inv.args.len() != 1 {
        return Err(CompileError::new(
            inv.span,
            format!("`target` expects 1 argument, got {}", inv.args.len()),
        ));
    }
    if cx.config().target.is_some() {
        return Err(CompileError::new(inv.span, "`target` already set"));
    }
    let name = expect_ident_or_str(&inv.args[0], "target name")?;
    cx.config_mut().target = Some(name);
    Ok(())
}

fn eval_u32_limit(
    inv: &MacroInvocation,
    cx: &MacroContext,
    macro_name: &str,
) -> Result<u32, CompileError> {
    if inv.args.len() != 1 {
        return Err(CompileError::new(
            inv.span,
            format!(
                "`{macro_name}` expects 1 integer expression argument, got {}",
                inv.args.len()
            ),
        ));
    }
    let val = cx.eval_const(&inv.args[0])?;
    if val < 1 || val > i64::from(u32::MAX) {
        return Err(CompileError::new(
            inv.args[0].span(),
            format!(
                "`{macro_name}` value must be in 1..={}, got {val}",
                u32::MAX
            ),
        ));
    }
    Ok(val as u32)
}

/// Built-in `#[memory(bytes)]` file macro.
///
/// Configures the VM's linear memory size (`1..=u32::MAX` bytes).
pub fn macro_memory(inv: &MacroInvocation, cx: &mut MacroContext) -> Result<(), CompileError> {
    if cx.config().memory.is_some() {
        return Err(CompileError::new(inv.span, "`memory` already set"));
    }
    let bytes = eval_u32_limit(inv, cx, "memory")?;
    cx.config_mut().memory = Some(bytes);
    Ok(())
}

/// Built-in `#[stack(frames)]` file macro.
///
/// Configures the VM's maximum call stack depth (`1..=u32::MAX` frames).
pub fn macro_stack(inv: &MacroInvocation, cx: &mut MacroContext) -> Result<(), CompileError> {
    if cx.config().stack.is_some() {
        return Err(CompileError::new(inv.span, "`stack` already set"));
    }
    let frames = eval_u32_limit(inv, cx, "stack")?;
    cx.config_mut().stack = Some(frames);
    Ok(())
}

/// Built-in `#[feature(name, ...)]` file macro.
///
/// Enables one or more compiler feature flags (such as `asserts`).
pub fn macro_feature(inv: &MacroInvocation, cx: &mut MacroContext) -> Result<(), CompileError> {
    if inv.args.is_empty() {
        return Err(CompileError::new(
            inv.span,
            "`feature` expects at least 1 feature name",
        ));
    }
    let mut names = Vec::with_capacity(inv.args.len());
    for arg in &inv.args {
        names.push(expect_ident_or_str(arg, "feature name")?);
    }
    for name in names {
        cx.config_mut().features.insert(name);
    }
    Ok(())
}

/// Built-in `#[trace]` function macro.
///
/// Inserts `print`/`println` calls at the start of the annotated function that
/// log `-> fn_name(arg0, arg1, ...)` on every invocation.
pub fn macro_trace(inv: &MacroInvocation, cx: &mut MacroContext) -> Result<(), CompileError> {
    if !inv.args.is_empty() {
        return Err(CompileError::new(inv.span, "`trace` takes no arguments"));
    }
    let span = inv.span;
    let func = cx
        .function_mut()
        .ok_or_else(|| CompileError::new(span, "`trace` must be applied to a function"))?;
    let fn_name = func.name.clone();
    let params = func.params.clone();

    let mut prefix_stmts = Vec::new();
    prefix_stmts.push(Stmt::Expr(
        Expr::Call(
            "print".into(),
            vec![Expr::Str(format!("-> {fn_name}("), span)],
            span,
        ),
        span,
    ));
    for (idx, param) in params.iter().enumerate() {
        if idx > 0 {
            prefix_stmts.push(Stmt::Expr(
                Expr::Call("print".into(), vec![Expr::Str(", ".into(), span)], span),
                span,
            ));
        }
        prefix_stmts.push(Stmt::Expr(
            Expr::Call("print".into(), vec![Expr::Var(param.clone(), span)], span),
            span,
        ));
    }
    prefix_stmts.push(Stmt::Expr(
        Expr::Call("println".into(), vec![Expr::Str(")".into(), span)], span),
        span,
    ));

    prefix_stmts.append(&mut func.body);
    func.body = prefix_stmts;
    Ok(())
}

/// Built-in `#[deprecated]` / `#[deprecated("msg")]` function macro.
///
/// Scans all function bodies in the program and emits a compiler warning for
/// every call to the annotated function.
pub fn macro_deprecated(inv: &MacroInvocation, cx: &mut MacroContext) -> Result<(), CompileError> {
    if inv.args.len() > 1 {
        return Err(CompileError::new(
            inv.span,
            format!(
                "`deprecated` expects 0 or 1 argument, got {}",
                inv.args.len()
            ),
        ));
    }
    let custom_msg = match inv.args.first() {
        Some(Expr::Str(s, _)) => Some(s.clone()),
        Some(other) => {
            return Err(CompileError::new(
                other.span(),
                "`deprecated` argument must be a string literal",
            ));
        }
        None => None,
    };

    let idx = cx
        .function_index()
        .ok_or_else(|| CompileError::new(inv.span, "`deprecated` must be applied to a function"))?;
    let target_name = cx.program().functions[idx].name.clone();

    let mut call_sites: Vec<(Option<String>, super::Span)> = Vec::new();
    for g in &cx.program().globals {
        collect_calls_in_expr(&g.init, &target_name, &g.file, &mut call_sites);
    }
    for f in &cx.program().functions {
        collect_calls_in_stmts(&f.body, &target_name, &f.file, &mut call_sites);
    }

    for (caller_file, call_span) in call_sites {
        let msg = match &custom_msg {
            Some(m) => format!("call to deprecated function `{target_name}`: {m}"),
            None => format!("call to deprecated function `{target_name}`"),
        };
        cx.driver
            .warnings
            .push(CompileError::new(call_span, msg).with_file(caller_file));
    }
    Ok(())
}

fn collect_calls_in_stmts(
    stmts: &[Stmt],
    target: &str,
    file: &Option<String>,
    out: &mut Vec<(Option<String>, super::Span)>,
) {
    for stmt in stmts {
        match stmt {
            Stmt::Let(_, e, _) | Stmt::Assign(_, e, _) | Stmt::Expr(e, _) => {
                collect_calls_in_expr(e, target, file, out);
            }
            Stmt::If(c, tb, eb, _) => {
                collect_calls_in_expr(c, target, file, out);
                collect_calls_in_stmts(tb, target, file, out);
                collect_calls_in_stmts(eb, target, file, out);
            }
            Stmt::While(c, body, _) => {
                collect_calls_in_expr(c, target, file, out);
                collect_calls_in_stmts(body, target, file, out);
            }
            Stmt::Return(Some(e), _) => collect_calls_in_expr(e, target, file, out),
            Stmt::Return(None, _) => {}
        }
    }
}

fn collect_calls_in_expr(
    expr: &Expr,
    target: &str,
    file: &Option<String>,
    out: &mut Vec<(Option<String>, super::Span)>,
) {
    match expr {
        Expr::Int(_, _) | Expr::Str(_, _) | Expr::Var(_, _) => {}
        Expr::Un(_, inner, _) => collect_calls_in_expr(inner, target, file, out),
        Expr::Bin(_, l, r, _) | Expr::And(l, r, _) | Expr::Or(l, r, _) => {
            collect_calls_in_expr(l, target, file, out);
            collect_calls_in_expr(r, target, file, out);
        }
        Expr::Call(name, args, span) => {
            if name == target {
                out.push((file.clone(), *span));
            }
            for a in args {
                collect_calls_in_expr(a, target, file, out);
            }
        }
    }
}
