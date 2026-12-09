//! Demonstrates implementing `Backend` for an older, hypothetical bytecode
//! format (`LegacyV0Backend`) without modifying the Xap compiler or IR.
//!
//! Differences from V2 (`XvmBackend`):
//! - No `.data` segment: strings are embedded inline in `PRS <u32 len> <bytes...>`.
//! - No `Gt`, `Not`, or `Jnz` opcodes: lowered to combinations of `SWAP`, `LT`, `PUSH 0`, `EQ`, `JZ`.
//! - Jump and call targets are **byte offsets** into the bytecode stream rather than instruction indices.
//! - Ignores `module.memory` and `module.max_call_depth` hints because the legacy V0 format has no header limits.

use std::collections::HashMap;
use std::fmt::Write as _;

use xapvm::backend::{Backend, GenError, XvmBackend};
use xapvm::ir::{self, BinOp, LabelId, Op, UnOp};
use xapvm::lang::Compiler;
use xapvm::vm::Vm;

mod v0_op {
    pub const PUSH: u8 = 0x01;
    pub const POP: u8 = 0x02;
    pub const DUP: u8 = 0x03;
    pub const SWAP: u8 = 0x04;
    pub const ADD: u8 = 0x05;
    pub const SUB: u8 = 0x06;
    pub const MUL: u8 = 0x07;
    pub const DIV: u8 = 0x08;
    pub const MOD: u8 = 0x09;
    pub const EQ: u8 = 0x0A;
    pub const LT: u8 = 0x0B;
    pub const JZ: u8 = 0x0C;
    pub const JMP: u8 = 0x0D;
    pub const CALL: u8 = 0x0E;
    pub const RET: u8 = 0x0F;
    pub const LOAD: u8 = 0x10;
    pub const STORE: u8 = 0x11;
    pub const PRN: u8 = 0x12;
    pub const PRS: u8 = 0x13;
    pub const HALT: u8 = 0x14;
    pub const LOADG: u8 = 0x15;
    pub const STOREG: u8 = 0x16;
    pub const REFL: u8 = 0x17;
    pub const REFG: u8 = 0x18;
    pub const LOADR: u8 = 0x19;
    pub const STORER: u8 = 0x1A;
}

/// Context-independent code generator targeting the Legacy V0 byte stream format.
pub struct LegacyV0Backend;

enum V0Fixup {
    U32Jump { patch_at: usize, label: LabelId },
    Call { patch_at: usize, func: String },
}

impl LegacyV0Backend {
    fn emit_push(buf: &mut Vec<u8>, v: i64) {
        buf.push(v0_op::PUSH);
        buf.extend_from_slice(&v.to_le_bytes());
    }

    fn emit_not(buf: &mut Vec<u8>) {
        Self::emit_push(buf, 0);
        buf.push(v0_op::EQ);
    }
}

impl Backend for LegacyV0Backend {
    type Output = Vec<u8>;

    fn name(&self) -> &'static str {
        "legacy-v0"
    }

    fn generate(&self, module: &ir::Module) -> Result<Vec<u8>, GenError> {
        module.validate().map_err(GenError)?;

        let mut code = Vec::new();
        let mut fixups = Vec::new();
        let mut func_offsets: HashMap<&str, u32> = HashMap::new();
        let mut label_offsets: HashMap<LabelId, u32> = HashMap::new();

        // Entry stub at byte 0: [CALL init, 0; POP;] CALL entry, 0; HALT
        if let Some(ref init_fn) = module.init {
            code.push(v0_op::CALL);
            fixups.push(V0Fixup::Call {
                patch_at: code.len(),
                func: init_fn.clone(),
            });
            code.extend_from_slice(&0u32.to_le_bytes());
            code.push(0u8);
            code.push(v0_op::POP);
        }

        code.push(v0_op::CALL);
        fixups.push(V0Fixup::Call {
            patch_at: code.len(),
            func: module.entry.clone(),
        });
        code.extend_from_slice(&0u32.to_le_bytes());
        code.push(0u8); // argc = 0
        code.push(v0_op::HALT);

        for func in &module.functions {
            func_offsets.insert(func.name.as_str(), code.len() as u32);
            for op in &func.body {
                match op {
                    Op::Const(v) => Self::emit_push(&mut code, *v),
                    Op::LoadLocal(s) => {
                        let s = u16::try_from(*s).map_err(|_| GenError("slot overflow".into()))?;
                        code.push(v0_op::LOAD);
                        code.extend_from_slice(&s.to_le_bytes());
                    }
                    Op::StoreLocal(s) => {
                        let s = u16::try_from(*s).map_err(|_| GenError("slot overflow".into()))?;
                        code.push(v0_op::STORE);
                        code.extend_from_slice(&s.to_le_bytes());
                    }
                    Op::LoadGlobal(s) => {
                        let s = u16::try_from(*s).map_err(|_| GenError("slot overflow".into()))?;
                        code.push(v0_op::LOADG);
                        code.extend_from_slice(&s.to_le_bytes());
                    }
                    Op::StoreGlobal(s) => {
                        let s = u16::try_from(*s).map_err(|_| GenError("slot overflow".into()))?;
                        code.push(v0_op::STOREG);
                        code.extend_from_slice(&s.to_le_bytes());
                    }
                    Op::AddrOfLocal(s) => {
                        let s = u16::try_from(*s).map_err(|_| GenError("slot overflow".into()))?;
                        code.push(v0_op::REFL);
                        code.extend_from_slice(&s.to_le_bytes());
                    }
                    Op::AddrOfGlobal(s) => {
                        let s = u16::try_from(*s).map_err(|_| GenError("slot overflow".into()))?;
                        code.push(v0_op::REFG);
                        code.extend_from_slice(&s.to_le_bytes());
                    }
                    Op::LoadRef => code.push(v0_op::LOADR),
                    Op::StoreRef => code.push(v0_op::STORER),
                    Op::Pop => code.push(v0_op::POP),
                    Op::Dup => code.push(v0_op::DUP),
                    Op::Bin(b) => match b {
                        BinOp::Add => code.push(v0_op::ADD),
                        BinOp::Sub => code.push(v0_op::SUB),
                        BinOp::Mul => code.push(v0_op::MUL),
                        BinOp::Div => code.push(v0_op::DIV),
                        BinOp::Mod => code.push(v0_op::MOD),
                        BinOp::Eq => code.push(v0_op::EQ),
                        BinOp::Ne => {
                            code.push(v0_op::EQ);
                            Self::emit_not(&mut code);
                        }
                        BinOp::Lt => code.push(v0_op::LT),
                        BinOp::Le => {
                            // a <= b  <=>  !(b < a)
                            code.push(v0_op::SWAP);
                            code.push(v0_op::LT);
                            Self::emit_not(&mut code);
                        }
                        BinOp::Gt => {
                            // a > b  <=>  b < a
                            code.push(v0_op::SWAP);
                            code.push(v0_op::LT);
                        }
                        BinOp::Ge => {
                            // a >= b  <=>  !(a < b)
                            code.push(v0_op::LT);
                            Self::emit_not(&mut code);
                        }
                    },
                    Op::Un(u) => match u {
                        UnOp::Neg => {
                            Self::emit_push(&mut code, -1);
                            code.push(v0_op::MUL);
                        }
                        UnOp::Not => Self::emit_not(&mut code),
                    },
                    Op::Label(id) => {
                        label_offsets.insert(*id, code.len() as u32);
                    }
                    Op::Jump(id) => {
                        code.push(v0_op::JMP);
                        fixups.push(V0Fixup::U32Jump {
                            patch_at: code.len(),
                            label: *id,
                        });
                        code.extend_from_slice(&0u32.to_le_bytes());
                    }
                    Op::JumpIfZero(id) => {
                        code.push(v0_op::JZ);
                        fixups.push(V0Fixup::U32Jump {
                            patch_at: code.len(),
                            label: *id,
                        });
                        code.extend_from_slice(&0u32.to_le_bytes());
                    }
                    Op::JumpIfNotZero(id) => {
                        // JNZ(L) <=> PUSH 0, EQ, JZ(L)
                        Self::emit_not(&mut code);
                        code.push(v0_op::JZ);
                        fixups.push(V0Fixup::U32Jump {
                            patch_at: code.len(),
                            label: *id,
                        });
                        code.extend_from_slice(&0u32.to_le_bytes());
                    }
                    Op::Call { func: callee, argc } => {
                        let argc = u8::try_from(*argc).map_err(|_| GenError("argc overflow".into()))?;
                        code.push(v0_op::CALL);
                        fixups.push(V0Fixup::Call {
                            patch_at: code.len(),
                            func: callee.clone(),
                        });
                        code.extend_from_slice(&0u32.to_le_bytes());
                        code.push(argc);
                    }
                    Op::Return => code.push(v0_op::RET),
                    Op::PrintInt => code.push(v0_op::PRN),
                    Op::PrintStr(id) => {
                        let bytes = module.strings[*id as usize].as_bytes();
                        code.push(v0_op::PRS);
                        code.extend_from_slice(&(bytes.len() as u32).to_le_bytes());
                        code.extend_from_slice(bytes);
                    }
                    Op::Halt => code.push(v0_op::HALT),
                    Op::Alloc
                    | Op::Free
                    | Op::HLoad8
                    | Op::HStore8
                    | Op::HLoad64
                    | Op::HStore64
                    | Op::HLen
                    | Op::GcCollect
                    | Op::GcLive
                    | Op::Spawn { .. }
                    | Op::Join
                    | Op::Yield
                    | Op::MutexNew
                    | Op::MutexLock
                    | Op::MutexUnlock
                    | Op::HPrintS
                    | Op::HFromData(_)
                    | Op::FileRead
                    | Op::FileWrite => {
                        return Err(GenError(
                            "legacy-v0 does not support GC or threading ops".into(),
                        ));
                    }
                }
            }
        }

        for fix in fixups {
            match fix {
                V0Fixup::U32Jump { patch_at, label } => {
                    let target = label_offsets[&label];
                    code[patch_at..patch_at + 4].copy_from_slice(&target.to_le_bytes());
                }
                V0Fixup::Call { patch_at, func } => {
                    let target = func_offsets[func.as_str()];
                    code[patch_at..patch_at + 4].copy_from_slice(&target.to_le_bytes());
                }
            }
        }

        Ok(code)
    }
}

/// Small V0 byte-addressed interpreter (~80 lines) to verify [`LegacyV0Backend`].
fn run_v0(code: &[u8]) -> String {
    struct Frame {
        ret_pc: usize,
        locals: Vec<i64>,
        base: usize,
    }
    let read_u16 = |pc: &mut usize| -> u16 {
        let v = u16::from_le_bytes([code[*pc], code[*pc + 1]]);
        *pc += 2;
        v
    };
    let read_u32 = |pc: &mut usize| -> u32 {
        let v = u32::from_le_bytes([code[*pc], code[*pc + 1], code[*pc + 2], code[*pc + 3]]);
        *pc += 4;
        v
    };
    let read_i64 = |pc: &mut usize| -> i64 {
        let v = i64::from_le_bytes(code[*pc..*pc + 8].try_into().unwrap());
        *pc += 8;
        v
    };

    let mut pc = 0usize;
    let mut stack: Vec<i64> = Vec::new();
    let mut frames = vec![Frame { ret_pc: 0, locals: vec![], base: 0 }];
    let mut globals: Vec<i64> = Vec::new();
    let mut out = String::new();

    while pc < code.len() {
        let op = code[pc];
        pc += 1;
        match op {
            v0_op::PUSH => { let v = read_i64(&mut pc); stack.push(v); }
            v0_op::POP => { stack.pop().unwrap(); }
            v0_op::DUP => { stack.push(*stack.last().unwrap()); }
            v0_op::SWAP => { let b = stack.pop().unwrap(); let a = stack.pop().unwrap(); stack.push(b); stack.push(a); }
            v0_op::ADD => { let b = stack.pop().unwrap(); let a = stack.pop().unwrap(); stack.push(a.wrapping_add(b)); }
            v0_op::SUB => { let b = stack.pop().unwrap(); let a = stack.pop().unwrap(); stack.push(a.wrapping_sub(b)); }
            v0_op::MUL => { let b = stack.pop().unwrap(); let a = stack.pop().unwrap(); stack.push(a.wrapping_mul(b)); }
            v0_op::DIV => { let b = stack.pop().unwrap(); let a = stack.pop().unwrap(); stack.push(a.wrapping_div(b)); }
            v0_op::MOD => { let b = stack.pop().unwrap(); let a = stack.pop().unwrap(); stack.push(a.wrapping_rem(b)); }
            v0_op::EQ => { let b = stack.pop().unwrap(); let a = stack.pop().unwrap(); stack.push(i64::from(a == b)); }
            v0_op::LT => { let b = stack.pop().unwrap(); let a = stack.pop().unwrap(); stack.push(i64::from(a < b)); }
            v0_op::JZ => { let t = read_u32(&mut pc) as usize; if stack.pop().unwrap() == 0 { pc = t; } }
            v0_op::JMP => { pc = read_u32(&mut pc) as usize; }
            v0_op::CALL => {
                let t = read_u32(&mut pc) as usize;
                let argc = code[pc] as usize;
                pc += 1;
                let split = stack.len() - argc;
                let locals = stack.split_off(split);
                frames.push(Frame { ret_pc: pc, locals, base: stack.len() });
                pc = t;
            }
            v0_op::RET => {
                let v = stack.pop().unwrap();
                let f = frames.pop().unwrap();
                stack.truncate(f.base);
                stack.push(v);
                pc = f.ret_pc;
            }
            v0_op::LOAD => { let s = read_u16(&mut pc) as usize; stack.push(frames.last().unwrap().locals[s]); }
            v0_op::STORE => {
                let s = read_u16(&mut pc) as usize;
                let v = stack.pop().unwrap();
                let locs = &mut frames.last_mut().unwrap().locals;
                if s >= locs.len() { locs.resize(s + 1, 0); }
                locs[s] = v;
            }
            v0_op::PRN => { let _ = write!(out, "{}", stack.pop().unwrap()); }
            v0_op::PRS => {
                let len = read_u32(&mut pc) as usize;
                out.push_str(&String::from_utf8_lossy(&code[pc..pc + len]));
                pc += len;
            }
            v0_op::HALT => break,
            v0_op::LOADG => { let s = read_u16(&mut pc) as usize; stack.push(globals[s]); }
            v0_op::STOREG => {
                let s = read_u16(&mut pc) as usize;
                let v = stack.pop().unwrap();
                if s >= globals.len() { globals.resize(s + 1, 0); }
                globals[s] = v;
            }
            v0_op::REFL => {
                let s = read_u16(&mut pc) as usize;
                let fi = frames.len() - 1;
                if s >= frames[fi].locals.len() { frames[fi].locals.resize(s + 1, 0); }
                stack.push(((fi as i64) << 16) | (s as i64));
            }
            v0_op::REFG => {
                let s = read_u16(&mut pc) as usize;
                if s >= globals.len() { globals.resize(s + 1, 0); }
                stack.push(-(s as i64) - 1);
            }
            v0_op::LOADR => {
                let r = stack.pop().unwrap();
                let v = if r < 0 { globals[(-r - 1) as usize] } else { frames[(r >> 16) as usize].locals[(r & 0xFFFF) as usize] };
                stack.push(v);
            }
            v0_op::STORER => {
                let v = stack.pop().unwrap();
                let r = stack.pop().unwrap();
                if r < 0 { globals[(-r - 1) as usize] = v; } else { frames[(r >> 16) as usize].locals[(r & 0xFFFF) as usize] = v; }
            }
            other => panic!("unknown v0 opcode 0x{other:02x}"),
        }
    }
    out
}

fn main() {
    let src = r#"
        fn fact(n) {
            if n <= 1 { return 1; }
            return n * fact(n - 1);
        }

        fn main() {
            let i = 1;
            while i <= 6 {
                println("fact(", i, ") = ", fact(i));
                i = i + 1;
            }
            println("gt/ge/ne/or test: ", 5 > 2 || false, " ", 5 >= 5 && 3 != 4);
        }
    "#;

    let compiled = Compiler::new().compile(src).expect("compile failed");
    let module = &compiled.module;

    // 1. Run via modern XvmBackend + Vm
    let v2_prog = XvmBackend.generate(module).expect("v2 codegen failed");
    let mut v2_bytes = Vec::new();
    Vm::new(&v2_prog).run(&mut v2_bytes).expect("v2 vm failed");
    let v2_out = String::from_utf8(v2_bytes).unwrap();

    // 2. Run via LegacyV0Backend + V0 interpreter
    let v0_bytes = LegacyV0Backend.generate(module).expect("v0 codegen failed");
    let v0_out = run_v0(&v0_bytes);

    println!("=== V2 (XvmBackend) output ===\n{v2_out}");
    println!("=== V0 (LegacyV0Backend) output ===\n{v0_out}");
    assert_eq!(v2_out, v0_out, "V2 and V0 outputs diverged!");
    println!("Outputs match identically ({} bytes of V0 bytecode).", v0_bytes.len());
}
