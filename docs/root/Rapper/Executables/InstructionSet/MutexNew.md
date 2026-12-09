# MutexNew (`Instr::MutexNew`)

Allocates a new VM mutex in `shared.mutexes` and pushes its integer handle `mid` onto the stack.

| Opcode | Mnemonic | Binary Operands | Stack Effect | Traps |
|---|---|---|---|---|
| `43` (`0x2b`) | `mutexnew` | — | `-> mid` | — |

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
