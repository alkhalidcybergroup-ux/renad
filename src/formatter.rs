/// Formats Renad source files cleanly without altering string literal contents:
/// - Converts leading indentation tabs to 4 spaces (tab-stop aligned)
/// - Trims trailing whitespace outside string literals
/// - Collapses excessive consecutive blank lines (max 1)
/// - Ensures a single trailing newline at end of file
pub fn format_source(source: &str) -> String {
    let mut lines: Vec<String> = Vec::new();
    let mut blank_run = 0usize;
    let mut in_quote: Option<char> = None;

    for raw_line in source.lines() {
        if let Some(q) = in_quote {
            // Inside a multi-line string literal: preserve content verbatim.
            lines.push(raw_line.to_string());
            let mut chars = raw_line.chars().peekable();
            while let Some(c) = chars.next() {
                if c == '\\' {
                    let _ = chars.next();
                } else if c == q {
                    in_quote = None;
                    break;
                }
            }
            blank_run = 0;
            continue;
        }

        // Convert leading indentation tabs to spaces using 4-space tab stops.
        let mut normalized = String::with_capacity(raw_line.len());
        let mut col = 0usize;
        let mut chars = raw_line.chars().peekable();
        while let Some(&c) = chars.peek() {
            if c == ' ' {
                normalized.push(' ');
                col += 1;
                chars.next();
            } else if c == '\t' {
                let add = 4 - (col % 4);
                for _ in 0..add {
                    normalized.push(' ');
                }
                col += add;
                chars.next();
            } else {
                break;
            }
        }

        // Copy remainder verbatim while tracking string literals and comments.
        let mut line_quote: Option<char> = None;
        let mut in_comment = false;
        while let Some(c) = chars.next() {
            normalized.push(c);
            if in_comment {
                continue;
            }
            if let Some(q) = line_quote {
                if c == '\\' {
                    if let Some(esc) = chars.next() {
                        normalized.push(esc);
                    }
                } else if c == q {
                    line_quote = None;
                }
            } else if c == '#' {
                in_comment = true;
            } else if c == '"' || c == '\'' {
                line_quote = Some(c);
            }
        }
        in_quote = line_quote;

        let final_line = if in_quote.is_some() {
            // Do not trim trailing whitespace if line ends inside an open string.
            normalized
        } else {
            normalized.trim_end().to_string()
        };

        if final_line.is_empty() && in_quote.is_none() {
            blank_run += 1;
            if blank_run <= 1 && !lines.is_empty() {
                lines.push(String::new());
            }
        } else {
            blank_run = 0;
            lines.push(final_line);
        }
    }

    while lines.last().map(|l| l.is_empty()).unwrap_or(false) {
        lines.pop();
    }

    let mut out = lines.join("\n");
    if !out.is_empty() {
        out.push('\n');
    }
    out
}
