# LoadG (`Instr::LoadG`)

Pushes the `i64` value stored in global variable `slot` onto the stack.

| Opcode | Mnemonic | Binary Operands | Stack Effect | Traps |
|---|---|---|---|---|
| `25` (`0x19`) | `loadg <slot>` | `u16` (LE) | `-> val` | `BadGlobal` |

## Semantics

- Accesses `shared.globals[slot]` under the shared globals lock.
- Traps with `VmError::BadGlobal` if `slot as usize >= globals.len()`.

## Example

```asm
.code
.entry main
main:
    push 99
    storeg 0
    loadg 0
    print
    halt
```
