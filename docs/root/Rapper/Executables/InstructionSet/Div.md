# Div (`Instr::Div`)

Pops two `i64` numbers (`b` first, then `a`) from the stack and pushes their signed wrapping quotient `a.wrapping_div(b)`.

| Opcode | Mnemonic | Binary Operands | Stack Effect | Traps |
|---|---|---|---|---|
| `8` (`0x08`) | `div` | — | `a b -> a/b` | `StackUnderflow`, `DivByZero` |

> [!NOTE]
> This instruction traps with `VmError::DivByZero` if `b == 0`. The VM state is safe and halts execution early to prevent further issues and memory violations.
