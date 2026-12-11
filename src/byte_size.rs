pub(crate) const KIB: u64 = 1024;
pub(crate) const MIB: u64 = KIB * 1024;
pub(crate) const GIB: u64 = MIB * 1024;
pub(crate) const TIB: u64 = GIB * 1024;

const UNITS: [(&str, u64); 9] = [
    ("TiB", TIB),
    ("GiB", GIB),
    ("MiB", MIB),
    ("KiB", KIB),
    ("TB", 1000_u64.pow(4)),
    ("GB", 1000_u64.pow(3)),
    ("MB", 1000_u64.pow(2)),
    ("KB", 1000),
    ("B", 1),
];

const OUTPUT_UNITS: [(&str, u64); 4] = [("TiB", TIB), ("GiB", GIB), ("MiB", MIB), ("KiB", KIB)];

#[must_use]
pub fn parse_byte_size(raw: &str) -> Option<u64> {
    let raw = raw.trim();
    UNITS.iter().find_map(|(suffix, mult)| {
        let digits = raw.strip_suffix(suffix)?.trim();
        if digits.is_empty() || !digits.bytes().all(|b| b.is_ascii_digit()) {
            return None;
        }
        digits.parse::<u64>().ok()?.checked_mul(*mult)
    })
}

#[must_use]
pub fn format_bytes(bytes: u64) -> String {
    let Some((label, unit)) = OUTPUT_UNITS.iter().find(|(_, unit)| bytes >= *unit) else {
        return format!("{bytes} B");
    };
    let tenths = u128::from(bytes) * 10 / u128::from(*unit);
    if tenths % 10 == 0 {
        format!("{} {label}", tenths / 10)
    } else {
        format!("{}.{} {label}", tenths / 10, tenths % 10)
    }
}

#[must_use]
pub fn is_formatted_byte_size(text: &str) -> bool {
    let Some((number, unit)) = text.trim().rsplit_once(' ') else {
        return false;
    };
    let unit_ok = unit == "B" || OUTPUT_UNITS.iter().any(|(label, _)| *label == unit);
    let mut parts = number.splitn(2, '.');
    let whole_ok = parts
        .next()
        .is_some_and(|w| !w.is_empty() && w.bytes().all(|b| b.is_ascii_digit()));
    let frac_ok = parts
        .next()
        .is_none_or(|f| f.len() == 1 && f.bytes().all(|b| b.is_ascii_digit()));
    unit_ok && whole_ok && frac_ok
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parser_distinguishes_binary_and_decimal_units() {
        assert_eq!(parse_byte_size("2GiB"), Some(2 * GIB));
        assert_eq!(parse_byte_size("2GB"), Some(2_000_000_000));
        assert_eq!(parse_byte_size(" 500 MB "), Some(500_000_000));
        assert_eq!(parse_byte_size("7B"), Some(7));
        for bad in [
            "",
            "GiB",
            "1.5GiB",
            "4gib",
            "4294967296",
            "-1GB",
            "99999999999TiB",
        ] {
            assert_eq!(parse_byte_size(bad), None, "{bad}");
        }
    }

    #[test]
    fn formatter_uses_binary_units_and_one_decimal() {
        assert_eq!(format_bytes(0), "0 B");
        assert_eq!(format_bytes(1023), "1023 B");
        assert_eq!(format_bytes(KIB), "1 KiB");
        assert_eq!(format_bytes(4 * GIB), "4 GiB");
        assert_eq!(format_bytes(GIB + GIB / 2), "1.5 GiB");
        assert_eq!(format_bytes(GIB + GIB / 30), "1 GiB");
        assert_eq!(format_bytes(3 * TIB), "3 TiB");
        for n in [0, 512, KIB, 1536, 4 * GIB, GIB + GIB / 2] {
            assert!(is_formatted_byte_size(&format_bytes(n)), "{n}");
        }
        for text in ["4 KB", "ms", "4", "1.25 GiB", "x GiB", " GiB"] {
            assert!(!is_formatted_byte_size(text), "{text}");
        }
    }
}
