# FileWrite (`Instr::FileWrite`)

Pops `data_handle`, then `path_handle`, decodes `path_handle` as a UTF-8 file path, writes `data_handle`'s bytes to disk, and pushes `1` on success or `0` on failure.

| Opcode | Mnemonic | Binary Operands | Stack Effect | Traps |
|---|---|---|---|---|
| `49` (`0x31`) | `filewrite` | — | `path_handle data_handle -> ok` | `StackUnderflow`, `BadHeapHandle` |

## Semantics

- Note pop order: `data_handle` (top), then `path_handle`.
- Traps with `VmError::BadHeapHandle` if either handle is invalid or freed.
- Parks the current thread (`gc_sync.enter_parked(...)` / `leave_parked()`) around `std::fs::write`.

## Example

```asm
.data
path: "out.txt"
body: "saved\n"

.code
.entry main
main:
    pushs path
    hfromdata
    pushs body
    hfromdata
    filewrite
    print       ; prints 1 on success
    halt
```
