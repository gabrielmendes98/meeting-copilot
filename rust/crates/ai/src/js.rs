//! JavaScript string semantics the original relied on: lengths and slices in UTF-16
//! code units (`.length`, `.slice`), `String.prototype.trim`, `JSON.stringify` string
//! escaping, and truthiness of parsed JSON values.
//!
//! A JS slice can split a surrogate pair, so sliced text is kept as UTF-16 code units
//! and written to JSON the way `JSON.stringify` writes a lone surrogate (`\udXXX`).

use serde_json::Value;

/// `s.slice(0, n)`, in UTF-16 code units.
pub(crate) fn head_units(s: &str, n: usize) -> Vec<u16> {
    s.encode_utf16().take(n).collect()
}

/// `s.slice(-n)`, in UTF-16 code units (`n` larger than the string keeps all of it).
pub(crate) fn tail_units(s: &str, n: usize) -> Vec<u16> {
    let units: Vec<u16> = s.encode_utf16().collect();
    let start = units.len().saturating_sub(n);
    units[start..].to_vec()
}

/// `s.slice(0, n)` as a Rust string; a surrogate pair cut in half is dropped.
pub(crate) fn head_string(s: &str, n: usize) -> String {
    let mut out = String::new();
    let mut used = 0;
    for c in s.chars() {
        used += c.len_utf16();
        if used > n {
            break;
        }
        out.push(c);
    }
    out
}

/// Characters `String.prototype.trim` removes: WhiteSpace (including U+FEFF and every
/// `Zs` space) and LineTerminator. Unlike `char::is_whitespace`, U+0085 is kept.
fn is_js_space(c: char) -> bool {
    matches!(
        c,
        '\t' | '\n'
            | '\u{B}'
            | '\u{C}'
            | '\r'
            | ' '
            | '\u{A0}'
            | '\u{1680}'
            | '\u{2000}'..='\u{200A}'
            | '\u{2028}'
            | '\u{2029}'
            | '\u{202F}'
            | '\u{205F}'
            | '\u{3000}'
            | '\u{FEFF}'
    )
}

/// `String.prototype.trim`.
pub(crate) fn trim(s: &str) -> &str {
    s.trim_matches(is_js_space)
}

/// Appends `JSON.stringify(s)` for a string given as UTF-16 code units.
pub(crate) fn write_json_units(units: &[u16], out: &mut String) {
    out.push('"');
    for item in char::decode_utf16(units.iter().copied()) {
        match item {
            Ok(c) => push_escaped(c, out),
            Err(lone) => {
                out.push_str(&format!("\\u{:04x}", lone.unpaired_surrogate()));
            }
        }
    }
    out.push('"');
}

/// Appends `JSON.stringify(s)`.
pub(crate) fn write_json_str(s: &str, out: &mut String) {
    out.push('"');
    for c in s.chars() {
        push_escaped(c, out);
    }
    out.push('"');
}

fn push_escaped(c: char, out: &mut String) {
    match c {
        '"' => out.push_str("\\\""),
        '\\' => out.push_str("\\\\"),
        '\u{8}' => out.push_str("\\b"),
        '\u{C}' => out.push_str("\\f"),
        '\n' => out.push_str("\\n"),
        '\r' => out.push_str("\\r"),
        '\t' => out.push_str("\\t"),
        c if (c as u32) < 0x20 => out.push_str(&format!("\\u{:04x}", c as u32)),
        c => out.push(c),
    }
}

/// JS truthiness of a parsed JSON value.
pub(crate) fn truthy(value: &Value) -> bool {
    match value {
        Value::Null => false,
        Value::Bool(b) => *b,
        Value::Number(n) => n.as_f64().is_some_and(|f| f != 0.0),
        Value::String(s) => !s.is_empty(),
        Value::Array(_) | Value::Object(_) => true,
    }
}

/// `new Date(ms).toISOString()`.
pub(crate) fn iso_date(ms: i64) -> String {
    let days = ms.div_euclid(86_400_000);
    let in_day = ms.rem_euclid(86_400_000);
    // Civil-from-days (Howard Hinnant), proleptic Gregorian calendar.
    let z = days + 719_468;
    let era = z.div_euclid(146_097);
    let doe = z.rem_euclid(146_097);
    let yoe = (doe - doe / 1_460 + doe / 36_524 - doe / 146_096) / 365;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let day = doy - (153 * mp + 2) / 5 + 1;
    let month = if mp < 10 { mp + 3 } else { mp - 9 };
    let year = yoe + era * 400 + i64::from(month <= 2);
    let year = if (0..=9999).contains(&year) {
        format!("{year:04}")
    } else if year < 0 {
        format!("-{:06}", -year)
    } else {
        format!("+{year:06}")
    };
    format!(
        "{year}-{month:02}-{day:02}T{:02}:{:02}:{:02}.{:03}Z",
        in_day / 3_600_000,
        in_day / 60_000 % 60,
        in_day / 1_000 % 60,
        in_day % 1_000
    )
}
