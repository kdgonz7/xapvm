# Print (`Instr::Print`)

Pops an `i64` value from the stack and writes its base-10 decimal representation to the VM output buffer (without a trailing newline).

| Opcode | Mnemonic | Binary Operands | Stack Effect | Traps |
|---|---|---|---|---|
| `23` (`0x17`) | `print` | — | `val ->` | `StackUnderflow`, `Io` |

## Example

```asm
.code
.entry main
main:
    push 123
    print
    halt
```
