use crate::token::{lookup_keyword, Token, TokenKind};

pub struct Lexer {
    chars: Vec<char>,
    pos: usize,
    line: usize,
    col: usize,
    indent_stack: Vec<usize>,
    at_line_start: bool,
    bracket_depth: usize,
}

impl Lexer {
    pub fn new(source: &str) -> Self {
        Self {
            chars: source.chars().collect(),
            pos: 0,
            line: 1,
            col: 1,
            indent_stack: vec![0],
            at_line_start: true,
            bracket_depth: 0,
        }
    }

    pub fn tokenize(&mut self) -> Result<Vec<Token>, String> {
        let mut tokens = Vec::new();

        while !self.is_at_end() {
            if self.at_line_start && self.bracket_depth == 0 {
                if let Some(handled) = self.handle_line_start(&mut tokens)? {
                    if handled {
                        continue;
                    }
                }
                self.at_line_start = false;
            }

            let ch = match self.peek() {
                Some(c) => c,
                None => break,
            };

            match ch {
                ' ' | '\t' | '\r' => {
                    self.advance();
                }
                '#' => {
                    while let Some(c) = self.peek() {
                        if c == '\n' {
                            break;
                        }
                        self.advance();
                    }
                }
                '\n' => {
                    let line = self.line;
                    let col = self.col;
                    self.advance();
                    self.line += 1;
                    self.col = 1;
                    if self.bracket_depth == 0 {
                        self.at_line_start = true;
                        if let Some(last) = tokens.last() {
                            if last.kind != TokenKind::Newline && last.kind != TokenKind::Indent {
                                tokens.push(Token::new(TokenKind::Newline, "\\n", line, col));
                            }
                        }
                    }
                }
                '+' => tokens.push(self.single(TokenKind::Plus, "+")),
                '-' => {
                    let (line, col) = (self.line, self.col);
                    self.advance();
                    if self.match_char('>') {
                        tokens.push(Token::new(TokenKind::Arrow, "->", line, col));
                    } else {
                        tokens.push(Token::new(TokenKind::Minus, "-", line, col));
                    }
                }
                '*' => tokens.push(self.single(TokenKind::Star, "*")),
                '/' => tokens.push(self.single(TokenKind::Slash, "/")),
                '%' => tokens.push(self.single(TokenKind::Percent, "%")),
                '(' => {
                    self.bracket_depth += 1;
                    tokens.push(self.single(TokenKind::LParen, "("));
                }
                ')' => {
                    self.bracket_depth = self.bracket_depth.saturating_sub(1);
                    tokens.push(self.single(TokenKind::RParen, ")"));
                }
                '[' => {
                    self.bracket_depth += 1;
                    tokens.push(self.single(TokenKind::LBracket, "["));
                }
                ']' => {
                    self.bracket_depth = self.bracket_depth.saturating_sub(1);
                    tokens.push(self.single(TokenKind::RBracket, "]"));
                }
                '{' => {
                    self.bracket_depth += 1;
                    tokens.push(self.single(TokenKind::LBrace, "{"));
                }
                '}' => {
                    self.bracket_depth = self.bracket_depth.saturating_sub(1);
                    tokens.push(self.single(TokenKind::RBrace, "}"));
                }
                ',' => tokens.push(self.single(TokenKind::Comma, ",")),
                ':' => tokens.push(self.single(TokenKind::Colon, ":")),
                '=' => {
                    let (line, col) = (self.line, self.col);
                    self.advance();
                    if self.match_char('=') {
                        tokens.push(Token::new(TokenKind::EqEq, "==", line, col));
                    } else {
                        tokens.push(Token::new(TokenKind::Eq, "=", line, col));
                    }
                }
                '!' => {
                    let (line, col) = (self.line, self.col);
                    self.advance();
                    if self.match_char('=') {
                        tokens.push(Token::new(TokenKind::BangEq, "!=", line, col));
                    } else {
                        return Err(format!(
                            "خطأ معجمي [سطر {}:عمود {}]: الرمز '!' يجب أن يتبعه '=' / Unexpected '!'",
                            line, col
                        ));
                    }
                }
                '<' => {
                    let (line, col) = (self.line, self.col);
                    self.advance();
                    if self.match_char('=') {
                        tokens.push(Token::new(TokenKind::LtEq, "<=", line, col));
                    } else {
                        tokens.push(Token::new(TokenKind::Lt, "<", line, col));
                    }
                }
                '>' => {
                    let (line, col) = (self.line, self.col);
                    self.advance();
                    if self.match_char('=') {
                        tokens.push(Token::new(TokenKind::GtEq, ">=", line, col));
                    } else {
                        tokens.push(Token::new(TokenKind::Gt, ">", line, col));
                    }
                }
                '"' | '\'' => {
                    let tok = self.read_string(ch)?;
                    tokens.push(tok);
                }
                c if is_digit_char(c) || (c == '.' && self.peek_next().map(is_digit_char).unwrap_or(false)) => {
                    let tok = self.read_number()?;
                    tokens.push(tok);
                }
                c if is_ident_start(c) => {
                    let tok = self.read_ident();
                    tokens.push(tok);
                }
                other => {
                    return Err(format!(
                        "خطأ معجمي [سطر {}:عمود {}]: رمز غير معروف '{}' / Unexpected character '{}'",
                        self.line, self.col, other, other
                    ));
                }
            }
        }

        if let Some(last) = tokens.last() {
            if last.kind != TokenKind::Newline && last.kind != TokenKind::Dedent {
                tokens.push(Token::new(TokenKind::Newline, "\\n", self.line, self.col));
            }
        }

        while self.indent_stack.len() > 1 {
            self.indent_stack.pop();
            tokens.push(Token::new(TokenKind::Dedent, "", self.line, self.col));
        }

        tokens.push(Token::new(TokenKind::Eof, "", self.line, self.col));
        Ok(tokens)
    }

    fn handle_line_start(&mut self, tokens: &mut Vec<Token>) -> Result<Option<bool>, String> {
        let mut spaces = 0usize;
        while let Some(c) = self.peek() {
            match c {
                ' ' => {
                    spaces += 1;
                    self.advance();
                }
                '\t' => {
                    spaces += 4 - (spaces % 4);
                    self.advance();
                }
                '\r' => {
                    self.advance();
                }
                _ => break,
            }
        }

        match self.peek() {
            Some('\n') => {
                self.advance();
                self.line += 1;
                self.col = 1;
                return Ok(Some(true));
            }
            Some('#') => {
                while let Some(c) = self.peek() {
                    if c == '\n' {
                        break;
                    }
                    self.advance();
                }
                return Ok(Some(true));
            }
            None => return Ok(Some(true)),
            _ => {}
        }

        let current_indent = *self.indent_stack.last().unwrap_or(&0);
        if spaces > current_indent {
            self.indent_stack.push(spaces);
            tokens.push(Token::new(TokenKind::Indent, "", self.line, 1));
        } else if spaces < current_indent {
            while let Some(&top) = self.indent_stack.last() {
                if top > spaces {
                    self.indent_stack.pop();
                    tokens.push(Token::new(TokenKind::Dedent, "", self.line, 1));
                } else {
                    break;
                }
            }
            if *self.indent_stack.last().unwrap_or(&0) != spaces {
                return Err(format!(
                    "خطأ في المسافة البادئة [سطر {}]: مستوى الإزاحة غير متطابق / Inconsistent indentation",
                    self.line
                ));
            }
        }

        Ok(Some(false))
    }

    fn read_string(&mut self, quote: char) -> Result<Token, String> {
        let (line, col) = (self.line, self.col);
        self.advance();
        let mut value = String::new();

        while let Some(c) = self.peek() {
            if c == quote {
                self.advance();
                return Ok(Token::new(
                    TokenKind::StringLit(value.clone()),
                    value,
                    line,
                    col,
                ));
            }
            if c == '\\' {
                self.advance();
                let esc = match self.advance() {
                    Some('n') => '\n',
                    Some('t') => '\t',
                    Some('r') => '\r',
                    Some('\\') => '\\',
                    Some('"') => '"',
                    Some('\'') => '\'',
                    Some(other) => other,
                    None => {
                        return Err(format!(
                            "خطأ معجمي [سطر {}:عمود {}]: نص غير مغلق / Unterminated string",
                            line, col
                        ));
                    }
                };
                value.push(esc);
            } else {
                if c == '\n' {
                    self.line += 1;
                    self.col = 0;
                }
                value.push(c);
                self.advance();
            }
        }

        Err(format!(
            "خطأ معجمي [سطر {}:عمود {}]: نص غير مغلق / Unterminated string",
            line, col
        ))
    }

    fn read_number(&mut self) -> Result<Token, String> {
        let (line, col) = (self.line, self.col);
        let mut raw = String::new();
        let mut seen_dot = false;

        if self.peek() == Some('.') {
            seen_dot = true;
            raw.push('0');
            raw.push('.');
            self.advance();
        }

        while let Some(c) = self.peek() {
            if let Some(d) = normalize_digit(c) {
                raw.push(d);
                self.advance();
            } else if c == '.' && !seen_dot {
                if self.peek_next().map(is_digit_char).unwrap_or(false) {
                    seen_dot = true;
                    raw.push('.');
                    self.advance();
                } else {
                    break;
                }
            } else {
                break;
            }
        }

        if matches!(self.peek(), Some('e' | 'E')) {
            raw.push('e');
            self.advance();
            if let Some(sign @ ('+' | '-')) = self.peek() {
                raw.push(sign);
                self.advance();
            }
            let mut exp_digits = 0usize;
            while let Some(c) = self.peek() {
                if let Some(d) = normalize_digit(c) {
                    raw.push(d);
                    self.advance();
                    exp_digits += 1;
                } else {
                    break;
                }
            }
            if exp_digits == 0 {
                return Err(format!(
                    "خطأ معجمي [سطر {}:عمود {}]: أسّ علمي غير صالح '{}' / Invalid exponent",
                    line, col, raw
                ));
            }
        }

        let num = raw.parse::<f64>().map_err(|_| {
            format!(
                "خطأ معجمي [سطر {}:عمود {}]: رقم غير صالح '{}' / Invalid number",
                line, col, raw
            )
        })?;
        Ok(Token::new(TokenKind::Number(num), raw, line, col))
    }

    fn read_ident(&mut self) -> Token {
        let (line, col) = (self.line, self.col);
        let mut text = String::new();
        while let Some(c) = self.peek() {
            if is_ident_continue(c) {
                text.push(c);
                self.advance();
            } else {
                break;
            }
        }

        let kind = lookup_keyword(&text).unwrap_or_else(|| TokenKind::Ident(text.clone()));
        Token::new(kind, text, line, col)
    }

    fn single(&mut self, kind: TokenKind, lexeme: &str) -> Token {
        let (line, col) = (self.line, self.col);
        self.advance();
        Token::new(kind, lexeme, line, col)
    }

    fn is_at_end(&self) -> bool {
        self.pos >= self.chars.len()
    }

    fn peek(&self) -> Option<char> {
        self.chars.get(self.pos).copied()
    }

    fn peek_next(&self) -> Option<char> {
        self.chars.get(self.pos + 1).copied()
    }

    fn advance(&mut self) -> Option<char> {
        let ch = self.chars.get(self.pos).copied()?;
        self.pos += 1;
        self.col += 1;
        Some(ch)
    }

    fn match_char(&mut self, expected: char) -> bool {
        if self.peek() == Some(expected) {
            self.advance();
            true
        } else {
            false
        }
    }
}

fn is_ident_start(c: char) -> bool {
    c == '_' || c.is_alphabetic()
}

fn is_ident_continue(c: char) -> bool {
    c == '_' || c.is_alphanumeric()
}

fn normalize_digit(c: char) -> Option<char> {
    if c.is_ascii_digit() {
        Some(c)
    } else if ('\u{0660}'..='\u{0669}').contains(&c) {
        let idx = (c as u32) - 0x0660;
        char::from_u32('0' as u32 + idx)
    } else {
        None
    }
}

fn is_digit_char(c: char) -> bool {
    normalize_digit(c).is_some()
}
