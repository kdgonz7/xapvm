# HStore64 (`Instr::HStore64`)

Pops `val`, then `offset`, then `handle`, and writes `val` as an 8-byte little-endian `i64` into `block[offset..offset + 8]` inside the GC heap block.

| Opcode | Mnemonic | Binary Operands | Stack Effect | Traps |
|---|---|---|---|---|
| `36` (`0x24`) | `hstore64` | — | `handle offset val ->` | `StackUnderflow`, `BadHeapHandle`, `HeapOutOfBounds` |

## Semantics

- Note pop order: `val` (top), then `offset`, then `handle`.
- Storing a handle at an **8-byte aligned** offset (`offset % 8 == 0`) allows [`GcCollect`](./GcCollect.md) to trace the nested block transitively during mark-and-sweep.
- Traps with `VmError::BadHeapHandle` if `handle` is invalid or freed, and `VmError::HeapOutOfBounds` if `offset < 0` or `offset + 8 > block.len()`.

## Example

```asm
.code
.entry main
main:
    push 16
    alloc
    store 0
    load 0
    push 8
    push 777
    hstore64
    load 0
    push 8
    hload64
    print       ; prints 777
    halt
```
