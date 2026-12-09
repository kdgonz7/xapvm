# Join (`Instr::Join`)

Pops a thread identifier `tid`, blocks the current thread until the target OS thread exits, and pushes that thread's `i64` return value onto the stack.

| Opcode | Mnemonic | Binary Operands | Stack Effect | Traps |
|---|---|---|---|---|
| `41` (`0x29`) | `join` | — | `tid -> ret` | `StackUnderflow`, `BadThread`, `ThreadPanicked`, or child `VmError` |

## Semantics

- Removes `tid` from `shared.threads`; traps with `VmError::BadThread` if `tid` is unknown or already joined.
- Calls `gc_sync.enter_parked(...)` before blocking on `JoinHandle::join()`, and `gc_sync.leave_parked()` after, so an ongoing or incoming [`GcCollect`](./GcCollect.md) will never deadlock waiting on the blocked thread.
- Propagates any `VmError` returned by the child thread, or `VmError::ThreadPanicked` if the OS thread panicked.

## Example

```asm
.code
.entry main
main:
    push 10
    spawn worker 1
    join
    print       ; prints 15
    halt

worker:
    load 0
    push 5
    add
    ret
```
