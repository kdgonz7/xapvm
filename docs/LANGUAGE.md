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
item        := attr | fn_decl
attr        := "#[" IDENT ("(" args? ")")? "]"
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
- **Variables & Constants**:
  - `#[const(NAME, expr)]` defines an `i64` constant at compile time.
  - `let x = expr;` introduces a new local variable in the current block scope, shadowing any outer local or constant with the same name.
  - `x = expr;` reassigns the nearest enclosing local variable `x` (assigning to a constant is a compile error).
  - Parameters occupy local slots `0..N` in declaration order.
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

### Adding a Built-in Function

1. Add the function name to `BUILTINS` in [src/lang/builtins.rs](../src/lang/builtins.rs) so `lower.rs` reserves it and routes calls to it.
2. Add a match arm in `lower_builtin` inside `src/lang/builtins.rs` emitting IR ops via `FnCtx` (use `ctx.alloc_temp()` if arguments must only be evaluated once, and respect `in_expr_pos` for void built-ins).
3. See [src/lang/lower.rs](../src/lang/lower.rs) where `Stmt::Expr(Expr::Call(...))` and `Expr::Call(...)` invoke `builtins::lower_builtin`.
