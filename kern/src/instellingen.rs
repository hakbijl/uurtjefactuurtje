//! Own business details and invoice settings (single row in `instellingen`).

use std::path::Path;

use rusqlite::{Connection, OptionalExtension, params};
use serde::{Deserialize, Serialize};

use crate::fout::Veldfout;
use crate::{Fout, geld, validatie};

/// Stored settings.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Instellingen {
    pub bedrijfsnaam: String,
    pub adres: String,
    pub postcode: String,
    pub plaats: String,
    pub kvk: String,
    pub btw_id: String,
    pub iban: String,
    pub tenaamstelling: String,
    pub email: String,
    pub telefoon: String,
    pub betaaltermijn_dagen: u32,
    pub voettekst: String,
    pub vrijstellingstekst: String,
    pub kor_grens_centen: i64,
}

/// Settings as typed in the form; numbers are still text.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct InstellingenInvoer {
    pub bedrijfsnaam: String,
    pub adres: String,
    pub postcode: String,
    pub plaats: String,
    pub kvk: String,
    pub btw_id: String,
    pub iban: String,
    pub tenaamstelling: String,
    pub email: String,
    pub telefoon: String,
    pub betaaltermijn_dagen: String,
    pub voettekst: String,
    pub vrijstellingstekst: String,
    pub kor_grens: String,
}

const MAX_BETAALTERMIJN_DAGEN: u32 = 9999;

/// Largest accepted logo file.
const MAX_LOGO_BYTES: usize = 2 * 1024 * 1024;
/// An SVG file must mention `<svg` within this many bytes.
const SVG_KOP_BYTES: usize = 4096;
pub(crate) const PNG_HANDTEKENING: &[u8] = b"\x89PNG\r\n\x1a\n";

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum LogoType {
    Png,
    Svg,
}

impl LogoType {
    /// Value stored in the `logo_type` column.
    pub fn als_tekst(self) -> &'static str {
        match self {
            LogoType::Png => "png",
            LogoType::Svg => "svg",
        }
    }

    fn van_tekst(tekst: &str) -> Result<Self, Fout> {
        match tekst {
            "png" => Ok(LogoType::Png),
            "svg" => Ok(LogoType::Svg),
            ander => Err(Fout::OngeldigeOpslag(format!("logo_type {ander:?}"))),
        }
    }
}

/// Settings form: the editable text fields plus the kind of logo, if one is set.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Formulier {
    pub invoer: InstellingenInvoer,
    pub logo: Option<LogoType>,
}

pub fn lees(conn: &Connection) -> Result<Instellingen, Fout> {
    let instellingen = conn.query_row(
        "SELECT bedrijfsnaam, adres, postcode, plaats, kvk, btw_id, iban, tenaamstelling,
                email, telefoon, betaaltermijn_dagen, voettekst, vrijstellingstekst,
                kor_grens_centen
         FROM instellingen WHERE id = 1",
        [],
        |r| {
            Ok(Instellingen {
                bedrijfsnaam: r.get(0)?,
                adres: r.get(1)?,
                postcode: r.get(2)?,
                plaats: r.get(3)?,
                kvk: r.get(4)?,
                btw_id: r.get(5)?,
                iban: r.get(6)?,
                tenaamstelling: r.get(7)?,
                email: r.get(8)?,
                telefoon: r.get(9)?,
                betaaltermijn_dagen: r.get(10)?,
                voettekst: r.get(11)?,
                vrijstellingstekst: r.get(12)?,
                kor_grens_centen: r.get(13)?,
            })
        },
    )?;
    Ok(instellingen)
}

/// The stored settings as form input, with numbers in Dutch notation.
pub fn als_invoer(instellingen: &Instellingen) -> InstellingenInvoer {
    InstellingenInvoer {
        bedrijfsnaam: instellingen.bedrijfsnaam.clone(),
        adres: instellingen.adres.clone(),
        postcode: instellingen.postcode.clone(),
        plaats: instellingen.plaats.clone(),
        kvk: instellingen.kvk.clone(),
        btw_id: instellingen.btw_id.clone(),
        iban: instellingen.iban.clone(),
        tenaamstelling: instellingen.tenaamstelling.clone(),
        email: instellingen.email.clone(),
        telefoon: instellingen.telefoon.clone(),
        betaaltermijn_dagen: instellingen.betaaltermijn_dagen.to_string(),
        voettekst: instellingen.voettekst.clone(),
        vrijstellingstekst: instellingen.vrijstellingstekst.clone(),
        kor_grens: geld::bedrag_als_invoer(instellingen.kor_grens_centen),
    }
}

/// Validates and stores the settings. Optional fields may be empty; filled-in fields
/// must have a valid format. Fields required on an invoice are checked when an
/// invoice is made final, so incomplete settings can still be saved.
pub fn bewaar(conn: &Connection, invoer: &InstellingenInvoer) -> Result<(), Fout> {
    let instellingen = controleer(invoer)?;
    conn.execute(
        "UPDATE instellingen SET
             bedrijfsnaam = ?1, adres = ?2, postcode = ?3, plaats = ?4, kvk = ?5, btw_id = ?6,
             iban = ?7, tenaamstelling = ?8, email = ?9, telefoon = ?10,
             betaaltermijn_dagen = ?11, voettekst = ?12, vrijstellingstekst = ?13,
             kor_grens_centen = ?14
         WHERE id = 1",
        params![
            instellingen.bedrijfsnaam,
            instellingen.adres,
            instellingen.postcode,
            instellingen.plaats,
            instellingen.kvk,
            instellingen.btw_id,
            instellingen.iban,
            instellingen.tenaamstelling,
            instellingen.email,
            instellingen.telefoon,
            instellingen.betaaltermijn_dagen,
            instellingen.voettekst,
            instellingen.vrijstellingstekst,
            instellingen.kor_grens_centen,
        ],
    )?;
    Ok(())
}

fn controleer(invoer: &InstellingenInvoer) -> Result<Instellingen, Fout> {
    let mut fouten = Vec::new();
    let mut optioneel = |veld: &str, tekst: &str, controle: fn(&str) -> Result<String, String>| {
        let tekst = tekst.trim();
        if tekst.is_empty() {
            return String::new();
        }
        controle(tekst).unwrap_or_else(|melding| {
            fouten.push(Veldfout::nieuw(veld, melding));
            tekst.to_string()
        })
    };
    let postcode = optioneel("postcode", &invoer.postcode, validatie::postcode);
    let kvk = optioneel("kvk", &invoer.kvk, validatie::kvk);
    let btw_id = optioneel("btw_id", &invoer.btw_id, validatie::btw_id);
    let iban = optioneel("iban", &invoer.iban, validatie::iban);

    let betaaltermijn_dagen = match invoer.betaaltermijn_dagen.trim().parse::<u32>() {
        Ok(dagen) if (1..=MAX_BETAALTERMIJN_DAGEN).contains(&dagen) => dagen,
        _ => {
            fouten.push(Veldfout::nieuw(
                "betaaltermijn_dagen",
                "Vul de betaaltermijn in als een heel aantal dagen, bijvoorbeeld 30.",
            ));
            0
        }
    };
    let kor_grens_centen = match geld::parse_bedrag(&invoer.kor_grens) {
        Ok(centen) if centen > 0 => centen,
        Ok(_) => {
            fouten.push(Veldfout::nieuw(
                "kor_grens",
                "De KOR-grens moet positief zijn.",
            ));
            0
        }
        Err(melding) => {
            fouten.push(Veldfout::nieuw("kor_grens", melding));
            0
        }
    };
    let vrijstellingstekst = invoer.vrijstellingstekst.trim().to_string();
    if vrijstellingstekst.is_empty() {
        fouten.push(Veldfout::nieuw(
            "vrijstellingstekst",
            "De vrijstellingstekst mag niet leeg zijn.",
        ));
    }

    if !fouten.is_empty() {
        return Err(Fout::Validatie(fouten));
    }
    Ok(Instellingen {
        bedrijfsnaam: invoer.bedrijfsnaam.trim().to_string(),
        adres: invoer.adres.trim().to_string(),
        postcode,
        plaats: invoer.plaats.trim().to_string(),
        kvk,
        btw_id,
        iban,
        tenaamstelling: invoer.tenaamstelling.trim().to_string(),
        email: invoer.email.trim().to_string(),
        telefoon: invoer.telefoon.trim().to_string(),
        betaaltermijn_dagen,
        voettekst: invoer.voettekst.trim().to_string(),
        vrijstellingstekst,
        kor_grens_centen,
    })
}

pub fn formulier(conn: &Connection) -> Result<Formulier, Fout> {
    Ok(Formulier {
        invoer: als_invoer(&lees(conn)?),
        logo: logo_type(conn)?,
    })
}

/// Kind of the stored logo, `None` if there is none.
pub fn logo_type(conn: &Connection) -> Result<Option<LogoType>, Fout> {
    let tekst: Option<String> = conn
        .query_row("SELECT logo_type FROM instellingen WHERE id = 1", [], |r| {
            r.get(0)
        })
        .optional()?
        .flatten();
    tekst.as_deref().map(LogoType::van_tekst).transpose()
}

/// Recognises a PNG or SVG logo by its contents.
pub fn herken_logo(inhoud: &[u8]) -> Result<LogoType, Fout> {
    let ongeldig = |melding: &str| Fout::Validatie(vec![Veldfout::nieuw("logo", melding)]);
    if inhoud.len() > MAX_LOGO_BYTES {
        return Err(ongeldig(
            "Het logo is groter dan 2 MB. Kies een kleiner bestand.",
        ));
    }
    if inhoud.starts_with(PNG_HANDTEKENING) {
        return Ok(LogoType::Png);
    }
    let kop = &inhoud[..inhoud.len().min(SVG_KOP_BYTES)];
    if std::str::from_utf8(inhoud).is_ok() && kop.windows(4).any(|w| w == b"<svg") {
        return Ok(LogoType::Svg);
    }
    Err(ongeldig("Het logo moet een PNG- of SVG-bestand zijn."))
}

/// Reads a PNG or SVG file and stores it as the logo.
pub fn laad_logo(conn: &Connection, pad: &Path) -> Result<LogoType, Fout> {
    let inhoud = std::fs::read(pad).map_err(|bron| Fout::Bestand {
        pad: pad.to_path_buf(),
        bron,
    })?;
    let soort = herken_logo(&inhoud)?;
    conn.execute(
        "UPDATE instellingen SET logo = ?1, logo_type = ?2 WHERE id = 1",
        params![inhoud, soort.als_tekst()],
    )?;
    Ok(soort)
}

pub fn verwijder_logo(conn: &Connection) -> Result<(), Fout> {
    conn.execute(
        "UPDATE instellingen SET logo = NULL, logo_type = NULL WHERE id = 1",
        [],
    )?;
    Ok(())
}

/// Descriptions of own details that an invoice requires but are still empty.
pub fn ontbrekend_voor_factuur(instellingen: &Instellingen) -> Vec<String> {
    [
        (&instellingen.bedrijfsnaam, "je bedrijfsnaam"),
        (&instellingen.adres, "je adres"),
        (&instellingen.postcode, "je postcode"),
        (&instellingen.plaats, "je plaats"),
        (&instellingen.kvk, "je KVK-nummer"),
        (&instellingen.iban, "je IBAN"),
        (
            &instellingen.tenaamstelling,
            "de tenaamstelling van je rekening",
        ),
        (&instellingen.vrijstellingstekst, "de vrijstellingstekst"),
    ]
    .into_iter()
    .filter(|(waarde, _)| waarde.trim().is_empty())
    .map(|(_, naam)| format!("{naam} (Instellingen)"))
    .collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::db;

    #[test]
    fn opslaan_normaliseert_en_valideert() {
        let conn = db::open_in_geheugen().unwrap();
        let mut invoer = als_invoer(&lees(&conn).unwrap());
        invoer.postcode = "1234ab".to_string();
        invoer.iban = "nl91abna0417164300".to_string();
        invoer.kor_grens = "25.000".to_string();
        bewaar(&conn, &invoer).unwrap();
        let opgeslagen = lees(&conn).unwrap();
        assert_eq!(opgeslagen.postcode, "1234 AB");
        assert_eq!(opgeslagen.iban, "NL91 ABNA 0417 1643 00");
        assert_eq!(opgeslagen.kor_grens_centen, 2_500_000);

        invoer.kvk = "123".to_string();
        invoer.vrijstellingstekst = "  ".to_string();
        let Err(Fout::Validatie(fouten)) = bewaar(&conn, &invoer) else {
            panic!("expected a validation error");
        };
        let velden: Vec<&str> = fouten.iter().map(|f| f.veld.as_str()).collect();
        assert_eq!(velden, ["kvk", "vrijstellingstekst"]);
    }

    #[test]
    fn logo_herkennen_en_opslaan() {
        let conn = db::open_in_geheugen().unwrap();
        let map = tempfile::tempdir().unwrap();
        let pad = map.path().join("logo.svg");
        std::fs::write(
            &pad,
            br#"<?xml version="1.0"?><svg xmlns="http://www.w3.org/2000/svg"/>"#,
        )
        .unwrap();
        assert_eq!(laad_logo(&conn, &pad).unwrap(), LogoType::Svg);
        assert_eq!(logo_type(&conn).unwrap(), Some(LogoType::Svg));
        verwijder_logo(&conn).unwrap();
        assert_eq!(logo_type(&conn).unwrap(), None);

        assert_eq!(
            herken_logo(b"\x89PNG\r\n\x1a\nrest").unwrap(),
            LogoType::Png
        );
        assert!(matches!(herken_logo(b"GIF89a"), Err(Fout::Validatie(_))));
        assert!(matches!(
            herken_logo(&vec![b' '; MAX_LOGO_BYTES + 1]),
            Err(Fout::Validatie(_))
        ));
    }
}
