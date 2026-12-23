//! Format checks for IBAN, KVK number, VAT id and Dutch postcode.
//! Each check returns the normalised value or a Dutch error message.

/// IBAN with a valid mod-97 checksum, returned in groups of four ("NL91 ABNA 0417 1643 00").
pub fn iban(tekst: &str) -> Result<String, String> {
    let schoon = zonder_spaties(tekst).to_ascii_uppercase();
    let ongeldig =
        || "Ongeldig IBAN. Controleer het nummer, bijvoorbeeld NL91 ABNA 0417 1643 00.".to_string();
    let b = schoon.as_bytes();
    if !(15..=34).contains(&b.len())
        || !b[..2].iter().all(u8::is_ascii_uppercase)
        || !b[2..4].iter().all(u8::is_ascii_digit)
        || !b[4..].iter().all(u8::is_ascii_alphanumeric)
    {
        return Err(ongeldig());
    }
    let mut rest: u32 = 0;
    for teken in schoon[4..].chars().chain(schoon[..4].chars()) {
        let waarde = teken.to_digit(36).ok_or_else(ongeldig)?;
        let schaal = if waarde < 10 { 10 } else { 100 };
        rest = (rest * schaal + waarde) % 97;
    }
    if rest != 1 {
        return Err(ongeldig());
    }
    let groepen: Vec<&str> = schoon
        .as_bytes()
        .chunks(4)
        .map(|groep| std::str::from_utf8(groep).unwrap_or_default())
        .collect();
    Ok(groepen.join(" "))
}

/// KVK number: exactly 8 digits.
pub fn kvk(tekst: &str) -> Result<String, String> {
    let schoon = zonder_spaties(tekst);
    if schoon.len() == 8 && schoon.bytes().all(|b| b.is_ascii_digit()) {
        Ok(schoon)
    } else {
        Err("Een KVK-nummer bestaat uit 8 cijfers.".to_string())
    }
}

/// Dutch VAT id: "NL" + 9 digits + "B" + 2 digits.
pub fn btw_id(tekst: &str) -> Result<String, String> {
    let schoon = zonder_spaties(tekst).to_ascii_uppercase();
    let b = schoon.as_bytes();
    let geldig = b.len() == 14
        && &b[..2] == b"NL"
        && b[2..11].iter().all(u8::is_ascii_digit)
        && b[11] == b'B'
        && b[12..].iter().all(u8::is_ascii_digit);
    if geldig {
        Ok(schoon)
    } else {
        Err("Een btw-id heeft de vorm NL123456789B01.".to_string())
    }
}

/// Dutch postcode, normalised to "1234 AB".
pub fn postcode(tekst: &str) -> Result<String, String> {
    let schoon = zonder_spaties(tekst).to_ascii_uppercase();
    let b = schoon.as_bytes();
    let geldig = b.len() == 6
        && (b'1'..=b'9').contains(&b[0])
        && b[1..4].iter().all(u8::is_ascii_digit)
        && b[4..].iter().all(u8::is_ascii_uppercase);
    if geldig {
        Ok(format!("{} {}", &schoon[..4], &schoon[4..]))
    } else {
        Err("Een postcode heeft de vorm 1234 AB.".to_string())
    }
}

fn zonder_spaties(tekst: &str) -> String {
    tekst.chars().filter(|c| !c.is_whitespace()).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn iban_controle() {
        assert_eq!(
            iban("nl91abna0417164300"),
            Ok("NL91 ABNA 0417 1643 00".to_string())
        );
        assert!(iban("NL91 ABNA 0417 1643 01").is_err());
        assert!(iban("NL91").is_err());
        assert!(iban("NL91 ABNA 0417 1643 0€").is_err());
    }

    #[test]
    fn kvk_btw_postcode() {
        assert_eq!(kvk("1234 5678"), Ok("12345678".to_string()));
        assert!(kvk("1234567").is_err());
        assert_eq!(btw_id("nl123456789b01"), Ok("NL123456789B01".to_string()));
        assert!(btw_id("NL123456789X01").is_err());
        assert_eq!(postcode("1234ab"), Ok("1234 AB".to_string()));
        assert!(postcode("0123 AB").is_err());
        assert!(postcode("1234 A").is_err());
    }
}
