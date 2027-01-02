//! English phone text, numbers and line wrapping.

mod number;
mod wrap;

pub use number::{group, money, num};
pub use wrap::{columns, fit, wrap, wrap_columns};

pub fn tr(key: &str) -> String {
    key.to_owned()
}

pub fn fill_args(template: &str, args: &[&dyn std::fmt::Display]) -> String {
    let values: Vec<String> = args.iter().map(ToString::to_string).collect();
    fill(template, &values.iter().map(String::as_str).collect::<Vec<_>>())
}

pub fn tr_args(key: &str, args: &[&str]) -> String {
    fill(key, args)
}

pub fn tr_n(one: &str, other: &str, n: u64, rest: &[&str]) -> String {
    let count = num(n);
    let mut args = Vec::with_capacity(rest.len() + 1);
    args.push(count.as_str());
    args.extend_from_slice(rest);
    fill(if n == 1 { one } else { other }, &args)
}

fn fill(template: &str, args: &[&str]) -> String {
    let mut out = String::with_capacity(template.len() + 4 * args.len());
    let bytes = template.as_bytes();
    let mut i = 0;
    while i < bytes.len() {
        if bytes[i] == b'{'
            && let Some(len) = placeholder_len(&bytes[i + 1..])
            && let Ok(n) = template[i + 1..i + 1 + len].parse::<usize>()
            && let Some(arg) = args.get(n)
        {
            out.push_str(arg);
            i += len + 2;
            continue;
        }
        let c = template[i..].chars().next().expect("a char boundary");
        out.push(c);
        i += c.len_utf8();
    }
    out
}

fn placeholder_len(rest: &[u8]) -> Option<usize> {
    let mut n = 0;
    while n < rest.len() && rest[n].is_ascii_digit() {
        n += 1;
    }
    if n == 0 || n > 3 || rest.get(n) != Some(&b'}') {
        return None;
    }
    Some(n)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn english_is_used_verbatim() {
        assert_eq!(tr("PandaMart"), "PandaMart");
        assert_eq!(tr("A missing English key"), "A missing English key");
        assert_eq!(tr_n("1 day", "{0} days", 1, &[]), "1 day");
        assert_eq!(tr_n("1 day", "{0} days", 21, &[]), "21 days");
        assert_eq!(tr_n("{0} item: {1}", "{0} items: {1}", 1_234, &["ready"]), "1,234 items: ready");
    }

    #[test]
    fn placeholders_fill_by_position_and_leave_unknown_ones() {
        assert_eq!(fill("{0} of {1}", &["3", "9"]), "3 of 9");
        assert_eq!(fill("{1} of {0}", &["3", "9"]), "9 of 3");
        assert_eq!(fill("{0} {2}", &["a"]), "a {2}");
        assert_eq!(fill("100 {0}%", &["{1}"]), "100 {1}%");
        assert_eq!(fill("no braces", &[]), "no braces");
        assert_eq!(fill_args("{1} / {0} / {9} / {", &[&"{1}", &32]), "32 / {1} / {9} / {");
    }
}
