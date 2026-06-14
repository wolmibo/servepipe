// Copyright (c) 2025 wolmibo
// SPDX-License-Identifier: MIT

pub fn percent_decode(s: &str) -> Result<String, String> {
    let mut output = Vec::with_capacity(s.len());

    let mut bytes = s.bytes();
    while let Some(b) = bytes.next() {
        if b == ('%' as u8) {
            let b1 = bytes
                .next()
                .ok_or("missing first hex character after %".to_string())?;

            let b2 = bytes
                .next()
                .ok_or("missing second hex character after %".to_string())?;

            output.push(char_to_value(b1)? * 16 + char_to_value(b2)?);

        } else {
            output.push(b);
        }
    }

    String::from_utf8(output)
        .map_err(|e| e.to_string())
}



pub fn percent_encode(s: &str, allowed: &[char]) -> String {
    let mut output = String::with_capacity(s.len());

    for b in s.bytes() {
        if is_allowed(b, allowed) {
            output.push(b as char);
        } else {
            output.push_str(&format!("%{b:02x}"));
        }
    }

    output
}



fn is_allowed(b: u8, allowed: &[char]) -> bool {
    match b as char {
        'A'..='Z' | 'a'..='z' | '0'..='9' | '-' | '.' | '_' | '~' => true,
        c => allowed.contains(&c)
    }
}



fn char_to_value(b: u8) -> Result<u8, String> {
    match b as char {
        '0'..='9' => Ok(b - '0' as u8),
        'a'..='f' => Ok(b - 'a' as u8 + 10),
        'A'..='F' => Ok(b - 'A' as u8 + 10),
        c => Err(format!("invalid character code in escape sequence: {c}({b})"))
    }
}
