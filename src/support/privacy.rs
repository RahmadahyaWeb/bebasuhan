/// Keep only the customer's first name so full names are not exposed on public links.
pub fn first_name(full_name: &str) -> String {
    let trimmed = full_name.trim();
    if trimmed.is_empty() {
        return "Pelanggan".to_owned();
    }
    trimmed.split_whitespace().next().unwrap_or("Pelanggan").to_owned()
}

/// Partially mask a pickup address so the customer recognizes it without exposing exact house numbers.
pub fn mask_address(address: &str) -> String {
    let clean: String = address.split_whitespace().collect::<Vec<_>>().join(" ");
    if clean.is_empty() {
        return String::new();
    }

    let mut without_digits = String::with_capacity(clean.len());
    let mut prev_digit = false;
    for ch in clean.chars() {
        if ch.is_ascii_digit() {
            if !prev_digit {
                without_digits.push('•');
                prev_digit = true;
            }
        } else {
            without_digits.push(ch);
            prev_digit = false;
        }
    }

    let chars: Vec<char> = without_digits.chars().collect();
    if chars.len() <= 10 {
        let head: String = chars.iter().take(3).collect();
        return format!("{head}••••");
    }

    let head: String = chars.iter().take(8).collect();
    let tail: String = chars[chars.len() - 4..].iter().collect();
    format!("{}••••{}", head.trim_end(), tail.trim_start())
}
