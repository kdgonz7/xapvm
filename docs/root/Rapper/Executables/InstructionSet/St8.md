# St8 (`Instr::St8`)

Pops `val`, then pops linear memory byte address `addr`, and writes `val as u8` into `memory[addr]`.

| Opcode | Mnemonic | Binary Operands | Stack Effect | Traps |
|---|---|---|---|---|
| `22` (`0x16`) | `st8` | — | `addr val ->` | `StackUnderflow`, `MemOutOfBounds` |

## Semantics

- Note pop order: `val` is popped first (top of stack), followed by `addr`.
- Traps with `VmError::MemOutOfBounds` if `addr < 0` or `addr as usize >= memory.len()`.

## Example

```asm
.code
.entry main
main:
    push 100
    push 65     ; 'A'
    st8
    push 100
    ld8
    print       ; prints 65
    halt
```
