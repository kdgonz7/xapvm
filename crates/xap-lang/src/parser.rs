//! Recursive-descent parser for Xap.

use super::ast::{BinOp, Expr, FnDecl, GlobalDecl, Item, MacroInvocation, SourceFile, Stmt, UnOp};
use super::lexer::{Token, TokenKind};
use super::{CompileError, Span};

const MACRO_POSITION_ERR: &str =
    "macros are only allowed at the top of a file or directly above a function";

struct Parser<'a> {
    tokens: &'a [Token],
    pos: usize,
}

impl<'a> Parser<'a> {
    fn new(tokens: &'a [Token]) -> Self {
        Self { tokens, pos: 0 }
    }

    fn peek(&self) -> &Token {
        &self.tokens[self.pos]
    }

    fn peek_next(&self) -> Option<&Token> {
        self.tokens.get(self.pos + 1)
    }

    fn advance(&mut self) -> &Token {
        let tok = &self.tokens[self.pos];
        if self.pos + 1 < self.tokens.len() {
            self.pos += 1;
        }
        tok
    }

    fn check(&self, kind: &TokenKind) -> bool {
        &self.peek().kind == kind
    }

    fn eat(&mut self, kind: &TokenKind) -> bool {
        if self.check(kind) {
            self.advance();
            true
        } else {
            false
        }
    }

    fn expect(&mut self, kind: &TokenKind, what: &str) -> Result<Span, CompileError> {
        if self.check(kind) {
            Ok(self.advance().span)
        } else {
            let tok = self.peek();
            Err(CompileError::new(
                tok.span,
                format!("expected {what}, found {:?}", tok.kind),
            ))
        }
    }

    fn expect_ident(&mut self, what: &str) -> Result<(String, Span), CompileError> {
        let tok = self.peek().clone();
        match tok.kind {
            TokenKind::Ident(name) => {
                self.advance();
                Ok((name, tok.span))
            }
            _ => Err(CompileError::new(
                tok.span,
                format!("expected {what}, found {:?}", tok.kind),
            )),
        }
    }

    fn parse_source_file(&mut self) -> Result<SourceFile, CompileError> {
        let mut items = Vec::new();
        while !self.check(&TokenKind::Eof) {
            if self.check(&TokenKind::MacroStart) {
                items.push(Item::Attr(self.parse_attr()?));
            } else if self.check(&TokenKind::Let) {
                items.push(Item::Global(self.parse_global()?));
            } else {
                items.push(Item::Fn(self.parse_fn()?));
            }
        }
        Ok(SourceFile { items })
    }

    fn parse_global(&mut self) -> Result<GlobalDecl, CompileError> {
        let span = self.expect(&TokenKind::Let, "`let`")?;
        let (name, _) = self.expect_ident("global variable name")?;
        self.expect(&TokenKind::Eq, "`=`")?;
        let init = self.parse_expr()?;
        self.expect(&TokenKind::Semi, "`;`")?;
        Ok(GlobalDecl {
            name,
            init,
            span,
            file: None,
        })
    }

    fn parse_attr(&mut self) -> Result<MacroInvocation, CompileError> {
        let span = self.expect(&TokenKind::MacroStart, "`#[`")?;
        let (name, _) = self.expect_ident("macro name")?;
        let args = if self.eat(&TokenKind::LParen) {
            let a = self.parse_arg_list(&TokenKind::RParen)?;
            self.expect(&TokenKind::RParen, "`)`")?;
            a
        } else {
            Vec::new()
        };
        self.expect(&TokenKind::RBracket, "`]`")?;
        Ok(MacroInvocation { name, args, span })
    }

    fn parse_fn(&mut self) -> Result<FnDecl, CompileError> {
        let span = self.expect(&TokenKind::Fn, "`fn`")?;
        let (name, _) = self.expect_ident("function name")?;

        self.expect(&TokenKind::LParen, "`(`")?;

        let mut params = Vec::new();

        if !self.check(&TokenKind::RParen) {
            loop {
                let (p, _) = self.expect_ident("parameter name")?;
                params.push(p);
                if !self.eat(&TokenKind::Comma) {
                    break;
                }
            }
        }
        self.expect(&TokenKind::RParen, "`)`")?;
        let body = self.parse_block()?;
        Ok(FnDecl {
            name,
            params,
            body,
            span,
            file: None,
        })
    }

    fn parse_block(&mut self) -> Result<Vec<Stmt>, CompileError> {
        self.expect(&TokenKind::LBrace, "`{`")?;
        let mut stmts = Vec::new();
        while !self.check(&TokenKind::RBrace) && !self.check(&TokenKind::Eof) {
            stmts.push(self.parse_stmt()?);
        }
        self.expect(&TokenKind::RBrace, "`}`")?;
        Ok(stmts)
    }

    fn parse_stmt(&mut self) -> Result<Stmt, CompileError> {
        let span = self.peek().span;

        if self.check(&TokenKind::MacroStart) {
            return Err(CompileError::new(span, MACRO_POSITION_ERR));
        }

        if self.eat(&TokenKind::Let) {
            let (name, _) = self.expect_ident("variable name")?;
            self.expect(&TokenKind::Eq, "`=`")?;
            let expr = self.parse_expr()?;
            self.expect(&TokenKind::Semi, "`;`")?;
            return Ok(Stmt::Let(name, expr, span));
        }

        if self.eat(&TokenKind::If) {
            return self.parse_if_stmt(span);
        }

        if self.eat(&TokenKind::While) {
            let cond = self.parse_expr()?;
            let body = self.parse_block()?;
            return Ok(Stmt::While(cond, body, span));
        }

        if self.eat(&TokenKind::Return) {
            if self.eat(&TokenKind::Semi) {
                return Ok(Stmt::Return(None, span));
            }
            let expr = self.parse_expr()?;
            self.expect(&TokenKind::Semi, "`;`")?;
            return Ok(Stmt::Return(Some(expr), span));
        }

        // Assignment lookahead: IDENT `=` expr `;`
        if let TokenKind::Ident(_) = &self.peek().kind {
            if matches!(self.peek_next().map(|t| &t.kind), Some(TokenKind::Eq)) {
                let (name, _) = self.expect_ident("variable name")?;
                self.expect(&TokenKind::Eq, "`=`")?;
                let expr = self.parse_expr()?;
                self.expect(&TokenKind::Semi, "`;`")?;
                return Ok(Stmt::Assign(name, expr, span));
            }
        }

        let expr = self.parse_expr()?;
        self.expect(&TokenKind::Semi, "`;`")?;
        Ok(Stmt::Expr(expr, span))
    }

    fn parse_if_stmt(&mut self, span: Span) -> Result<Stmt, CompileError> {
        let cond = self.parse_expr()?;
        let then_body = self.parse_block()?;
        let else_body = if self.eat(&TokenKind::Else) {
            if let Some(else_if_span) = self.check(&TokenKind::If).then(|| self.peek().span) {
                self.advance();
                vec![self.parse_if_stmt(else_if_span)?]
            } else {
                self.parse_block()?
            }
        } else {
            Vec::new()
        };
        Ok(Stmt::If(cond, then_body, else_body, span))
    }

    fn parse_arg_list(&mut self, stop: &TokenKind) -> Result<Vec<Expr>, CompileError> {
        let mut args = Vec::new();
        if !self.check(stop) {
            loop {
                args.push(self.parse_expr()?);
                if !self.eat(&TokenKind::Comma) {
                    break;
                }
                if self.check(stop) {
                    break;
                }
            }
        }
        Ok(args)
    }

    fn parse_expr(&mut self) -> Result<Expr, CompileError> {
        self.parse_or()
    }

    fn parse_or(&mut self) -> Result<Expr, CompileError> {
        let mut left = self.parse_and()?;
        while self.check(&TokenKind::OrOr) {
            let span = self.advance().span;
            let right = self.parse_and()?;
            left = Expr::Or(Box::new(left), Box::new(right), span);
        }
        Ok(left)
    }

    fn parse_and(&mut self) -> Result<Expr, CompileError> {
        let mut left = self.parse_eq()?;
        while self.check(&TokenKind::AndAnd) {
            let span = self.advance().span;
            let right = self.parse_eq()?;
            left = Expr::And(Box::new(left), Box::new(right), span);
        }
        Ok(left)
    }

    fn parse_eq(&mut self) -> Result<Expr, CompileError> {
        let mut left = self.parse_cmp()?;
        loop {
            let op = match self.peek().kind {
                TokenKind::EqEq => BinOp::Eq,
                TokenKind::BangEq => BinOp::Ne,
                _ => break,
            };
            let span = self.advance().span;
            let right = self.parse_cmp()?;
            left = Expr::Bin(op, Box::new(left), Box::new(right), span);
        }
        Ok(left)
    }

    fn parse_cmp(&mut self) -> Result<Expr, CompileError> {
        let mut left = self.parse_add()?;
        loop {
            let op = match self.peek().kind {
                TokenKind::Lt => BinOp::Lt,
                TokenKind::LtEq => BinOp::Le,
                TokenKind::Gt => BinOp::Gt,
                TokenKind::GtEq => BinOp::Ge,
                _ => break,
            };
            let span = self.advance().span;
            let right = self.parse_add()?;
            left = Expr::Bin(op, Box::new(left), Box::new(right), span);
        }
        Ok(left)
    }

    fn parse_add(&mut self) -> Result<Expr, CompileError> {
        let mut left = self.parse_mul()?;
        loop {
            let op = match self.peek().kind {
                TokenKind::Plus => BinOp::Add,
                TokenKind::Minus => BinOp::Sub,
                _ => break,
            };
            let span = self.advance().span;
            let right = self.parse_mul()?;
            left = Expr::Bin(op, Box::new(left), Box::new(right), span);
        }
        Ok(left)
    }

    fn parse_mul(&mut self) -> Result<Expr, CompileError> {
        let mut left = self.parse_unary()?;
        loop {
            let op = match self.peek().kind {
                TokenKind::Star => BinOp::Mul,
                TokenKind::Slash => BinOp::Div,
                TokenKind::Percent => BinOp::Mod,
                _ => break,
            };
            let span = self.advance().span;
            let right = self.parse_unary()?;
            left = Expr::Bin(op, Box::new(left), Box::new(right), span);
        }
        Ok(left)
    }

    fn parse_unary(&mut self) -> Result<Expr, CompileError> {
        let span = self.peek().span;
        if self.eat(&TokenKind::Minus) {
            let operand = self.parse_unary()?;
            return Ok(Expr::Un(UnOp::Neg, Box::new(operand), span));
        }
        if self.eat(&TokenKind::Bang) {
            let operand = self.parse_unary()?;
            return Ok(Expr::Un(UnOp::Not, Box::new(operand), span));
        }
        self.parse_primary()
    }

    fn parse_primary(&mut self) -> Result<Expr, CompileError> {
        let tok = self.peek().clone();
        match tok.kind {
            TokenKind::Int(v) => {
                self.advance();
                Ok(Expr::Int(v, tok.span))
            }
            TokenKind::True => {
                self.advance();
                Ok(Expr::Int(1, tok.span))
            }
            TokenKind::False => {
                self.advance();
                Ok(Expr::Int(0, tok.span))
            }
            TokenKind::Str(s) => {
                self.advance();
                Ok(Expr::Str(s, tok.span))
            }
            TokenKind::Ident(name) => {
                self.advance();
                if self.eat(&TokenKind::Dot) {
                    let (member, _) = self.expect_ident("member name")?;
                    self.expect(&TokenKind::LParen, "`(`")?;
                    let args = self.parse_arg_list(&TokenKind::RParen)?;
                    self.expect(&TokenKind::RParen, "`)`")?;
                    Ok(Expr::Call(format!("{name}.{member}"), args, tok.span))
                } else if self.eat(&TokenKind::LParen) {
                    let args = self.parse_arg_list(&TokenKind::RParen)?;
                    self.expect(&TokenKind::RParen, "`)`")?;
                    Ok(Expr::Call(name, args, tok.span))
                } else {
                    Ok(Expr::Var(name, tok.span))
                }
            }
            TokenKind::LParen => {
                self.advance();
                let inner = self.parse_expr()?;
                self.expect(&TokenKind::RParen, "`)`")?;
                Ok(inner)
            }
            TokenKind::MacroStart => Err(CompileError::new(tok.span, MACRO_POSITION_ERR)),
            other => Err(CompileError::new(
                tok.span,
                format!("unexpected token `{other:?}` in expression"),
            )),
        }
    }
}

/// Parse a slice of tokens into a [`SourceFile`].
pub fn parse(tokens: &[Token]) -> Result<SourceFile, CompileError> {
    Parser::new(tokens).parse_source_file()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::lexer::lex;

    #[test]
    fn parses_attrs_globals_functions_and_builtin_calls() {
        let src = "#[const(A, 1)]\r\nlet g = 10;\r\n#[trace]\r\nfn add(a, b) {\r\n  return a + b;\r\n}\r\nfn main() {\r\n  let x = max(1, 2);\r\n  let m = gc.alloc(64);\r\n  let t = thread.spawn(add, x, 3);\r\n  println(add(x, 3), m, t);\r\n}\r\n";
        let toks = lex(src).unwrap();
        let file = parse(&toks).unwrap();
        assert_eq!(file.items.len(), 5);
        assert!(matches!(file.items[1], Item::Global(_)));
    }

    #[test]
    fn rejects_macro_inside_function_body_or_expression() {
        let stmt_src = "fn main() {\n  #[trace]\n}\n";
        let err1 = parse(&lex(stmt_src).unwrap()).unwrap_err();
        assert!(err1.message.contains("macros are only allowed"));

        let expr_src = "fn main() {\n  let x = #[max(1, 2)];\n}\n";
        let err2 = parse(&lex(expr_src).unwrap()).unwrap_err();
        assert!(err2.message.contains("macros are only allowed"));
    }

    #[test]
    fn reports_accurate_error_span() {
        let src = "fn main() {\n  let x = ;\n}\n";
        let toks = lex(src).unwrap();
        let err = parse(&toks).unwrap_err();
        assert_eq!(err.span.line, 2);
        assert_eq!(err.span.col, 11);
    }
}
