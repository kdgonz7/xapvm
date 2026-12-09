# FileRead (`Instr::FileRead`)

Pops `path_handle`, decodes that GC heap block's bytes as a UTF-8 file path, reads the file from disk, allocates a new GC heap block with its contents, and pushes the resulting handle (or `0` on I/O or UTF-8 error).

| Opcode | Mnemonic | Binary Operands | Stack Effect | Traps |
|---|---|---|---|---|
| `48` (`0x30`) | `fileread` | — | `path_handle -> data_handle \| 0` | `StackUnderflow`, `BadHeapHandle` |

## Semantics

- Traps with `VmError::BadHeapHandle` if `path_handle` is invalid or freed.
- Parks the current thread (`gc_sync.enter_parked(...)` / `leave_parked()`) around `std::fs::read` so concurrent threads can run stop-the-world GC without waiting on disk I/O.
- Triggers auto-GC after pushing `data_handle` if `auto_collect_threshold` is reached.

## Example

```asm
.data
path: "config.ini"

.code
.entry main
main:
    pushs path
    hfromdata
    fileread
    print
    halt
```
