# Swap (`Instr::Swap`)

Swaps the top two elements `a` and `b` on the stack (`b` is popped first, then `a`; `b` is pushed, then `a`).

| Opcode | Mnemonic | Binary Operands | Stack Effect | Traps |
|---|---|---|---|---|
| `4` (`0x04`) | `swap` | — | `a b -> b a` | `StackUnderflow` |

```asm
Stack before swap: [a, b]
Stack after swap: [b, a]
```
