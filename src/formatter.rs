/// Formats Renad source files cleanly:
/// - Converts tabs to 4 spaces
/// - Trims trailing whitespace
/// - Collapses excessive consecutive blank lines (max 1)
/// - Ensures a single trailing newline at end of file
pub fn format_source(source: &str) -> String {
    let mut lines: Vec<String> = Vec::new();
    let mut blank_run = 0usize;

    for raw_line in source.lines() {
        let normalized = raw_line.replace('\t', "    ");
        let trimmed_end = normalized.trim_end().to_string();

        if trimmed_end.is_empty() {
            blank_run += 1;
            if blank_run <= 1 && !lines.is_empty() {
                lines.push(String::new());
            }
        } else {
            blank_run = 0;
            lines.push(trimmed_end);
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
