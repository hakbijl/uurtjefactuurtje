//! Clients. A client that appears on an invoice can be archived, not deleted.

use rusqlite::{Connection, OptionalExtension, Row, params};
use serde::{Deserialize, Serialize};

use crate::fout::Veldfout;
use crate::{Fout, validatie};

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Klant {
    pub id: i64,
    pub naam: String,
    pub tav: String,
    pub adres: String,
    pub postcode: String,
    pub plaats: String,
    pub email: String,
    pub gearchiveerd: bool,
    /// Whether any invoice (concept or final) refers to this client.
    pub in_gebruik: bool,
}

/// Client details as typed in the form.
#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
pub struct KlantInvoer {
    pub naam: String,
    pub tav: String,
    pub adres: String,
    pub postcode: String,
    pub plaats: String,
    pub email: String,
}

const KOLOMMEN: &str = "id, naam, tav, adres, postcode, plaats, email, gearchiveerd,
     EXISTS (SELECT 1 FROM facturen f WHERE f.klant_id = klanten.id)";

fn van_rij(r: &Row<'_>) -> rusqlite::Result<Klant> {
    Ok(Klant {
        id: r.get(0)?,
        naam: r.get(1)?,
        tav: r.get(2)?,
        adres: r.get(3)?,
        postcode: r.get(4)?,
        plaats: r.get(5)?,
        email: r.get(6)?,
        gearchiveerd: r.get(7)?,
        in_gebruik: r.get(8)?,
    })
}

pub fn haal(conn: &Connection, id: i64) -> Result<Klant, Fout> {
    conn.query_row(
        &format!("SELECT {KOLOMMEN} FROM klanten WHERE id = ?1"),
        [id],
        van_rij,
    )
    .optional()?
    .ok_or(Fout::NietGevonden { wat: "Klant", id })
}

/// All clients, archived ones included, sorted by name.
pub fn lijst(conn: &Connection) -> Result<Vec<Klant>, Fout> {
    let mut stmt = conn.prepare(&format!("SELECT {KOLOMMEN} FROM klanten"))?;
    let mut klanten = stmt
        .query_map([], van_rij)?
        .collect::<Result<Vec<_>, _>>()?;
    klanten.sort_by_cached_key(|k| k.naam.to_lowercase());
    Ok(klanten)
}

/// Active clients whose name contains `tekst` (case-insensitive), sorted by name.
pub fn zoek(conn: &Connection, tekst: &str) -> Result<Vec<Klant>, Fout> {
    let gezocht = tekst.trim().to_lowercase();
    Ok(lijst(conn)?
        .into_iter()
        .filter(|k| !k.gearchiveerd && k.naam.to_lowercase().contains(&gezocht))
        .collect())
}

pub fn voeg_toe(conn: &Connection, invoer: &KlantInvoer) -> Result<i64, Fout> {
    let klant = controleer(invoer)?;
    conn.execute(
        "INSERT INTO klanten (naam, tav, adres, postcode, plaats, email)
         VALUES (?1, ?2, ?3, ?4, ?5, ?6)",
        params![
            klant.naam,
            klant.tav,
            klant.adres,
            klant.postcode,
            klant.plaats,
            klant.email
        ],
    )?;
    Ok(conn.last_insert_rowid())
}

/// Changes a client. Final invoices keep their own snapshot of the old details.
pub fn wijzig(conn: &Connection, id: i64, invoer: &KlantInvoer) -> Result<(), Fout> {
    let klant = controleer(invoer)?;
    let gewijzigd = conn.execute(
        "UPDATE klanten SET naam = ?1, tav = ?2, adres = ?3, postcode = ?4, plaats = ?5,
             email = ?6
         WHERE id = ?7",
        params![
            klant.naam,
            klant.tav,
            klant.adres,
            klant.postcode,
            klant.plaats,
            klant.email,
            id
        ],
    )?;
    vereis_gevonden(gewijzigd, id)
}

pub fn archiveer(conn: &Connection, id: i64) -> Result<(), Fout> {
    let gewijzigd = conn.execute("UPDATE klanten SET gearchiveerd = 1 WHERE id = ?1", [id])?;
    vereis_gevonden(gewijzigd, id)
}

pub fn haal_uit_archief(conn: &Connection, id: i64) -> Result<(), Fout> {
    let gewijzigd = conn.execute("UPDATE klanten SET gearchiveerd = 0 WHERE id = ?1", [id])?;
    vereis_gevonden(gewijzigd, id)
}

/// Deletes a client that is not on any invoice.
pub fn verwijder(conn: &Connection, id: i64) -> Result<(), Fout> {
    if haal(conn, id)?.in_gebruik {
        return Err(Fout::KlantInGebruik);
    }
    conn.execute("DELETE FROM klanten WHERE id = ?1", [id])?;
    Ok(())
}

/// Address-related details an invoice requires but are empty for this client.
pub fn ontbrekend_voor_factuur(klant: &Klant) -> Vec<String> {
    [
        (&klant.naam, "de naam van de klant"),
        (&klant.adres, "het adres van de klant"),
        (&klant.postcode, "de postcode van de klant"),
        (&klant.plaats, "de plaats van de klant"),
    ]
    .into_iter()
    .filter(|(waarde, _)| waarde.trim().is_empty())
    .map(|(_, naam)| naam.to_string())
    .collect()
}

fn vereis_gevonden(gewijzigd: usize, id: i64) -> Result<(), Fout> {
    if gewijzigd == 0 {
        return Err(Fout::NietGevonden { wat: "Klant", id });
    }
    Ok(())
}

fn controleer(invoer: &KlantInvoer) -> Result<KlantInvoer, Fout> {
    let mut fouten = Vec::new();
    let mut verplicht = |veld: &str, tekst: &str, naam: &str| {
        let tekst = tekst.trim();
        if tekst.is_empty() {
            fouten.push(Veldfout::nieuw(veld, format!("Vul {naam} in.")));
        }
        tekst.to_string()
    };
    let naam = verplicht("naam", &invoer.naam, "de naam");
    let adres = verplicht("adres", &invoer.adres, "het adres");
    let plaats = verplicht("plaats", &invoer.plaats, "de plaats");
    let postcode = match validatie::postcode(&invoer.postcode) {
        Ok(postcode) => postcode,
        Err(melding) => {
            fouten.push(Veldfout::nieuw("postcode", melding));
            invoer.postcode.trim().to_string()
        }
    };
    if !fouten.is_empty() {
        return Err(Fout::Validatie(fouten));
    }
    Ok(KlantInvoer {
        naam,
        tav: invoer.tav.trim().to_string(),
        adres,
        postcode,
        plaats,
        email: invoer.email.trim().to_string(),
    })
}
