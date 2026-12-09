# PrintS (`Instr::PrintS`)

Pops `len`, then pops `addr`, reads `memory[addr..addr + len]`, and writes the slice as UTF-8 (`String::from_utf8_lossy`) to the VM output buffer.

| Opcode | Mnemonic | Binary Operands | Stack Effect | Traps |
|---|---|---|---|---|
| `24` (`0x18`) | `prints` | — | `addr len ->` | `StackUnderflow`, `MemOutOfBounds`, `Io` |

## Semantics

- Note pop order: `len` is popped first (top of stack), followed by `addr`.
- Traps with `VmError::MemOutOfBounds` if `addr < 0`, `len < 0`, `addr + len` overflows `usize`, or `addr + len > memory.len()`.
- In `.xasm`, the `pushs <data_label>` pseudo-instruction expands to `push <addr>` followed by `push <len>`.

## Example

```asm
.data
msg: "Hello, world!\n"

.code
.entry main
main:
    pushs msg
    prints
    halt
```
