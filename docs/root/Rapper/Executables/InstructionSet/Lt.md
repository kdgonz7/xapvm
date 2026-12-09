# Lt (`Instr::Lt`)

Pops `b`, then `a` from the stack. If `a < b`, pushes `1`; otherwise pushes `0`.

| Opcode | Mnemonic | Binary Operands | Stack Effect | Traps |
|---|---|---|---|---|
| `11` (`0x0b`) | `lt` | — | `a b -> 0\|1` | `StackUnderflow` |
