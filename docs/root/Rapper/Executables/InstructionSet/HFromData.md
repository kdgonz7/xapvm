# HFromData (`Instr::HFromData`)

Pops `len`, then `addr`, copies `memory[addr..addr + len]` from linear memory into a newly allocated GC heap block, and pushes the block's tagged handle.

| Opcode | Mnemonic | Binary Operands | Stack Effect | Traps |
|---|---|---|---|---|
| `47` (`0x2f`) | `hfromdata` | — | `addr len -> handle` | `StackUnderflow`, `MemOutOfBounds` |

## Semantics

- Traps with `VmError::MemOutOfBounds` if `addr < 0`, `len < 0`, `addr + len` overflows `usize`, or `addr + len > memory.len()`.
- Checks the GC safepoint before allocating, pushes `handle` onto the operand stack so it is immediately rooted, and triggers auto-GC if `auto_collect_threshold` is reached.

## Example

```asm
.data
greeting: "hello\n"

.code
.entry main
main:
    pushs greeting
    hfromdata
    push 0
    push 6
    hprints
    halt
```
