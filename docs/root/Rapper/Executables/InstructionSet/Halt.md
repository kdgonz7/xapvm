# Halt (`Instr::Halt`)

Halts the execution of the current thread. This instruction cleanly ends the VM's execution, ends the state, and prevents the execution of subsequent sections.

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
$ xap run programs/xasm/instr_examples/halt.xasm
>> Hello, world!This isn't supposed to print!
```
