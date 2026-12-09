# Xap Programming Language + Garbage Collected Virtual Runtime

The Xap toolkit is a cumulative project including the Xap programming language, the Xap VM, and XASM assembly language.

## Xap

Xap is the flagship programming language that currently resides in the `xap-lang` crate. The language's grammar definition is as follows:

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

In addition to a comprehensive built-in function library (with function instructions handled in Rust and lowered through `/crates/xap-lang/src/lower.rs`), the Xap programming language implements *macros* that can modify compilation behaviors and provide opportunities for optimization through defining static compile-time constants. For more information on the Xap programming language methodologies and history, see the [Xap index.](./Xap/Index.md)

## XASM

XASM is a standardized extension of the LR assembly standard with useful features for low-level application development, including:

+ Code & Data Sections `.code`, `.entry main`
+ A modern instruction set similar to x86 or ARM.
+ Encoding/Decoding functionality to debug applications converted from Xap (see the Xap section for more information)

XASM was designed to provide a direct translation layer into the Xap VM IR format. This means that code compiled directly from other languages can be translated back into XASM from XVM or vice versa (through the XVM IR Translation layers).

For more information on XASM specifically, how to use the language effectively, and how to debug applications written in languages supporting the Xap VM runtime, see the [XASM index.](./XASM/Index.md)

## Backends & Code Generation

The Xap Rust implementation prioritizes extensibility over pure semantics or hardcoded generation. To learn more about how to compile a given language into Xap, or decode Xap into a usable text format (or other binary format), see the [Rapper index.](./Rapper)
