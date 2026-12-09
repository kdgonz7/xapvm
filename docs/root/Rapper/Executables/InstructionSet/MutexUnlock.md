# MutexUnlock (`Instr::MutexUnlock`)

Pops a mutex identifier `mid` and releases the mutex, waking one waiting thread if any.

| Opcode | Mnemonic | Binary Operands | Stack Effect | Traps |
|---|---|---|---|---|
| `45` (`0x2d`) | `mutexunlock` | — | `mid ->` | `StackUnderflow`, `BadMutex` |

## Semantics

- Traps with `VmError::BadMutex` if `mid < 0` or `mid as usize >= shared.mutexes.len()`.

## Example

```asm
.code
.entry main
main:
    mutexnew
    dup
    mutexlock
    mutexunlock
    halt
```
