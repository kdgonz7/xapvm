//! Built-in Xap functions (`print`, `println`, `assert`, `max`, `min`,
//! `gc.*`, `thread.*`, `mutex.*`).
//!
//! # Adding a New Built-in Function
//!
//! 1. Add the function's name to [`BUILTINS`].
//! 2. Add a match arm for it in [`lower_builtin`] (decide whether it is void or
//!    returns a value on the operand stack via `in_expr_pos`).
//! 3. Implement its IR emission helper using `FnCtx` (use `ctx.alloc_temp()`
//!    if an argument expression must not be evaluated twice).

use xap_ir::{BinOp, Op};

use super::ast::Expr;
use super::lower::FnCtx;
use super::{CompileError, Span};

/// Names of all built-in functions that cannot be redefined by user code.
pub const BUILTINS: &[&str] = &[
    "print",
    "println",
    "assert",
    "max",
    "min",
    "gc.alloc",
    "gc.free",
    "gc.read",
    "gc.write",
    "gc.read8",
    "gc.write8",
    "gc.len",
    "gc.collect",
    "gc.live",
    "gc.str",
    "gc.print",
    "gc.prints",
    "fs.read",
    "fs.write",
    "thread.spawn",
    "thread.join",
    "thread.yield",
    "mutex.new",
    "mutex.lock",
    "mutex.unlock",
];

/// Returns `true` if `name` is a built-in Xap function.
pub fn is_builtin(name: &str) -> bool {
    BUILTINS.contains(&name)
}

fn expect_argc(name: &str, args: &[Expr], expected: usize, span: Span) -> Result<(), CompileError> {
    if args.len() != expected {
        Err(CompileError::new(
            span,
            format!("`{name}` expects {expected} argument(s), got {}", args.len()),
        ))
    } else {
        Ok(())
    }
}

fn lower_val_op(
    ctx: &mut FnCtx<'_, '_>,
    name: &str,
    args: &[Expr],
    expected: usize,
    op: Op,
    span: Span,
) -> Result<bool, CompileError> {
    expect_argc(name, args, expected, span)?;
    for arg in args {
        ctx.lower_expr(arg)?;
    }
    ctx.push_op(op);
    Ok(true)
}

fn lower_void_op(
    ctx: &mut FnCtx<'_, '_>,
    name: &str,
    args: &[Expr],
    expected: usize,
    op: Op,
    in_expr_pos: bool,
    span: Span,
) -> Result<bool, CompileError> {
    expect_argc(name, args, expected, span)?;
    for arg in args {
        ctx.lower_expr(arg)?;
    }
    ctx.push_op(op);
    if in_expr_pos {
        ctx.push_op(Op::Const(0));
    }
    Ok(in_expr_pos)
}

/// Lower a call to a built-in function.
///
/// When `in_expr_pos` is `true`, void built-ins (`print`, `println`, `assert`,
/// `gc.free`, `gc.write`, `gc.write8`, `thread.yield`, `mutex.lock`, `mutex.unlock`)
/// emit an extra `Op::Const(0)` so every expression pushes exactly one value.
/// When `in_expr_pos` is `false` (statement position), void built-ins emit no
/// return value and require no `Pop`, whereas value-returning built-ins leave
/// one value on the stack for the caller to `Pop`.
///
/// Returns `true` if the built-in produced a value on the stack.
pub(crate) fn lower_builtin(
    ctx: &mut FnCtx<'_, '_>,
    name: &str,
    args: &[Expr],
    span: Span,
    in_expr_pos: bool,
) -> Result<bool, CompileError> {
    match name {
        "print" => {
            if args.is_empty() {
                return Err(CompileError::new(
                    span,
                    "`print` expects at least 1 argument",
                ));
            }
            emit_print_args(ctx, args)?;
            if in_expr_pos {
                ctx.push_op(Op::Const(0));
            }
            Ok(in_expr_pos)
        }
        "println" => {
            emit_print_args(ctx, args)?;
            let nl = ctx.intern_str("\n");
            ctx.push_op(Op::PrintStr(nl));
            if in_expr_pos {
                ctx.push_op(Op::Const(0));
            }
            Ok(in_expr_pos)
        }
        "assert" => {
            lower_assert(ctx, args, span)?;
            if in_expr_pos {
                ctx.push_op(Op::Const(0));
            }
            Ok(in_expr_pos)
        }
        "max" => {
            lower_minmax(ctx, args, span, "max", BinOp::Gt)?;
            Ok(true)
        }
        "min" => {
            lower_minmax(ctx, args, span, "min", BinOp::Lt)?;
            Ok(true)
        }
        "gc.alloc" => lower_val_op(ctx, name, args, 1, Op::Alloc, span),
        "gc.free" => lower_void_op(ctx, name, args, 1, Op::Free, in_expr_pos, span),
        "gc.read" => lower_val_op(ctx, name, args, 2, Op::HLoad64, span),
        "gc.write" => lower_void_op(ctx, name, args, 3, Op::HStore64, in_expr_pos, span),
        "gc.read8" => lower_val_op(ctx, name, args, 2, Op::HLoad8, span),
        "gc.write8" => lower_void_op(ctx, name, args, 3, Op::HStore8, in_expr_pos, span),
        "gc.len" => lower_val_op(ctx, name, args, 1, Op::HLen, span),
        "gc.collect" => lower_val_op(ctx, name, args, 0, Op::GcCollect, span),
        "gc.live" => lower_val_op(ctx, name, args, 0, Op::GcLive, span),
        "gc.str" => {
            expect_argc(name, args, 1, span)?;
            match &args[0] {
                Expr::Str(s, _) => {
                    let id = ctx.intern_str(s);
                    ctx.push_op(Op::HFromData(id));
                    Ok(true)
                }
                other => Err(CompileError::new(
                    other.span(),
                    "`gc.str` argument must be a string literal",
                )),
            }
        }
        "gc.print" => {
            expect_argc(name, args, 1, span)?;
            let tmp = ctx.alloc_temp();
            ctx.lower_expr(&args[0])?;
            ctx.push_op(Op::StoreLocal(tmp));
            ctx.push_op(Op::LoadLocal(tmp));
            ctx.push_op(Op::Const(0));
            ctx.push_op(Op::LoadLocal(tmp));
            ctx.push_op(Op::HLen);
            ctx.push_op(Op::HPrintS);
            if in_expr_pos {
                ctx.push_op(Op::Const(0));
            }
            Ok(in_expr_pos)
        }
        "gc.prints" => lower_void_op(ctx, name, args, 3, Op::HPrintS, in_expr_pos, span),
        "fs.read" => {
            expect_argc(name, args, 1, span)?;
            lower_str_or_handle(ctx, &args[0])?;
            ctx.push_op(Op::FileRead);
            Ok(true)
        }
        "fs.write" => {
            expect_argc(name, args, 2, span)?;
            lower_str_or_handle(ctx, &args[0])?;
            lower_str_or_handle(ctx, &args[1])?;
            ctx.push_op(Op::FileWrite);
            Ok(true)
        }
        "thread.spawn" => {
            lower_spawn(ctx, args, span)?;
            Ok(true)
        }
        "thread.join" => lower_val_op(ctx, name, args, 1, Op::Join, span),
        "thread.yield" => lower_void_op(ctx, name, args, 0, Op::Yield, in_expr_pos, span),
        "mutex.new" => lower_val_op(ctx, name, args, 0, Op::MutexNew, span),
        "mutex.lock" => lower_void_op(ctx, name, args, 1, Op::MutexLock, in_expr_pos, span),
        "mutex.unlock" => lower_void_op(ctx, name, args, 1, Op::MutexUnlock, in_expr_pos, span),
        _ => Err(CompileError::new(
            span,
            format!("unknown built-in function `{name}`"),
        )),
    }
}

fn lower_str_or_handle(ctx: &mut FnCtx<'_, '_>, expr: &Expr) -> Result<(), CompileError> {
    match expr {
        Expr::Str(s, _) => {
            let id = ctx.intern_str(s);
            ctx.push_op(Op::HFromData(id));
        }
        other => ctx.lower_expr(other)?,
    }
    Ok(())
}

fn lower_spawn(ctx: &mut FnCtx<'_, '_>, args: &[Expr], span: Span) -> Result<(), CompileError> {
    let Some(first) = args.first() else {
        return Err(CompileError::new(
            span,
            "`thread.spawn` expects a function name followed by its arguments",
        ));
    };

    let callee = match first {
        Expr::Var(name, _) => name.as_str(),
        other => {
            return Err(CompileError::new(
                other.span(),
                "`thread.spawn` first argument must be a function name",
            ));
        }
    };

    if is_builtin(callee) {
        return Err(CompileError::new(
            first.span(),
            format!("cannot spawn built-in function `{callee}`"),
        ));
    }

    let expected = ctx.fn_arity(callee).ok_or_else(|| {
        CompileError::new(first.span(), format!("undefined function `{callee}`"))
    })?;

    let provided = args.len() - 1;

    if provided != expected {
        return Err(CompileError::new(
            span,
            format!("function `{callee}` expects {expected} argument(s), got {provided}"),
        ));
    }

    for arg in &args[1..] {
        ctx.lower_expr(arg)?;
    }
    let trampoline = ctx.get_or_create_spawn_trampoline(callee, expected);
    ctx.push_op(Op::Spawn {
        func: trampoline,
        argc: provided as u32,
    });
    Ok(())
}

fn emit_print_args(ctx: &mut FnCtx<'_, '_>, args: &[Expr]) -> Result<(), CompileError> {
    for arg in args {
        match arg {
            Expr::Str(s, _) => {
                let id = ctx.intern_str(s);
                ctx.push_op(Op::PrintStr(id));
            }
            other => {
                ctx.lower_expr(other)?;
                ctx.push_op(Op::PrintInt);
            }
        }
    }
    Ok(())
}

fn lower_assert(ctx: &mut FnCtx<'_, '_>, args: &[Expr], span: Span) -> Result<(), CompileError> {
    if args.is_empty() || args.len() > 2 {
        return Err(CompileError::new(
            span,
            format!("`assert` expects 1 or 2 arguments, got {}", args.len()),
        ));
    }
    let msg = match args.get(1) {
        Some(Expr::Str(s, _)) => s.as_str(),
        Some(other) => {
            return Err(CompileError::new(
                other.span(),
                "`assert` second argument must be a string literal",
            ));
        }
        None => "<expr>",
    };

    if !ctx.has_feature("asserts") {
        ctx.warn_disabled_assert(span);
        return Ok(());
    }

    let ok_lbl = ctx.fresh_label();
    ctx.lower_expr(&args[0])?;
    ctx.push_op(Op::JumpIfNotZero(ok_lbl));

    let prefix_id = ctx.intern_str("assertion failed: ");
    let msg_id = ctx.intern_str(msg);
    let nl_id = ctx.intern_str("\n");

    ctx.push_op(Op::PrintStr(prefix_id));
    ctx.push_op(Op::PrintStr(msg_id));
    ctx.push_op(Op::PrintStr(nl_id));
    ctx.push_op(Op::Halt);
    ctx.push_op(Op::Label(ok_lbl));
    Ok(())
}

fn lower_minmax(
    ctx: &mut FnCtx<'_, '_>,
    args: &[Expr],
    span: Span,
    name: &str,
    cmp: BinOp,
) -> Result<(), CompileError> {
    if args.len() != 2 {
        return Err(CompileError::new(
            span,
            format!("`{name}` expects 2 arguments, got {}", args.len()),
        ));
    }
    let t1 = ctx.alloc_temp();
    let t2 = ctx.alloc_temp();

    ctx.lower_expr(&args[0])?;
    ctx.push_op(Op::StoreLocal(t1));
    ctx.lower_expr(&args[1])?;
    ctx.push_op(Op::StoreLocal(t2));

    let else_lbl = ctx.fresh_label();
    let end_lbl = ctx.fresh_label();

    ctx.push_op(Op::LoadLocal(t1));
    ctx.push_op(Op::LoadLocal(t2));
    ctx.push_op(Op::Bin(cmp));
    ctx.push_op(Op::JumpIfZero(else_lbl));
    ctx.push_op(Op::LoadLocal(t1));
    ctx.push_op(Op::Jump(end_lbl));
    ctx.push_op(Op::Label(else_lbl));
    ctx.push_op(Op::LoadLocal(t2));
    ctx.push_op(Op::Label(end_lbl));
    Ok(())
}
