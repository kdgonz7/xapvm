# Eq (`Instr::Eq`)

Pops `b`, then `a` from the stack. If `a == b`, pushes `1`; otherwise pushes `0`.

| Opcode | Mnemonic | Binary Operands | Stack Effect | Traps |
|---|---|---|---|---|
| `10` (`0x0a`) | `eq` | — | `a b -> 0\|1` | `StackUnderflow` |
