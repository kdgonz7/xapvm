# HLoad64 (`Instr::HLoad64`)

Pops `offset`, then pops `handle`, reads an 8-byte little-endian `i64` from `block[offset..offset + 8]`, and pushes it onto the stack.

| Opcode | Mnemonic | Binary Operands | Stack Effect | Traps |
|---|---|---|---|---|
| `35` (`0x23`) | `hload64` | — | `handle offset -> val` | `StackUnderflow`, `BadHeapHandle`, `HeapOutOfBounds` |

## Semantics

- Note pop order: `offset` is popped first (top of stack), followed by `handle`.
- Traps with `VmError::BadHeapHandle` if `handle` is invalid or freed, and `VmError::HeapOutOfBounds` if `offset < 0` or `offset + 8 > block.len()`.

## Example

```asm
.code
.entry main
main:
    push 8
    alloc
    dup
    push 0
    push 123456
    hstore64
    push 0
    hload64
    print       ; prints 123456
    halt
```
