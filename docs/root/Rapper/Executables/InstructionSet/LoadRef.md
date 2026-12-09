# LoadRef (`Instr::LoadRef`)

Pops a reference `ref` created by [`RefLocal`](./RefLocal.md) or [`RefGlobal`](./RefGlobal.md) and pushes the `i64` value stored at the referenced local or global slot.

| Opcode | Mnemonic | Binary Operands | Stack Effect | Traps |
|---|---|---|---|---|
| `29` (`0x1d`) | `loadr` | — | `ref -> val` | `StackUnderflow`, `BadRef` |

## Semantics

- If `ref < 0`, reads `shared.globals[(-ref - 1) as usize]`.
- If `ref >= 0`, reads `frames[(ref >> 16) as usize].locals[(ref & 0xFFFF) as usize]`.
- Traps with `VmError::BadRef` if the target frame or slot no longer exists or is out of bounds.

## Example

```asm
.code
.entry main
main:
    push 77
    store 0
    refl 0
    loadr
    print
    halt
```
