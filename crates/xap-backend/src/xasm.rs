//! Backend targeting readable `.xasm` assembly text.

use std::fmt::Write as _;

use xap_ir::{self as ir, BinOp, Op, UnOp};
use xap_vm::disasm::escape_bytes;

use super::{Backend, GenError};

/// Code generator that emits `.xasm` assembly source from [`ir::Module`].
#[derive(Debug, Default, Clone, Copy)]
pub struct XasmBackend;

impl Backend for XasmBackend {
    type Output = String;

    fn name(&self) -> &'static str {
        "xasm"
    }

    fn generate(&self, module: &ir::Module) -> Result<String, GenError> {
        module.validate().map_err(GenError)?;

        let mut out = String::new();

        if !module.strings.is_empty() {
            out.push_str(".data\n");
            for (idx, s) in module.strings.iter().enumerate() {
                let _ = writeln!(out, "str{idx}: {}", escape_bytes(s.as_bytes()));
            }
            out.push('\n');
        }

        out.push_str(".code\n");
        if let Some(mem) = module.memory {
            let _ = writeln!(out, ".memory {mem}");
        }
        if let Some(depth) = module.max_call_depth {
            let _ = writeln!(out, ".stack {depth}");
        }
        out.push_str(".entry __start\n");
        out.push_str("__start:\n");
        if let Some(ref init_fn) = module.init {
            let _ = writeln!(out, "    call fn_{init_fn} 0");
            out.push_str("    pop\n");
        }
        let _ = writeln!(out, "    call fn_{} 0", module.entry);
        out.push_str("    halt\n");

        for func in &module.functions {
            let _ = writeln!(out, "\nfn_{}:", func.name);
            for op in &func.body {
                match op {
                    Op::Const(v) => {
                        let _ = writeln!(out, "    push {v}");
                    }
                    Op::LoadLocal(slot) => {
                        let slot = u16::try_from(*slot).map_err(|_| {
                            GenError(format!("local slot {slot} exceeds u16::MAX"))
                        })?;
                        let _ = writeln!(out, "    load {slot}");
                    }
                    Op::StoreLocal(slot) => {
                        let slot = u16::try_from(*slot).map_err(|_| {
                            GenError(format!("local slot {slot} exceeds u16::MAX"))
                        })?;
                        let _ = writeln!(out, "    store {slot}");
                    }
                    Op::LoadGlobal(slot) => {
                        let slot = u16::try_from(*slot).map_err(|_| {
                            GenError(format!("global slot {slot} exceeds u16::MAX"))
                        })?;
                        let _ = writeln!(out, "    loadg {slot}");
                    }
                    Op::StoreGlobal(slot) => {
                        let slot = u16::try_from(*slot).map_err(|_| {
                            GenError(format!("global slot {slot} exceeds u16::MAX"))
                        })?;
                        let _ = writeln!(out, "    storeg {slot}");
                    }
                    Op::AddrOfLocal(slot) => {
                        let slot = u16::try_from(*slot).map_err(|_| {
                            GenError(format!("local slot {slot} exceeds u16::MAX"))
                        })?;
                        let _ = writeln!(out, "    refl {slot}");
                    }
                    Op::AddrOfGlobal(slot) => {
                        let slot = u16::try_from(*slot).map_err(|_| {
                            GenError(format!("global slot {slot} exceeds u16::MAX"))
                        })?;
                        let _ = writeln!(out, "    refg {slot}");
                    }
                    Op::LoadRef => out.push_str("    loadr\n"),
                    Op::StoreRef => out.push_str("    storer\n"),
                    Op::Pop => out.push_str("    pop\n"),
                    Op::Dup => out.push_str("    dup\n"),
                    Op::Bin(bin) => match bin {
                        BinOp::Add => out.push_str("    add\n"),
                        BinOp::Sub => out.push_str("    sub\n"),
                        BinOp::Mul => out.push_str("    mul\n"),
                        BinOp::Div => out.push_str("    div\n"),
                        BinOp::Mod => out.push_str("    mod\n"),
                        BinOp::Eq => out.push_str("    eq\n"),
                        BinOp::Ne => {
                            out.push_str("    eq\n");
                            out.push_str("    not\n");
                        }
                        BinOp::Lt => out.push_str("    lt\n"),
                        BinOp::Le => {
                            out.push_str("    gt\n");
                            out.push_str("    not\n");
                        }
                        BinOp::Gt => out.push_str("    gt\n"),
                        BinOp::Ge => {
                            out.push_str("    lt\n");
                            out.push_str("    not\n");
                        }
                    },
                    Op::Un(un) => match un {
                        UnOp::Neg => {
                            out.push_str("    push -1\n");
                            out.push_str("    mul\n");
                        }
                        UnOp::Not => out.push_str("    not\n"),
                    },
                    Op::Label(id) => {
                        let _ = writeln!(out, "L{id}:");
                    }
                    Op::Jump(id) => {
                        let _ = writeln!(out, "    jmp L{id}");
                    }
                    Op::JumpIfZero(id) => {
                        let _ = writeln!(out, "    jz L{id}");
                    }
                    Op::JumpIfNotZero(id) => {
                        let _ = writeln!(out, "    jnz L{id}");
                    }
                    Op::Call { func: callee, argc } => {
                        let argc_u8 = u8::try_from(*argc).map_err(|_| {
                            GenError(format!("call to `{callee}` has {argc} args (max 255)"))
                        })?;
                        let _ = writeln!(out, "    call fn_{callee} {argc_u8}");
                    }
                    Op::Return => out.push_str("    ret\n"),
                    Op::PrintInt => out.push_str("    print\n"),
                    Op::PrintStr(id) => {
                        let _ = writeln!(out, "    pushs str{id}");
                        out.push_str("    prints\n");
                    }
                    Op::Halt => out.push_str("    halt\n"),
                    Op::Alloc => out.push_str("    alloc\n"),
                    Op::Free => out.push_str("    free\n"),
                    Op::HLoad8 => out.push_str("    hload8\n"),
                    Op::HStore8 => out.push_str("    hstore8\n"),
                    Op::HLoad64 => out.push_str("    hload64\n"),
                    Op::HStore64 => out.push_str("    hstore64\n"),
                    Op::HLen => out.push_str("    hlen\n"),
                    Op::GcCollect => out.push_str("    gccollect\n"),
                    Op::GcLive => out.push_str("    gclive\n"),
                    Op::Spawn { func: callee, argc } => {
                        let argc_u8 = u8::try_from(*argc).map_err(|_| {
                            GenError(format!("spawn `{callee}` has {argc} args (max 255)"))
                        })?;
                        let _ = writeln!(out, "    spawn fn_{callee} {argc_u8}");
                    }
                    Op::Join => out.push_str("    join\n"),
                    Op::Yield => out.push_str("    yield\n"),
                    Op::MutexNew => out.push_str("    mutexnew\n"),
                    Op::MutexLock => out.push_str("    mutexlock\n"),
                    Op::MutexUnlock => out.push_str("    mutexunlock\n"),
                    Op::HPrintS => out.push_str("    hprints\n"),
                    Op::HFromData(id) => {
                        let _ = writeln!(out, "    pushs str{id}");
                        out.push_str("    hfromdata\n");
                    }
                    Op::FileRead => out.push_str("    fileread\n"),
                    Op::FileWrite => out.push_str("    filewrite\n"),
                }
            }
        }

        Ok(out)
    }
}
