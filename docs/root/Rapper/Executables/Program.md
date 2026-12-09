# `Program`

```rust
/// A compiled VM program consisting of a data segment, instruction list,
/// entry point, and runtime limits.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Program {
    /// Initial bytes copied into linear memory starting at address 0.
    pub data: Vec<u8>,
    /// Sequence of VM instructions.
    pub code: Vec<Instr>,
    /// Starting instruction index.
    pub entry: u32,
    /// Configured linear memory size in bytes.
    pub memory: u32,
    /// Maximum call stack depth in frames.
    pub max_call_depth: u32,
}
```

The `Program` object is the lowest level construct within the overall Rapper pipeline, encapsulating a given program's memory, data, and code sequences. A program can configure a maximum call depth which sets a threshold on the max allowed function calls during a given execution sequence (assuming that Program is the target executable).

## Related Articles

+ [Instructions](./Executables/Instructions.md)

