//! Helpers for the loosely formatted leaf values in `nvidia-smi` XML
//! ("34 C", "62.36 W", "16x", "N/A", "[Not Supported]", "Unknown Error").

/// Trimmed value, or `None` when the field is empty or one of the
/// "no data" markers nvidia-smi uses.
pub fn clean(v: &Option<String>) -> Option<&str> {
    let s = v.as_deref()?.trim();
    if s.is_empty() {
        return None;
    }
    let bare = s.trim_start_matches('[').trim_end_matches(']').trim();
    match bare {
        "N/A"
        | "Not Supported"
        | "Not Available"
        | "Unknown"
        | "Requested functionality has been deprecated" => None,
        _ => Some(s),
    }
}

/// Leading number of a value such as `"34 C"`, `"62.36 W"` or `"16x"`.
pub fn number(v: &Option<String>) -> Option<f64> {
    let s = clean(v)?;
    let end = s
        .find(|c: char| !(c.is_ascii_digit() || c == '.' || c == '-'))
        .unwrap_or(s.len());
    s[..end].parse::<f64>().ok().filter(|n| n.is_finite())
}

/// Non-negative integer counter.
pub fn count(v: &Option<String>) -> Option<u64> {
    number(v).filter(|n| *n >= 0.0).map(|n| n as u64)
}

/// `Yes` / `No`.
pub fn yes_no(v: &Option<String>) -> Option<bool> {
    match clean(v)? {
        "Yes" => Some(true),
        "No" => Some(false),
        _ => None,
    }
}

/// `Enabled` / `Disabled`.
pub fn enabled(v: &Option<String>) -> Option<bool> {
    match clean(v)? {
        "Enabled" => Some(true),
        "Disabled" => Some(false),
        _ => None,
    }
}

/// `Active` / `Not Active` (clock event / throttle reasons).
pub fn active(v: &Option<String>) -> Option<bool> {
    match clean(v)? {
        "Active" => Some(true),
        "Not Active" => Some(false),
        _ => None,
    }
}

/// True when the raw value is one of the error markers nvidia-smi prints
/// for a failing sensor or a GPU that needs a reset.
pub fn is_error_value(v: &Option<String>) -> bool {
    let Some(s) = v.as_deref() else {
        return false;
    };
    const MARKERS: [&str; 5] = [
        "ERR!",
        "Unknown Error",
        "GPU requires reset",
        "GPU is lost",
        "Unable to determine",
    ];
    MARKERS.iter().any(|m| s.contains(m))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn s(v: &str) -> Option<String> {
        Some(v.to_string())
    }

    #[test]
    fn clean_drops_markers() {
        assert_eq!(clean(&s("  34 C ")), Some("34 C"));
        assert_eq!(clean(&s("N/A")), None);
        assert_eq!(clean(&s("[N/A]")), None);
        assert_eq!(clean(&s("[Not Supported]")), None);
        assert_eq!(clean(&s("")), None);
        assert_eq!(clean(&None), None);
        assert_eq!(clean(&s("[Unknown Error]")), Some("[Unknown Error]"));
    }

    #[test]
    fn number_reads_leading_value() {
        assert_eq!(number(&s("34 C")), Some(34.0));
        assert_eq!(number(&s("62.36 W")), Some(62.36));
        assert_eq!(number(&s("16x")), Some(16.0));
        assert_eq!(number(&s("45 %")), Some(45.0));
        assert_eq!(number(&s("N/A")), None);
        assert_eq!(number(&s("Unknown Error")), None);
        assert_eq!(count(&s("12")), Some(12));
        assert_eq!(count(&s("-1")), None);
    }

    #[test]
    fn states() {
        assert_eq!(yes_no(&s("Yes")), Some(true));
        assert_eq!(yes_no(&s("No")), Some(false));
        assert_eq!(yes_no(&s("N/A")), None);
        assert_eq!(enabled(&s("Enabled")), Some(true));
        assert_eq!(enabled(&s("Disabled")), Some(false));
        assert_eq!(active(&s("Active")), Some(true));
        assert_eq!(active(&s("Not Active")), Some(false));
    }

    #[test]
    fn error_markers() {
        assert!(is_error_value(&s("ERR!")));
        assert!(is_error_value(&s("[Unknown Error]")));
        assert!(is_error_value(&s("[GPU requires reset]")));
        assert!(!is_error_value(&s("45 %")));
        assert!(!is_error_value(&None));
    }
}
