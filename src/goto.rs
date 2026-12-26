//! Flexible "go to" target parsing and resolution.
//!
//! Accepted forms (all trimmed, full-width `：，％` are normalized):
//! - `42`          line 42, caret at the first non-whitespace character
//! - `42:8`        line 42, column 8 (1-based, clamped to the end of the line)
//! - `:8`          column 8 on the current line
//! - `50%`         proportional position in the document (`0%` first line, `100%` last)
//! - `+10`, `-5`   relative to the current line (clamped to the document)
//! - `+10:3`, `50%:1`, `-5:2` — column can be combined with any form above.

use crate::document::line_char_range;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct GotoPosition {
    /// 0-based logical line.
    pub line0: usize,
    /// 0-based character column inside the line.
    pub col0: usize,
    /// Character index (as used by `TextEdit` cursors) of the resolved caret.
    pub caret: usize,
}

#[derive(Clone, Debug, PartialEq)]
enum Target {
    Absolute(usize),
    Relative(isize),
    Percent(f64),
    None,
}

fn normalize(input: &str) -> String {
    input
        .trim()
        .replace('：', ":")
        .replace('，', ",")
        .replace('％', "%")
        .replace('＋', "+")
        .replace('－', "-")
}

fn parse_column(raw: &str) -> Result<usize, String> {
    let raw = raw.trim();
    if raw.is_empty() {
        return Err("冒号后需要填写列号".to_owned());
    }
    let col: usize = raw
        .parse()
        .ok()
        .filter(|c| *c >= 1)
        .ok_or_else(|| "列号需为大于 0 的整数".to_owned())?;
    Ok(col)
}

fn parse_target(main: &str) -> Result<Target, String> {
    if main.is_empty() {
        return Ok(Target::None);
    }
    if let Some(num) = main.strip_suffix('%') {
        let pct: f64 = num
            .trim()
            .parse()
            .ok()
            .filter(|p: &f64| p.is_finite())
            .ok_or_else(|| "百分比需为 0 到 100 之间的数字".to_owned())?;
        if !(0.0..=100.0).contains(&pct) {
            return Err("百分比需在 0 到 100 之间".to_owned());
        }
        return Ok(Target::Percent(pct));
    }
    if let Some(rest) = main.strip_prefix('+') {
        let delta: isize = rest
            .trim()
            .parse()
            .map_err(|_| "相对行号需写成 +10 或 -5".to_owned())?;
        return Ok(Target::Relative(delta));
    }
    if let Some(rest) = main.strip_prefix('-') {
        let delta: isize = rest
            .trim()
            .parse()
            .map_err(|_| "相对行号需写成 +10 或 -5".to_owned())?;
        return Ok(Target::Relative(-delta));
    }
    let line: usize = main
        .parse()
        .map_err(|_| "无法识别输入。支持行号 42、行:列 42:8、百分比 50% 或相对行 +10 / -5".to_owned())?;
    if line == 0 {
        return Err("行号从 1 开始".to_owned());
    }
    Ok(Target::Absolute(line))
}

/// Resolve go-to input against the current document text and cursor line (0-based).
pub fn resolve(text: &str, current_line0: usize, input: &str) -> Result<GotoPosition, String> {
    let normalized = normalize(input);
    if normalized.is_empty() {
        return Err("请输入行号、行:列、百分比（50%）或相对行（+10 / -5）".to_owned());
    }
    let total_lines = crate::document::line_count(text).max(1);
    let current_line0 = current_line0.min(total_lines - 1);

    let (main, col_raw) = match normalized.find([':', ',']) {
        Some(idx) => (&normalized[..idx], Some(&normalized[idx + 1..])),
        None => (normalized.as_str(), None),
    };
    let target = parse_target(main.trim())?;
    let column = match col_raw {
        Some(raw) => Some(parse_column(raw)?),
        None => None,
    };

    let line0 = match target {
        Target::None => current_line0,
        Target::Absolute(line) => {
            if line > total_lines {
                return Err(format!("行号需在 1 到 {total_lines} 之间"));
            }
            line - 1
        }
        Target::Relative(delta) => {
            let target = current_line0 as isize + delta;
            target.clamp(0, (total_lines - 1) as isize) as usize
        }
        Target::Percent(pct) => {
            let max_line = (total_lines - 1) as f64;
            (((pct / 100.0) * max_line).round() as usize).min(total_lines - 1)
        }
    };

    let range = line_char_range(text, line0);
    let line_len = range.end.saturating_sub(range.start);
    let offset = match column {
        Some(col) => (col - 1).min(line_len),
        None => {
            // Default: first non-whitespace character of the line.
            let line_slice = text
                .chars()
                .skip(range.start)
                .take(line_len)
                .collect::<String>();
            line_slice.chars().take_while(|c| *c == ' ' || *c == '\t').count()
        }
    };
    Ok(GotoPosition { line0, col0: offset, caret: range.start + offset })
}

#[cfg(test)]
mod tests {
    use super::*;

    const TEXT: &str = "l1\n  l2\nl3 long line\nl4\n";

    #[test]
    fn line_and_indent() {
        let pos = resolve(TEXT, 0, "2").unwrap();
        assert_eq!((pos.line0, pos.col0, pos.caret), (1, 2, 5));
        // Clamped column at end of line; first line handling.
        let pos = resolve(TEXT, 0, "1:99").unwrap();
        assert_eq!((pos.line0, pos.col0, pos.caret), (0, 2, 2));
        // Column-only relative to the current line.
        let pos = resolve(TEXT, 2, ":4").unwrap();
        assert_eq!((pos.line0, pos.col0), (2, 3));
        // Full-width punctuation is normalized.
        let pos = resolve(TEXT, 0, "3：4").unwrap();
        assert_eq!((pos.line0, pos.col0), (2, 3));
    }

    #[test]
    fn percent_and_relative() {
        let pos = resolve(TEXT, 0, "50%").unwrap();
        assert_eq!(pos.line0, 2); // 4 lines: round(0.5 * 3) = 2
        let pos = resolve(TEXT, 0, "0%").unwrap();
        assert_eq!(pos.line0, 0);
        let pos = resolve(TEXT, 0, "100%").unwrap();
        assert_eq!(pos.line0, 4);
        let pos = resolve(TEXT, 2, "-2").unwrap();
        assert_eq!(pos.line0, 0);
        let pos = resolve(TEXT, 1, "+1:6").unwrap();
        assert_eq!((pos.line0, pos.col0), (2, 5));
        // Relative positions clamp instead of failing.
        let pos = resolve(TEXT, 0, "-5").unwrap();
        assert_eq!(pos.line0, 0);
        let pos = resolve(TEXT, 0, "+99").unwrap();
        assert_eq!(pos.line0, 4);
    }

    #[test]
    fn errors_are_actionable() {
        assert!(resolve(TEXT, 0, "").unwrap_err().contains("请输入"));
        assert!(resolve(TEXT, 0, "0").unwrap_err().contains("从 1 开始"));
        assert!(resolve(TEXT, 0, "99").unwrap_err().contains("1 到 5"));
        assert!(resolve(TEXT, 0, "150%").unwrap_err().contains("0 到 100"));
        assert!(resolve(TEXT, 0, "4:0").unwrap_err().contains("大于 0"));
        assert!(resolve(TEXT, 0, "abc").unwrap_err().contains("无法识别"));
        assert!(resolve(TEXT, 0, "2:").unwrap_err().contains("列号"));
        assert!(resolve(TEXT, 0, "+").unwrap_err().contains("+10"));
    }
}
