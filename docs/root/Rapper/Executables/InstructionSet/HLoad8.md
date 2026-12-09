# HLoad8 (`Instr::HLoad8`)

Pops `offset`, then pops `handle`, reads the single byte at `block[offset]` inside the GC heap block, and pushes it zero-extended to `i64`.

| Opcode | Mnemonic | Binary Operands | Stack Effect | Traps |
|---|---|---|---|---|
| `33` (`0x21`) | `hload8` | — | `handle offset -> byte` | `StackUnderflow`, `BadHeapHandle`, `HeapOutOfBounds` |

## Semantics

- Note pop order: `offset` is popped first (top of stack), followed by `handle`.
- Traps with `VmError::BadHeapHandle` if `handle` is invalid or freed, and `VmError::HeapOutOfBounds` if `offset < 0` or `offset as usize >= block.len()`.

## Example

```asm
.code
.entry main
main:
    push 4
    alloc
    store 0
    load 0
    push 2
    push 65
    hstore8
    load 0
    push 2
    hload8
    print       ; prints 65
    halt
```
