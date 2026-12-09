# Jnz (`Instr::Jnz`)

Pops `cond` from the stack and [jumps](./Jmp.md) to `target` if `cond != 0`.

| Opcode | Mnemonic | Binary Operands | Stack Effect | Traps |
|---|---|---|---|---|
| `16` (`0x10`) | `jnz <label>` | `u32` (LE) | `cond ->` | `StackUnderflow`, `BadJump` |
