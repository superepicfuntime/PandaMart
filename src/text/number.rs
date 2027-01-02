//! English counts and dollar formatting.

pub fn group(n: u64) -> String {
    let digits = n.to_string();
    let mut out = String::with_capacity(digits.len() + digits.len() / 3 + 1);
    for (i, c) in digits.chars().enumerate() {
        if i > 0 && (digits.len() - i).is_multiple_of(3) {
            out.push(',');
        }
        out.push(c);
    }
    out
}

pub fn num(n: u64) -> String { group(n) }

pub fn money(v: i64) -> String {
    format!("{}${}", if v < 0 { "-" } else { "" }, group(v.unsigned_abs()))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn english_groups_thousands_and_keeps_short_numbers_unseparated() {
        assert_eq!(group(1_234_567), "1,234,567");
        assert_eq!(group(0), "0");
        assert_eq!(group(999), "999");
        assert_eq!(group(1_000), "1,000");
        assert_eq!(money(-4_000), "-$4,000");
        assert_eq!(money(0), "$0");
    }
}
