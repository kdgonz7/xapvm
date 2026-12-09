# HPrintS (`Instr::HPrintS`)

Pops `len`, then `offset`, then `handle`, reads `block[offset..offset + len]` from the GC heap block, and writes the slice as UTF-8 (`String::from_utf8_lossy`) to the VM output buffer.

| Opcode | Mnemonic | Binary Operands | Stack Effect | Traps |
|---|---|---|---|---|
| `46` (`0x2e`) | `hprints` | — | `handle offset len ->` | `StackUnderflow`, `BadHeapHandle`, `HeapOutOfBounds`, `Io` |

## Semantics

- Note pop order: `len` (top), then `offset`, then `handle`.
- Traps with `VmError::BadHeapHandle` if `handle` is invalid or freed, and `VmError::HeapOutOfBounds` if `offset < 0`, `len < 0`, `offset + len` overflows `usize`, or `offset + len > block.len()`.

## Example

```asm
.data
msg: "Heap text\n"

.code
.entry main
main:
    pushs msg
    hfromdata
    dup
    push 0
    swap
    hlen
    hprints
    free
    halt
```
