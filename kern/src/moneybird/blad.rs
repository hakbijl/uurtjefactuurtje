//! Cells of the xlsx sheets in a Moneybird export, read as text, numbers and dates.

use std::collections::HashMap;
use std::io::Cursor;

use calamine::{Data, ExcelDateTime, ExcelDateTimeType, Reader, Xlsx};
use chrono::NaiveDate;

/// The first worksheet of an xlsx file, as rows of cells.
pub struct Blad {
    /// Path inside the export, used in messages.
    pub naam: String,
    pub rijen: Vec<Vec<Data>>,
}

impl Blad {
    /// Reads the first worksheet of the xlsx file `inhoud`.
    pub fn lees(naam: &str, inhoud: Vec<u8>) -> Result<Blad, String> {
        let onleesbaar = |fout: String| format!("{naam} is geen leesbaar Excel-bestand ({fout}).");
        let mut boek: Xlsx<_> =
            Xlsx::new(Cursor::new(inhoud)).map_err(|fout| onleesbaar(fout.to_string()))?;
        let eerste = boek
            .sheet_names()
            .first()
            .cloned()
            .ok_or_else(|| format!("{naam} heeft geen werkblad."))?;
        let bereik = boek
            .worksheet_range(&eerste)
            .map_err(|fout| onleesbaar(fout.to_string()))?;
        Ok(Blad {
            naam: naam.to_string(),
            rijen: bereik.rows().map(<[Data]>::to_vec).collect(),
        })
    }
}

/// A sheet whose first row holds the column names.
pub struct Tabel<'a> {
    blad: &'a Blad,
    kolommen: HashMap<String, usize>,
}

impl<'a> Tabel<'a> {
    /// Fails when one of the `verplicht` columns is missing. When a name occurs twice
    /// (Moneybird has two "e-mailadres" columns), the first one counts.
    pub fn nieuw(blad: &'a Blad, verplicht: &[&str]) -> Result<Tabel<'a>, String> {
        let mut kolommen = HashMap::new();
        for (index, cel) in blad.rijen.first().into_iter().flatten().enumerate() {
            kolommen.entry(tekst(cel)).or_insert(index);
        }
        let ontbrekend: Vec<&str> = verplicht
            .iter()
            .copied()
            .filter(|kolom| !kolommen.contains_key(*kolom))
            .collect();
        if !ontbrekend.is_empty() {
            return Err(format!(
                "In {} ontbreekt de kolom {}.",
                blad.naam,
                ontbrekend.join(", ")
            ));
        }
        Ok(Tabel { blad, kolommen })
    }

    pub fn heeft(&self, kolom: &str) -> bool {
        self.kolommen.contains_key(kolom)
    }

    /// The rows under the column names, without empty rows.
    pub fn rijen(&self) -> impl Iterator<Item = Rij<'_>> {
        self.blad
            .rijen
            .iter()
            .skip(1)
            .filter(|cellen| !cellen.iter().all(|cel| tekst(cel).is_empty()))
            .map(|cellen| Rij {
                cellen,
                kolommen: &self.kolommen,
            })
    }
}

pub struct Rij<'a> {
    cellen: &'a [Data],
    kolommen: &'a HashMap<String, usize>,
}

impl Rij<'_> {
    /// The cell in column `kolom`; empty when the row is shorter or the column unknown.
    pub fn cel(&self, kolom: &str) -> &Data {
        self.kolommen
            .get(kolom)
            .and_then(|&index| self.cellen.get(index))
            .unwrap_or(&Data::Empty)
    }

    pub fn tekst(&self, kolom: &str) -> String {
        tekst(self.cel(kolom))
    }
}

/// The cell as trimmed text. Numbers come out as Rust writes them: 13.0 as "13",
/// 904.31 as "904.31", with the noise Excel may add ("904.3099999999999").
pub fn tekst(cel: &Data) -> String {
    match cel {
        Data::String(s) | Data::DateTimeIso(s) | Data::DurationIso(s) => s.trim().to_string(),
        Data::Float(f) => f.to_string(),
        Data::Int(i) => i.to_string(),
        Data::Bool(b) => b.to_string(),
        Data::DateTime(d) => d.as_f64().to_string(),
        Data::Error(_) | Data::Empty => String::new(),
    }
}

/// The cell as a whole number of 10^-decimalen units, e.g. cents for 2. `None` when
/// the cell is empty; `Err` when it is not a number or has more decimals than fit.
pub fn decimaal(cel: &Data, decimalen: usize) -> Result<Option<i64>, ()> {
    let tekst = tekst(cel);
    if tekst.is_empty() {
        return Ok(None);
    }
    decimaal_uit_tekst(&tekst, decimalen).map(Some).ok_or(())
}

/// Digits after the kept decimals that must all be 0 or all be 9: Excel stores
/// numbers as binary floating point, so 67.15 can come out as 67.15000000000001.
const RUISCIJFERS: usize = 4;

/// Parses a number written with a decimal point, such as "-904.3099999999999", as a
/// whole number of 10^-decimalen units. Floating-point noise is rounded away; a value
/// that really has more decimals (12.3456 as cents) is refused, never rounded.
pub fn decimaal_uit_tekst(tekst: &str, decimalen: usize) -> Option<i64> {
    let (negatief, rest) = match tekst.strip_prefix('-') {
        Some(rest) => (true, rest),
        None => (false, tekst),
    };
    let (geheel, fractie) = rest.split_once('.').unwrap_or((rest, ""));
    let alleen_cijfers = |s: &str| s.bytes().all(|b| b.is_ascii_digit());
    if (geheel.is_empty() && fractie.is_empty())
        || !alleen_cijfers(geheel)
        || !alleen_cijfers(fractie)
        || geheel.len() > 15
    {
        return None;
    }
    let mut cijfers = fractie.to_string();
    while cijfers.len() < decimalen + RUISCIJFERS {
        cijfers.push('0');
    }
    let (behouden, overschot) = cijfers.split_at(decimalen);
    let mut waarde: i64 = format!("0{geheel}{behouden}").parse().ok()?;
    match &overschot[..RUISCIJFERS] {
        "0000" => {}
        "9999" => waarde = waarde.checked_add(1)?,
        _ => return None,
    }
    Some(if negatief { -waarde } else { waarde })
}

/// The cell as a date: an Excel date (serial number) or text as dd-mm-jjjj or
/// jjjj-mm-dd. `None` when the cell is empty; `Err` when it is not a date.
pub fn datum(cel: &Data) -> Result<Option<NaiveDate>, ()> {
    let excel = |serieel: f64| ExcelDateTime::new(serieel, ExcelDateTimeType::DateTime, false);
    let gevonden = match cel {
        Data::Empty => return Ok(None),
        Data::String(s) if s.trim().is_empty() => return Ok(None),
        Data::String(s) | Data::DateTimeIso(s) => tekstdatum(s.trim()),
        Data::DateTime(d) => van_excel(d),
        Data::Float(f) => van_excel(&excel(*f)),
        Data::Int(i) => van_excel(&excel(*i as f64)),
        Data::Bool(_) | Data::DurationIso(_) | Data::Error(_) => None,
    };
    gevonden.map(Some).ok_or(())
}

fn van_excel(datum: &ExcelDateTime) -> Option<NaiveDate> {
    let (jaar, maand, dag, ..) = datum.to_ymd_hms_milli();
    NaiveDate::from_ymd_opt(jaar.into(), maand.into(), dag.into())
}

fn tekstdatum(tekst: &str) -> Option<NaiveDate> {
    NaiveDate::parse_from_str(tekst, "%d-%m-%Y")
        .ok()
        .or_else(|| NaiveDate::parse_from_str(tekst.get(..10)?, "%Y-%m-%d").ok())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn ruis_van_excel_verdwijnt() {
        assert_eq!(decimaal_uit_tekst("904.3099999999999", 2), Some(90_431));
        assert_eq!(decimaal_uit_tekst("67.15000000000001", 2), Some(6_715));
        assert_eq!(decimaal_uit_tekst("8.949999999999999", 2), Some(895));
        assert_eq!(decimaal_uit_tekst("-350", 2), Some(-35_000));
        assert_eq!(decimaal_uit_tekst("1.5", 3), Some(1_500));
        assert_eq!(decimaal_uit_tekst("0.999999999", 2), Some(100));
    }

    #[test]
    fn echte_extra_decimalen_worden_geweigerd() {
        assert_eq!(decimaal_uit_tekst("12.3456", 2), None);
        assert_eq!(decimaal_uit_tekst("0.125", 2), None);
        assert_eq!(decimaal_uit_tekst("1,5", 2), None);
        assert_eq!(decimaal_uit_tekst("-", 2), None);
        assert_eq!(decimaal_uit_tekst("1e3", 2), None);
    }

    #[test]
    fn datums() {
        let d = |j, m, dag| Ok(Some(NaiveDate::from_ymd_opt(j, m, dag).unwrap()));
        assert_eq!(datum(&Data::Float(45_687.0)), d(2025, 1, 30));
        assert_eq!(datum(&Data::String("27-12-2025".into())), d(2025, 12, 27));
        assert_eq!(datum(&Data::String("2025-12-27".into())), d(2025, 12, 27));
        assert_eq!(datum(&Data::Empty), Ok(None));
        assert_eq!(datum(&Data::String("morgen".into())), Err(()));
    }
}
