# GcLive (`Instr::GcLive`)

Pushes the current count of live blocks (`Heap::stats().live_blocks as i64`) in the garbage-collected heap.

| Opcode | Mnemonic | Binary Operands | Stack Effect | Traps |
|---|---|---|---|---|
| `39` (`0x27`) | `gclive` | — | `-> count` | — |

## Example

```asm
.code
.entry main
main:
    push 8
    alloc
    gclive
    print       ; prints 1
    free
    halt
```
