# Jz (`Instr::Jz`)

Pops `cond` from the stack and [jumps](./Jmp.md) to `target` if `cond == 0`.

| Opcode | Mnemonic | Binary Operands | Stack Effect | Traps |
|---|---|---|---|---|
| `15` (`0x0f`) | `jz <label>` | `u32` (LE) | `cond ->` | `StackUnderflow`, `BadJump` |
