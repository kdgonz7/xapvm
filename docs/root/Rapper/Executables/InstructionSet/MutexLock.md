# MutexLock (`Instr::MutexLock`)

Pops a mutex identifier `mid` and blocks until the mutex is acquired.

| Opcode | Mnemonic | Binary Operands | Stack Effect | Traps |
|---|---|---|---|---|
| `44` (`0x2c`) | `mutexlock` | — | `mid ->` | `StackUnderflow`, `BadMutex` |

## Semantics

- Traps with `VmError::BadMutex` if `mid < 0` or `mid as usize >= shared.mutexes.len()`.
- Calls `gc_sync.enter_parked(...)` before waiting on the mutex's `Condvar`, and `gc_sync.leave_parked()` after acquiring it, preventing stop-the-world GC deadlocks when another thread holds the lock or triggers [`GcCollect`](./GcCollect.md).
- Locks are non-reentrant (`VmMutex` tracks a boolean `locked` state); locking an already-held mutex from the same thread will deadlock.

## Example

```asm
.code
.entry main
main:
    mutexnew
    store 0
    load 0
    mutexlock
    load 0
    mutexunlock
    halt
```
