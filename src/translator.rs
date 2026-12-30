use crate::token::{keyword_to_arabic, keyword_to_english, lookup_keyword};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TargetLang {
    English,
    Arabic,
}

/// Converts Renad keywords, contextual type annotations, and built-in function
/// calls between Arabic and English while preserving string literals, comments,
/// indentation, formatting, and user variable names.
pub fn translate_source(source: &str, target: TargetLang) -> String {
    let chars: Vec<char> = source.chars().collect();
    let mut out = String::with_capacity(source.len());
    let mut i = 0;
    let mut after_colon = false;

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
            after_colon = false;
            continue;
        }

        if ch == '_' || ch.is_alphabetic() {
            let mut word = String::new();
            while i < chars.len() && (chars[i] == '_' || chars[i].is_alphanumeric()) {
                word.push(chars[i]);
                i += 1;
            }
            // Peek ahead (skipping spaces/tabs) to check if this is a function call.
            let mut j = i;
            while j < chars.len() && (chars[j] == ' ' || chars[j] == '\t') {
                j += 1;
            }
            let is_call = j < chars.len() && chars[j] == '(';

            let replaced = translate_word(&word, target, after_colon, is_call);
            out.push_str(replaced.unwrap_or(&word));
            after_colon = false;
            continue;
        }

        if ch == ':' {
            after_colon = true;
        } else if !matches!(ch, ' ' | '\t') {
            after_colon = false;
        }

        out.push(ch);
        i += 1;
    }

    out
}

fn translate_word(
    word: &str,
    target: TargetLang,
    after_colon: bool,
    is_call: bool,
) -> Option<&'static str> {
    // 1. Always translate reserved keywords.
    if let Some(kind) = lookup_keyword(word) {
        return match target {
            TargetLang::English => keyword_to_english(&kind),
            TargetLang::Arabic => keyword_to_arabic(&kind),
        };
    }

    // 2. Translate type annotations strictly after ':' (when not a call).
    if after_colon && !is_call {
        let t = match target {
            TargetLang::English => match word {
                "رقم" => Some("num"),
                "نص" => Some("str"),
                "منطقي" => Some("bool"),
                "مصفوفة" => Some("list"),
                "قاموس" => Some("map"),
                "فارغ" => Some("null"),
                "أي" | "اي" => Some("any"),
                _ => None,
            },
            TargetLang::Arabic => match word {
                "num" | "int" | "float" | "number" => Some("رقم"),
                "str" | "string" => Some("نص"),
                "bool" => Some("منطقي"),
                "list" | "array" => Some("مصفوفة"),
                "map" | "dict" => Some("قاموس"),
                "null" => Some("فارغ"),
                "any" => Some("أي"),
                _ => None,
            },
        };
        if t.is_some() {
            return t;
        }
    }

    // 3. Translate built-in function names only in call position: name(...)
    if !is_call {
        return None;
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
            "جا" => Some("sin"),
            "جتا" => Some("cos"),
            "ظا" => Some("tan"),
            "ظا_عكسي" => Some("atan2"),
            "أس" | "اس" => Some("pow"),
            "أدنى" | "ادنى" => Some("min"),
            "أقصى" | "اقصى" => Some("max"),
            "حصر" => Some("clamp"),
            "مزج" => Some("lerp"),
            "عشوائي" => Some("rand"),
            "الوقت_مللي" => Some("time_ms"),
            "متجه3" => Some("vec3"),
            "ضرب_نقطي3" => Some("dot3"),
            "ضرب_اتجاهي3" => Some("cross3"),
            "تطبيع3" => Some("norm3"),
            "مسافة3" => Some("dist3"),
            "خروج" => Some("exit"),
            _ => None,
        },
        TargetLang::Arabic => match word {
            "print" => Some("اطبع"),
            "input" => Some("أدخل"),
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
            "sin" => Some("جا"),
            "cos" => Some("جتا"),
            "tan" => Some("ظا"),
            "atan2" => Some("ظا_عكسي"),
            "pow" => Some("أس"),
            "min" => Some("أدنى"),
            "max" => Some("أقصى"),
            "clamp" => Some("حصر"),
            "lerp" => Some("مزج"),
            "rand" => Some("عشوائي"),
            "time_ms" => Some("الوقت_مللي"),
            "vec3" => Some("متجه3"),
            "dot3" => Some("ضرب_نقطي3"),
            "cross3" => Some("ضرب_اتجاهي3"),
            "norm3" => Some("تطبيع3"),
            "dist3" => Some("مسافة3"),
            "exit" => Some("خروج"),
            _ => None,
        },
    }
}
