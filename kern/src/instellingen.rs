//! Own business details and invoice settings (single row in `instellingen`).

use rusqlite::{Connection, params};
use serde::{Deserialize, Serialize};

use crate::fout::Veldfout;
use crate::{Fout, geld};

/// Stored settings.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Instellingen {
    pub bedrijfsnaam: String,
    /// The entrepreneur's own name.
    pub naam: String,
    pub adres: String,
    pub postcode: String,
    pub plaats: String,
    pub kvk: String,
    pub iban: String,
    pub tenaamstelling: String,
    pub email: String,
    pub telefoon: String,
    pub betaaltermijn_dagen: u32,
    pub voettekst: String,
    pub vrijstellingstekst: String,
    pub kor_grens_centen: i64,
}

/// Settings as shown in the form; numbers in Dutch notation.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct InstellingenInvoer {
    pub bedrijfsnaam: String,
    /// The entrepreneur's own name.
    pub naam: String,
    pub adres: String,
    pub postcode: String,
    pub plaats: String,
    pub kvk: String,
    pub iban: String,
    pub tenaamstelling: String,
    pub email: String,
    pub telefoon: String,
    pub betaaltermijn_dagen: String,
    pub voettekst: String,
    pub vrijstellingstekst: String,
    pub kor_grens: String,
}

/// One setting, named as in [`InstellingenInvoer`].
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Veld {
    Bedrijfsnaam,
    Naam,
    Adres,
    Postcode,
    Plaats,
    Kvk,
    Iban,
    Tenaamstelling,
    Email,
    Telefoon,
    BetaaltermijnDagen,
    Voettekst,
    Vrijstellingstekst,
    KorGrens,
}

impl Veld {
    /// Column in `instellingen`; a fixed name, never user input.
    fn kolom(self) -> &'static str {
        match self {
            Veld::Bedrijfsnaam => "bedrijfsnaam",
            Veld::Naam => "naam",
            Veld::Adres => "adres",
            Veld::Postcode => "postcode",
            Veld::Plaats => "plaats",
            Veld::Kvk => "kvk",
            Veld::Iban => "iban",
            Veld::Tenaamstelling => "tenaamstelling",
            Veld::Email => "email",
            Veld::Telefoon => "telefoon",
            Veld::BetaaltermijnDagen => "betaaltermijn_dagen",
            Veld::Voettekst => "voettekst",
            Veld::Vrijstellingstekst => "vrijstellingstekst",
            Veld::KorGrens => "kor_grens_centen",
        }
    }

    /// Field name in the form.
    fn naam(self) -> &'static str {
        match self {
            Veld::KorGrens => "kor_grens",
            veld => veld.kolom(),
        }
    }
}

const MAX_BETAALTERMIJN_DAGEN: u32 = 9999;

pub fn lees(conn: &Connection) -> Result<Instellingen, Fout> {
    let instellingen = conn.query_row(
        "SELECT bedrijfsnaam, adres, postcode, plaats, kvk, iban, tenaamstelling,
                email, telefoon, betaaltermijn_dagen, voettekst, vrijstellingstekst,
                kor_grens_centen, naam
         FROM instellingen WHERE id = 1",
        [],
        |r| {
            Ok(Instellingen {
                bedrijfsnaam: r.get(0)?,
                adres: r.get(1)?,
                postcode: r.get(2)?,
                plaats: r.get(3)?,
                kvk: r.get(4)?,
                iban: r.get(5)?,
                tenaamstelling: r.get(6)?,
                email: r.get(7)?,
                telefoon: r.get(8)?,
                betaaltermijn_dagen: r.get(9)?,
                voettekst: r.get(10)?,
                vrijstellingstekst: r.get(11)?,
                kor_grens_centen: r.get(12)?,
                naam: r.get(13)?,
            })
        },
    )?;
    Ok(instellingen)
}

/// Settings as form input.
pub fn formulier(conn: &Connection) -> Result<InstellingenInvoer, Fout> {
    let instellingen = lees(conn)?;
    Ok(InstellingenInvoer {
        bedrijfsnaam: instellingen.bedrijfsnaam,
        naam: instellingen.naam,
        adres: instellingen.adres,
        postcode: instellingen.postcode,
        plaats: instellingen.plaats,
        kvk: instellingen.kvk,
        iban: instellingen.iban,
        tenaamstelling: instellingen.tenaamstelling,
        email: instellingen.email,
        telefoon: instellingen.telefoon,
        betaaltermijn_dagen: instellingen.betaaltermijn_dagen.to_string(),
        voettekst: instellingen.voettekst,
        vrijstellingstekst: instellingen.vrijstellingstekst,
        kor_grens: geld::bedrag_als_invoer(instellingen.kor_grens_centen),
    })
}

/// Stores one setting as typed (trimmed) and returns it as the form shows it.
/// Only numbers and the exemption text are checked; details an invoice requires
/// are checked when an invoice is made final.
pub fn bewaar_veld(conn: &Connection, veld: Veld, waarde: &str) -> Result<String, Fout> {
    let waarde = waarde.trim();
    let fout = |melding: &str| Fout::Validatie(vec![Veldfout::nieuw(veld.naam(), melding)]);
    let sql = format!("UPDATE instellingen SET {} = ?1 WHERE id = 1", veld.kolom());
    match veld {
        Veld::BetaaltermijnDagen => {
            let dagen = waarde
                .parse::<u32>()
                .ok()
                .filter(|dagen| (1..=MAX_BETAALTERMIJN_DAGEN).contains(dagen))
                .ok_or_else(|| {
                    fout("Vul de betaaltermijn in als een heel aantal dagen, bijvoorbeeld 30.")
                })?;
            conn.execute(&sql, params![dagen])?;
            Ok(dagen.to_string())
        }
        Veld::KorGrens => {
            let centen = geld::parse_bedrag(waarde).map_err(|melding| fout(&melding))?;
            if centen <= 0 {
                return Err(fout("De omzetgrens moet hoger zijn dan 0."));
            }
            conn.execute(&sql, params![centen])?;
            Ok(geld::bedrag_als_invoer(centen))
        }
        Veld::Vrijstellingstekst if waarde.is_empty() => {
            Err(fout("De vrijstellingstekst mag niet leeg zijn."))
        }
        _ => {
            conn.execute(&sql, params![waarde])?;
            Ok(waarde.to_string())
        }
    }
}

/// Descriptions of own details that an invoice requires but are still empty.
pub fn ontbrekend_voor_factuur(instellingen: &Instellingen) -> Vec<String> {
    [
        (&instellingen.bedrijfsnaam, "je bedrijfsnaam"),
        (&instellingen.naam, "je naam"),
        (&instellingen.adres, "je adres"),
        (&instellingen.postcode, "je postcode"),
        (&instellingen.plaats, "je plaats"),
        (&instellingen.kvk, "je KVK-nummer"),
        (&instellingen.iban, "je IBAN"),
        (&instellingen.tenaamstelling, "de naam bij je rekening"),
        (&instellingen.vrijstellingstekst, "de vrijstellingstekst"),
    ]
    .into_iter()
    .filter(|(waarde, _)| waarde.trim().is_empty())
    .map(|(_, naam)| naam.to_string())
    .collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::db;

    #[test]
    fn veld_voor_veld_bewaren() {
        let conn = db::open_in_geheugen().unwrap();
        assert_eq!(
            bewaar_veld(&conn, Veld::Postcode, " 1234ab ").unwrap(),
            "1234ab"
        );
        assert_eq!(bewaar_veld(&conn, Veld::Kvk, "123").unwrap(), "123");
        assert_eq!(
            bewaar_veld(&conn, Veld::KorGrens, "25.000").unwrap(),
            "25.000,00"
        );
        assert_eq!(
            bewaar_veld(&conn, Veld::BetaaltermijnDagen, "14").unwrap(),
            "14"
        );
        let opgeslagen = lees(&conn).unwrap();
        assert_eq!(opgeslagen.postcode, "1234ab");
        assert_eq!(opgeslagen.kvk, "123");
        assert_eq!(opgeslagen.kor_grens_centen, 2_500_000);
        assert_eq!(opgeslagen.betaaltermijn_dagen, 14);

        for (veld, waarde, naam) in [
            (Veld::Vrijstellingstekst, "  ", "vrijstellingstekst"),
            (Veld::KorGrens, "0", "kor_grens"),
            (Veld::BetaaltermijnDagen, "dertig", "betaaltermijn_dagen"),
        ] {
            let Err(Fout::Validatie(fouten)) = bewaar_veld(&conn, veld, waarde) else {
                panic!("expected a validation error for {veld:?}");
            };
            assert_eq!(fouten[0].veld, naam);
        }
        assert_eq!(lees(&conn).unwrap(), opgeslagen);
    }
}
