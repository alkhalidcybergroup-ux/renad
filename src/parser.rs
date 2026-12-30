use crate::ast::{BinaryOp, Expr, Stmt, UnaryOp};
use crate::token::{Token, TokenKind};

pub struct Parser {
    tokens: Vec<Token>,
    pos: usize,
}

impl Parser {
    pub fn new(tokens: Vec<Token>) -> Self {
        Self { tokens, pos: 0 }
    }

    pub fn parse(&mut self) -> Result<Vec<Stmt>, String> {
        let mut stmts = Vec::new();
        self.skip_newlines();
        while !self.is_at_end() {
            stmts.push(self.parse_stmt()?);
            self.skip_newlines();
        }
        Ok(stmts)
    }

    fn parse_stmt(&mut self) -> Result<Stmt, String> {
        let tok = self.peek().clone();
        match tok.kind {
            TokenKind::Let => self.parse_let_stmt(),
            TokenKind::Import => self.parse_import_stmt(),
            TokenKind::Extern => self.parse_extern_fn(),
            TokenKind::If => self.parse_if_stmt(),
            TokenKind::While => self.parse_while_stmt(),
            TokenKind::For => self.parse_for_stmt(),
            TokenKind::Break => {
                self.advance();
                self.consume_newline_or_eof()?;
                Ok(Stmt::Break { line: tok.line })
            }
            TokenKind::Continue => {
                self.advance();
                self.consume_newline_or_eof()?;
                Ok(Stmt::Continue { line: tok.line })
            }
            TokenKind::Fn => self.parse_fn_def(),
            TokenKind::Return => self.parse_return_stmt(),
            TokenKind::Ident(_) => {
                if matches!(self.peek_at(1).kind, TokenKind::Eq) {
                    let name_tok = self.advance().clone();
                    let name = match name_tok.kind {
                        TokenKind::Ident(s) => s,
                        _ => unreachable!(),
                    };
                    self.advance();
                    let value = self.parse_expr()?;
                    self.consume_newline_or_eof()?;
                    return Ok(Stmt::Assign {
                        name,
                        type_ann: None,
                        value,
                        explicit_let: false,
                        line: name_tok.line,
                    });
                }

                if matches!(self.peek_at(1).kind, TokenKind::Colon) {
                    let name_tok = self.advance().clone();
                    let name = match name_tok.kind {
                        TokenKind::Ident(s) => s,
                        _ => unreachable!(),
                    };
                    self.advance();
                    let type_ann = self.parse_type_name()?;
                    self.expect(&TokenKind::Eq, "المتوقع '=' بعد تحديد النوع / Expected '=' after type annotation")?;
                    let value = self.parse_expr()?;
                    self.consume_newline_or_eof()?;
                    return Ok(Stmt::Assign {
                        name,
                        type_ann: Some(type_ann),
                        value,
                        explicit_let: false,
                        line: name_tok.line,
                    });
                }

                let expr = self.parse_expr()?;
                if self.match_kind(&TokenKind::Eq) {
                    match expr {
                        Expr::Index {
                            target,
                            index,
                            line,
                        } => {
                            let value = self.parse_expr()?;
                            self.consume_newline_or_eof()?;
                            return Ok(Stmt::IndexAssign {
                                target: *target,
                                index: *index,
                                value,
                                line,
                            });
                        }
                        _ => {
                            return Err(format!(
                                "خطأ نحوي [سطر {}]: هدف الإسناد غير صالح / Invalid assignment target",
                                tok.line
                            ));
                        }
                    }
                }
                self.consume_newline_or_eof()?;
                Ok(Stmt::Expr {
                    expr,
                    line: tok.line,
                })
            }
            _ => {
                let expr = self.parse_expr()?;
                self.consume_newline_or_eof()?;
                Ok(Stmt::Expr {
                    expr,
                    line: tok.line,
                })
            }
        }
    }

    fn parse_import_stmt(&mut self) -> Result<Stmt, String> {
        let imp_tok = self.advance().clone();
        let path_tok = self.advance().clone();
        let path = match path_tok.kind {
            TokenKind::StringLit(s) => s,
            _ => {
                return Err(format!(
                    "خطأ نحوي [سطر {}]: المتوقع مسار ملف نصي بعد import/استيراد (مثال: import \"utils.rn\")",
                    path_tok.line
                ));
            }
        };
        self.consume_newline_or_eof()?;
        Ok(Stmt::Import {
            path,
            line: imp_tok.line,
        })
    }

    fn parse_let_stmt(&mut self) -> Result<Stmt, String> {
        let let_tok = self.advance().clone();
        let name_tok = self.advance().clone();
        let name = match name_tok.kind {
            TokenKind::Ident(s) => s,
            _ => {
                return Err(format!(
                    "خطأ نحوي [سطر {}]: المتوقع اسم متغير بعد let/متغير / Expected identifier after let",
                    name_tok.line
                ));
            }
        };
        let type_ann = if self.match_kind(&TokenKind::Colon) {
            Some(self.parse_type_name()?)
        } else {
            None
        };
        self.expect(&TokenKind::Eq, "المتوقع '=' في تعريف المتغير / Expected '='")?;
        let value = self.parse_expr()?;
        self.consume_newline_or_eof()?;
        Ok(Stmt::Assign {
            name,
            type_ann,
            value,
            explicit_let: true,
            line: let_tok.line,
        })
    }

    fn parse_type_name(&mut self) -> Result<String, String> {
        let t = self.advance().clone();
        match t.kind {
            TokenKind::Ident(s) => Ok(s),
            _ => Err(format!(
                "خطأ نحوي [سطر {}]: المتوقع اسم نوع بعد ':' (مثل int / num / str / list / map)",
                t.line
            )),
        }
    }

    fn parse_if_stmt(&mut self) -> Result<Stmt, String> {
        let if_tok = self.advance().clone();
        let cond = self.parse_expr()?;
        self.expect(&TokenKind::Colon, "المتوقع ':' بعد شرط إذا/if")?;
        let body = self.parse_block()?;
        let mut branches = vec![(cond, body)];

        loop {
            if self.match_kind(&TokenKind::Elif)
                || (self.check(&TokenKind::Else) && matches!(self.peek_at(1).kind, TokenKind::If))
            {
                if self.check(&TokenKind::Else) {
                    self.advance();
                    self.advance();
                }
                let elif_cond = self.parse_expr()?;
                self.expect(&TokenKind::Colon, "المتوقع ':' بعد شرط elif / وإلا إذا")?;
                let elif_body = self.parse_block()?;
                branches.push((elif_cond, elif_body));
            } else {
                break;
            }
        }

        let else_body = if self.match_kind(&TokenKind::Else) {
            self.expect(&TokenKind::Colon, "المتوقع ':' بعد وإلا/else")?;
            Some(self.parse_block()?)
        } else {
            None
        };

        Ok(Stmt::If {
            branches,
            else_body,
            line: if_tok.line,
        })
    }

    fn parse_while_stmt(&mut self) -> Result<Stmt, String> {
        let while_tok = self.advance().clone();
        let cond = self.parse_expr()?;
        self.expect(&TokenKind::Colon, "المتوقع ':' بعد شرط طالما/while")?;
        let body = self.parse_block()?;
        Ok(Stmt::While {
            cond,
            body,
            line: while_tok.line,
        })
    }

    fn parse_for_stmt(&mut self) -> Result<Stmt, String> {
        let for_tok = self.advance().clone();
        let var_tok = self.advance().clone();
        let var = match var_tok.kind {
            TokenKind::Ident(s) => s,
            _ => {
                return Err(format!(
                    "خطأ نحوي [سطر {}]: المتوقع اسم متغير بعد for/لكل",
                    var_tok.line
                ));
            }
        };
        self.expect(&TokenKind::In, "المتوقع 'in' أو 'في' داخل حلقة for/لكل")?;
        let iterable = self.parse_expr()?;
        self.expect(&TokenKind::Colon, "المتوقع ':' بعد عبارة التكرار")?;
        let body = self.parse_block()?;
        Ok(Stmt::For {
            var,
            iterable,
            body,
            line: for_tok.line,
        })
    }

    fn parse_fn_def(&mut self) -> Result<Stmt, String> {
        let fn_tok = self.advance().clone();
        let name_tok = self.advance().clone();
        let name = match name_tok.kind {
            TokenKind::Ident(s) => s,
            _ => {
                return Err(format!(
                    "خطأ نحوي [سطر {}]: المتوقع اسم دالة بعد fn/دالة",
                    name_tok.line
                ));
            }
        };

        self.expect(&TokenKind::LParen, "المتوقع '(' بعد اسم الدالة")?;
        let mut params = Vec::new();
        if !self.check(&TokenKind::RParen) {
            loop {
                let p_tok = self.advance().clone();
                match p_tok.kind {
                    TokenKind::Ident(s) => params.push(s),
                    _ => {
                        return Err(format!(
                            "خطأ نحوي [سطر {}]: المتوقع اسم معامل",
                            p_tok.line
                        ));
                    }
                }
                if !self.match_kind(&TokenKind::Comma) {
                    break;
                }
                if self.check(&TokenKind::RParen) {
                    break;
                }
            }
        }
        self.expect(&TokenKind::RParen, "المتوقع ')' بعد معاملات الدالة")?;
        self.expect(&TokenKind::Colon, "المتوقع ':' قبل جسم الدالة")?;
        let body = self.parse_block()?;

        Ok(Stmt::FnDef {
            name,
            params,
            body,
            line: fn_tok.line,
        })
    }

    fn parse_extern_fn(&mut self) -> Result<Stmt, String> {
        let ext_tok = self.advance().clone();
        self.expect(&TokenKind::Fn, "المتوقع 'fn' أو 'دالة' بعد extern/خارجي")?;
        let name_tok = self.advance().clone();
        let name = match name_tok.kind {
            TokenKind::Ident(s) => s,
            _ => {
                return Err(format!(
                    "خطأ نحوي [سطر {}]: المتوقع اسم الدالة الخارجية بعد extern fn",
                    name_tok.line
                ));
            }
        };
        self.expect(&TokenKind::LParen, "المتوقع '(' بعد اسم الدالة الخارجية")?;
        let mut params = Vec::new();
        if !self.check(&TokenKind::RParen) {
            loop {
                let p_tok = self.advance().clone();
                let pname = match p_tok.kind {
                    TokenKind::Ident(s) => s,
                    _ => {
                        return Err(format!(
                            "خطأ نحوي [سطر {}]: المتوقع اسم معامل في extern fn",
                            p_tok.line
                        ));
                    }
                };
                let ptype = if self.match_kind(&TokenKind::Colon) {
                    Some(self.parse_type_name()?)
                } else {
                    None
                };
                params.push((pname, ptype));
                if !self.match_kind(&TokenKind::Comma) {
                    break;
                }
                if self.check(&TokenKind::RParen) {
                    break;
                }
            }
        }
        self.expect(&TokenKind::RParen, "المتوقع ')' بعد معاملات extern fn")?;
        let ret_type = if self.match_kind(&TokenKind::Arrow) {
            Some(self.parse_type_name()?)
        } else {
            None
        };
        self.consume_newline_or_eof()?;
        Ok(Stmt::ExternFn {
            name,
            params,
            ret_type,
            line: ext_tok.line,
        })
    }

    fn parse_return_stmt(&mut self) -> Result<Stmt, String> {
        let ret_tok = self.advance().clone();
        let value = if self.check(&TokenKind::Newline) || self.check(&TokenKind::Dedent) || self.is_at_end() {
            None
        } else {
            Some(self.parse_expr()?)
        };
        self.consume_newline_or_eof()?;
        Ok(Stmt::Return {
            value,
            line: ret_tok.line,
        })
    }

    fn parse_block(&mut self) -> Result<Vec<Stmt>, String> {
        self.expect(&TokenKind::Newline, "المتوقع سطر جديد بعد ':'")?;
        self.expect(&TokenKind::Indent, "المتوقع مسافة بادئة داخل الكتلة")?;
        let mut stmts = Vec::new();
        self.skip_newlines();
        while !self.check(&TokenKind::Dedent) && !self.is_at_end() {
            stmts.push(self.parse_stmt()?);
            self.skip_newlines();
        }
        self.expect(&TokenKind::Dedent, "نهاية كتلة غير مكتملة")?;
        Ok(stmts)
    }

    fn parse_expr(&mut self) -> Result<Expr, String> {
        self.parse_or()
    }

    fn parse_or(&mut self) -> Result<Expr, String> {
        let mut expr = self.parse_and()?;
        while self.match_kind(&TokenKind::Or) {
            let right = self.parse_and()?;
            expr = Expr::Binary {
                left: Box::new(expr),
                op: BinaryOp::Or,
                right: Box::new(right),
            };
        }
        Ok(expr)
    }

    fn parse_and(&mut self) -> Result<Expr, String> {
        let mut expr = self.parse_equality()?;
        while self.match_kind(&TokenKind::And) {
            let right = self.parse_equality()?;
            expr = Expr::Binary {
                left: Box::new(expr),
                op: BinaryOp::And,
                right: Box::new(right),
            };
        }
        Ok(expr)
    }

    fn parse_equality(&mut self) -> Result<Expr, String> {
        let mut expr = self.parse_comparison()?;
        loop {
            if self.match_kind(&TokenKind::EqEq) {
                let right = self.parse_comparison()?;
                expr = Expr::Binary {
                    left: Box::new(expr),
                    op: BinaryOp::Eq,
                    right: Box::new(right),
                };
            } else if self.match_kind(&TokenKind::BangEq) {
                let right = self.parse_comparison()?;
                expr = Expr::Binary {
                    left: Box::new(expr),
                    op: BinaryOp::NotEq,
                    right: Box::new(right),
                };
            } else {
                break;
            }
        }
        Ok(expr)
    }

    fn parse_comparison(&mut self) -> Result<Expr, String> {
        let mut expr = self.parse_term()?;
        loop {
            let op = if self.match_kind(&TokenKind::Lt) {
                Some(BinaryOp::Lt)
            } else if self.match_kind(&TokenKind::LtEq) {
                Some(BinaryOp::LtEq)
            } else if self.match_kind(&TokenKind::Gt) {
                Some(BinaryOp::Gt)
            } else if self.match_kind(&TokenKind::GtEq) {
                Some(BinaryOp::GtEq)
            } else {
                None
            };
            if let Some(op) = op {
                let right = self.parse_term()?;
                expr = Expr::Binary {
                    left: Box::new(expr),
                    op,
                    right: Box::new(right),
                };
            } else {
                break;
            }
        }
        Ok(expr)
    }

    fn parse_term(&mut self) -> Result<Expr, String> {
        let mut expr = self.parse_factor()?;
        loop {
            if self.match_kind(&TokenKind::Plus) {
                let right = self.parse_factor()?;
                expr = Expr::Binary {
                    left: Box::new(expr),
                    op: BinaryOp::Add,
                    right: Box::new(right),
                };
            } else if self.match_kind(&TokenKind::Minus) {
                let right = self.parse_factor()?;
                expr = Expr::Binary {
                    left: Box::new(expr),
                    op: BinaryOp::Sub,
                    right: Box::new(right),
                };
            } else {
                break;
            }
        }
        Ok(expr)
    }

    fn parse_factor(&mut self) -> Result<Expr, String> {
        let mut expr = self.parse_unary()?;
        loop {
            if self.match_kind(&TokenKind::Star) {
                let right = self.parse_unary()?;
                expr = Expr::Binary {
                    left: Box::new(expr),
                    op: BinaryOp::Mul,
                    right: Box::new(right),
                };
            } else if self.match_kind(&TokenKind::Slash) {
                let right = self.parse_unary()?;
                expr = Expr::Binary {
                    left: Box::new(expr),
                    op: BinaryOp::Div,
                    right: Box::new(right),
                };
            } else if self.match_kind(&TokenKind::Percent) {
                let right = self.parse_unary()?;
                expr = Expr::Binary {
                    left: Box::new(expr),
                    op: BinaryOp::Mod,
                    right: Box::new(right),
                };
            } else {
                break;
            }
        }
        Ok(expr)
    }

    fn parse_unary(&mut self) -> Result<Expr, String> {
        if self.match_kind(&TokenKind::Minus) {
            let right = self.parse_unary()?;
            return Ok(Expr::Unary {
                op: UnaryOp::Neg,
                right: Box::new(right),
            });
        }
        if self.match_kind(&TokenKind::Not) {
            let right = self.parse_unary()?;
            return Ok(Expr::Unary {
                op: UnaryOp::Not,
                right: Box::new(right),
            });
        }
        self.parse_postfix()
    }

    fn parse_postfix(&mut self) -> Result<Expr, String> {
        let mut expr = self.parse_primary()?;
        while self.check(&TokenKind::LBracket) {
            let bracket_tok = self.advance().clone();
            let index = self.parse_expr()?;
            self.expect(&TokenKind::RBracket, "المتوقع ']' لإغلاق الفهرس")?;
            expr = Expr::Index {
                target: Box::new(expr),
                index: Box::new(index),
                line: bracket_tok.line,
            };
        }
        Ok(expr)
    }

    fn parse_primary(&mut self) -> Result<Expr, String> {
        let tok = self.advance().clone();
        match tok.kind {
            TokenKind::Number(n) => Ok(Expr::Number(n)),
            TokenKind::StringLit(s) => Ok(Expr::StringLit(s)),
            TokenKind::True => Ok(Expr::Bool(true)),
            TokenKind::False => Ok(Expr::Bool(false)),
            TokenKind::Null => Ok(Expr::Null),
            TokenKind::LBracket => {
                let mut items = Vec::new();
                if !self.check(&TokenKind::RBracket) {
                    loop {
                        items.push(self.parse_expr()?);
                        if !self.match_kind(&TokenKind::Comma) {
                            break;
                        }
                        if self.check(&TokenKind::RBracket) {
                            break;
                        }
                    }
                }
                self.expect(&TokenKind::RBracket, "المتوقع ']' لإغلاق المصفوفة")?;
                Ok(Expr::List(items))
            }
            TokenKind::LBrace => {
                let mut pairs = Vec::new();
                if !self.check(&TokenKind::RBrace) {
                    loop {
                        let key = self.parse_expr()?;
                        self.expect(&TokenKind::Colon, "المتوقع ':' بين المفتاح والقيمة في القاموس")?;
                        let val = self.parse_expr()?;
                        pairs.push((key, val));
                        if !self.match_kind(&TokenKind::Comma) {
                            break;
                        }
                        if self.check(&TokenKind::RBrace) {
                            break;
                        }
                    }
                }
                self.expect(&TokenKind::RBrace, "المتوقع '}' لإغلاق القاموس")?;
                Ok(Expr::Map(pairs))
            }
            TokenKind::Ident(name) => {
                if self.match_kind(&TokenKind::LParen) {
                    let mut args = Vec::new();
                    if !self.check(&TokenKind::RParen) {
                        loop {
                            args.push(self.parse_expr()?);
                            if !self.match_kind(&TokenKind::Comma) {
                                break;
                            }
                            if self.check(&TokenKind::RParen) {
                                break;
                            }
                        }
                    }
                    self.expect(&TokenKind::RParen, "المتوقع ')' بعد وسائط الاستدعاء")?;
                    Ok(Expr::Call {
                        callee: name,
                        args,
                        line: tok.line,
                    })
                } else {
                    Ok(Expr::Ident(name))
                }
            }
            TokenKind::LParen => {
                let expr = self.parse_expr()?;
                self.expect(&TokenKind::RParen, "المتوقع ')' لإغلاق القوس")?;
                Ok(expr)
            }
            other => Err(format!(
                "خطأ نحوي [سطر {}:عمود {}]: تعبير غير متوقع ({:?})",
                tok.line, tok.col, other
            )),
        }
    }

    fn consume_newline_or_eof(&mut self) -> Result<(), String> {
        if self.is_at_end() {
            return Ok(());
        }
        if self.match_kind(&TokenKind::Newline) {
            return Ok(());
        }
        if self.check(&TokenKind::Dedent) {
            return Ok(());
        }
        let tok = self.peek();
        Err(format!(
            "خطأ نحوي [سطر {}]: المتوقع نهاية السطر، وُجد '{}'",
            tok.line, tok.lexeme
        ))
    }

    fn skip_newlines(&mut self) {
        while self.match_kind(&TokenKind::Newline) {}
    }

    fn expect(&mut self, expected: &TokenKind, msg: &str) -> Result<Token, String> {
        if self.check(expected) {
            Ok(self.advance().clone())
        } else {
            let tok = self.peek();
            Err(format!(
                "خطأ نحوي [سطر {}:عمود {}]: {} (وُجد '{}')",
                tok.line, tok.col, msg, tok.lexeme
            ))
        }
    }

    fn match_kind(&mut self, kind: &TokenKind) -> bool {
        if self.check(kind) {
            self.advance();
            true
        } else {
            false
        }
    }

    fn check(&self, kind: &TokenKind) -> bool {
        std::mem::discriminant(&self.peek().kind) == std::mem::discriminant(kind)
    }

    fn peek(&self) -> &Token {
        self.tokens
            .get(self.pos)
            .unwrap_or_else(|| self.tokens.last().unwrap())
    }

    fn peek_at(&self, offset: usize) -> &Token {
        self.tokens
            .get(self.pos + offset)
            .unwrap_or_else(|| self.tokens.last().unwrap())
    }

    fn advance(&mut self) -> &Token {
        let idx = self.pos;
        if self.pos < self.tokens.len() - 1 {
            self.pos += 1;
        }
        &self.tokens[idx]
    }

    fn is_at_end(&self) -> bool {
        matches!(self.peek().kind, TokenKind::Eof)
    }
}
