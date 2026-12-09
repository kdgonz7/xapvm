# Push (`Instr::Push`)

Pushes a 64-bit signed integer (`i64`) onto the stack. This is a fundamental instruction used in mathematics, exploring inputs, and algorithm development. In `.xasm`, `push <data_label>` pushes the byte address of that `.data` entry.

| Opcode | Mnemonic | Binary Operands | Stack Effect | Traps |
|---|---|---|---|---|
| `1` (`0x01`) | `push <i64 \| data_label>` | `i64` (LE) | `-> v` | — |

Assume that an application wants to find out if two numbers `a` and `b` are equal. A basic logical flow follows:

```text
Program Init:
    Push a into stack
    Push b into stack
    Run equality check (yield `1` or `0` on top of stack -- pops a and b)
    Jump X if 1 TRUE
    Jump Y if 0 FALSE
```

## Example (*In practice*)

```asm
.data
should_print: "(7+8) == 15 is true!"
should_not_print: "(7+8) == 15 is not true!"

.code
.entry main
main:
    push 7
    push 8
    add
    push 15
    eq
        jnz push_addition_works
        jz push_addition_fails
    halt
push_addition_fails:
    pushs should_not_print
    prints
    halt
push_addition_works:
    pushs should_print
    prints
    halt
```
