# Dup (`Instr::Dup`)

Duplicates the top of the stack without popping it.

| Opcode | Mnemonic | Binary Operands | Stack Effect | Traps |
|---|---|---|---|---|
| `3` (`0x03`) | `dup` | — | `v -> v v` | `StackUnderflow` |

Assume the stack is `[a]`. A duplication instruction yields a stack of:

```
[a, a]
```

## Example (*In practice*)

```asm
.data
stack_output: "Stack elements are identical!"
.code
.entry main
main:
    push 7
    dup
    eq
    jnz stack_elements_identical
    halt
stack_elements_identical:
    pushs stack_output
    prints
    halt
```
