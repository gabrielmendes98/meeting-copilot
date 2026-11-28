//! Bounded user text (`boundedText` in `src/meeting-history.ts`) and the small
//! JavaScript string semantics the port depends on: `.length` counts UTF-16 code
//! units, `.trim()` strips the ECMAScript whitespace set, and `.sort()` orders by
//! UTF-16 code units.

use std::cmp::Ordering;

/// JS `string.length`: the number of UTF-16 code units.
pub fn js_len(text: &str) -> usize {
    text.encode_utf16().count()
}

/// Characters removed by JS `String.prototype.trim` and matched by `\s`
/// (ECMAScript WhiteSpace and LineTerminator). Differs from Rust's
/// `char::is_whitespace`: U+FEFF is included, U+0085 is not.
pub fn is_js_whitespace(c: char) -> bool {
    matches!(
        c,
        '\u{9}' | '\u{a}' | '\u{b}' | '\u{c}' | '\u{d}' | ' ' | '\u{a0}' | '\u{1680}' | '\u{2000}'
            ..='\u{200a}'
                | '\u{2028}'
                | '\u{2029}'
                | '\u{202f}'
                | '\u{205f}'
                | '\u{3000}'
                | '\u{feff}'
    )
}

/// JS `String.prototype.trim`.
pub fn js_trim(text: &str) -> &str {
    text.trim_matches(is_js_whitespace)
}

/// JS `text.split(/\s+/).filter(Boolean)`.
pub fn js_split_whitespace(text: &str) -> impl Iterator<Item = &str> {
    text.split(is_js_whitespace).filter(|part| !part.is_empty())
}

/// Default JS `Array.prototype.sort` order for strings (UTF-16 code units).
pub fn js_cmp(a: &str, b: &str) -> Ordering {
    a.encode_utf16().cmp(b.encode_utf16())
}

/// JS `Number(string)`: surrounding whitespace is ignored, an empty string is 0,
/// `0x`/`0o`/`0b` integers and `Infinity` are accepted, anything else that is not
/// a plain decimal literal is NaN. Rust's float parser alone would also accept
/// `inf` and `nan`, which JS rejects.
pub fn js_number(text: &str) -> f64 {
    let text = js_trim(text);
    if text.is_empty() {
        return 0.0;
    }
    for (prefix, radix) in [
        ("0x", 16),
        ("0X", 16),
        ("0o", 8),
        ("0O", 8),
        ("0b", 2),
        ("0B", 2),
    ] {
        if let Some(digits) = text.strip_prefix(prefix) {
            if digits.is_empty() || !digits.chars().all(|c| c.is_digit(radix)) {
                return f64::NAN;
            }
            return digits
                .chars()
                .filter_map(|c| c.to_digit(radix))
                .fold(0.0, |total, digit| {
                    total * f64::from(radix) + f64::from(digit)
                });
        }
    }
    let unsigned = text.strip_prefix(['+', '-']).unwrap_or(text);
    if unsigned == "Infinity" {
        return if text.starts_with('-') {
            f64::NEG_INFINITY
        } else {
            f64::INFINITY
        };
    }
    let bytes = unsigned.as_bytes();
    let digits_from = |start: usize| {
        bytes[start..]
            .iter()
            .take_while(|b| b.is_ascii_digit())
            .count()
    };
    let integer = digits_from(0);
    let mut index = integer;
    let mut fraction = 0;
    if bytes.get(index) == Some(&b'.') {
        fraction = digits_from(index + 1);
        index += 1 + fraction;
    }
    if integer == 0 && fraction == 0 {
        return f64::NAN;
    }
    if matches!(bytes.get(index), Some(b'e' | b'E')) {
        index += 1;
        if matches!(bytes.get(index), Some(b'+' | b'-')) {
            index += 1;
        }
        let exponent = digits_from(index);
        if exponent == 0 {
            return f64::NAN;
        }
        index += exponent;
    }
    if index != bytes.len() {
        return f64::NAN;
    }
    text.parse().unwrap_or(f64::NAN)
}

/// Port of `boundedText` (`src/meeting-history.ts:16`). `None` stands for a value
/// that is not a string. The limit is checked on the untrimmed input, emptiness on
/// the trimmed input, and the trimmed text is returned.
pub fn bounded_text(
    input: Option<&str>,
    max: usize,
    label: &str,
    optional: bool,
) -> Result<String, String> {
    match input {
        Some(text) if js_len(text) <= max && (optional || !js_trim(text).is_empty()) => {
            Ok(js_trim(text).to_string())
        }
        _ => Err(format!(
            "{label} must {} {max} characters.",
            if optional {
                "contain at most"
            } else {
                "contain between 1 and"
            }
        )),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn bounded_text_matches_the_original_messages_and_limits() {
        assert_eq!(
            bounded_text(Some("  Title "), 160, "Title", false).unwrap(),
            "Title"
        );
        assert_eq!(
            bounded_text(Some(" "), 160, "Title", false).unwrap_err(),
            "Title must contain between 1 and 160 characters."
        );
        assert_eq!(
            bounded_text(None, 160, "Title", false).unwrap_err(),
            "Title must contain between 1 and 160 characters."
        );
        assert_eq!(bounded_text(Some(""), 10, "Notes", true).unwrap(), "");
        assert_eq!(
            bounded_text(Some(&"x".repeat(11)), 10, "Notes", true).unwrap_err(),
            "Notes must contain at most 10 characters."
        );
        // The limit counts UTF-16 code units of the untrimmed input, like JS `.length`.
        assert!(bounded_text(Some("😀😀"), 3, "Name", false).is_err());
        assert!(bounded_text(Some("😀"), 2, "Name", false).is_ok());
        assert!(bounded_text(Some("ab  "), 3, "Name", false).is_err());
    }

    #[test]
    fn js_string_helpers() {
        assert_eq!(js_len("São😀"), 5);
        assert_eq!(js_trim("\u{feff}\u{3000} a \n"), "a");
        assert_eq!(js_trim("\u{85}a"), "\u{85}a");
        assert_eq!(
            js_split_whitespace("  ROLLBACK \t deployment ").collect::<Vec<_>>(),
            ["ROLLBACK", "deployment"]
        );
        assert_eq!(js_cmp("\u{ffff}", "😀"), Ordering::Greater);
        assert_eq!(js_cmp("alt", "ctrl"), Ordering::Less);
    }

    #[test]
    fn js_number_follows_string_to_number() {
        for (input, expected) in [
            ("30", 30.0),
            (" 65 ", 65.0),
            ("", 0.0),
            ("1e2", 100.0),
            ("50.", 50.0),
            (".5", 0.5),
            ("+40", 40.0),
            ("0x40", 64.0),
            ("0b11", 3.0),
            ("0o17", 15.0),
            ("-Infinity", f64::NEG_INFINITY),
        ] {
            assert_eq!(js_number(input), expected, "{input:?}");
        }
        for input in [
            "NaN", "inf", "infinity", "abc", "1e", "1_0", "-0x10", "0x", ".", "5 5", "e5",
        ] {
            assert!(js_number(input).is_nan(), "{input:?}");
        }
    }
}
