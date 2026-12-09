# Halt (`Instr::Halt`)

Halts the execution of the current thread. This instruction cleanly ends the thread's execution loop (on the main thread, joins any remaining background threads, flushes output, and ends the VM).

| Opcode | Mnemonic | Binary Operands | Stack Effect | Traps |
|---|---|---|---|---|
| `0` (`0x00`) | `halt` | — | `->` | — |

## Example (*In practice*)

```asm
.data
hello_world: "Hello, world!"
this_message: "This isn't supposed to print!"

.code
.entry main
main:
    pushs hello_world
    prints
    ; without `halt` here, the below section will run.
sub:
    pushs this_message
    prints
    halt
```

### Output (without `halt` in `main`)

```bash
$ xapvm run programs/xasm/instr_examples/halt.xasm
>> Hello, world!This isn't supposed to print!
```
