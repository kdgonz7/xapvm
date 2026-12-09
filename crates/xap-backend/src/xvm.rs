//! Backend targeting the `xapvm` binary [`Program`] representation.

use std::collections::HashMap;

use xap_ir::{self as ir, BinOp, LabelId, Op, UnOp};
use xap_vm::{bytecode, Instr, Program, DEFAULT_CALL_DEPTH, DEFAULT_MEM_SIZE};

use super::{Backend, GenError};

/// Code generator that lowers [`ir::Module`] to a [`vm::Program`].
#[derive(Debug, Default, Clone, Copy)]
pub struct XvmBackend;

impl XvmBackend {
    /// Generate a [`Program`] and encode it directly into `.xvm` bytes.
    pub fn to_bytes(&self, module: &ir::Module) -> Result<Vec<u8>, GenError> {
        let program = self.generate(module)?;
        Ok(bytecode::encode(&program))
    }
}

enum Fixup {
    Jump { instr_idx: usize, label: LabelId },
    Call { instr_idx: usize, func: String, argc: u8 },
    Spawn { instr_idx: usize, func: String, argc: u8 },
}

impl Backend for XvmBackend {
    type Output = Program;

    fn name(&self) -> &'static str {
        "xvm"
    }

    fn generate(&self, module: &ir::Module) -> Result<Program, GenError> {
        module.validate().map_err(GenError)?;

        // Build data segment and record (addr, len) per StrId.
        let mut data = Vec::new();
        let mut str_slices: Vec<(i64, i64)> = Vec::with_capacity(module.strings.len());
        for s in &module.strings {
            let addr = data.len() as i64;
            let bytes = s.as_bytes();
            let len = bytes.len() as i64;
            data.extend_from_slice(bytes);
            str_slices.push((addr, len));
        }

        // Prologue at index 0: [Call(init, 0), Pop,] Call(entry, 0), Halt
        let mut code: Vec<Instr> = Vec::new();
        let mut fixups: Vec<Fixup> = Vec::new();
        let mut func_addrs: HashMap<&str, u32> = HashMap::new();
        let mut label_addrs: HashMap<LabelId, u32> = HashMap::new();

        if let Some(ref init_fn) = module.init {
            fixups.push(Fixup::Call {
                instr_idx: code.len(),
                func: init_fn.clone(),
                argc: 0,
            });
            code.push(Instr::Call(0, 0));
            code.push(Instr::Pop);
        }

        fixups.push(Fixup::Call {
            instr_idx: code.len(),
            func: module.entry.clone(),
            argc: 0,
        });
        code.push(Instr::Call(0, 0));
        code.push(Instr::Halt);

        for func in &module.functions {
            let start = u32::try_from(code.len())
                .map_err(|_| GenError("program code exceeds u32::MAX".into()))?;
            func_addrs.insert(func.name.as_str(), start);

            for op in &func.body {
                match op {
                    Op::Const(v) => code.push(Instr::Push(*v)),
                    Op::LoadLocal(slot) => {
                        let slot = u16::try_from(*slot).map_err(|_| {
                            GenError(format!("local slot {slot} exceeds u16::MAX"))
                        })?;
                        code.push(Instr::Load(slot));
                    }
                    Op::StoreLocal(slot) => {
                        let slot = u16::try_from(*slot).map_err(|_| {
                            GenError(format!("local slot {slot} exceeds u16::MAX"))
                        })?;
                        code.push(Instr::Store(slot));
                    }
                    Op::LoadGlobal(slot) => {
                        let slot = u16::try_from(*slot).map_err(|_| {
                            GenError(format!("global slot {slot} exceeds u16::MAX"))
                        })?;
                        code.push(Instr::LoadG(slot));
                    }
                    Op::StoreGlobal(slot) => {
                        let slot = u16::try_from(*slot).map_err(|_| {
                            GenError(format!("global slot {slot} exceeds u16::MAX"))
                        })?;
                        code.push(Instr::StoreG(slot));
                    }
                    Op::AddrOfLocal(slot) => {
                        let slot = u16::try_from(*slot).map_err(|_| {
                            GenError(format!("local slot {slot} exceeds u16::MAX"))
                        })?;
                        code.push(Instr::RefLocal(slot));
                    }
                    Op::AddrOfGlobal(slot) => {
                        let slot = u16::try_from(*slot).map_err(|_| {
                            GenError(format!("global slot {slot} exceeds u16::MAX"))
                        })?;
                        code.push(Instr::RefGlobal(slot));
                    }
                    Op::LoadRef => code.push(Instr::LoadRef),
                    Op::StoreRef => code.push(Instr::StoreRef),
                    Op::Pop => code.push(Instr::Pop),
                    Op::Dup => code.push(Instr::Dup),
                    Op::Bin(bin) => match bin {
                        BinOp::Add => code.push(Instr::Add),
                        BinOp::Sub => code.push(Instr::Sub),
                        BinOp::Mul => code.push(Instr::Mul),
                        BinOp::Div => code.push(Instr::Div),
                        BinOp::Mod => code.push(Instr::Mod),
                        BinOp::Eq => code.push(Instr::Eq),
                        BinOp::Ne => {
                            code.push(Instr::Eq);
                            code.push(Instr::Not);
                        }
                        BinOp::Lt => code.push(Instr::Lt),
                        BinOp::Le => {
                            code.push(Instr::Gt);
                            code.push(Instr::Not);
                        }
                        BinOp::Gt => code.push(Instr::Gt),
                        BinOp::Ge => {
                            code.push(Instr::Lt);
                            code.push(Instr::Not);
                        }
                    },
                    Op::Un(un) => match un {
                        UnOp::Neg => {
                            code.push(Instr::Push(-1));
                            code.push(Instr::Mul);
                        }
                        UnOp::Not => code.push(Instr::Not),
                    },
                    Op::Label(id) => {
                        let pos = u32::try_from(code.len())
                            .map_err(|_| GenError("program code exceeds u32::MAX".into()))?;
                        label_addrs.insert(*id, pos);
                    }
                    Op::Jump(id) => {
                        fixups.push(Fixup::Jump {
                            instr_idx: code.len(),
                            label: *id,
                        });
                        code.push(Instr::Jmp(0));
                    }
                    Op::JumpIfZero(id) => {
                        fixups.push(Fixup::Jump {
                            instr_idx: code.len(),
                            label: *id,
                        });
                        code.push(Instr::Jz(0));
                    }
                    Op::JumpIfNotZero(id) => {
                        fixups.push(Fixup::Jump {
                            instr_idx: code.len(),
                            label: *id,
                        });
                        code.push(Instr::Jnz(0));
                    }
                    Op::Call { func: callee, argc } => {
                        let argc_u8 = u8::try_from(*argc).map_err(|_| {
                            GenError(format!("call to `{callee}` has {argc} args (max 255)"))
                        })?;
                        fixups.push(Fixup::Call {
                            instr_idx: code.len(),
                            func: callee.clone(),
                            argc: argc_u8,
                        });
                        code.push(Instr::Call(0, argc_u8));
                    }
                    Op::Return => code.push(Instr::Ret),
                    Op::PrintInt => code.push(Instr::Print),
                    Op::PrintStr(id) => {
                        let (addr, len) = str_slices[*id as usize];
                        code.push(Instr::Push(addr));
                        code.push(Instr::Push(len));
                        code.push(Instr::PrintS);
                    }
                    Op::Halt => code.push(Instr::Halt),
                    Op::Alloc => code.push(Instr::Alloc),
                    Op::Free => code.push(Instr::Free),
                    Op::HLoad8 => code.push(Instr::HLoad8),
                    Op::HStore8 => code.push(Instr::HStore8),
                    Op::HLoad64 => code.push(Instr::HLoad64),
                    Op::HStore64 => code.push(Instr::HStore64),
                    Op::HLen => code.push(Instr::HLen),
                    Op::GcCollect => code.push(Instr::GcCollect),
                    Op::GcLive => code.push(Instr::GcLive),
                    Op::Spawn { func: callee, argc } => {
                        let argc_u8 = u8::try_from(*argc).map_err(|_| {
                            GenError(format!("spawn `{callee}` has {argc} args (max 255)"))
                        })?;
                        fixups.push(Fixup::Spawn {
                            instr_idx: code.len(),
                            func: callee.clone(),
                            argc: argc_u8,
                        });
                        code.push(Instr::Spawn(0, argc_u8));
                    }
                    Op::Join => code.push(Instr::Join),
                    Op::Yield => code.push(Instr::Yield),
                    Op::MutexNew => code.push(Instr::MutexNew),
                    Op::MutexLock => code.push(Instr::MutexLock),
                    Op::MutexUnlock => code.push(Instr::MutexUnlock),
                    Op::HPrintS => code.push(Instr::HPrintS),
                    Op::HFromData(id) => {
                        let (addr, len) = str_slices[*id as usize];
                        code.push(Instr::Push(addr));
                        code.push(Instr::Push(len));
                        code.push(Instr::HFromData);
                    }
                    Op::FileRead => code.push(Instr::FileRead),
                    Op::FileWrite => code.push(Instr::FileWrite),
                }
            }
        }

        // Patch jump, call, and spawn fixups.
        for fix in fixups {
            match fix {
                Fixup::Jump { instr_idx, label } => {
                    let target = *label_addrs
                        .get(&label)
                        .ok_or_else(|| GenError(format!("unresolved label L{label}")))?;
                    match &mut code[instr_idx] {
                        Instr::Jmp(t) | Instr::Jz(t) | Instr::Jnz(t) => *t = target,
                        _ => unreachable!(),
                    }
                }
                Fixup::Call {
                    instr_idx,
                    func,
                    argc,
                } => {
                    let target = *func_addrs
                        .get(func.as_str())
                        .ok_or_else(|| GenError(format!("unresolved function `{func}`")))?;
                    code[instr_idx] = Instr::Call(target, argc);
                }
                Fixup::Spawn {
                    instr_idx,
                    func,
                    argc,
                } => {
                    let target = *func_addrs
                        .get(func.as_str())
                        .ok_or_else(|| GenError(format!("unresolved function `{func}`")))?;
                    code[instr_idx] = Instr::Spawn(target, argc);
                }
            }
        }

        Ok(Program {
            data,
            code,
            entry: 0,
            memory: module.memory.unwrap_or(DEFAULT_MEM_SIZE),
            max_call_depth: module.max_call_depth.unwrap_or(DEFAULT_CALL_DEPTH),
        })
    }
}
