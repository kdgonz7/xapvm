# Not (`Instr::Not`)

Pops `a` from the stack. If `a == 0`, pushes `1`; otherwise pushes `0`.

| Opcode | Mnemonic | Binary Operands | Stack Effect | Traps |
|---|---|---|---|---|
| `13` (`0x0d`) | `not` | — | `a -> 0\|1` | `StackUnderflow` |
