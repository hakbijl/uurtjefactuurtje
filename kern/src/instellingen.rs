//! Own business details and invoice settings (single row in `instellingen`).

use rusqlite::{Connection, params};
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

/// Settings as form input.
pub fn formulier(conn: &Connection) -> Result<InstellingenInvoer, Fout> {
    Ok(als_invoer(&lees(conn)?))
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
}
