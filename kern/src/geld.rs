//! Money and quantities as integers: amounts in cents, quantities in thousandths.
//! Parsing and formatting use Dutch notation ("€ 1.234,56", "1,5").

use crate::Fout;

const DECIMALEN_BEDRAG: u32 = 2;
const DECIMALEN_AANTAL: u32 = 3;
const DUIZENDSTEN_PER_EENHEID: i128 = 1000;

/// Parses an amount such as "1.234,56", "85" or "-12,5" into cents.
pub fn parse_bedrag(tekst: &str) -> Result<i64, String> {
    parse_decimaal(tekst, DECIMALEN_BEDRAG, "1.234,56")
}

/// Parses a quantity such as "3", "1,5" (e.g. hours) or "0,125" into thousandths.
pub fn parse_aantal(tekst: &str) -> Result<i64, String> {
    parse_decimaal(tekst, DECIMALEN_AANTAL, "1,5")
}

/// Formats cents as "€ 1.234,56" (negative: "€ -1.234,56").
pub fn formatteer_bedrag(centen: i64) -> String {
    format!("€ {}", bedrag_als_invoer(centen))
}

/// Rewrites an amount in standard notation: "1000" and "2001.000,00" become "1.000,00"
/// and "2.001.000,00". `None` when the text is no amount.
pub fn herschrijf_bedrag(tekst: &str) -> Option<String> {
    parse_bedrag(tekst).ok().map(bedrag_als_invoer)
}

/// Formats cents for an input field: "1.234,56", without euro sign.
pub fn bedrag_als_invoer(centen: i64) -> String {
    formatteer_decimaal(centen, DECIMALEN_BEDRAG, DECIMALEN_BEDRAG as usize)
}

/// Formats thousandths without trailing zeros: "3", "1,5", "0,125".
pub fn formatteer_aantal(duizendsten: i64) -> String {
    formatteer_decimaal(duizendsten, DECIMALEN_AANTAL, 0)
}

/// Line total in cents: quantity × unit price, rounded to cents half away from zero.
pub fn regeltotaal(aantal_duizendsten: i64, stukprijs_centen: i64) -> Result<i64, Fout> {
    let product = i128::from(aantal_duizendsten) * i128::from(stukprijs_centen);
    let mut centen = product / DUIZENDSTEN_PER_EENHEID;
    let rest = product % DUIZENDSTEN_PER_EENHEID;
    if rest.abs() * 2 >= DUIZENDSTEN_PER_EENHEID {
        centen += product.signum();
    }
    i64::try_from(centen).map_err(|_| Fout::TeGroot)
}

/// Sum of amounts in cents, failing on overflow.
pub fn som(bedragen: impl IntoIterator<Item = i64>) -> Result<i64, Fout> {
    bedragen
        .into_iter()
        .try_fold(0_i64, |totaal, bedrag| totaal.checked_add(bedrag))
        .ok_or(Fout::TeGroot)
}

/// Parses Dutch notation with at most `decimalen` decimals; `voorbeeld` is shown in the
/// error for text that is not a number.
fn parse_decimaal(tekst: &str, decimalen: u32, voorbeeld: &str) -> Result<i64, String> {
    let schoon: String = tekst
        .chars()
        .filter(|c| !c.is_whitespace() && *c != '€')
        .collect();
    if schoon.is_empty() {
        return Err("Vul een getal in.".to_string());
    }
    let (negatief, zonder_teken) = match schoon.strip_prefix('-') {
        Some(rest) => (true, rest),
        None => (false, schoon.strip_prefix('+').unwrap_or(&schoon)),
    };
    let met_komma = zonder_teken.contains(',');
    let (geheel, fractie) = zonder_teken.split_once(',').unwrap_or((zonder_teken, ""));

    let ongeldig = || format!("Geen geldig getal. Schrijf bijvoorbeeld {voorbeeld}.");
    if (geheel.is_empty() && fractie.is_empty())
        || !geldig_geheel_deel(geheel, met_komma)
        || !fractie.bytes().all(|b| b.is_ascii_digit())
    {
        return Err(ongeldig());
    }
    if fractie.len() > decimalen as usize {
        return Err(format!(
            "Gebruik hoogstens {decimalen} cijfers achter de komma."
        ));
    }

    let te_groot = || "Het getal is te groot.".to_string();
    let cijfers = geheel.replace('.', "");
    let geheel_waarde: i64 = if cijfers.is_empty() {
        0
    } else {
        cijfers.parse().map_err(|_| te_groot())?
    };
    let fractie_waarde: i64 = if fractie.is_empty() {
        0
    } else {
        format!("{fractie:0<width$}", width = decimalen as usize)
            .parse()
            .map_err(|_| ongeldig())?
    };
    let waarde = geheel_waarde
        .checked_mul(10_i64.pow(decimalen))
        .and_then(|w| w.checked_add(fractie_waarde))
        .ok_or_else(te_groot)?;
    Ok(if negatief { -waarde } else { waarde })
}

/// Digits, optionally with dots as thousand separators. With a decimal comma every dot
/// is one, wherever it stands ("2001.000,00"). Without one, a dot must come before a
/// group of three digits ("2001.000"), so "12.50" is not read as 1250.
fn geldig_geheel_deel(geheel: &str, met_komma: bool) -> bool {
    let alleen_cijfers = |deel: &str| deel.bytes().all(|b| b.is_ascii_digit());
    if met_komma {
        return alleen_cijfers(&geheel.replace('.', ""));
    }
    let mut groepen = geheel.split('.');
    let eerste = groepen.next().unwrap_or("");
    alleen_cijfers(eerste) && groepen.all(|groep| groep.len() == 3 && alleen_cijfers(groep))
}

fn formatteer_decimaal(waarde: i64, decimalen: u32, min_decimalen: usize) -> String {
    let schaal = 10_u64.pow(decimalen);
    let absoluut = waarde.unsigned_abs();
    let mut fractie = format!("{:0width$}", absoluut % schaal, width = decimalen as usize);
    while fractie.len() > min_decimalen && fractie.ends_with('0') {
        fractie.pop();
    }
    let teken = if waarde < 0 { "-" } else { "" };
    let geheel = met_duizendtallen(absoluut / schaal);
    if fractie.is_empty() {
        format!("{teken}{geheel}")
    } else {
        format!("{teken}{geheel},{fractie}")
    }
}

fn met_duizendtallen(getal: u64) -> String {
    let cijfers = getal.to_string();
    let mut uitvoer = String::with_capacity(cijfers.len() + cijfers.len() / 3);
    for (positie, cijfer) in cijfers.chars().enumerate() {
        if positie > 0 && (cijfers.len() - positie).is_multiple_of(3) {
            uitvoer.push('.');
        }
        uitvoer.push(cijfer);
    }
    uitvoer
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn bedragen_lezen() {
        assert_eq!(parse_bedrag("85"), Ok(8500));
        assert_eq!(parse_bedrag("85,5"), Ok(8550));
        assert_eq!(parse_bedrag("€ 1.234,56"), Ok(123_456));
        assert_eq!(parse_bedrag("-0,33"), Ok(-33));
        assert_eq!(parse_bedrag(",5"), Ok(50));
        assert_eq!(parse_bedrag("1.000.000"), Ok(100_000_000));
        // Dots in the wrong place, e.g. after editing 200.000,00 into 2001.000,00.
        assert_eq!(parse_bedrag("2001.000,00"), Ok(200_100_000));
        assert_eq!(parse_bedrag("2001.000"), Ok(200_100_000));
        for fout in [
            "", "12.50", "1,234", "1,2,3", "abc", "1.23.456", "--5", "1e3",
        ] {
            assert!(parse_bedrag(fout).is_err(), "{fout:?} should be rejected");
        }
    }

    #[test]
    fn bedragen_herschrijven() {
        assert_eq!(herschrijf_bedrag("1000").as_deref(), Some("1.000,00"));
        assert_eq!(
            herschrijf_bedrag("2001.000,00").as_deref(),
            Some("2.001.000,00")
        );
        assert_eq!(herschrijf_bedrag("€ 85,5").as_deref(), Some("85,50"));
        assert_eq!(herschrijf_bedrag("-12").as_deref(), Some("-12,00"));
        assert_eq!(herschrijf_bedrag("12.50"), None);
        assert_eq!(herschrijf_bedrag(""), None);
    }

    #[test]
    fn aantallen_lezen() {
        assert_eq!(parse_aantal("3"), Ok(3000));
        assert_eq!(parse_aantal("1,5"), Ok(1500));
        assert_eq!(parse_aantal("0,125"), Ok(125));
        assert_eq!(parse_aantal("-2"), Ok(-2000));
        assert!(parse_aantal("0,1234").is_err());
        assert_eq!(
            parse_aantal("1.5"),
            Err("Geen geldig getal. Schrijf bijvoorbeeld 1,5.".to_string())
        );
        // Hours: 1,75 × € 45,00 = € 78,75.
        assert_eq!(
            regeltotaal(parse_aantal("1,75").unwrap(), 4500).unwrap(),
            7875
        );
    }

    #[test]
    fn opmaak() {
        assert_eq!(formatteer_bedrag(123_456), "€ 1.234,56");
        assert_eq!(formatteer_bedrag(-8500), "€ -85,00");
        assert_eq!(formatteer_bedrag(5), "€ 0,05");
        assert_eq!(formatteer_bedrag(2_000_000), "€ 20.000,00");
        assert_eq!(formatteer_aantal(1500), "1,5");
        assert_eq!(formatteer_aantal(3000), "3");
        assert_eq!(formatteer_aantal(-125), "-0,125");
        assert_eq!(formatteer_aantal(1_000_000), "1.000");
        assert_eq!(formatteer_bedrag(i64::MIN), "€ -92.233.720.368.547.758,08");
    }

    #[test]
    fn afronding_half_van_nul_af() {
        assert_eq!(regeltotaal(1500, 33).unwrap(), 50);
        assert_eq!(regeltotaal(-1500, 33).unwrap(), -50);
        assert_eq!(regeltotaal(1499, 33).unwrap(), 49);
        assert_eq!(regeltotaal(3000, 8500).unwrap(), 25_500);
        assert!(regeltotaal(i64::MAX, i64::MAX).is_err());
    }
}
