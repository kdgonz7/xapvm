# Add (`Instr::Add`)

Pops two `i64` numbers (`b`, then `a`) from the stack and pushes their wrapping sum `a.wrapping_add(b)`.

| Opcode | Mnemonic | Binary Operands | Stack Effect | Traps |
|---|---|---|---|---|
| `5` (`0x05`) | `add` | — | `a b -> a+b` | `StackUnderflow` |
