//! Target-independent Intermediate Representation (IR).
//!
//! This module defines the contract between language frontends and code-generation
//! `Backend` implementations.

use std::collections::{HashMap, HashSet};

pub type LabelId = u32;
pub type StrId = u32;

/// Binary arithmetic and comparison operators shared by AST and IR.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum BinOp {
    Add,
    Sub,
    Mul,
    Div,
    Mod,
    Eq,
    Ne,
    Lt,
    Le,
    Gt,
    Ge,
}

/// Unary operators shared by AST and IR.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum UnOp {
    Neg,
    Not,
}

/// A single IR instruction.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Op {
    Const(i64),
    LoadLocal(u32),
    StoreLocal(u32),
    LoadGlobal(u32),
    StoreGlobal(u32),
    AddrOfLocal(u32),
    AddrOfGlobal(u32),
    LoadRef,
    StoreRef,
    Pop,
    Dup,
    Bin(BinOp),
    Un(UnOp),
    Label(LabelId),
    Jump(LabelId),
    JumpIfZero(LabelId),
    JumpIfNotZero(LabelId),
    Call { func: String, argc: u32 },
    /// Pops the return value and returns from the current function.
    Return,
    PrintInt,
    PrintStr(StrId),
    Halt,
    Alloc,
    Free,
    HLoad8,
    HStore8,
    HLoad64,
    HStore64,
    HLen,
    GcCollect,
    GcLive,
    Spawn { func: String, argc: u32 },
    Join,
    Yield,
    MutexNew,
    MutexLock,
    MutexUnlock,
    HPrintS,
    HFromData(StrId),
    FileRead,
    FileWrite,
}

/// A compiled IR function.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Function {
    pub name: String,
    pub params: u32,
    /// Total local slots including `params`.
    pub locals: u32,
    pub body: Vec<Op>,
}

/// A self-contained, target-independent IR module.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Module {
    pub strings: Vec<String>,
    pub functions: Vec<Function>,
    pub entry: String,
    /// Number of global variable slots used by the module.
    pub globals: u32,
    /// Optional 0-parameter initializer function run once before `entry`.
    pub init: Option<String>,
    /// Optional linear memory size hint in bytes.
    pub memory: Option<u32>,
    /// Optional maximum call stack depth hint in frames.
    pub max_call_depth: Option<u32>,
}

impl Module {
    /// Validate structural invariants of the IR module before code generation.
    pub fn validate(&self) -> Result<(), String> {
        let mut func_params: HashMap<&str, u32> = HashMap::new();
        for f in &self.functions {
            if f.params > f.locals {
                return Err(format!(
                    "function `{}` has params ({}) > locals ({})",
                    f.name, f.params, f.locals
                ));
            }
            if func_params.insert(f.name.as_str(), f.params).is_some() {
                return Err(format!("duplicate function `{}` in IR module", f.name));
            }
        }

        match func_params.get(self.entry.as_str()) {
            None => {
                return Err(format!("entry function `{}` not found", self.entry));
            }
            Some(&params) if params != 0 => {
                return Err(format!(
                    "entry function `{}` must take 0 parameters, takes {params}",
                    self.entry
                ));
            }
            _ => {}
        }

        if let Some(ref init_name) = self.init {
            match func_params.get(init_name.as_str()) {
                None => {
                    return Err(format!("init function `{init_name}` not found"));
                }
                Some(&params) if params != 0 => {
                    return Err(format!(
                        "init function `{init_name}` must take 0 parameters, takes {params}",
                    ));
                }
                _ => {}
            }
        }

        // Labels must be unique module-wide
        let mut defined_labels: HashSet<LabelId> = HashSet::new();
        for f in &self.functions {
            for op in &f.body {
                if let Op::Label(id) = *op {
                    if !defined_labels.insert(id) {
                        return Err(format!("duplicate label L{id} in IR module"));
                    }
                }
            }
        }

        let str_count = self.strings.len();
        for f in &self.functions {
            for op in &f.body {
                match op {
                    Op::LoadLocal(slot) | Op::StoreLocal(slot) | Op::AddrOfLocal(slot)
                        if *slot >= f.locals =>
                    {
                        return Err(format!(
                            "function `{}` accesses local slot {slot} >= locals ({})",
                            f.name, f.locals
                        ));
                    }
                    Op::LoadGlobal(slot) | Op::StoreGlobal(slot) | Op::AddrOfGlobal(slot)
                        if *slot >= self.globals =>
                    {
                        return Err(format!(
                            "function `{}` accesses global slot {slot} >= globals ({})",
                            f.name, self.globals
                        ));
                    }
                    Op::Jump(id) | Op::JumpIfZero(id) | Op::JumpIfNotZero(id)
                        if !defined_labels.contains(id) =>
                    {
                        return Err(format!(
                            "function `{}` jumps to undefined label L{id}",
                            f.name
                        ));
                    }
                    Op::Call { func, argc } | Op::Spawn { func, argc } => {
                        match func_params.get(func.as_str()) {
                            None => {
                                return Err(format!(
                                    "function `{}` references undefined function `{func}`",
                                    f.name
                                ));
                            }
                            Some(&expected) if expected != *argc => {
                                return Err(format!(
                                    "function `{}` passes {argc} arg(s) to `{func}`, expected {expected}",
                                    f.name
                                ));
                            }
                            _ => {}
                        }
                    }
                    Op::PrintStr(id) | Op::HFromData(id) if (*id as usize) >= str_count => {
                        return Err(format!(
                            "function `{}` references out-of-range StrId {id}",
                            f.name
                        ));
                    }
                    _ => {}
                }
            }
        }

        Ok(())
    }
}
