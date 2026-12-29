use crate::token::{keyword_to_arabic, keyword_to_english, lookup_keyword};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TargetLang {
    English,
    Arabic,
}

/// Converts Renad keywords and built-in function names between Arabic and English
/// while preserving string literals, comments, indentation, and formatting.
pub fn translate_source(source: &str, target: TargetLang) -> String {
    let chars: Vec<char> = source.chars().collect();
    let mut out = String::with_capacity(source.len());
    let mut i = 0;

    while i < chars.len() {
        let ch = chars[i];

        if ch == '#' {
            while i < chars.len() && chars[i] != '\n' {
                out.push(chars[i]);
                i += 1;
            }
            continue;
        }

        if ch == '"' || ch == '\'' {
            let quote = ch;
            out.push(ch);
            i += 1;
            while i < chars.len() {
                let c = chars[i];
                out.push(c);
                i += 1;
                if c == '\\' && i < chars.len() {
                    out.push(chars[i]);
                    i += 1;
                } else if c == quote {
                    break;
                }
            }
            continue;
        }

        if ch == '_' || ch.is_alphabetic() {
            let mut word = String::new();
            while i < chars.len() && (chars[i] == '_' || chars[i].is_alphanumeric()) {
                word.push(chars[i]);
                i += 1;
            }
            let replaced = translate_word(&word, target);
            out.push_str(replaced.unwrap_or(&word));
            continue;
        }

        out.push(ch);
        i += 1;
    }

    out
}

fn translate_word(word: &str, target: TargetLang) -> Option<&'static str> {
    if let Some(kind) = lookup_keyword(word) {
        return match target {
            TargetLang::English => keyword_to_english(&kind),
            TargetLang::Arabic => keyword_to_arabic(&kind),
        };
    }

    match target {
        TargetLang::English => match word {
            "اطبع" => Some("print"),
            "ادخل" | "أدخل" => Some("input"),
            "طول" => Some("len"),
            "مفاتيح" => Some("keys"),
            "أضف" | "اضف" => Some("push"),
            "نص" => Some("str"),
            "رقم" => Some("num"),
            "نوع" => Some("type"),
            "اقرأ_ملف" | "اقرا_ملف" => Some("read_file"),
            "اكتب_ملف" => Some("write_file"),
            "مطلق" => Some("abs"),
            "جذر" => Some("sqrt"),
            "أرضية" | "ارضية" => Some("floor"),
            "سقف" => Some("ceil"),
            "خروج" => Some("exit"),
            _ => None,
        },
        TargetLang::Arabic => match word {
            "print" => Some("اطبع"),
            "input" => Some("ادخل"),
            "len" => Some("طول"),
            "keys" => Some("مفاتيح"),
            "push" => Some("أضف"),
            "str" => Some("نص"),
            "num" => Some("رقم"),
            "type" => Some("نوع"),
            "read_file" => Some("اقرأ_ملف"),
            "write_file" => Some("اكتب_ملف"),
            "abs" => Some("مطلق"),
            "sqrt" => Some("جذر"),
            "floor" => Some("أرضية"),
            "ceil" => Some("سقف"),
            "exit" => Some("خروج"),
            _ => None,
        },
    }
}
