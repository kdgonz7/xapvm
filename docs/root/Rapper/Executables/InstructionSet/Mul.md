# Mul (`Instr::Mul`)

Pops two `i64` numbers (`b`, then `a`) from the stack and pushes their wrapping product `a.wrapping_mul(b)`.

| Opcode | Mnemonic | Binary Operands | Stack Effect | Traps |
|---|---|---|---|---|
| `7` (`0x07`) | `mul` | — | `a b -> a*b` | `StackUnderflow` |
