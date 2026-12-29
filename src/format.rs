//! Deterministic formatting and parsing helpers for the TUI.

use std::fmt;

/// Replace control characters (including escape sequences and line breaks)
/// with spaces so untrusted index text is safe to render in a terminal.
pub fn sanitize_text(text: &str) -> String {
    text.chars()
        .map(|c| if c.is_control() { ' ' } else { c })
        .collect()
}

/// Format a byte count using binary units (1 KiB = 1024 B).
///
/// Byte counts below 1 KiB are printed exactly. Larger values use one decimal
/// place and the largest binary unit up to TiB.
pub fn format_bytes(bytes: u64) -> String {
    const UNITS: [&str; 4] = ["KiB", "MiB", "GiB", "TiB"];
    if bytes < 1024 {
        return format!("{bytes} B");
    }
    let bytes_f = bytes as f64;
    let mut unit = 0usize;
    let mut divisor = 1024.0f64;
    while unit + 1 < UNITS.len() && bytes_f / divisor >= 1024.0 {
        unit += 1;
        divisor *= 1024.0;
    }
    // Byte counts are integers, so floating point here is only a formatting
    // choice, not accounting math.
    format!("{:.1} {}", bytes_f / divisor, UNITS[unit])
}

/// Format `part` as a percentage of `total` with one decimal place.
pub fn format_percent(part: u64, total: u64) -> String {
    if total == 0 {
        return "0.0%".to_string();
    }
    let percent = (part as f64) * 100.0 / (total as f64);
    format!("{percent:.1}%")
}

/// Format a timestamp for compact list display.
pub fn format_timestamp(timestamp: Option<&str>) -> String {
    match timestamp {
        None => "unknown time".to_string(),
        Some(raw) => {
            let trimmed = raw.trim();
            if trimmed.is_empty() {
                return "unknown time".to_string();
            }
            if trimmed.chars().count() >= 16 {
                let prefix: String = trimmed.chars().take(16).collect();
                sanitize_text(&prefix.replacen('T', " ", 1))
            } else {
                sanitize_text(trimmed)
            }
        }
    }
}

/// Error returned when parsing a target size.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum TargetParseError {
    Empty,
    InvalidNumber,
    AmbiguousDecimalUnit(String),
    UnknownUnit(String),
    Zero,
    NotWholeBytes,
    Overflow,
}

impl fmt::Display for TargetParseError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Empty => write!(f, "enter a target size (for example '10 GiB')"),
            Self::InvalidNumber => write!(f, "invalid number"),
            Self::AmbiguousDecimalUnit(unit) => write!(
                f,
                "'{unit}' is ambiguous; use '{}' (binary units, 1 KiB = 1024 B)",
                match unit.to_ascii_lowercase().as_str() {
                    "kb" => "KiB",
                    "mb" => "MiB",
                    "gb" => "GiB",
                    _ => "TiB",
                }
            ),
            Self::UnknownUnit(unit) => write!(
                f,
                "unknown unit '{unit}'; use B, K/KiB, M/MiB, G/GiB, T/TiB"
            ),
            Self::Zero => write!(f, "target must be greater than zero"),
            Self::NotWholeBytes => write!(f, "value is not a whole number of bytes"),
            Self::Overflow => write!(f, "target is too large"),
        }
    }
}

impl std::error::Error for TargetParseError {}

/// Parse a target byte amount using binary units.
///
/// Accepted forms: raw digits (bytes), `B`, `KiB`/`K`, `MiB`/`M`, `GiB`/`G`,
/// `TiB`/`T` (case-insensitive, optional whitespace before the suffix).
/// Fractions are accepted only when they resolve to a whole number of bytes.
/// Ambiguous decimal-looking units (`KB`, `MB`, `GB`, `TB`) are rejected.
pub fn parse_byte_target(input: &str) -> Result<u64, TargetParseError> {
    let text = input.trim();
    if text.is_empty() {
        return Err(TargetParseError::Empty);
    }

    let bytes = text.as_bytes();
    let mut index = 0usize;
    let mut integer_digits = String::new();
    while index < bytes.len() && bytes[index].is_ascii_digit() {
        integer_digits.push(bytes[index] as char);
        index += 1;
    }
    if integer_digits.is_empty() {
        return Err(TargetParseError::InvalidNumber);
    }

    let mut fraction_digits = String::new();
    if index < bytes.len() && bytes[index] == b'.' {
        index += 1;
        while index < bytes.len() && bytes[index].is_ascii_digit() {
            fraction_digits.push(bytes[index] as char);
            index += 1;
        }
        if fraction_digits.is_empty() {
            return Err(TargetParseError::InvalidNumber);
        }
    }

    // A second decimal point or other punctuation before the unit is invalid.
    while index < bytes.len() && bytes[index].is_ascii_whitespace() {
        index += 1;
    }
    let unit_text = &text[index..];
    if !unit_text.is_empty() && !unit_text.chars().all(|c| c.is_ascii_alphabetic()) {
        return Err(TargetParseError::InvalidNumber);
    }

    let power = match unit_text.to_ascii_lowercase().as_str() {
        "" | "b" => 0u32,
        "k" | "kib" => 1,
        "m" | "mib" => 2,
        "g" | "gib" => 3,
        "t" | "tib" => 4,
        "kb" | "mb" | "gb" | "tb" => {
            return Err(TargetParseError::AmbiguousDecimalUnit(
                unit_text.to_string(),
            ));
        }
        _ => return Err(TargetParseError::UnknownUnit(unit_text.to_string())),
    };

    let decimals = fraction_digits.len() as u32;
    if decimals > 18 {
        return Err(TargetParseError::Overflow);
    }
    let ten_pow: u128 = 10u128.pow(decimals);
    let integer: u128 = integer_digits
        .parse()
        .map_err(|_| TargetParseError::Overflow)?;
    let fraction: u128 = if fraction_digits.is_empty() {
        0
    } else {
        fraction_digits
            .parse()
            .map_err(|_| TargetParseError::Overflow)?
    };
    let numerator = integer
        .checked_mul(ten_pow)
        .and_then(|value| value.checked_add(fraction))
        .ok_or(TargetParseError::Overflow)?;
    let scale: u128 = 1024u128.pow(power);
    let scaled = numerator
        .checked_mul(scale)
        .ok_or(TargetParseError::Overflow)?;
    if scaled % ten_pow != 0 {
        return Err(TargetParseError::NotWholeBytes);
    }
    let value = scaled / ten_pow;
    if value == 0 {
        return Err(TargetParseError::Zero);
    }
    u64::try_from(value).map_err(|_| TargetParseError::Overflow)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn format_bytes_uses_binary_units() {
        assert_eq!(format_bytes(0), "0 B");
        assert_eq!(format_bytes(1), "1 B");
        assert_eq!(format_bytes(1023), "1023 B");
        assert_eq!(format_bytes(1024), "1.0 KiB");
        assert_eq!(format_bytes(1536), "1.5 KiB");
        assert_eq!(format_bytes(1024 * 1024), "1.0 MiB");
        assert_eq!(format_bytes(3 * 1024 * 1024 * 1024), "3.0 GiB");
        assert_eq!(format_bytes(2 * 1024u64.pow(4)), "2.0 TiB");
        assert_eq!(format_bytes(u64::MAX), "16777216.0 TiB");
    }

    #[test]
    fn format_percent_handles_zero_total() {
        assert_eq!(format_percent(0, 0), "0.0%");
        assert_eq!(format_percent(1, 4), "25.0%");
        assert_eq!(format_percent(1, 3), "33.3%");
    }

    #[test]
    fn format_timestamp_trims_and_replaces_t() {
        assert_eq!(format_timestamp(None), "unknown time");
        assert_eq!(format_timestamp(Some("")), "unknown time");
        assert_eq!(
            format_timestamp(Some("2026-12-29T11:30:00Z")),
            "2026-12-29 11:30"
        );
        assert_eq!(format_timestamp(Some("short")), "short");
        // Multi-byte timestamps must not panic on slicing.
        assert_eq!(
            format_timestamp(Some("日本語のタイムスタンプです")),
            "日本語のタイムスタンプです"
        );
        // Control characters are sanitized.
        let sanitized = format_timestamp(Some("2026-12-29T11:30:00Z\n\x1b[2J"));
        assert!(!sanitized.contains('\n'));
        assert!(!sanitized.contains('\x1b'));
    }

    #[test]
    fn sanitize_text_replaces_controls() {
        assert_eq!(sanitize_text("a\x1b[2Jb\nc\td"), "a [2Jb c d");
        assert_eq!(sanitize_text("plain"), "plain");
    }

    #[test]
    fn parse_raw_bytes() {
        assert_eq!(parse_byte_target("1"), Ok(1));
        assert_eq!(parse_byte_target(" 4096 "), Ok(4096));
        assert_eq!(parse_byte_target("0 B"), Err(TargetParseError::Zero));
        assert_eq!(parse_byte_target("12 B"), Ok(12));
    }

    #[test]
    fn parse_binary_units() {
        assert_eq!(parse_byte_target("1 KiB"), Ok(1024));
        assert_eq!(parse_byte_target("1k"), Ok(1024));
        assert_eq!(parse_byte_target("2M"), Ok(2 * 1024 * 1024));
        assert_eq!(parse_byte_target("3 GiB"), Ok(3 * 1024 * 1024 * 1024));
        assert_eq!(parse_byte_target("4tib"), Ok(4 * 1024u64.pow(4)));
    }

    #[test]
    fn parse_exact_fractions() {
        assert_eq!(parse_byte_target("1.5 KiB"), Ok(1536));
        assert_eq!(parse_byte_target("0.5 MiB"), Ok(512 * 1024));
        assert_eq!(parse_byte_target("0.25 GiB"), Ok(256 * 1024 * 1024));
    }

    #[test]
    fn parse_rejects_fraction_that_is_not_whole_bytes() {
        assert_eq!(
            parse_byte_target("0.1 KiB"),
            Err(TargetParseError::NotWholeBytes)
        );
        assert_eq!(
            parse_byte_target("1.5 B"),
            Err(TargetParseError::NotWholeBytes)
        );
    }

    #[test]
    fn parse_rejects_ambiguous_decimal_units() {
        for (input, suggestion) in [
            ("1 KB", "KiB"),
            ("1 MB", "MiB"),
            ("1 GB", "GiB"),
            ("1 TB", "TiB"),
        ] {
            let error = parse_byte_target(input).unwrap_err();
            let message = error.to_string();
            assert!(message.contains("ambiguous"), "{message}");
            assert!(message.contains(suggestion), "{message}");
        }
    }

    #[test]
    fn parse_rejects_invalid_empty_and_zero_input() {
        assert_eq!(parse_byte_target(""), Err(TargetParseError::Empty));
        assert_eq!(parse_byte_target("   "), Err(TargetParseError::Empty));
        assert_eq!(
            parse_byte_target("-1 GiB"),
            Err(TargetParseError::InvalidNumber)
        );
        assert_eq!(
            parse_byte_target("1.2.3 GiB"),
            Err(TargetParseError::InvalidNumber)
        );
        assert_eq!(
            parse_byte_target("1..2"),
            Err(TargetParseError::InvalidNumber)
        );
        assert_eq!(
            parse_byte_target("1 XiB"),
            Err(TargetParseError::UnknownUnit("XiB".to_string()))
        );
        assert_eq!(parse_byte_target("0"), Err(TargetParseError::Zero));
        assert_eq!(parse_byte_target("0 GiB"), Err(TargetParseError::Zero));
        assert_eq!(parse_byte_target("G"), Err(TargetParseError::InvalidNumber));
    }

    #[test]
    fn parse_rejects_overflow() {
        assert_eq!(
            parse_byte_target("999999999999999999999999999999"),
            Err(TargetParseError::Overflow)
        );
        assert_eq!(
            parse_byte_target("999999999 TiB"),
            Err(TargetParseError::Overflow)
        );
    }
}
