//! Stack-based virtual machine with 46 instructions, linear byte memory,
//! call frames, mark-and-sweep garbage collection, and OS threading.

pub mod bytecode;
pub mod disasm;
pub mod gc;

use std::collections::HashMap;
use std::fmt;
use std::io::Write;
use std::sync::atomic::{AtomicBool, AtomicI64, Ordering};
use std::sync::{Arc, Condvar, Mutex};
use std::thread;

pub use gc::{GcConfig, GcStats, Heap};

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
    /// Pop `size`, allocate GC heap block, push handle.
    Alloc,
    /// Pop `handle`, free GC heap block immediately.
    Free,
    /// Pop `offset`, pop `handle`, push zero-extended byte at `block[offset]`.
    HLoad8,
    /// Pop `val`, pop `offset`, pop `handle`, store `val as u8` at `block[offset]`.
    HStore8,
    /// Pop `offset`, pop `handle`, push little-endian `i64` at `block[offset..offset+8]`.
    HLoad64,
    /// Pop `val`, pop `offset`, pop `handle`, store little-endian `i64` at `block[offset..offset+8]`.
    HStore64,
    /// Pop `handle`, push byte length of the heap block.
    HLen,
    /// Trigger stop-the-world mark-and-sweep GC, push freed block count.
    GcCollect,
    /// Push current count of live heap blocks.
    GcLive,
    /// Pop `argc` arguments and spawn an OS thread at `addr`, pushing `tid`.
    Spawn(u32, u8),
    /// Pop `tid`, block until thread completes, push its return value.
    Join,
    /// Yield current OS thread and check GC safepoint.
    Yield,
    /// Create a new VM mutex and push `mid`.
    MutexNew,
    /// Pop `mid` and acquire the mutex.
    MutexLock,
    /// Pop `mid` and release the mutex.
    MutexUnlock,
    /// Pop `len`, `offset`, `handle`; print UTF-8 lossy slice `block[offset..offset+len]`.
    HPrintS,
    /// Pop `len`, `addr`; allocate GC heap block initialized with `memory[addr..addr+len]`.
    HFromData,
    /// Pop `path_handle`; read file contents into a new GC heap block (or push `0` on error).
    FileRead,
    /// Pop `data_handle`, `path_handle`; write `data` block to `path` (pushes `1` on ok, `0` on err).
    FileWrite,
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
    BadHeapHandle { pc: usize, handle: i64 },
    HeapOutOfBounds { pc: usize, offset: i64 },
    BadAllocSize { pc: usize, size: i64 },
    BadThread { pc: usize, tid: i64 },
    ThreadPanicked { pc: usize, tid: i64 },
    BadMutex { pc: usize, mid: i64 },
    Io(String),
}

impl fmt::Display for VmError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            VmError::StackUnderflow { pc } => write!(f, "stack underflow at pc={pc}"),
            VmError::DivByZero { pc } => write!(f, "division by zero at pc={pc}"),
            VmError::BadJump { pc, target } => write!(f, "bad jump target {target} at pc={pc}"),
            VmError::BadLocal { pc, slot } => {
                write!(f, "uninitialized local slot {slot} at pc={pc}")
            }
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
            VmError::BadHeapHandle { pc, handle } => {
                write!(f, "invalid or freed heap handle 0x{handle:016x} at pc={pc}")
            }
            VmError::HeapOutOfBounds { pc, offset } => {
                write!(f, "heap access out of bounds (offset={offset}) at pc={pc}")
            }
            VmError::BadAllocSize { pc, size } => {
                write!(f, "invalid allocation size {size} at pc={pc}")
            }
            VmError::BadThread { pc, tid } => write!(f, "invalid thread id {tid} at pc={pc}"),
            VmError::ThreadPanicked { pc, tid } => write!(f, "thread {tid} panicked at pc={pc}"),
            VmError::BadMutex { pc, mid } => write!(f, "invalid mutex id {mid} at pc={pc}"),
            VmError::Io(msg) => write!(f, "I/O error: {msg}"),
        }
    }
}

impl std::error::Error for VmError {}

#[derive(Debug)]
struct VmMutex {
    locked: Mutex<bool>,
    cv: Condvar,
}

impl VmMutex {
    fn new() -> Self {
        Self {
            locked: Mutex::new(false),
            cv: Condvar::new(),
        }
    }

    fn lock(&self) {
        let mut guard = self.locked.lock().unwrap();
        while *guard {
            guard = self.cv.wait(guard).unwrap();
        }
        *guard = true;
    }

    fn unlock(&self) {
        let mut guard = self.locked.lock().unwrap();
        *guard = false;
        self.cv.notify_one();
    }
}

#[derive(Debug, Default)]
struct StwState {
    active: usize,
    parked: usize,
    gc_requested: bool,
    parked_roots: HashMap<thread::ThreadId, Vec<i64>>,
}

#[derive(Debug, Default)]
struct GcSync {
    gc_requested: AtomicBool,
    stw_mu: Mutex<StwState>,
    stw_cv: Condvar,
}

impl GcSync {
    fn register_thread(&self) {
        let mut stw = self.stw_mu.lock().unwrap();
        stw.active += 1;
    }

    fn unregister_thread(&self) {
        let mut stw = self.stw_mu.lock().unwrap();
        let tid = thread::current().id();
        if stw.parked_roots.remove(&tid).is_some() {
            stw.parked -= 1;
        }
        stw.active -= 1;
        self.stw_cv.notify_all();
    }

    #[inline]
    fn safepoint(&self, roots_fn: impl FnOnce() -> Vec<i64>) {
        if !self.gc_requested.load(Ordering::Acquire) {
            return;
        }
        let roots = roots_fn();
        let tid = thread::current().id();
        let mut stw = self.stw_mu.lock().unwrap();
        if stw.gc_requested {
            stw.parked += 1;
            stw.parked_roots.insert(tid, roots);
            self.stw_cv.notify_all();
            while stw.gc_requested {
                stw = self.stw_cv.wait(stw).unwrap();
            }
            stw.parked_roots.remove(&tid);
            stw.parked -= 1;
        }
    }

    fn enter_parked(&self, roots: Vec<i64>) {
        let tid = thread::current().id();
        let mut stw = self.stw_mu.lock().unwrap();
        stw.parked += 1;
        stw.parked_roots.insert(tid, roots);
        self.stw_cv.notify_all();
    }

    fn leave_parked(&self) {
        let tid = thread::current().id();
        let mut stw = self.stw_mu.lock().unwrap();
        while stw.gc_requested {
            stw = self.stw_cv.wait(stw).unwrap();
        }
        stw.parked_roots.remove(&tid);
        stw.parked -= 1;
    }

    fn run_gc(&self, shared: &SharedState, caller_roots: Vec<i64>) -> usize {
        let tid = thread::current().id();
        let mut stw = self.stw_mu.lock().unwrap();
        // If another thread already initiated a STW GC, park at this safepoint
        // so it can finish rather than deadlocking waiting on a separate GC lock.
        if stw.gc_requested {
            stw.parked += 1;
            stw.parked_roots.insert(tid, caller_roots.clone());
            self.stw_cv.notify_all();
            while stw.gc_requested {
                stw = self.stw_cv.wait(stw).unwrap();
            }
            stw.parked_roots.remove(&tid);
            stw.parked -= 1;
        }
        stw.gc_requested = true;
        self.gc_requested.store(true, Ordering::Release);

        while stw.parked < stw.active.saturating_sub(1) {
            stw = self.stw_cv.wait(stw).unwrap();
        }

        let mut all_roots = caller_roots;
        for r in stw.parked_roots.values() {
            all_roots.extend_from_slice(r);
        }
        {
            let globals = shared.globals.lock().unwrap();
            all_roots.extend_from_slice(&globals);
        }

        let freed = {
            let mut heap = shared.heap.lock().unwrap();
            heap.collect(&all_roots)
        };

        stw.gc_requested = false;
        self.gc_requested.store(false, Ordering::Release);
        self.stw_cv.notify_all();
        freed
    }
}

struct ThreadGuard<'a>(&'a GcSync);
impl Drop for ThreadGuard<'_> {
    fn drop(&mut self) {
        self.0.unregister_thread();
    }
}

#[derive(Debug, Clone)]
struct Frame {
    ret_pc: usize,
    locals: Vec<i64>,
    stack_base: usize,
    is_root: bool,
}

impl Frame {
    fn root() -> Self {
        Self {
            ret_pc: 0,
            locals: Vec::new(),
            stack_base: 0,
            is_root: true,
        }
    }
}

#[derive(Debug)]
struct SharedState {
    program: Program,
    globals: Mutex<Vec<i64>>,
    memory: Mutex<Vec<u8>>,
    heap: Mutex<Heap>,
    mutexes: Mutex<Vec<Arc<VmMutex>>>,
    threads: Mutex<HashMap<i64, thread::JoinHandle<Result<i64, VmError>>>>,
    next_tid: AtomicI64,
    output: Mutex<Vec<u8>>,
    gc_sync: GcSync,
}

#[derive(Debug, Clone)]
struct ThreadState {
    pc: usize,
    stack: Vec<i64>,
    frames: Vec<Frame>,
}

impl ThreadState {
    fn pop(&mut self, pc: usize) -> Result<i64, VmError> {
        self.stack.pop().ok_or(VmError::StackUnderflow { pc })
    }

    fn collect_roots(&self) -> Vec<i64> {
        let mut roots = self.stack.clone();
        for f in &self.frames {
            roots.extend_from_slice(&f.locals);
        }
        roots
    }
}

fn check_target(program: &Program, pc: usize, target: u32) -> Result<usize, VmError> {
    let idx = target as usize;
    if idx >= program.code.len() {
        Err(VmError::BadJump { pc, target })
    } else {
        Ok(idx)
    }
}

fn run_thread(
    shared: &Arc<SharedState>,
    state: &mut ThreadState,
    is_spawned: bool,
) -> Result<i64, VmError> {
    if shared.program.code.is_empty() {
        return Ok(0);
    }

    if state.pc >= shared.program.code.len() {
        return Err(VmError::BadJump {
            pc: state.pc,
            target: state.pc as u32,
        });
    }

    let mut steps: u64 = 0;

    while state.pc < shared.program.code.len() {
        if steps & 63 == 0 {
            shared.gc_sync.safepoint(|| state.collect_roots());
        }
        steps = steps.wrapping_add(1);

        let pc = state.pc;
        let instr = shared.program.code[pc];
        state.pc += 1;

        match instr {
            Instr::Halt => return Ok(0),
            Instr::Push(v) => state.stack.push(v),
            Instr::Pop => {
                state.pop(pc)?;
            }
            Instr::Dup => {
                let v = *state.stack.last().ok_or(VmError::StackUnderflow { pc })?;
                state.stack.push(v);
            }
            Instr::Swap => {
                let b = state.pop(pc)?;
                let a = state.pop(pc)?;
                state.stack.push(b);
                state.stack.push(a);
            }
            Instr::Add => {
                let b = state.pop(pc)?;
                let a = state.pop(pc)?;
                state.stack.push(a.wrapping_add(b));
            }
            Instr::Sub => {
                let b = state.pop(pc)?;
                let a = state.pop(pc)?;
                state.stack.push(a.wrapping_sub(b));
            }
            Instr::Mul => {
                let b = state.pop(pc)?;
                let a = state.pop(pc)?;
                state.stack.push(a.wrapping_mul(b));
            }
            Instr::Div => {
                let b = state.pop(pc)?;
                let a = state.pop(pc)?;
                if b == 0 {
                    return Err(VmError::DivByZero { pc });
                }
                state.stack.push(a.wrapping_div(b));
            }
            Instr::Mod => {
                let b = state.pop(pc)?;
                let a = state.pop(pc)?;
                if b == 0 {
                    return Err(VmError::DivByZero { pc });
                }
                state.stack.push(a.wrapping_rem(b));
            }
            Instr::Eq => {
                let b = state.pop(pc)?;
                let a = state.pop(pc)?;
                state.stack.push(i64::from(a == b));
            }
            Instr::Lt => {
                let b = state.pop(pc)?;
                let a = state.pop(pc)?;
                state.stack.push(i64::from(a < b));
            }
            Instr::Gt => {
                let b = state.pop(pc)?;
                let a = state.pop(pc)?;
                state.stack.push(i64::from(a > b));
            }
            Instr::Not => {
                let a = state.pop(pc)?;
                state.stack.push(i64::from(a == 0));
            }
            Instr::Jmp(target) => {
                state.pc = check_target(&shared.program, pc, target)?;
            }
            Instr::Jz(target) => {
                let cond = state.pop(pc)?;
                if cond == 0 {
                    state.pc = check_target(&shared.program, pc, target)?;
                }
            }
            Instr::Jnz(target) => {
                let cond = state.pop(pc)?;
                if cond != 0 {
                    state.pc = check_target(&shared.program, pc, target)?;
                }
            }
            Instr::Call(target, argc) => {
                if state.frames.len() >= shared.program.max_call_depth as usize {
                    return Err(VmError::CallStackOverflow {
                        limit: shared.program.max_call_depth,
                    });
                }

                let target_pc = check_target(&shared.program, pc, target)?;
                let n = argc as usize;
                
                if state.stack.len() < n {
                    return Err(VmError::StackUnderflow { pc });
                }
                let split = state.stack.len() - n;
                let locals = state.stack.split_off(split);
                let frame = Frame {
                    ret_pc: state.pc,
                    locals,
                    stack_base: state.stack.len(),
                    is_root: false,
                };
                state.frames.push(frame);
                state.pc = target_pc;
            }
            Instr::Ret => {
                let is_root = state.frames.last().map(|f| f.is_root).unwrap_or(true);
                if is_root {
                    return Err(VmError::ReturnOutsideCall { pc });
                }
                let ret_val = state.pop(pc)?;
                let frame = state.frames.pop().unwrap();
                if is_spawned && state.frames.last().map(|f| f.is_root).unwrap_or(true) {
                    return Ok(ret_val);
                }
                state.stack.truncate(frame.stack_base);
                state.stack.push(ret_val);
                state.pc = frame.ret_pc;
            }
            Instr::Load(slot) => {
                let frame = state.frames.last().expect("root frame always present");
                let val = *frame
                    .locals
                    .get(slot as usize)
                    .ok_or(VmError::BadLocal { pc, slot })?;
                state.stack.push(val);
            }
            Instr::Store(slot) => {
                let val = state.pop(pc)?;
                let frame = state.frames.last_mut().expect("root frame always present");
                let idx = slot as usize;
                if idx >= frame.locals.len() {
                    frame.locals.resize(idx + 1, 0);
                }
                frame.locals[idx] = val;
            }
            Instr::Ld8 => {
                let addr = state.pop(pc)?;
                let mem = shared.memory.lock().unwrap();
                if addr < 0 || (addr as usize) >= mem.len() {
                    return Err(VmError::MemOutOfBounds { pc, addr });
                }
                state.stack.push(i64::from(mem[addr as usize]));
            }
            Instr::St8 => {
                let val = state.pop(pc)?;
                let addr = state.pop(pc)?;
                let mut mem = shared.memory.lock().unwrap();
                if addr < 0 || (addr as usize) >= mem.len() {
                    return Err(VmError::MemOutOfBounds { pc, addr });
                }
                mem[addr as usize] = val as u8;
            }
            Instr::Print => {
                let val = state.pop(pc)?;
                let mut out = shared.output.lock().unwrap();
                write!(out, "{val}").map_err(|e| VmError::Io(e.to_string()))?;
            }
            Instr::PrintS => {
                let len = state.pop(pc)?;
                let addr = state.pop(pc)?;
                let bytes = {
                    let mem = shared.memory.lock().unwrap();
                    if addr < 0 || len < 0 {
                        return Err(VmError::MemOutOfBounds { pc, addr });
                    }
                    let start = addr as usize;
                    let end = start
                        .checked_add(len as usize)
                        .ok_or(VmError::MemOutOfBounds { pc, addr })?;
                    if end > mem.len() {
                        return Err(VmError::MemOutOfBounds { pc, addr });
                    }
                    mem[start..end].to_vec()
                };
                let s = String::from_utf8_lossy(&bytes);
                let mut out = shared.output.lock().unwrap();
                out.write_all(s.as_bytes())
                    .map_err(|e| VmError::Io(e.to_string()))?;
            }
            Instr::LoadG(slot) => {
                let globals = shared.globals.lock().unwrap();
                let val = *globals
                    .get(slot as usize)
                    .ok_or(VmError::BadGlobal { pc, slot })?;
                state.stack.push(val);
            }
            Instr::StoreG(slot) => {
                let val = state.pop(pc)?;
                let mut globals = shared.globals.lock().unwrap();
                let idx = slot as usize;
                if idx >= globals.len() {
                    globals.resize(idx + 1, 0);
                }
                globals[idx] = val;
            }
            Instr::RefLocal(slot) => {
                let frame_idx = state.frames.len() - 1;
                let frame = &mut state.frames[frame_idx];
                let idx = slot as usize;
                if idx >= frame.locals.len() {
                    frame.locals.resize(idx + 1, 0);
                }
                let encoded = ((frame_idx as i64) << 16) | (slot as i64);
                state.stack.push(encoded);
            }
            Instr::RefGlobal(slot) => {
                let mut globals = shared.globals.lock().unwrap();
                let idx = slot as usize;
                if idx >= globals.len() {
                    globals.resize(idx + 1, 0);
                }
                state.stack.push(-(slot as i64) - 1);
            }
            Instr::LoadRef => {
                let r = state.pop(pc)?;
                let val = if r < 0 {
                    let idx = usize::try_from(-(r as i128) - 1)
                        .map_err(|_| VmError::BadRef { pc })?;
                    let globals = shared.globals.lock().unwrap();
                    *globals.get(idx).ok_or(VmError::BadRef { pc })?
                } else {
                    let frame_idx = (r >> 16) as usize;
                    let slot = (r & 0xFFFF) as usize;
                    *state
                        .frames
                        .get(frame_idx)
                        .and_then(|f| f.locals.get(slot))
                        .ok_or(VmError::BadRef { pc })?
                };
                state.stack.push(val);
            }
            Instr::StoreRef => {
                let val = state.pop(pc)?;
                let r = state.pop(pc)?;
                if r < 0 {
                    let idx = usize::try_from(-(r as i128) - 1)
                        .map_err(|_| VmError::BadRef { pc })?;
                    let mut globals = shared.globals.lock().unwrap();
                    let cell = globals.get_mut(idx).ok_or(VmError::BadRef { pc })?;
                    *cell = val;
                } else {
                    let frame_idx = (r >> 16) as usize;
                    let slot = (r & 0xFFFF) as usize;
                    let cell = state
                        .frames
                        .get_mut(frame_idx)
                        .and_then(|f| f.locals.get_mut(slot))
                        .ok_or(VmError::BadRef { pc })?;
                    *cell = val;
                }
            }
            Instr::Alloc => {
                let size = state.pop(pc)?;
                
                let size_usize = usize::try_from(size)
                    .map_err(|_| VmError::BadAllocSize { pc, size })?;
                
                shared.gc_sync.safepoint(|| state.collect_roots());
                
                let (handle, should_collect) = {
                    let mut heap = shared.heap.lock().unwrap();
                    let h = heap.alloc(size_usize);
                    (h, heap.should_collect())
                };

                // Push handle BEFORE auto-GC so it is rooted.
                state.stack.push(handle);
                if should_collect {
                    shared.gc_sync.run_gc(shared, state.collect_roots());
                }
            }
            Instr::Free => {
                let handle = state.pop(pc)?;
                let mut heap = shared.heap.lock().unwrap();
                if !heap.free(handle) {
                    return Err(VmError::BadHeapHandle { pc, handle });
                }
            }
            Instr::HLoad8 => {
                let offset = state.pop(pc)?;
                let handle = state.pop(pc)?;
                let heap = shared.heap.lock().unwrap();
                let block = heap
                    .get(handle)
                    .ok_or(VmError::BadHeapHandle { pc, handle })?;
                let off = usize::try_from(offset)
                    .ok()
                    .filter(|&o| o < block.len())
                    .ok_or(VmError::HeapOutOfBounds { pc, offset })?;
                state.stack.push(i64::from(block[off]));
            }
            Instr::HStore8 => {
                let val = state.pop(pc)?;
                let offset = state.pop(pc)?;
                let handle = state.pop(pc)?;
                let mut heap = shared.heap.lock().unwrap();
                let block = heap
                    .get_mut(handle)
                    .ok_or(VmError::BadHeapHandle { pc, handle })?;
                let off = usize::try_from(offset)
                    .ok()
                    .filter(|&o| o < block.len())
                    .ok_or(VmError::HeapOutOfBounds { pc, offset })?;
                block[off] = val as u8;
            }
            Instr::HLoad64 => {
                let offset = state.pop(pc)?;
                let handle = state.pop(pc)?;
                let heap = shared.heap.lock().unwrap();
                let block = heap
                    .get(handle)
                    .ok_or(VmError::BadHeapHandle { pc, handle })?;
                let off = usize::try_from(offset)
                    .ok()
                    .and_then(|o| o.checked_add(8).map(|end| (o, end)))
                    .filter(|&(_, end)| end <= block.len())
                    .ok_or(VmError::HeapOutOfBounds { pc, offset })?;
                let val = i64::from_le_bytes(block[off.0..off.1].try_into().unwrap());
                state.stack.push(val);
            }
            Instr::HStore64 => {
                let val = state.pop(pc)?;
                let offset = state.pop(pc)?;
                let handle = state.pop(pc)?;
                let mut heap = shared.heap.lock().unwrap();
                let block = heap
                    .get_mut(handle)
                    .ok_or(VmError::BadHeapHandle { pc, handle })?;
                let off = usize::try_from(offset)
                    .ok()
                    .and_then(|o| o.checked_add(8).map(|end| (o, end)))
                    .filter(|&(_, end)| end <= block.len())
                    .ok_or(VmError::HeapOutOfBounds { pc, offset })?;
                block[off.0..off.1].copy_from_slice(&val.to_le_bytes());
            }
            Instr::HLen => {
                let handle = state.pop(pc)?;
                let heap = shared.heap.lock().unwrap();
                let len = heap
                    .len(handle)
                    .ok_or(VmError::BadHeapHandle { pc, handle })?;
                state.stack.push(len as i64);
            }
            Instr::GcCollect => {
                let freed = shared.gc_sync.run_gc(shared, state.collect_roots());
                state.stack.push(freed as i64);
            }
            Instr::GcLive => {
                let heap = shared.heap.lock().unwrap();
                state.stack.push(heap.stats().live_blocks as i64);
            }
            Instr::Spawn(target, argc) => {
                let target_pc = check_target(&shared.program, pc, target)?;
                let n = argc as usize;
                if state.stack.len() < n {
                    return Err(VmError::StackUnderflow { pc });
                }
                let split = state.stack.len() - n;
                let args = state.stack.split_off(split);
                let tid = shared.next_tid.fetch_add(1, Ordering::Relaxed);

                // Register before spawning so any GC sees the child as active immediately.
                shared.gc_sync.register_thread();
                let child_shared = Arc::clone(shared);
                let mut child_state = ThreadState {
                    pc: target_pc,
                    stack: Vec::new(),
                    frames: vec![
                        Frame::root(),
                        Frame {
                            ret_pc: 0,
                            locals: args,
                            stack_base: 0,
                            is_root: false,
                        },
                    ],
                };

                let join_handle = thread::spawn(move || {
                    let _guard = ThreadGuard(&child_shared.gc_sync);
                    run_thread(&child_shared, &mut child_state, true)
                });

                shared.threads.lock().unwrap().insert(tid, join_handle);
                state.stack.push(tid);
            }
            Instr::Join => {
                let tid = state.pop(pc)?;
                let handle = shared
                    .threads
                    .lock()
                    .unwrap()
                    .remove(&tid)
                    .ok_or(VmError::BadThread { pc, tid })?;
                shared.gc_sync.enter_parked(state.collect_roots());
                let res = handle.join();
                shared.gc_sync.leave_parked();
                match res {
                    Ok(Ok(val)) => state.stack.push(val),
                    Ok(Err(e)) => return Err(e),
                    Err(_) => return Err(VmError::ThreadPanicked { pc, tid }),
                }
            }
            Instr::Yield => {
                shared.gc_sync.safepoint(|| state.collect_roots());
                thread::yield_now();
            }
            Instr::MutexNew => {
                let mut mutexes = shared.mutexes.lock().unwrap();
                let mid = mutexes.len() as i64;
                mutexes.push(Arc::new(VmMutex::new()));
                state.stack.push(mid);
            }
            Instr::MutexLock => {
                let mid = state.pop(pc)?;
                let m = {
                    let mutexes = shared.mutexes.lock().unwrap();
                    usize::try_from(mid)
                        .ok()
                        .and_then(|idx| mutexes.get(idx).cloned())
                        .ok_or(VmError::BadMutex { pc, mid })?
                };
                shared.gc_sync.enter_parked(state.collect_roots());
                m.lock();
                shared.gc_sync.leave_parked();
            }
            Instr::MutexUnlock => {
                let mid = state.pop(pc)?;
                let m = {
                    let mutexes = shared.mutexes.lock().unwrap();
                    usize::try_from(mid)
                        .ok()
                        .and_then(|idx| mutexes.get(idx).cloned())
                        .ok_or(VmError::BadMutex { pc, mid })?
                };
                m.unlock();
            }
            Instr::HPrintS => {
                let len = state.pop(pc)?;
                let offset = state.pop(pc)?;
                let handle = state.pop(pc)?;
                let bytes = {
                    let heap = shared.heap.lock().unwrap();
                    let block = heap
                        .get(handle)
                        .ok_or(VmError::BadHeapHandle { pc, handle })?;
                    if offset < 0 || len < 0 {
                        return Err(VmError::HeapOutOfBounds { pc, offset });
                    }
                    let start = offset as usize;
                    let end = start
                        .checked_add(len as usize)
                        .ok_or(VmError::HeapOutOfBounds { pc, offset })?;
                    if end > block.len() {
                        return Err(VmError::HeapOutOfBounds { pc, offset });
                    }
                    block[start..end].to_vec()
                };
                let s = String::from_utf8_lossy(&bytes);
                let mut out = shared.output.lock().unwrap();
                out.write_all(s.as_bytes())
                    .map_err(|e| VmError::Io(e.to_string()))?;
            }
            Instr::HFromData => {
                let len = state.pop(pc)?;
                let addr = state.pop(pc)?;
                let bytes = {
                    let mem = shared.memory.lock().unwrap();
                    if addr < 0 || len < 0 {
                        return Err(VmError::MemOutOfBounds { pc, addr });
                    }
                    let start = addr as usize;
                    let end = start
                        .checked_add(len as usize)
                        .ok_or(VmError::MemOutOfBounds { pc, addr })?;
                    if end > mem.len() {
                        return Err(VmError::MemOutOfBounds { pc, addr });
                    }
                    mem[start..end].to_vec()
                };
                shared.gc_sync.safepoint(|| state.collect_roots());
                let (handle, should_collect) = {
                    let mut heap = shared.heap.lock().unwrap();
                    let h = heap.alloc_from_bytes(bytes);
                    (h, heap.should_collect())
                };
                state.stack.push(handle);
                if should_collect {
                    shared.gc_sync.run_gc(shared, state.collect_roots());
                }
            }
            Instr::FileRead => {
                let path_handle = state.pop(pc)?;
                let path_bytes = {
                    let heap = shared.heap.lock().unwrap();
                    heap.get(path_handle)
                        .ok_or(VmError::BadHeapHandle {
                            pc,
                            handle: path_handle,
                        })?
                        .to_vec()
                };
                let Ok(path) = String::from_utf8(path_bytes) else {
                    state.stack.push(0);
                    continue;
                };
                shared.gc_sync.enter_parked(state.collect_roots());
                let read_res = std::fs::read(&path);
                shared.gc_sync.leave_parked();
                match read_res {
                    Ok(bytes) => {
                        let (handle, should_collect) = {
                            let mut heap = shared.heap.lock().unwrap();
                            let h = heap.alloc_from_bytes(bytes);
                            (h, heap.should_collect())
                        };
                        state.stack.push(handle);
                        if should_collect {
                            shared.gc_sync.run_gc(shared, state.collect_roots());
                        }
                    }
                    Err(_) => state.stack.push(0),
                }
            }
            Instr::FileWrite => {
                let data_handle = state.pop(pc)?;
                let path_handle = state.pop(pc)?;
                let (path_bytes, data_bytes) = {
                    let heap = shared.heap.lock().unwrap();
                    let p = heap
                        .get(path_handle)
                        .ok_or(VmError::BadHeapHandle {
                            pc,
                            handle: path_handle,
                        })?
                        .to_vec();
                    let d = heap
                        .get(data_handle)
                        .ok_or(VmError::BadHeapHandle {
                            pc,
                            handle: data_handle,
                        })?
                        .to_vec();
                    (p, d)
                };
                let Ok(path) = String::from_utf8(path_bytes) else {
                    state.stack.push(0);
                    continue;
                };
                shared.gc_sync.enter_parked(state.collect_roots());
                let ok = std::fs::write(&path, &data_bytes).is_ok();
                shared.gc_sync.leave_parked();
                state.stack.push(i64::from(ok));
            }
        }
    }
    Ok(0)
}

/// Execution state for a [`Program`].
#[derive(Debug)]
pub struct Vm {
    shared: Arc<SharedState>,
    main_thread: ThreadState,
}

impl Vm {
    /// Initialize a new VM for `program` with default [`GcConfig`].
    pub fn new(program: &Program) -> Self {
        Self::with_gc_config(program, GcConfig::default())
    }

    /// Initialize a new VM for `program` with a custom [`GcConfig`].
    pub fn with_gc_config(program: &Program, gc_config: GcConfig) -> Self {
        let mem_len = program.data.len().max(program.memory as usize);
        let mut memory = vec![0u8; mem_len];
        memory[..program.data.len()].copy_from_slice(&program.data);

        let shared = Arc::new(SharedState {
            program: program.clone(),
            globals: Mutex::new(Vec::new()),
            memory: Mutex::new(memory),
            heap: Mutex::new(Heap::new(gc_config)),
            mutexes: Mutex::new(Vec::new()),
            threads: Mutex::new(HashMap::new()),
            next_tid: AtomicI64::new(1),
            output: Mutex::new(Vec::new()),
            gc_sync: GcSync::default(),
        });

        let main_thread = ThreadState {
            pc: program.entry as usize,
            stack: Vec::new(),
            frames: vec![Frame::root()],
        };

        Self {
            shared,
            main_thread,
        }
    }

    /// Borrow the main thread's current value stack (useful for tests and inspection).
    pub fn stack(&self) -> &[i64] {
        &self.main_thread.stack
    }

    /// Snapshot current GC heap statistics.
    pub fn gc_stats(&self) -> GcStats {
        self.shared.heap.lock().unwrap().stats()
    }

    /// Run the program until `Halt` or end of code, writing output to `out`.
    pub fn run(&mut self, out: &mut impl Write) -> Result<(), VmError> {
        let res = {
            self.shared.gc_sync.register_thread();
            let _guard = ThreadGuard(&self.shared.gc_sync);
            run_thread(&self.shared, &mut self.main_thread, false)
        };

        // Ensure all background threads finish before flushing output or returning.
        let remaining: Vec<(i64, thread::JoinHandle<Result<i64, VmError>>)> =
            self.shared.threads.lock().unwrap().drain().collect();
        let mut bg_err = None;
        for (tid, h) in remaining {
            match h.join() {
                Ok(Ok(_)) => {}
                Ok(Err(e)) => {
                    if bg_err.is_none() {
                        bg_err = Some(e);
                    }
                }
                Err(_) => {
                    if bg_err.is_none() {
                        bg_err = Some(VmError::ThreadPanicked { pc: 0, tid });
                    }
                }
            }
        }

        let buf = std::mem::take(&mut *self.shared.output.lock().unwrap());
        out.write_all(&buf).map_err(|e| VmError::Io(e.to_string()))?;

        res?;
        if let Some(e) = bg_err {
            return Err(e);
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
        assert_eq!(*vm.shared.globals.lock().unwrap(), vec![15]);
        assert_eq!(vm.main_thread.frames[0].locals, vec![27]);
    }

    #[test]
    fn dangling_ref_returns_bad_ref() {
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

    #[test]
    fn heap_alloc_rw_free_and_gc_collect() {
        let code = vec![
            // Allocate 16 bytes, store 1234 at offset 0, read it back, drop handle, allocate garbage, collect
            Instr::Push(16),
            Instr::Alloc,
            Instr::Store(0), // local 0 = live_handle
            Instr::Load(0),
            Instr::Push(0),
            Instr::Push(1234),
            Instr::HStore64,
            Instr::Load(0),
            Instr::Push(0),
            Instr::HLoad64,
            Instr::Print,
            // Allocate unrooted block
            Instr::Push(8),
            Instr::Alloc,
            Instr::Pop,
            // GcCollect -> frees 1 unrooted block
            Instr::GcCollect,
            Instr::Print,
            // Explicit free of local 0
            Instr::Load(0),
            Instr::Free,
            Instr::GcLive,
            Instr::Print,
            Instr::Halt,
        ];
        let prog = Program::new(vec![], code, 0);
        let mut vm = Vm::new(&prog);
        let mut out = Vec::new();
        vm.run(&mut out).unwrap();
        assert_eq!(String::from_utf8(out).unwrap(), "123410");
        assert_eq!(vm.gc_stats().live_blocks, 0);

        // Use after free -> BadHeapHandle
        let bad_uaf = vec![
            Instr::Push(8),
            Instr::Alloc,
            Instr::Dup,
            Instr::Free,
            Instr::HLen,
        ];
        let mut vm2 = Vm::new(&Program::new(vec![], bad_uaf, 0));
        assert!(matches!(
            vm2.run(&mut Vec::new()),
            Err(VmError::BadHeapHandle { pc: 4, .. })
        ));
    }

    #[test]
    fn multithreaded_spawn_join_mutex_and_gc() {
        // global 0 = shared counter (0), global 1 = mutex id
        // worker(iters): loops iters times locking mutex, incrementing global 0, allocating & discarding temp block, yielding; returns 1
        let code = vec![
            // 0: init global 0 = 0, global 1 = MutexNew
            Instr::Push(0),
            Instr::StoreG(0),
            Instr::MutexNew,
            Instr::StoreG(1),
            // 4: spawn 2 workers each with 50 iterations
            Instr::Push(50),
            Instr::Spawn(17, 1),
            Instr::Store(0), // tid1
            Instr::Push(50),
            Instr::Spawn(17, 1),
            Instr::Store(1), // tid2
            // 10: trigger GC while workers run
            Instr::GcCollect,
            Instr::Pop,
            // 12: join both
            Instr::Load(0),
            Instr::Join,
            Instr::Pop,
            Instr::Load(1),
            Instr::Join,
            Instr::Pop, // wait: index 17! Let's check index carefully:
            // Let's push LoadG(0), Print, Halt -> worker starts at 21!
            Instr::LoadG(0),
            Instr::Print,
            Instr::Halt,
            // 21: worker(iters in local 0)
            Instr::Load(0), // loop_head = 21
            Instr::Jz(40),
            Instr::LoadG(1),
            Instr::MutexLock,
            Instr::LoadG(0),
            Instr::Push(1),
            Instr::Add,
            Instr::StoreG(0),
            Instr::LoadG(1),
            Instr::MutexUnlock,
            Instr::Push(16),
            Instr::Alloc,
            Instr::Pop,
            Instr::Yield,
            Instr::Load(0),
            Instr::Push(1),
            Instr::Sub,
            Instr::Store(0),
            Instr::Jmp(21),
            // 40: return 1
            Instr::Push(1),
            Instr::Ret,
        ];
        // Patch Spawn targets to 21
        let mut code = code;
        code[5] = Instr::Spawn(21, 1);
        code[8] = Instr::Spawn(21, 1);

        let prog = Program::new(vec![], code, 0);
        let mut vm = Vm::with_gc_config(&prog, GcConfig { auto_collect_threshold: 25 });
        let mut out = Vec::new();
        vm.run(&mut out).unwrap();
        assert_eq!(String::from_utf8(out).unwrap(), "100");
    }
}
