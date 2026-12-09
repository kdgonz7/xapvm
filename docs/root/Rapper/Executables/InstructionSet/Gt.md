# Gt (`Instr::Gt`)

Pops `b`, then `a` from the stack. If `a > b`, pushes `1`; otherwise pushes `0`.

| Opcode | Mnemonic | Binary Operands | Stack Effect | Traps |
|---|---|---|---|---|
| `12` (`0x0c`) | `gt` | — | `a b -> 0\|1` | `StackUnderflow` |
