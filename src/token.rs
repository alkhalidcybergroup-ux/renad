#[derive(Debug, Clone, PartialEq)]
pub enum TokenKind {
    // Keywords (dual-syntax: English & Arabic map to the exact same token)
    Let,      // let | متغير
    Fn,       // fn | دالة
    Return,   // return | أرجع | ارجع
    If,       // if | إذا | اذا
    Elif,     // elif | وإذا | واذا
    Else,     // else | وإلا | والا
    While,    // while | طالما
    For,      // for | لكل
    In,       // in | في
    Break,    // break | توقف
    Continue, // continue | تابع
    Import,   // import | استيراد
    Extern,   // extern | خارجي
    True,     // true | صحيح
    False,    // false | خطأ | خطا
    Null,     // null | فارغ
    And,      // and | و
    Or,       // or | أو | او
    Not,      // not | ليس

    // Literals & identifiers
    Ident(String),
    Number(f64),
    StringLit(String),

    // Operators
    Plus,    // +
    Minus,   // -
    Star,    // *
    Slash,   // /
    Percent, // %
    Eq,      // =
    EqEq,    // ==
    BangEq,  // !=
    Lt,      // <
    LtEq,    // <=
    Gt,      // >
    GtEq,    // >=

    // Delimiters
    LParen,   // (
    RParen,   // )
    LBracket, // [
    RBracket, // ]
    LBrace,   // {
    RBrace,   // }
    Comma,    // ,
    Colon,    // :
    Arrow,    // ->

    // Layout
    Newline,
    Indent,
    Dedent,
    Eof,
}

#[derive(Debug, Clone)]
pub struct Token {
    pub kind: TokenKind,
    pub lexeme: String,
    pub line: usize,
    pub col: usize,
}

impl Token {
    pub fn new(kind: TokenKind, lexeme: impl Into<String>, line: usize, col: usize) -> Self {
        Self {
            kind,
            lexeme: lexeme.into(),
            line,
            col,
        }
    }
}

pub fn lookup_keyword(word: &str) -> Option<TokenKind> {
    match word {
        "let" | "متغير" => Some(TokenKind::Let),
        "fn" | "دالة" => Some(TokenKind::Fn),
        "return" | "أرجع" | "ارجع" => Some(TokenKind::Return),
        "if" | "إذا" | "اذا" => Some(TokenKind::If),
        "elif" | "وإذا" | "واذا" => Some(TokenKind::Elif),
        "else" | "وإلا" | "والا" => Some(TokenKind::Else),
        "while" | "طالما" => Some(TokenKind::While),
        "for" | "لكل" => Some(TokenKind::For),
        "in" | "في" => Some(TokenKind::In),
        "break" | "توقف" => Some(TokenKind::Break),
        "continue" | "تابع" => Some(TokenKind::Continue),
        "import" | "استيراد" => Some(TokenKind::Import),
        "extern" | "خارجي" => Some(TokenKind::Extern),
        "true" | "صحيح" => Some(TokenKind::True),
        "false" | "خطأ" | "خطا" => Some(TokenKind::False),
        "null" | "فارغ" => Some(TokenKind::Null),
        "and" | "و" => Some(TokenKind::And),
        "or" | "أو" | "او" => Some(TokenKind::Or),
        "not" | "ليس" => Some(TokenKind::Not),
        _ => None,
    }
}

pub fn keyword_to_english(kind: &TokenKind) -> Option<&'static str> {
    match kind {
        TokenKind::Let => Some("let"),
        TokenKind::Fn => Some("fn"),
        TokenKind::Return => Some("return"),
        TokenKind::If => Some("if"),
        TokenKind::Elif => Some("elif"),
        TokenKind::Else => Some("else"),
        TokenKind::While => Some("while"),
        TokenKind::For => Some("for"),
        TokenKind::In => Some("in"),
        TokenKind::Break => Some("break"),
        TokenKind::Continue => Some("continue"),
        TokenKind::Import => Some("import"),
        TokenKind::Extern => Some("extern"),
        TokenKind::True => Some("true"),
        TokenKind::False => Some("false"),
        TokenKind::Null => Some("null"),
        TokenKind::And => Some("and"),
        TokenKind::Or => Some("or"),
        TokenKind::Not => Some("not"),
        _ => None,
    }
}

pub fn keyword_to_arabic(kind: &TokenKind) -> Option<&'static str> {
    match kind {
        TokenKind::Let => Some("متغير"),
        TokenKind::Fn => Some("دالة"),
        TokenKind::Return => Some("أرجع"),
        TokenKind::If => Some("إذا"),
        TokenKind::Elif => Some("وإذا"),
        TokenKind::Else => Some("وإلا"),
        TokenKind::While => Some("طالما"),
        TokenKind::For => Some("لكل"),
        TokenKind::In => Some("في"),
        TokenKind::Break => Some("توقف"),
        TokenKind::Continue => Some("تابع"),
        TokenKind::Import => Some("استيراد"),
        TokenKind::Extern => Some("خارجي"),
        TokenKind::True => Some("صحيح"),
        TokenKind::False => Some("خطأ"),
        TokenKind::Null => Some("فارغ"),
        TokenKind::And => Some("و"),
        TokenKind::Or => Some("أو"),
        TokenKind::Not => Some("ليس"),
        _ => None,
    }
}
