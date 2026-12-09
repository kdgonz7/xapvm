# Sub (`Instr::Sub`)

Pops two `i64` numbers (`b` first, then `a`) from the stack and pushes their wrapping difference `a.wrapping_sub(b)`.

| Opcode | Mnemonic | Binary Operands | Stack Effect | Traps |
|---|---|---|---|---|
| `6` (`0x06`) | `sub` | — | `a b -> a-b` | `StackUnderflow` |
