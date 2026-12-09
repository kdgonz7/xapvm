# StoreRef (`Instr::StoreRef`)

Pops `val`, then pops a reference `ref`, and writes `val` into the referenced local or global slot.

| Opcode | Mnemonic | Binary Operands | Stack Effect | Traps |
|---|---|---|---|---|
| `30` (`0x1e`) | `storer` | — | `ref val ->` | `StackUnderflow`, `BadRef` |

## Semantics

- Note pop order: `val` is popped first (top of stack), followed by `ref`.
- If `ref < 0`, writes `shared.globals[(-ref - 1) as usize]`.
- If `ref >= 0`, writes `frames[(ref >> 16) as usize].locals[(ref & 0xFFFF) as usize]`.
- Traps with `VmError::BadRef` if the target frame or slot is invalid or dangling.

## Example

```asm
.code
.entry main
main:
    push 1
    store 0
    refl 0
    push 99
    storer
    load 0
    print       ; prints 99
    halt
```
