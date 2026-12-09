# Free (`Instr::Free`)

Pops `handle` and immediately frees the corresponding GC heap block without waiting for a mark-and-sweep cycle.

| Opcode | Mnemonic | Binary Operands | Stack Effect | Traps |
|---|---|---|---|---|
| `32` (`0x20`) | `free` | — | `handle ->` | `StackUnderflow`, `BadHeapHandle` |

## Semantics

- Traps with `VmError::BadHeapHandle` if `handle` does not match `HEAP_TAG` or refers to a block that was already freed or swept.
- Any subsequent [`HLoad8`](./HLoad8.md), [`HStore8`](./HStore8.md), [`HLoad64`](./HLoad64.md), [`HStore64`](./HStore64.md), [`HLen`](./HLen.md), or `Free` on the freed handle traps with `VmError::BadHeapHandle`.

## Example

```asm
.code
.entry main
main:
    push 8
    alloc
    free
    gclive
    print       ; prints 0
    halt
```
