//! Disassembler converting a [`Program`] back into valid `.xasm` assembly text.

use std::collections::BTreeSet;
use std::fmt::Write as _;

use super::{Instr, Program, DEFAULT_CALL_DEPTH, DEFAULT_MEM_SIZE};

/// Escape raw bytes into a `.xasm` quoted string literal.
pub fn escape_bytes(bytes: &[u8]) -> String {
    let mut out = String::from("\"");
    for &b in bytes {
        match b {
            b'\n' => out.push_str("\\n"),
            b'\t' => out.push_str("\\t"),
            b'\\' => out.push_str("\\\\"),
            b'"' => out.push_str("\\\""),
            b'\0' => out.push_str("\\0"),
            0x20..=0x7e => out.push(b as char),
            _ => {
                let _ = write!(out, "\\x{b:02x}");
            }
        }
    }
    out.push('"');
    out
}

/// Disassemble a [`Program`] into `.xasm` text that re-assembles cleanly.
pub fn disassemble(program: &Program) -> String {
    let mut out = String::new();

    if !program.data.is_empty() {
        out.push_str(".data\n");
        let _ = writeln!(out, "d0: {}", escape_bytes(&program.data));
        out.push('\n');
    }

    let mut labels = BTreeSet::new();
    labels.insert(program.entry as usize);
    for instr in &program.code {
        match *instr {
            Instr::Jmp(t)
            | Instr::Jz(t)
            | Instr::Jnz(t)
            | Instr::Call(t, _)
            | Instr::Spawn(t, _) => {
                labels.insert(t as usize);
            }
            _ => {}
        }
    }

    out.push_str(".code\n");
    if program.memory != DEFAULT_MEM_SIZE {
        let _ = writeln!(out, ".memory {}", program.memory);
    }
    if program.max_call_depth != DEFAULT_CALL_DEPTH {
        let _ = writeln!(out, ".stack {}", program.max_call_depth);
    }
    if !program.code.is_empty() {
        let _ = writeln!(out, ".entry L{}", program.entry);
    }

    for (idx, instr) in program.code.iter().enumerate() {
        if labels.contains(&idx) {
            let _ = writeln!(out, "L{idx}:");
        }
        let line = match *instr {
            Instr::Halt => "halt".to_string(),
            Instr::Push(v) => format!("push {v}"),
            Instr::Pop => "pop".to_string(),
            Instr::Dup => "dup".to_string(),
            Instr::Swap => "swap".to_string(),
            Instr::Add => "add".to_string(),
            Instr::Sub => "sub".to_string(),
            Instr::Mul => "mul".to_string(),
            Instr::Div => "div".to_string(),
            Instr::Mod => "mod".to_string(),
            Instr::Eq => "eq".to_string(),
            Instr::Lt => "lt".to_string(),
            Instr::Gt => "gt".to_string(),
            Instr::Not => "not".to_string(),
            Instr::Jmp(t) => format!("jmp L{t}"),
            Instr::Jz(t) => format!("jz L{t}"),
            Instr::Jnz(t) => format!("jnz L{t}"),
            Instr::Call(t, argc) => format!("call L{t} {argc}"),
            Instr::Ret => "ret".to_string(),
            Instr::Load(s) => format!("load {s}"),
            Instr::Store(s) => format!("store {s}"),
            Instr::Ld8 => "ld8".to_string(),
            Instr::St8 => "st8".to_string(),
            Instr::Print => "print".to_string(),
            Instr::PrintS => "prints".to_string(),
            Instr::LoadG(s) => format!("loadg {s}"),
            Instr::StoreG(s) => format!("storeg {s}"),
            Instr::RefLocal(s) => format!("refl {s}"),
            Instr::RefGlobal(s) => format!("refg {s}"),
            Instr::LoadRef => "loadr".to_string(),
            Instr::StoreRef => "storer".to_string(),
            Instr::Alloc => "alloc".to_string(),
            Instr::Free => "free".to_string(),
            Instr::HLoad8 => "hload8".to_string(),
            Instr::HStore8 => "hstore8".to_string(),
            Instr::HLoad64 => "hload64".to_string(),
            Instr::HStore64 => "hstore64".to_string(),
            Instr::HLen => "hlen".to_string(),
            Instr::GcCollect => "gccollect".to_string(),
            Instr::GcLive => "gclive".to_string(),
            Instr::Spawn(t, argc) => format!("spawn L{t} {argc}"),
            Instr::Join => "join".to_string(),
            Instr::Yield => "yield".to_string(),
            Instr::MutexNew => "mutexnew".to_string(),
            Instr::MutexLock => "mutexlock".to_string(),
            Instr::MutexUnlock => "mutexunlock".to_string(),
            Instr::HPrintS => "hprints".to_string(),
            Instr::HFromData => "hfromdata".to_string(),
            Instr::FileRead => "fileread".to_string(),
            Instr::FileWrite => "filewrite".to_string(),
        };
        let _ = writeln!(out, "    {line}");
    }

    // Handle trailing label if entry or jump points to code.len()
    for &lbl in &labels {
        if lbl >= program.code.len() {
            let _ = writeln!(out, "L{lbl}:");
        }
    }

    out
}
