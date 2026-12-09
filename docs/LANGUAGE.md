# Xap Language Reference

**Xap** (`.xap`) is a small imperative language compiling through top-of-file/function macros and built-in functions into `xapvm`'s target-independent IR.

## Lexical Structure

- **Comments**: `//` runs to the end of the line.
- **Identifiers**: `[A-Za-z_][A-Za-z0-9_]*`.
- **Keywords**: `fn`, `let`, `if`, `else`, `while`, `return`, `true`, `false`.
- **Integer literals**: signed 64-bit decimal integers (underscores allowed, e.g. `1_000`). `true` and `false` desugar to `1` and `0`.
- **String literals**: double-quoted strings with escapes `\n`, `\t`, `\r`, `\\`, `\"`, `\0`, and `\xHH`. Strings are valid as arguments to `print`, `println`, `assert`, and compile-time macros.
- **Macros**: `#[name]` or `#[name(arg1, arg2, ...)]`. `#[` is lexed as a single token and `]` closes the invocation. Macros are only permitted at the top of a file or directly above a `fn`.

## Grammar

```ebnf
source_file := item*
item        := attr | global_decl | fn_decl
attr        := "#[" IDENT ("(" args? ")")? "]"
global_decl := "let" IDENT "=" expr ";"
fn_decl     := "fn" IDENT "(" params? ")" block
params      := IDENT ("," IDENT)*

block       := "{" stmt* "}"
stmt        := "let" IDENT "=" expr ";"
             | IDENT "=" expr ";"
             | "if" expr block ("else" (block | if_stmt))?
             | "while" expr block
             | "return" expr? ";"
             | expr ";"

expr        := or_expr
or_expr     := and_expr ("||" and_expr)*
and_expr    := eq_expr ("&&" eq_expr)*
eq_expr     := cmp_expr (("==" | "!=") cmp_expr)*
cmp_expr    := add_expr (("<" | "<=" | ">" | ">=") add_expr)*
add_expr    := mul_expr (("+" | "-") mul_expr)*
mul_expr    := unary (("*" | "/" | "%") unary)*
unary       := ("-" | "!") unary | primary
primary     := INT
             | "true" | "false"
             | STR
             | IDENT
             | IDENT "(" args? ")"
             | "(" expr ")"
args        := expr ("," expr)* ","?
```

## Semantics

- **Entry point**: Defaults to `fn main()` (0 parameters), or whatever 0-parameter function is named by `#[entry(fname)]`.
- **Values**: All runtime values are 64-bit signed integers (`i64`). Zero is falsy; any non-zero value is truthy.
- **Variables, Globals & Constants**:
  - `#[const(NAME, expr)]` defines an `i64` constant at compile time.
  - Top-level `let g = expr;` declares a mutable global variable initialized in declaration order before the entry function runs, readable and writable from any function.
  - `let x = expr;` inside a function introduces a new local variable in the current block scope, shadowing any outer local, parameter, global, or constant with the same name.
  - `x = expr;` reassigns the nearest enclosing local variable, referenced parameter (mutating the caller's variable), or global variable (assigning to a constant is a compile error).
- **Parameters (Pass-by-Reference)**:
  - User function arguments are passed by reference: passing a local, global, or parameter variable forwards a reference so mutations inside the callee update the caller's variable (including transitively across nested calls).
  - Passing an rvalue expression (such as a literal, constant, or arithmetic expression) stores it into a caller temporary slot and passes a reference to that temporary.
- **Control Flow**:
  - `&&` and `||` short-circuit and always evaluate to `0` or `1`.
  - `if` / `else if` / `else` and `while` branch on truthiness (`!= 0`).
  - `return;` returns `0`. Functions that fall off the end implicitly return `0`.
- **Operators**:
  - Arithmetic: `+`, `-`, `*`, `/`, `%` (wrapping `i64`; `/` and `%` trap on division by zero).
  - Comparisons: `==`, `!=`, `<`, `<=`, `>`, `>=` yield `1` or `0`.
  - Unary: `-` (negation), `!` (logical not: `0 -> 1`, non-zero `-> 0`).

## Built-in Functions

Built-in functions cannot be redefined by user `fn` declarations:

- `print(args...)`: requires 1 or more arguments. String literals print as UTF-8 text; integer expressions print in decimal. Returns nothing (`0` if used in expression position).
- `println(args...)`: same as `print`, followed by `"\n"` (0 arguments prints just a newline).
- `assert(cond)` / `assert(cond, "msg")`:
  - Active only when `#[feature(asserts)]` is enabled at the top of the file; if false, prints `"assertion failed: <msg>\n"` (default `"<expr>"`) and halts.
  - Without `#[feature(asserts)]`, emits no code (does not evaluate `cond`) and produces a compiler warning on the first `assert` call.
- `max(a, b)` / `min(a, b)`: evaluate `a` and `b` exactly once and return the larger/smaller `i64`.
- **Garbage-Collected Heap (`gc.*`)**:
  - `gc.alloc(size)` -> allocates a zero-initialized, variable-sized heap block and returns a tagged handle (`i64`). Automatic mark-and-sweep collection runs when the allocation threshold is reached, and any 8-byte aligned handle stored inside a live block is traced transitively.
  - `gc.free(handle)` -> explicitly frees a block immediately (void).
  - `gc.read(handle, offset)` / `gc.write(handle, offset, val)` -> 64-bit little-endian `i64` load/store inside a block.
  - `gc.read8(handle, offset)` / `gc.write8(handle, offset, val)` -> single-byte load/store inside a block.
  - `gc.len(handle)` -> returns the byte length of the block.
  - `gc.collect()` -> triggers a stop-the-world mark-and-sweep collection across all active threads and globals, returning the number of freed blocks.
  - `gc.live()` -> returns the number of currently live heap blocks.
- **OS Threading & Synchronization (`thread.*`, `mutex.*`)**:
  - `thread.spawn(fn_name, args...)` -> spawns a real OS thread running `fn_name(args...)` and returns a `tid` handle (`args` are passed by value into the new thread's own frame).
  - `thread.join(tid)` -> blocks until thread `tid` finishes and returns its `i64` return value.
  - `thread.yield()` -> yields the OS thread and polls the GC safepoint.
  - `mutex.new()` -> creates a new mutex and returns its `mid`.
  - `mutex.lock(mid)` / `mutex.unlock(mid)` -> acquires/releases mutex `mid` (blocking safely while parked for GC).

### Adding a Built-in Function

1. Add the function name to `BUILTINS` in [crates/xap-lang/src/builtins.rs](../crates/xap-lang/src/builtins.rs) so `lower.rs` reserves it and routes calls to it.
2. Add a match arm in `lower_builtin` inside `crates/xap-lang/src/builtins.rs` emitting IR ops via `FnCtx` (use `ctx.alloc_temp()` if arguments must only be evaluated once, and respect `in_expr_pos` for void built-ins).
3. See [crates/xap-lang/src/lower.rs](../crates/xap-lang/src/lower.rs) where `Stmt::Expr(Expr::Call(...))` and `Expr::Call(...)` invoke `builtins::lower_builtin`.
