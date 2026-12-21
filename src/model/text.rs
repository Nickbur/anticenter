//! Numbers in the words of the interface.

/// "12,480": thousands apart by commas.
pub fn thousands(number: u32) -> String {
    let digits = number.to_string();
    let mut grouped = String::with_capacity(digits.len() + digits.len() / 3);
    for (at, digit) in digits.chars().enumerate() {
        if at > 0 && (digits.len() - at).is_multiple_of(3) {
            grouped.push(',');
        }
        grouped.push(digit);
    }
    grouped
}

/// "1 password", "95 passwords", "12,480 pages": `many` is the plural form.
pub fn counted(number: u32, one: &str, many: &str) -> String {
    format!(
        "{} {}",
        thousands(number),
        if number == 1 { one } else { many }
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn thousands_are_set_apart_from_the_right() {
        assert_eq!(thousands(0), "0");
        assert_eq!(thousands(999), "999");
        assert_eq!(thousands(1000), "1,000");
        assert_eq!(thousands(12480), "12,480");
        assert_eq!(thousands(1_234_567), "1,234,567");
    }

    #[test]
    fn a_count_is_right_for_none_one_and_many() {
        assert_eq!(counted(0, "password", "passwords"), "0 passwords");
        assert_eq!(counted(1, "password", "passwords"), "1 password");
        assert_eq!(counted(12480, "page", "pages"), "12,480 pages");
    }
}
