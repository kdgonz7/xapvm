# Ld8 (`Instr::Ld8`)

Pops a linear memory byte address `addr`, reads the single byte at `memory[addr]`, and pushes it zero-extended to `i64` (`0..=255`).

| Opcode | Mnemonic | Binary Operands | Stack Effect | Traps |
|---|---|---|---|---|
| `21` (`0x15`) | `ld8` | — | `addr -> byte` | `StackUnderflow`, `MemOutOfBounds` |

## Semantics

- Traps with `VmError::MemOutOfBounds` if `addr < 0` or `addr as usize >= memory.len()`.
- Linear memory size defaults to `65536` (`DEFAULT_MEM_SIZE`) unless configured via `.memory` or `#[memory(...)]`.

## Example

```asm
.data
msg: "ABC"

.code
.entry main
main:
    push msg
    ld8         ; pushes 65 ('A')
    print
    halt
```
