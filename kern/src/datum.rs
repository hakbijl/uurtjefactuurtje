//! Dates: shown and typed as dd-mm-jjjj, stored as JJJJ-MM-DD.

use chrono::{Datelike, Days, Local, NaiveDate};

use crate::Fout;

const DB_FORMAAT: &str = "%Y-%m-%d";
const TOON_FORMAAT: &str = "%d-%m-%Y";

/// Today's date in the local time zone.
pub fn vandaag() -> NaiveDate {
    Local::now().date_naive()
}

/// The current calendar year.
pub fn dit_jaar() -> i32 {
    vandaag().year()
}

/// Parses a typed date "dd-mm-jjjj"; day and month may have one digit.
pub fn parse(tekst: &str) -> Result<NaiveDate, String> {
    let schoon = tekst.trim();
    let ongeldig = || {
        format!("\"{schoon}\" is geen geldige datum. Gebruik dd-mm-jjjj, bijvoorbeeld 23-12-2026.")
    };
    let delen: Vec<&str> = schoon.split('-').collect();
    let [dag, maand, jaar] = delen.as_slice() else {
        return Err(ongeldig());
    };
    let cijfers = |deel: &str, lengte: std::ops::RangeInclusive<usize>| {
        lengte.contains(&deel.len()) && deel.bytes().all(|b| b.is_ascii_digit())
    };
    if !cijfers(dag, 1..=2) || !cijfers(maand, 1..=2) || !cijfers(jaar, 4..=4) {
        return Err(ongeldig());
    }
    let getal = |deel: &str| deel.parse::<u32>().map_err(|_| ongeldig());
    let jaar = i32::try_from(getal(jaar)?).map_err(|_| ongeldig())?;
    NaiveDate::from_ymd_opt(jaar, getal(maand)?, getal(dag)?).ok_or_else(ongeldig)
}

/// Formats a date as dd-mm-jjjj.
pub fn toon(datum: NaiveDate) -> String {
    datum.format(TOON_FORMAAT).to_string()
}

/// Formats a date for storage: JJJJ-MM-DD.
pub fn naar_db(datum: NaiveDate) -> String {
    datum.format(DB_FORMAAT).to_string()
}

/// Reads a stored JJJJ-MM-DD date.
pub fn van_db(tekst: &str) -> Result<NaiveDate, Fout> {
    NaiveDate::parse_from_str(tekst, DB_FORMAAT)
        .map_err(|_| Fout::OngeldigeOpslag(format!("datum {tekst:?}")))
}

/// Date `dagen` days after `datum`.
pub fn plus_dagen(datum: NaiveDate, dagen: u32) -> Result<NaiveDate, Fout> {
    datum
        .checked_add_days(Days::new(u64::from(dagen)))
        .ok_or_else(|| Fout::OngeldigeOpslag(format!("{dagen} dagen na {datum}")))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn datums_lezen_en_tonen() {
        let datum = parse("23-12-2026").unwrap();
        assert_eq!(toon(datum), "23-12-2026");
        assert_eq!(naar_db(datum), "2026-12-23");
        assert_eq!(
            parse(" 1-2-2027 ").map(naar_db),
            Ok("2027-02-01".to_string())
        );
        for fout in [
            "",
            "2026-12-23",
            "31-02-2026",
            "23/12/2026",
            "23-12-26",
            "+1-12-2026",
        ] {
            assert!(parse(fout).is_err(), "{fout:?} should be rejected");
        }
    }
}
