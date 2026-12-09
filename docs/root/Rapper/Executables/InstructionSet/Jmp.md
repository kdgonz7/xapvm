# Jmp (`Instr::Jmp`) 

Unconditional jump to supplied argument instruction index.

## Example

```asm
.code
.entry main
main:
    jmp xyz
    halt

xyz:
    push 7
    push 7
    add
    push 14
    eq
    ...
    halt
```
