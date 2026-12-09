# Spawn (`Instr::Spawn`)

Pops `argc` arguments from the stack, spawns a new OS thread (`std::thread::spawn`) starting at instruction index `addr`, and pushes a unique thread identifier `tid` onto the caller's stack.

| Opcode | Mnemonic | Binary Operands | Stack Effect | Traps |
|---|---|---|---|---|
| `40` (`0x28`) | `spawn <label> <argc>` | `u32 addr` (LE), `u8 argc` | `a0..an -> tid` | `StackUnderflow`, `BadJump` |

## Semantics

- Checks `addr < code.len()` (`VmError::BadJump`) and `stack.len() >= argc as usize` (`VmError::StackUnderflow`).
- Pops the top `argc` values into the child thread's initial call frame `locals[0..argc]` (with `a0` at slot `0`), above a fresh root frame.
- Registers the child thread with `GcSync` **before** returning to the caller so any subsequent `GcCollect` sees the new thread as active immediately.
- When the spawned entry function executes `Ret` back to its root frame, the OS thread terminates and returns the popped `i64` to [`Join`](./Join.md).
- Any threads still running when the main thread finishes are joined automatically before `Vm::run` returns.

## Example

```asm
.code
.entry main
main:
    push 21
    spawn double 1
    join
    print       ; prints 42
    halt

double:
    load 0
    push 2
    mul
    ret
```
