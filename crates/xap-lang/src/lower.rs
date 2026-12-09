//! Lowering from macro-processed Xap [`Program`] AST to target-independent [`xap_ir::Module`].

use std::collections::{BTreeMap, HashMap};

use xap_ir::{self as ir, LabelId, Op, StrId, UnOp};

use super::ast::{Expr, FnDecl, GlobalDecl, Program, Stmt};
use super::builtins;
use super::{CompileConfig, CompileError, Span};

const INIT_FN_NAME: &str = "__xap_init";
const SPAWN_PREFIX: &str = "__spawn_";

#[derive(Debug, Clone, Copy)]
enum Binding {
    Local(u32),
    RefParam(u32),
}

struct ModuleCtx<'a> {
    consts: &'a BTreeMap<String, i64>,
    global_slots: HashMap<String, u32>,
    config: &'a CompileConfig,
    warnings: &'a mut Vec<CompileError>,
    warned_disabled_assert: bool,
    strings: Vec<String>,
    string_map: HashMap<String, StrId>,
    next_label: LabelId,
    fn_arities: HashMap<String, usize>,
    spawn_trampolines: HashMap<String, ir::Function>,
}

impl<'a> ModuleCtx<'a> {
    fn new(
        consts: &'a BTreeMap<String, i64>,
        config: &'a CompileConfig,
        warnings: &'a mut Vec<CompileError>,
    ) -> Self {
        Self {
            consts,
            global_slots: HashMap::new(),
            config,
            warnings,
            warned_disabled_assert: false,
            strings: Vec::new(),
            string_map: HashMap::new(),
            next_label: 0,
            fn_arities: HashMap::new(),
            spawn_trampolines: HashMap::new(),
        }
    }

    fn intern_str(&mut self, s: &str) -> StrId {
        if let Some(&id) = self.string_map.get(s) {
            return id;
        }
        // next available string slot id
        let id = self.strings.len() as StrId;

        // push to available strings, return id
        self.strings.push(s.to_string());
        self.string_map.insert(s.to_string(), id);
        id
    }

    fn fresh_label(&mut self) -> LabelId {
        let id = self.next_label;
        self.next_label += 1;
        id
    }
}

pub(crate) struct FnCtx<'a, 'm> {
    module: &'a mut ModuleCtx<'m>,
    file: Option<String>,
    scopes: Vec<HashMap<String, Binding>>,
    next_slot: u32,
    body: Vec<Op>,
}

impl<'a, 'm> FnCtx<'a, 'm> {
    fn new(module: &'a mut ModuleCtx<'m>, decl: &FnDecl) -> Self {
        let mut root = HashMap::new();
        for (idx, p) in decl.params.iter().enumerate() {
            root.insert(p.clone(), Binding::RefParam(idx as u32));
        }
        Self {
            module,
            file: decl.file.clone(),
            scopes: vec![root],
            next_slot: decl.params.len() as u32,
            body: Vec::new(),
        }
    }

    pub(crate) fn intern_str(&mut self, s: &str) -> StrId {
        self.module.intern_str(s)
    }

    pub(crate) fn fresh_label(&mut self) -> LabelId {
        self.module.fresh_label()
    }

    pub(crate) fn fn_arity(&self, name: &str) -> Option<usize> {
        self.module.fn_arities.get(name).copied()
    }

    pub(crate) fn get_or_create_spawn_trampoline(&mut self, callee: &str, argc: usize) -> String {
        let tname = format!("{SPAWN_PREFIX}{callee}");
        if !self.module.spawn_trampolines.contains_key(&tname) {
            let mut body = Vec::with_capacity(argc + 2);
            for i in 0..argc {
                body.push(Op::AddrOfLocal(i as u32));
            }
            body.push(Op::Call {
                func: callee.to_string(),
                argc: argc as u32,
            });
            body.push(Op::Return);
            self.module.spawn_trampolines.insert(
                tname.clone(),
                ir::Function {
                    name: tname.clone(),
                    params: argc as u32,
                    locals: argc as u32,
                    body,
                },
            );
        }
        tname
    }

    pub(crate) fn alloc_temp(&mut self) -> u32 {
        let slot = self.next_slot;
        self.next_slot += 1;
        slot
    }

    pub(crate) fn push_op(&mut self, op: Op) {
        self.body.push(op);
    }

    pub(crate) fn has_feature(&self, name: &str) -> bool {
        self.module.config.features.contains(name)
    }

    pub(crate) fn warn_disabled_assert(&mut self, span: Span) {
        if !self.module.warned_disabled_assert {
            self.module.warned_disabled_assert = true;
            self.module.warnings.push(
                CompileError::new(
                    span,
                    "assert() is disabled; add #[feature(asserts)] at the top of the file to enable it",
                )
                .with_file(self.file.clone()),
            );
        }
    }

    fn push_scope(&mut self) {
        self.scopes.push(HashMap::new());
    }

    fn pop_scope(&mut self) {
        self.scopes.pop();
    }

    fn declare(&mut self, name: String) -> u32 {
        let slot = self.next_slot;
        self.next_slot += 1;
        self.scopes
            .last_mut()
            .unwrap()
            .insert(name, Binding::Local(slot));
        slot
    }

    fn resolve_local(&self, name: &str) -> Option<Binding> {
        for scope in self.scopes.iter().rev() {
            if let Some(&binding) = scope.get(name) {
                return Some(binding);
            }
        }
        None
    }

    fn lower_stmts(&mut self, stmts: &[Stmt]) -> Result<(), CompileError> {
        for stmt in stmts {
            self.lower_stmt(stmt)?;
        }
        Ok(())
    }

    fn lower_stmt(&mut self, stmt: &Stmt) -> Result<(), CompileError> {
        match stmt {
            Stmt::Let(name, expr, _) => {
                self.lower_expr(expr)?;
                let slot = self.declare(name.clone());
                self.body.push(Op::StoreLocal(slot));
            }
            Stmt::Assign(name, expr, span) => {
                if let Some(binding) = self.resolve_local(name) {
                    match binding {
                        Binding::Local(slot) => {
                            self.lower_expr(expr)?;
                            self.body.push(Op::StoreLocal(slot));
                        }
                        Binding::RefParam(slot) => {
                            self.body.push(Op::LoadLocal(slot));
                            self.lower_expr(expr)?;
                            self.body.push(Op::StoreRef);
                        }
                    }
                } else if let Some(&gslot) = self.module.global_slots.get(name) {
                    self.lower_expr(expr)?;
                    self.body.push(Op::StoreGlobal(gslot));
                } else if self.module.consts.contains_key(name) {
                    return Err(CompileError::new(
                        *span,
                        format!("cannot assign to constant `{name}`"),
                    ));
                } else {
                    return Err(CompileError::new(
                        *span,
                        format!("undefined variable `{name}`"),
                    ));
                }
            }
            Stmt::If(cond, then_b, else_b, _) => {
                let else_lbl = self.module.fresh_label();
                let end_lbl = self.module.fresh_label();

                self.lower_expr(cond)?;
                self.body.push(Op::JumpIfZero(else_lbl));

                self.push_scope();
                self.lower_stmts(then_b)?;
                self.pop_scope();
                self.body.push(Op::Jump(end_lbl));

                self.body.push(Op::Label(else_lbl));
                if !else_b.is_empty() {
                    self.push_scope();
                    self.lower_stmts(else_b)?;
                    self.pop_scope();
                }
                self.body.push(Op::Label(end_lbl));
            }
            Stmt::While(cond, body, _) => {
                let head_lbl = self.module.fresh_label();
                let end_lbl = self.module.fresh_label();

                self.body.push(Op::Label(head_lbl));
                self.lower_expr(cond)?;
                self.body.push(Op::JumpIfZero(end_lbl));

                self.push_scope();
                self.lower_stmts(body)?;
                self.pop_scope();
                self.body.push(Op::Jump(head_lbl));
                self.body.push(Op::Label(end_lbl));
            }
            Stmt::Return(Some(expr), _) => {
                self.lower_expr(expr)?;
                self.body.push(Op::Return);
            }
            Stmt::Return(None, _) => {
                self.body.push(Op::Const(0));
                self.body.push(Op::Return);
            }
            Stmt::Expr(Expr::Call(name, args, span), _) if builtins::is_builtin(name) => {
                let pushed = builtins::lower_builtin(self, name, args, *span, false)?;
                if pushed {
                    self.body.push(Op::Pop);
                }
            }
            Stmt::Expr(expr, _) => {
                self.lower_expr(expr)?;
                self.body.push(Op::Pop);
            }
        }
        Ok(())
    }

    pub(crate) fn lower_expr(&mut self, expr: &Expr) -> Result<(), CompileError> {
        match expr {
            Expr::Int(v, _) => {
                self.body.push(Op::Const(*v));
            }
            Expr::Str(_, span) => {
                return Err(CompileError::new(
                    *span,
                    "string literals are only allowed as arguments to print/println/assert",
                ));
            }
            Expr::Var(name, span) => {
                if let Some(binding) = self.resolve_local(name) {
                    match binding {
                        Binding::Local(slot) => self.body.push(Op::LoadLocal(slot)),
                        Binding::RefParam(slot) => {
                            self.body.push(Op::LoadLocal(slot));
                            self.body.push(Op::LoadRef);
                        }
                    }
                } else if let Some(&gslot) = self.module.global_slots.get(name) {
                    self.body.push(Op::LoadGlobal(gslot));
                } else if let Some(&val) = self.module.consts.get(name) {
                    self.body.push(Op::Const(val));
                } else {
                    return Err(CompileError::new(
                        *span,
                        format!("undefined variable `{name}`"),
                    ));
                }
            }
            Expr::Bin(op, l, r, _) => {
                self.lower_expr(l)?;
                self.lower_expr(r)?;
                self.body.push(Op::Bin(*op));
            }
            Expr::Un(op, inner, _) => {
                self.lower_expr(inner)?;
                self.body.push(Op::Un(*op));
            }
            Expr::And(l, r, _) => {
                let false_lbl = self.module.fresh_label();
                let end_lbl = self.module.fresh_label();
                self.lower_expr(l)?;
                self.body.push(Op::JumpIfZero(false_lbl));
                self.lower_expr(r)?;
                self.body.push(Op::Un(UnOp::Not));
                self.body.push(Op::Un(UnOp::Not));
                self.body.push(Op::Jump(end_lbl));
                self.body.push(Op::Label(false_lbl));
                self.body.push(Op::Const(0));
                self.body.push(Op::Label(end_lbl));
            }
            Expr::Or(l, r, _) => {
                let true_lbl = self.module.fresh_label();
                let end_lbl = self.module.fresh_label();
                self.lower_expr(l)?;
                self.body.push(Op::JumpIfNotZero(true_lbl));
                self.lower_expr(r)?;
                self.body.push(Op::Un(UnOp::Not));
                self.body.push(Op::Un(UnOp::Not));
                self.body.push(Op::Jump(end_lbl));
                self.body.push(Op::Label(true_lbl));
                self.body.push(Op::Const(1));
                self.body.push(Op::Label(end_lbl));
            }
            Expr::Call(name, args, span) => {
                if builtins::is_builtin(name) {
                    builtins::lower_builtin(self, name, args, *span, true)?;
                } else {
                    let expected = self.module.fn_arities.get(name).copied().ok_or_else(|| {
                        CompileError::new(*span, format!("undefined function `{name}`"))
                    })?;
                    if args.len() != expected {
                        return Err(CompileError::new(
                            *span,
                            format!(
                                "function `{name}` expects {expected} argument(s), got {}",
                                args.len()
                            ),
                        ));
                    }
                    for a in args {
                        self.lower_arg_ref(a)?;
                    }
                    self.body.push(Op::Call {
                        func: name.clone(),
                        argc: args.len() as u32,
                    });
                }
            }
        }
        Ok(())
    }

    fn lower_arg_ref(&mut self, arg: &Expr) -> Result<(), CompileError> {
        if let Expr::Var(vname, _) = arg {
            if let Some(binding) = self.resolve_local(vname) {
                match binding {
                    Binding::Local(slot) => self.body.push(Op::AddrOfLocal(slot)),
                    Binding::RefParam(slot) => self.body.push(Op::LoadLocal(slot)),
                }
                return Ok(());
            }
            if let Some(&gslot) = self.module.global_slots.get(vname) {
                self.body.push(Op::AddrOfGlobal(gslot));
                return Ok(());
            }
        }
        let tmp = self.alloc_temp();
        self.lower_expr(arg)?;
        self.body.push(Op::StoreLocal(tmp));
        self.body.push(Op::AddrOfLocal(tmp));
        Ok(())
    }
}

fn lower_globals_init(
    module: &mut ModuleCtx<'_>,
    globals: &[GlobalDecl],
) -> Result<Option<ir::Function>, CompileError> {
    if globals.is_empty() {
        return Ok(None);
    }
    let init_decl = FnDecl {
        name: INIT_FN_NAME.to_string(),
        params: Vec::new(),
        body: Vec::new(),
        span: Span::new(1, 1),
        file: None,
    };
    let mut ctx = FnCtx::new(module, &init_decl);
    for (slot, g) in globals.iter().enumerate() {
        ctx.file = g.file.clone();
        ctx.lower_expr(&g.init)
            .map_err(|e| e.with_file(g.file.clone()))?;
        ctx.body.push(Op::StoreGlobal(slot as u32));
    }
    ctx.body.push(Op::Const(0));
    ctx.body.push(Op::Return);
    Ok(Some(ir::Function {
        name: INIT_FN_NAME.to_string(),
        params: 0,
        locals: ctx.next_slot,
        body: ctx.body,
    }))
}

fn lower_fn(module: &mut ModuleCtx<'_>, decl: &FnDecl) -> Result<ir::Function, CompileError> {
    let mut ctx = FnCtx::new(module, decl);
    ctx.lower_stmts(&decl.body)
        .map_err(|e| e.with_file(decl.file.clone()))?;
    ctx.body.push(Op::Const(0));
    ctx.body.push(Op::Return);
    Ok(ir::Function {
        name: decl.name.clone(),
        params: decl.params.len() as u32,
        locals: ctx.next_slot,
        body: ctx.body,
    })
}

/// Lower a macro-processed [`Program`] and [`CompileConfig`] into an [`ir::Module`].
pub fn lower(
    program: &Program,
    config: &CompileConfig,
    warnings: &mut Vec<CompileError>,
) -> Result<ir::Module, CompileError> {
    let mut module = ModuleCtx::new(&program.consts, config, warnings);
    for (idx, g) in program.globals.iter().enumerate() {
        if program.consts.contains_key(&g.name) {
            return Err(CompileError::new(
                g.span,
                format!(
                    "global variable `{}` conflicts with constant `{}`",
                    g.name, g.name
                ),
            )
            .with_file(g.file.clone()));
        }
        if module
            .global_slots
            .insert(g.name.clone(), idx as u32)
            .is_some()
        {
            return Err(CompileError::new(
                g.span,
                format!("duplicate global variable `{}`", g.name),
            )
            .with_file(g.file.clone()));
        }
    }

    for f in &program.functions {
        if f.name == INIT_FN_NAME || f.name.starts_with(SPAWN_PREFIX) {
            return Err(CompileError::new(
                f.span,
                format!("function name `{}` is reserved", f.name),
            )
            .with_file(f.file.clone()));
        }
        if builtins::is_builtin(&f.name) {
            return Err(CompileError::new(
                f.span,
                format!(
                    "`{}` is a built-in function and cannot be redefined",
                    f.name
                ),
            )
            .with_file(f.file.clone()));
        }
        if module
            .fn_arities
            .insert(f.name.clone(), f.params.len())
            .is_some()
        {
            return Err(
                CompileError::new(f.span, format!("duplicate function `{}`", f.name))
                    .with_file(f.file.clone()),
            );
        }
    }

    match module.fn_arities.get(&config.entry) {
        None => {
            return Err(CompileError::new(
                Span::new(1, 1),
                format!("entry function `{}` not found", config.entry),
            ));
        }
        Some(&n) if n != 0 => {
            let entry_fn = program.functions.iter().find(|f| f.name == config.entry);
            let span = entry_fn.map(|f| f.span).unwrap_or_else(|| Span::new(1, 1));
            let file = entry_fn.and_then(|f| f.file.clone());
            return Err(CompileError::new(
                span,
                format!("`{}` must take 0 parameters, takes {n}", config.entry),
            )
            .with_file(file));
        }
        _ => {}
    }

    let mut functions = Vec::with_capacity(program.functions.len() + 1);
    let init = if let Some(init_fn) = lower_globals_init(&mut module, &program.globals)? {
        functions.push(init_fn);
        Some(INIT_FN_NAME.to_string())
    } else {
        None
    };
    for f in &program.functions {
        functions.push(lower_fn(&mut module, f)?);
    }
    let mut trampolines: Vec<ir::Function> = module.spawn_trampolines.into_values().collect();
    trampolines.sort_by(|a, b| a.name.cmp(&b.name));
    functions.extend(trampolines);

    Ok(ir::Module {
        strings: module.strings,
        functions,
        entry: config.entry.clone(),
        globals: program.globals.len() as u32,
        init,
        memory: config.memory,
        max_call_depth: config.stack,
    })
}

#[cfg(test)]
mod tests {
    use crate::{Compiler, MemoryLoader};
    use xap_backend::{Backend, XvmBackend};
    use xap_vm::{Vm, VmError};

    fn run_xap(src: &str) -> (String, Vec<String>) {
        let out = Compiler::new().compile(src).unwrap();
        let warns = out.warnings.iter().map(|w| w.to_string()).collect();
        let prog = XvmBackend.generate(&out.module).unwrap();
        let mut buf = Vec::new();
        Vm::new(&prog).run(&mut buf).unwrap();
        (String::from_utf8(buf).unwrap(), warns)
    }

    #[test]
    fn unknown_macro_and_placement_errors() {
        let comp = Compiler::new();

        let err1 = comp.compile("#[nope(1)]\nfn main() {}").unwrap_err();
        assert!(err1.message.contains("unknown macro `nope`"));

        let err2 = comp
            .compile("fn f() {}\n#[const(A, 1)]\nfn main() {}")
            .unwrap_err();
        assert!(err2.message.contains("must appear at the top of the file"));

        let err3 = comp
            .compile("#[trace]\n#[const(A, 1)]\nfn main() {}")
            .unwrap_err();
        assert!(err3.message.contains("must directly precede a function"));

        let err4 = comp.compile("fn main() { #[trace] }").unwrap_err();
        assert!(err4.message.contains("macros are only allowed"));
    }

    #[test]
    fn trace_and_deprecated_macros() {
        let (stdout, warns) = run_xap(
            r#"
            #[trace]
            #[deprecated("use add2")]
            fn add(a, b) {
                return a + b;
            }
            fn main() {
                println(add(2, 3));
            }
            "#,
        );
        assert_eq!(stdout, "-> add(2, 3)\n5\n");
        assert_eq!(warns.len(), 1);
        assert!(warns[0].contains("call to deprecated function `add`: use add2"));
    }

    #[test]
    fn const_eval_shadowing_and_errors() {
        let (stdout, _) = run_xap(
            r#"
            #[const(A, 5)]
            #[const(B, A * 2 + 3)]
            fn main() {
                println(A, " ", B);
                let A = 99;
                println(A);
            }
            "#,
        );
        assert_eq!(stdout, "5 13\n99\n");

        let comp = Compiler::new();
        let err1 = comp
            .compile("#[const(X, UNKNOWN + 1)]\nfn main() {}")
            .unwrap_err();
        assert!(err1.message.contains("unknown constant `UNKNOWN`"));

        let err2 = comp
            .compile("#[const(X, 1)]\nfn main() { X = 2; }")
            .unwrap_err();
        assert!(err2.message.contains("cannot assign to constant `X`"));
    }

    #[test]
    fn include_once_and_missing_file_via_memory_loader() {
        let loader = MemoryLoader::new()
            .with_file("a.xap", "#[include(\"b.xap\")]\nfn fa() { return 10; }")
            .with_file("b.xap", "#[include(\"a.xap\")]\nfn fb() { return 20; }");

        let comp = Compiler::new().with_loader(Box::new(loader));
        let out = comp
            .compile("#[include(\"a.xap\")]\nfn main() { println(fa() + fb()); }")
            .unwrap();
        let prog = XvmBackend.generate(&out.module).unwrap();
        let mut buf = Vec::new();
        Vm::new(&prog).run(&mut buf).unwrap();
        assert_eq!(String::from_utf8(buf).unwrap(), "30\n");

        let err = comp
            .compile("#[include(\"missing.xap\")]\nfn main() {}")
            .unwrap_err();
        assert!(err.message.contains("missing.xap"));
    }

    #[test]
    fn entry_macro_and_missing_entry() {
        let (stdout, _) = run_xap("#[entry(start)]\nfn start() { println(42); }");
        assert_eq!(stdout, "42\n");

        let err = Compiler::new()
            .compile("#[entry(missing)]\nfn main() {}")
            .unwrap_err();
        assert!(err.message.contains("entry function `missing` not found"));
    }

    #[test]
    fn assert_feature_and_disabled_warning() {
        let (stdout, warns) = run_xap("fn main() { assert(false, \"boom\"); println(\"ok\"); }");
        assert_eq!(stdout, "ok\n");
        assert_eq!(warns.len(), 1);
        assert!(warns[0].contains("assert() is disabled"));

        let (stdout2, warns2) = run_xap(
            "#[feature(asserts)]\nfn main() { assert(false, \"boom\"); println(\"unreachable\"); }",
        );
        assert_eq!(stdout2, "assertion failed: boom\n");
        assert!(warns2.is_empty());
    }

    #[test]
    fn max_min_no_double_evaluation() {
        let (stdout, _) = run_xap(
            r#"
            fn bump(x) {
                println("bump ", x);
                return x;
            }
            fn main() {
                println(max(bump(3), bump(7)));
                println(min(bump(3), bump(7)));
            }
            "#,
        );
        assert_eq!(stdout, "bump 3\nbump 7\n7\nbump 3\nbump 7\n3\n");
    }

    #[test]
    fn redefining_builtin_is_error() {
        let err = Compiler::new()
            .compile("fn print(x) { return x; }\nfn main() {}")
            .unwrap_err();
        assert!(err.message.contains("built-in function"));
    }

    #[test]
    fn stack_and_memory_macros_configure_vm() {
        let out = Compiler::new()
            .compile(
                r#"
                #[memory(4096)]
                #[stack(8)]
                fn dive(n) { return dive(n + 1); }
                fn main() { dive(0); }
                "#,
            )
            .unwrap();
        let prog = XvmBackend.generate(&out.module).unwrap();
        assert_eq!(prog.memory, 4096);
        assert_eq!(prog.max_call_depth, 8);
        let mut vm = Vm::new(&prog);
        assert_eq!(
            vm.run(&mut Vec::new()),
            Err(VmError::CallStackOverflow { limit: 8 })
        );
    }

    #[test]
    fn undefined_var_and_arity_errors() {
        let comp = Compiler::new();
        let err1 = comp.compile("fn main() { return nope; }").unwrap_err();
        assert!(err1.message.contains("undefined variable `nope`"));

        let err2 = comp
            .compile("fn f(a) { return a; } fn main() { return f(1, 2); }")
            .unwrap_err();
        assert!(err2.message.contains("expects 1 argument(s), got 2"));
    }

    #[test]
    fn globals_read_write_and_errors() {
        let (stdout, _) = run_xap(
            r#"
            #[const(BASE, 10)]
            let g = BASE + 2;
            let h = g * 3;
            fn bump() {
                g = g + 1;
            }
            fn main() {
                println(g, " ", h);
                bump();
                println(g);
                let g = 999;
                println(g);
            }
            "#,
        );
        assert_eq!(stdout, "12 36\n13\n999\n");

        let comp = Compiler::new();
        let err_dup = comp
            .compile("let x = 1;\nlet x = 2;\nfn main() {}")
            .unwrap_err();
        assert!(err_dup.message.contains("duplicate global variable `x`"));

        let err_const = comp
            .compile("#[const(C, 1)]\nlet C = 2;\nfn main() {}")
            .unwrap_err();
        assert!(err_const.message.contains("conflicts with constant `C`"));

        let err_file_macro = comp
            .compile("let g = 1;\n#[const(C, 2)]\nfn main() {}")
            .unwrap_err();
        assert!(err_file_macro
            .message
            .contains("must appear at the top of the file"));

        let err_fn_macro = comp
            .compile("#[trace]\nlet g = 1;\nfn main() {}")
            .unwrap_err();
        assert!(err_fn_macro
            .message
            .contains("must directly precede a function"));
    }

    #[test]
    fn pass_by_reference_and_rvalues() {
        let (stdout, _) = run_xap(
            r#"
            let g = 50;
            fn add_one(given) {
                given = given + 1;
            }
            fn add_two(v) {
                add_one(v);
                add_one(v);
            }
            fn swap(a, b) {
                let tmp = a;
                a = b;
                b = tmp;
            }
            fn shadow_param(p) {
                let p = 777;
                return p;
            }
            fn fact(n) {
                if n <= 1 { return 1; }
                return n * fact(n - 1);
            }
            fn main() {
                let x = 10;
                add_one(x);
                println(x);
                add_two(x);
                println(x);
                add_one(g);
                println(g);
                let a = 1;
                let b = 2;
                swap(a, b);
                println(a, " ", b);
                add_one(5);
                println(shadow_param(x), " ", x);
                println(fact(5));
            }
            "#,
        );
        assert_eq!(stdout, "11\n13\n51\n2 1\n777 13\n120\n");
    }

    #[test]
    fn gc_alloc_rw_nested_trace_and_free() {
        let (stdout, _) = run_xap(
            r#"
            fn make_garbage() {
                let tmp = gc.alloc(32);
                gc.write(tmp, 0, 999);
            }
            fn main() {
                let parent = gc.alloc(16);
                let child = gc.alloc(16);
                gc.write(child, 0, 777);
                gc.write(parent, 0, 123);
                gc.write(parent, 8, child);
                gc.write8(child, 8, 65);
                make_garbage();
                let freed = gc.collect();
                println(freed, " ", gc.live());
                let c = gc.read(parent, 8);
                println(gc.read(parent, 0), " ", gc.read(c, 0), " ", gc.read8(c, 8), " ", gc.len(parent));
                child = 0;
                c = 0;
                gc.free(parent);
                let freed2 = gc.collect();
                println(freed2, " ", gc.live());
            }
            "#,
        );
        assert_eq!(stdout, "1 2\n123 777 65 16\n1 0\n");
    }

    #[test]
    fn threads_and_mutex_with_gc() {
        let (stdout, _) = run_xap(
            r#"
            let shared = 0;
            let lock = 0;

            fn worker(iters, buf) {
                let i = 0;
                while i < iters {
                    mutex.lock(lock);
                    shared = shared + 1;
                    gc.write(buf, 0, gc.read(buf, 0) + 1);
                    mutex.unlock(lock);
                    let scratch = gc.alloc(8);
                    gc.write(scratch, 0, i);
                    thread.yield();
                    i = i + 1;
                }
                return iters;
            }

            fn main() {
                lock = mutex.new();
                let buf = gc.alloc(8);
                let t1 = thread.spawn(worker, 25, buf);
                let t2 = thread.spawn(worker, 25, buf);
                gc.collect();
                let r1 = thread.join(t1);
                let r2 = thread.join(t2);
                println(shared, " ", gc.read(buf, 0), " ", r1 + r2);
            }
            "#,
        );
        assert_eq!(stdout, "50 50 50\n");
    }
}
