//! Stack-based virtual machine with 25 instructions, linear byte memory,
//! and call frames for functions and recursion.

pub mod bytecode;
pub mod disasm;

use std::fmt;
use std::io::Write;

/// Default linear memory size in bytes.
pub const DEFAULT_MEM_SIZE: u32 = 65536;

/// Default maximum nested call depth before [`VmError::CallStackOverflow`].
pub const DEFAULT_CALL_DEPTH: u32 = 1024;

/// A single VM bytecode instruction.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Instr {
    /// Stop execution.
    Halt,
    /// Push a 64-bit signed integer onto the stack.
    Push(i64),
    /// Discard the top of the stack.
    Pop,
    /// Duplicate the top of the stack.
    Dup,
    /// Swap the top two stack elements.
    Swap,
    /// Pop `b`, pop `a`, push `a + b` (wrapping).
    Add,
    /// Pop `b`, pop `a`, push `a - b` (wrapping).
    Sub,
    /// Pop `b`, pop `a`, push `a * b` (wrapping).
    Mul,
    /// Pop `b`, pop `a`, push `a / b` (errors on `b == 0`).
    Div,
    /// Pop `b`, pop `a`, push `a % b` (errors on `b == 0`).
    Mod,
    /// Pop `b`, pop `a`, push `1` if `a == b` else `0`.
    Eq,
    /// Pop `b`, pop `a`, push `1` if `a < b` else `0`.
    Lt,
    /// Pop `b`, pop `a`, push `1` if `a > b` else `0`.
    Gt,
    /// Pop `a`, push `1` if `a == 0` else `0`.
    Not,
    /// Unconditional jump to instruction index.
    Jmp(u32),
    /// Pop condition; jump to instruction index if `cond == 0`.
    Jz(u32),
    /// Pop condition; jump to instruction index if `cond != 0`.
    Jnz(u32),
    /// Call function at instruction index `addr` with `argc` arguments.
    Call(u32, u8),
    /// Return from current call frame with top-of-stack value.
    Ret,
    /// Push local slot `slot` of the current frame.
    Load(u16),
    /// Pop value and store into local slot `slot` (grows locals if needed).
    Store(u16),
    /// Pop `addr`, push byte at `memory[addr]` zero-extended to `i64`.
    Ld8,
    /// Pop `val`, pop `addr`, store `val as u8` into `memory[addr]`.
    St8,
    /// Pop integer and write decimal representation to output.
    Print,
    /// Pop `len`, pop `addr`, write UTF-8 lossy slice `memory[addr..addr+len]`.
    PrintS,
    /// Push global slot `slot`.
    LoadG(u16),
    /// Pop value and store into global slot `slot` (grows globals if needed).
    StoreG(u16),
    /// Push a reference to local slot `slot` in the current call frame.
    RefLocal(u16),
    /// Push a reference to global slot `slot`.
    RefGlobal(u16),
    /// Pop a reference and push the referenced `i64` value.
    LoadRef,
    /// Pop value, pop reference, and store the value at the referenced slot.
    StoreRef,
}

/// A compiled VM program consisting of a data segment, instruction list,
/// entry point, and runtime limits.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Program {
    /// Initial bytes copied into linear memory starting at address 0.
    pub data: Vec<u8>,
    /// Sequence of VM instructions.
    pub code: Vec<Instr>,
    /// Starting instruction index.
    pub entry: u32,
    /// Configured linear memory size in bytes.
    pub memory: u32,
    /// Maximum call stack depth in frames.
    pub max_call_depth: u32,
}

impl Program {
    /// Create a new [`Program`] with default memory size and call depth.
    pub fn new(data: Vec<u8>, code: Vec<Instr>, entry: u32) -> Self {
        Self {
            data,
            code,
            entry,
            memory: DEFAULT_MEM_SIZE,
            max_call_depth: DEFAULT_CALL_DEPTH,
        }
    }
}

/// Errors produced during VM execution.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum VmError {
    StackUnderflow { pc: usize },
    DivByZero { pc: usize },
    BadJump { pc: usize, target: u32 },
    BadLocal { pc: usize, slot: u16 },
    BadGlobal { pc: usize, slot: u16 },
    BadRef { pc: usize },
    MemOutOfBounds { pc: usize, addr: i64 },
    CallStackOverflow { limit: u32 },
    ReturnOutsideCall { pc: usize },
    Io(String),
}

impl fmt::Display for VmError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            VmError::StackUnderflow { pc } => write!(f, "stack underflow at pc={pc}"),
            VmError::DivByZero { pc } => write!(f, "division by zero at pc={pc}"),
            VmError::BadJump { pc, target } => write!(f, "bad jump target {target} at pc={pc}"),
            VmError::BadLocal { pc, slot } => write!(f, "uninitialized local slot {slot} at pc={pc}"),
            VmError::BadGlobal { pc, slot } => {
                write!(f, "uninitialized global slot {slot} at pc={pc}")
            }
            VmError::BadRef { pc } => write!(f, "invalid or dangling reference at pc={pc}"),
            VmError::MemOutOfBounds { pc, addr } => {
                write!(f, "memory access out of bounds (addr={addr}) at pc={pc}")
            }
            VmError::CallStackOverflow { limit } => {
                write!(f, "call stack overflow (limit {limit})")
            }
            VmError::ReturnOutsideCall { pc } => write!(f, "return outside call frame at pc={pc}"),
            VmError::Io(msg) => write!(f, "I/O error: {msg}"),
        }
    }
}

impl std::error::Error for VmError {}

#[derive(Debug, Clone)]
struct Frame {
    ret_pc: usize,
    locals: Vec<i64>,
    stack_base: usize,
    is_root: bool,
}

/// Execution state for a [`Program`].
#[derive(Debug, Clone)]
pub struct Vm<'a> {
    program: &'a Program,
    pc: usize,
    stack: Vec<i64>,
    memory: Vec<u8>,
    frames: Vec<Frame>,
    globals: Vec<i64>,
}

impl<'a> Vm<'a> {
    /// Initialize a new VM for `program`.
    pub fn new(program: &'a Program) -> Self {
        let mem_len = program.data.len().max(program.memory as usize);
        let mut memory = vec![0u8; mem_len];
        memory[..program.data.len()].copy_from_slice(&program.data);

        let root = Frame {
            ret_pc: 0,
            locals: Vec::new(),
            stack_base: 0,
            is_root: true,
        };

        Self {
            program,
            pc: program.entry as usize,
            stack: Vec::new(),
            memory,
            frames: vec![root],
            globals: Vec::new(),
        }
    }

    /// Borrow the current value stack (useful for tests and inspection).
    pub fn stack(&self) -> &[i64] {
        &self.stack
    }

    /// Borrow linear memory.
    pub fn memory(&self) -> &[u8] {
        &self.memory
    }

    fn pop(&mut self, pc: usize) -> Result<i64, VmError> {
        self.stack.pop().ok_or(VmError::StackUnderflow { pc })
    }

    fn check_target(&self, pc: usize, target: u32) -> Result<usize, VmError> {
        let idx = target as usize;
        if idx >= self.program.code.len() {
            Err(VmError::BadJump { pc, target })
        } else {
            Ok(idx)
        }
    }

    /// Run the program until `Halt` or end of code, writing output to `out`.
    pub fn run(&mut self, out: &mut impl Write) -> Result<(), VmError> {
        if self.program.code.is_empty() {
            return Ok(());
        }
        if self.pc >= self.program.code.len() {
            return Err(VmError::BadJump {
                pc: self.pc,
                target: self.pc as u32,
            });
        }

        while self.pc < self.program.code.len() {
            let pc = self.pc;
            let instr = self.program.code[pc];
            self.pc += 1;

            match instr {
                Instr::Halt => break,
                Instr::Push(v) => self.stack.push(v),
                Instr::Pop => {
                    self.pop(pc)?;
                }
                Instr::Dup => {
                    let v = *self.stack.last().ok_or(VmError::StackUnderflow { pc })?;
                    self.stack.push(v);
                }
                Instr::Swap => {
                    let b = self.pop(pc)?;
                    let a = self.pop(pc)?;
                    self.stack.push(b);
                    self.stack.push(a);
                }
                Instr::Add => {
                    let b = self.pop(pc)?;
                    let a = self.pop(pc)?;
                    self.stack.push(a.wrapping_add(b));
                }
                Instr::Sub => {
                    let b = self.pop(pc)?;
                    let a = self.pop(pc)?;
                    self.stack.push(a.wrapping_sub(b));
                }
                Instr::Mul => {
                    let b = self.pop(pc)?;
                    let a = self.pop(pc)?;
                    self.stack.push(a.wrapping_mul(b));
                }
                Instr::Div => {
                    let b = self.pop(pc)?;
                    let a = self.pop(pc)?;
                    if b == 0 {
                        return Err(VmError::DivByZero { pc });
                    }
                    self.stack.push(a.wrapping_div(b));
                }
                Instr::Mod => {
                    let b = self.pop(pc)?;
                    let a = self.pop(pc)?;
                    if b == 0 {
                        return Err(VmError::DivByZero { pc });
                    }
                    self.stack.push(a.wrapping_rem(b));
                }
                Instr::Eq => {
                    let b = self.pop(pc)?;
                    let a = self.pop(pc)?;
                    self.stack.push(i64::from(a == b));
                }
                Instr::Lt => {
                    let b = self.pop(pc)?;
                    let a = self.pop(pc)?;
                    self.stack.push(i64::from(a < b));
                }
                Instr::Gt => {
                    let b = self.pop(pc)?;
                    let a = self.pop(pc)?;
                    self.stack.push(i64::from(a > b));
                }
                Instr::Not => {
                    let a = self.pop(pc)?;
                    self.stack.push(i64::from(a == 0));
                }
                Instr::Jmp(target) => {
                    self.pc = self.check_target(pc, target)?;
                }
                Instr::Jz(target) => {
                    let cond = self.pop(pc)?;
                    if cond == 0 {
                        self.pc = self.check_target(pc, target)?;
                    }
                }
                Instr::Jnz(target) => {
                    let cond = self.pop(pc)?;
                    if cond != 0 {
                        self.pc = self.check_target(pc, target)?;
                    }
                }
                Instr::Call(target, argc) => {
                    if self.frames.len() >= self.program.max_call_depth as usize {
                        return Err(VmError::CallStackOverflow {
                            limit: self.program.max_call_depth,
                        });
                    }
                    let target_pc = self.check_target(pc, target)?;
                    let n = argc as usize;
                    if self.stack.len() < n {
                        return Err(VmError::StackUnderflow { pc });
                    }
                    let split = self.stack.len() - n;
                    let locals = self.stack.split_off(split);
                    let frame = Frame {
                        ret_pc: self.pc,
                        locals,
                        stack_base: self.stack.len(),
                        is_root: false,
                    };
                    self.frames.push(frame);
                    self.pc = target_pc;
                }
                Instr::Ret => {
                    let is_root = self
                        .frames
                        .last()
                        .map(|f| f.is_root)
                        .unwrap_or(true);
                    if is_root {
                        return Err(VmError::ReturnOutsideCall { pc });
                    }
                    let ret_val = self.pop(pc)?;
                    let frame = self.frames.pop().unwrap();
                    self.stack.truncate(frame.stack_base);
                    self.stack.push(ret_val);
                    self.pc = frame.ret_pc;
                }
                Instr::Load(slot) => {
                    let frame = self.frames.last().expect("root frame always present");
                    let val = *frame
                        .locals
                        .get(slot as usize)
                        .ok_or(VmError::BadLocal { pc, slot })?;
                    self.stack.push(val);
                }
                Instr::Store(slot) => {
                    let val = self.pop(pc)?;
                    let frame = self.frames.last_mut().expect("root frame always present");
                    let idx = slot as usize;
                    if idx >= frame.locals.len() {
                        frame.locals.resize(idx + 1, 0);
                    }
                    frame.locals[idx] = val;
                }
                Instr::Ld8 => {
                    let addr = self.pop(pc)?;
                    if addr < 0 || (addr as usize) >= self.memory.len() {
                        return Err(VmError::MemOutOfBounds { pc, addr });
                    }
                    self.stack.push(i64::from(self.memory[addr as usize]));
                }
                Instr::St8 => {
                    let val = self.pop(pc)?;
                    let addr = self.pop(pc)?;
                    if addr < 0 || (addr as usize) >= self.memory.len() {
                        return Err(VmError::MemOutOfBounds { pc, addr });
                    }
                    self.memory[addr as usize] = val as u8;
                }
                Instr::Print => {
                    let val = self.pop(pc)?;
                    write!(out, "{val}").map_err(|e| VmError::Io(e.to_string()))?;
                }
                Instr::PrintS => {
                    let len = self.pop(pc)?;
                    let addr = self.pop(pc)?;
                    if addr < 0 || len < 0 {
                        return Err(VmError::MemOutOfBounds { pc, addr });
                    }
                    let start = addr as usize;
                    let end = start
                        .checked_add(len as usize)
                        .ok_or(VmError::MemOutOfBounds { pc, addr })?;
                    if end > self.memory.len() {
                        return Err(VmError::MemOutOfBounds { pc, addr });
                    }
                    let s = String::from_utf8_lossy(&self.memory[start..end]);
                    out.write_all(s.as_bytes())
                        .map_err(|e| VmError::Io(e.to_string()))?;
                }
                Instr::LoadG(slot) => {
                    let val = *self
                        .globals
                        .get(slot as usize)
                        .ok_or(VmError::BadGlobal { pc, slot })?;
                    self.stack.push(val);
                }
                Instr::StoreG(slot) => {
                    let val = self.pop(pc)?;
                    let idx = slot as usize;
                    if idx >= self.globals.len() {
                        self.globals.resize(idx + 1, 0);
                    }
                    self.globals[idx] = val;
                }
                Instr::RefLocal(slot) => {
                    let frame_idx = self.frames.len() - 1;
                    let frame = &mut self.frames[frame_idx];
                    let idx = slot as usize;
                    if idx >= frame.locals.len() {
                        frame.locals.resize(idx + 1, 0);
                    }
                    let encoded = ((frame_idx as i64) << 16) | (slot as i64);
                    self.stack.push(encoded);
                }
                Instr::RefGlobal(slot) => {
                    let idx = slot as usize;
                    if idx >= self.globals.len() {
                        self.globals.resize(idx + 1, 0);
                    }
                    self.stack.push(-(slot as i64) - 1);
                }
                Instr::LoadRef => {
                    let r = self.pop(pc)?;
                    let val = if r < 0 {
                        let idx = usize::try_from(-(r as i128) - 1)
                            .map_err(|_| VmError::BadRef { pc })?;
                        *self.globals.get(idx).ok_or(VmError::BadRef { pc })?
                    } else {
                        let frame_idx = (r >> 16) as usize;
                        let slot = (r & 0xFFFF) as usize;
                        *self
                            .frames
                            .get(frame_idx)
                            .and_then(|f| f.locals.get(slot))
                            .ok_or(VmError::BadRef { pc })?
                    };
                    self.stack.push(val);
                }
                Instr::StoreRef => {
                    let val = self.pop(pc)?;
                    let r = self.pop(pc)?;
                    if r < 0 {
                        let idx = usize::try_from(-(r as i128) - 1)
                            .map_err(|_| VmError::BadRef { pc })?;
                        let cell = self.globals.get_mut(idx).ok_or(VmError::BadRef { pc })?;
                        *cell = val;
                    } else {
                        let frame_idx = (r >> 16) as usize;
                        let slot = (r & 0xFFFF) as usize;
                        let cell = self
                            .frames
                            .get_mut(frame_idx)
                            .and_then(|f| f.locals.get_mut(slot))
                            .ok_or(VmError::BadRef { pc })?;
                        *cell = val;
                    }
                }
            }
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn arithmetic_and_comparisons() {
        let code = vec![
            Instr::Push(10),
            Instr::Push(3),
            Instr::Add,
            Instr::Push(2),
            Instr::Mul,
            Instr::Push(26),
            Instr::Eq,
            Instr::Dup,
            Instr::Print,
            Instr::Halt,
        ];
        let prog = Program::new(vec![], code, 0);
        let mut vm = Vm::new(&prog);
        let mut out = Vec::new();
        vm.run(&mut out).unwrap();
        assert_eq!(vm.stack(), &[1]);
        assert_eq!(String::from_utf8(out).unwrap(), "1");
    }

    #[test]
    fn div_by_zero_and_stack_underflow() {
        let div_prog = Program::new(vec![], vec![Instr::Push(4), Instr::Push(0), Instr::Div], 0);
        let mut vm = Vm::new(&div_prog);
        assert_eq!(vm.run(&mut Vec::new()), Err(VmError::DivByZero { pc: 2 }));

        let underflow_prog = Program::new(vec![], vec![Instr::Pop], 0);
        let mut vm2 = Vm::new(&underflow_prog);
        assert_eq!(
            vm2.run(&mut Vec::new()),
            Err(VmError::StackUnderflow { pc: 0 })
        );
    }

    #[test]
    fn call_and_ret_with_args() {
        let code = vec![
            Instr::Push(10),
            Instr::Push(3),
            Instr::Call(4, 2),
            Instr::Halt,
            Instr::Load(0),
            Instr::Load(1),
            Instr::Sub,
            Instr::Ret,
        ];
        let prog = Program::new(vec![], code, 0);
        let mut vm = Vm::new(&prog);
        vm.run(&mut Vec::new()).unwrap();
        assert_eq!(vm.stack(), &[7]);
    }

    #[test]
    fn ld8_st8_memory() {
        let code = vec![
            Instr::Push(100),
            Instr::Push(b'A' as i64),
            Instr::St8,
            Instr::Push(100),
            Instr::Ld8,
            Instr::Halt,
        ];
        let prog = Program::new(vec![], code, 0);
        let mut vm = Vm::new(&prog);
        vm.run(&mut Vec::new()).unwrap();
        assert_eq!(vm.stack(), &[b'A' as i64]);
    }

    #[test]
    fn globals_and_references() {
        // Store 10 in global 0, pass ref to global 0 and ref to local 0 to fn at pc 9
        let code = vec![
            Instr::Push(10),
            Instr::StoreG(0),
            Instr::Push(20),
            Instr::Store(0),
            Instr::RefGlobal(0),
            Instr::RefLocal(0),
            Instr::Call(9, 2),
            Instr::Pop,
            Instr::Halt,
            // fn(r0, r1): *r0 += 5; *r1 += 7; return *r0 + *r1
            Instr::Load(0),
            Instr::Load(0),
            Instr::LoadRef,
            Instr::Push(5),
            Instr::Add,
            Instr::StoreRef,
            Instr::Load(1),
            Instr::Load(1),
            Instr::LoadRef,
            Instr::Push(7),
            Instr::Add,
            Instr::StoreRef,
            Instr::LoadG(0),
            Instr::Load(0),
            Instr::Add,
            Instr::Ret,
        ];
        let prog = Program::new(vec![], code, 0);
        let mut vm = Vm::new(&prog);
        vm.run(&mut Vec::new()).unwrap();
        assert_eq!(vm.globals, vec![15]);
        assert_eq!(vm.frames[0].locals, vec![27]);
    }

    #[test]
    fn dangling_ref_returns_bad_ref() {
        // Call fn at pc 4 that returns RefLocal(0), then main tries LoadRef on it
        let code = vec![
            Instr::Call(3, 0),
            Instr::LoadRef,
            Instr::Halt,
            Instr::Push(42),
            Instr::Store(0),
            Instr::RefLocal(0),
            Instr::Ret,
        ];
        let prog = Program::new(vec![], code, 0);
        let mut vm = Vm::new(&prog);
        assert_eq!(vm.run(&mut Vec::new()), Err(VmError::BadRef { pc: 1 }));
    }
}
