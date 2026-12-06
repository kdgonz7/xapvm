//! Abstract Syntax Tree definitions for the Xap language.
//!
//! All fields are `pub` so custom [`crate::lang::Macro`] implementations can
//! inspect and transform programs directly.

use std::collections::BTreeMap;

pub use crate::ir::{BinOp, UnOp};

use super::Span;

/// An expression node.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Expr {
    Int(i64, Span),
    Str(String, Span),
    Var(String, Span),
    Bin(BinOp, Box<Expr>, Box<Expr>, Span),
    Un(UnOp, Box<Expr>, Span),
    And(Box<Expr>, Box<Expr>, Span),
    Or(Box<Expr>, Box<Expr>, Span),
    Call(String, Vec<Expr>, Span),
}

impl Expr {
    /// Return the source [`Span`] associated with this expression.
    pub fn span(&self) -> Span {
        match self {
            Expr::Int(_, s)
            | Expr::Str(_, s)
            | Expr::Var(_, s)
            | Expr::Bin(_, _, _, s)
            | Expr::Un(_, _, s)
            | Expr::And(_, _, s)
            | Expr::Or(_, _, s)
            | Expr::Call(_, _, s) => *s,
        }
    }
}

/// A statement node.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Stmt {
    Let(String, Expr, Span),
    Assign(String, Expr, Span),
    If(Expr, Vec<Stmt>, Vec<Stmt>, Span),
    While(Expr, Vec<Stmt>, Span),
    Return(Option<Expr>, Span),
    Expr(Expr, Span),
}

/// A top-level or function-attached `#[name(args)]` macro invocation.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MacroInvocation {
    pub name: String,
    pub args: Vec<Expr>,
    pub span: Span,
}

/// A top-level global variable declaration (`let name = expr;`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct GlobalDecl {
    pub name: String,
    pub init: Expr,
    pub span: Span,
    pub file: Option<String>,
}

/// A top-level function declaration.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FnDecl {
    pub name: String,
    pub params: Vec<String>,
    pub body: Vec<Stmt>,
    pub span: Span,
    pub file: Option<String>,
}

/// A top-level item inside a single [`SourceFile`].
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Item {
    Attr(MacroInvocation),
    Global(GlobalDecl),
    Fn(FnDecl),
}

/// Parsed items from one Xap source file before macro processing.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SourceFile {
    pub items: Vec<Item>,
}

/// Assembled program across the root file and any `#[include(...)]` files.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct Program {
    pub globals: Vec<GlobalDecl>,
    pub functions: Vec<FnDecl>,
    pub consts: BTreeMap<String, i64>,
}
