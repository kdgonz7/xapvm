# HStore8 (`Instr::HStore8`)

Pops `val`, then `offset`, then `handle`, and writes `val as u8` into `block[offset]` inside the GC heap block.

| Opcode | Mnemonic | Binary Operands | Stack Effect | Traps |
|---|---|---|---|---|
| `34` (`0x22`) | `hstore8` | — | `handle offset val ->` | `StackUnderflow`, `BadHeapHandle`, `HeapOutOfBounds` |

## Semantics

- Note pop order: `val` (top), then `offset`, then `handle`.
- Traps with `VmError::BadHeapHandle` if `handle` is invalid or freed, and `VmError::HeapOutOfBounds` if `offset < 0` or `offset as usize >= block.len()`.

## Example

```asm
.code
.entry main
main:
    push 8
    alloc
    dup
    push 0
    push 90
    hstore8
    push 0
    hload8
    print       ; prints 90
    halt
```
