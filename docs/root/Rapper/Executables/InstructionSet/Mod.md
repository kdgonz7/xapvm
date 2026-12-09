# Mod (`Instr::Mod`)

Pops two `i64` numbers (`b` first, then `a`) from the stack and pushes the signed wrapping remainder `a.wrapping_rem(b)`.

| Opcode | Mnemonic | Binary Operands | Stack Effect | Traps |
|---|---|---|---|---|
| `9` (`0x09`) | `mod` | — | `a b -> a%b` | `StackUnderflow`, `DivByZero` |

> [!NOTE]
> Traps with `VmError::DivByZero` if `b == 0`.
