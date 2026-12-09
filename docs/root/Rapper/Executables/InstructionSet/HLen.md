# HLen (`Instr::HLen`)

Pops `handle` and pushes the byte length (`len() as i64`) of the referenced GC heap block.

| Opcode | Mnemonic | Binary Operands | Stack Effect | Traps |
|---|---|---|---|---|
| `37` (`0x25`) | `hlen` | — | `handle -> len` | `StackUnderflow`, `BadHeapHandle` |

## Semantics

- Traps with `VmError::BadHeapHandle` if `handle` is invalid or has already been freed/swept.

## Example

```asm
.code
.entry main
main:
    push 24
    alloc
    hlen
    print       ; prints 24
    halt
```
