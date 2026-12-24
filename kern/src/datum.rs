//! Dates: shown and typed as dd-mm-jjjj, stored as JJJJ-MM-DD.

use chrono::{Datelike, Days, Local, NaiveDate};
use serde::Serialize;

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

/// Parses a typed or picked date. Accepted: dd-mm-jjjj with "-", "/", "." or a space
/// between the parts, where day and month may have one digit and the year two (26 is
/// 2026); the same without separators (24122026 or 241226); and JJJJ-MM-DD, as the
/// native date picker gives it.
pub fn parse(tekst: &str) -> Result<NaiveDate, String> {
    let schoon = tekst.trim();
    let ongeldig = || {
        format!("\"{schoon}\" is geen geldige datum. Gebruik dd-mm-jjjj, bijvoorbeeld 23-12-2026.")
    };
    let cijfers = |deel: &str, lengtes: &[usize]| {
        lengtes.contains(&deel.len()) && deel.bytes().all(|b| b.is_ascii_digit())
    };
    let delen: Vec<&str> = if cijfers(schoon, &[6, 8]) {
        vec![&schoon[..2], &schoon[2..4], &schoon[4..]]
    } else {
        schoon.split(['-', '/', '.', ' ']).collect()
    };
    let [eerste, maand, laatste] = delen.as_slice() else {
        return Err(ongeldig());
    };
    if !cijfers(maand, &[1, 2]) {
        return Err(ongeldig());
    }
    let (dag, jaar) = if cijfers(eerste, &[4]) && cijfers(laatste, &[1, 2]) {
        (laatste, eerste.to_string())
    } else if cijfers(eerste, &[1, 2]) && cijfers(laatste, &[4]) {
        (eerste, laatste.to_string())
    } else if cijfers(eerste, &[1, 2]) && cijfers(laatste, &[2]) {
        (eerste, format!("20{laatste}"))
    } else {
        return Err(ongeldig());
    };
    let getal = |deel: &str| deel.parse::<u32>().map_err(|_| ongeldig());
    let jaar = i32::try_from(getal(&jaar)?).map_err(|_| ongeldig())?;
    NaiveDate::from_ymd_opt(jaar, getal(maand)?, getal(dag)?).ok_or_else(ongeldig)
}

/// A date as shown (dd-mm-jjjj) and as the native date picker wants it (JJJJ-MM-DD).
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct DatumInvoer {
    pub tekst: String,
    pub iso: String,
}

/// Reads a typed or picked date, see `parse`; None when `tekst` is not a date.
pub fn lees_invoer(tekst: &str) -> Option<DatumInvoer> {
    let datum = parse(tekst).ok()?;
    Some(DatumInvoer {
        tekst: toon(datum),
        iso: naar_db(datum),
    })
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
        for (getypt, verwacht) in [
            (" 1-2-2027 ", "01-02-2027"),
            ("24122026", "24-12-2026"),
            ("241226", "24-12-2026"),
            ("24/12/2026", "24-12-2026"),
            ("24.12.26", "24-12-2026"),
            ("24 12 2026", "24-12-2026"),
            ("2026-12-24", "24-12-2026"),
        ] {
            assert_eq!(
                parse(getypt).map(toon),
                Ok(verwacht.to_string()),
                "{getypt:?}"
            );
        }
        for fout in [
            "",
            "31-02-2026",
            "31022026",
            "2412202",
            "20261224",
            "24-12-202",
            "24--12-2026",
            "+1-12-2026",
            "1-2-3-2026",
            "24-dec-2026",
        ] {
            assert!(parse(fout).is_err(), "{fout:?} should be rejected");
        }
        assert_eq!(
            lees_invoer("24122026"),
            Some(DatumInvoer {
                tekst: "24-12-2026".to_string(),
                iso: "2026-12-24".to_string()
            })
        );
        assert_eq!(lees_invoer("morgen"), None);
    }
}
