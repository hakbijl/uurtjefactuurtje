//! Costs: date, description and an amount including btw (under the KOR btw cannot be
//! reclaimed), optionally with a receipt stored in the database.

use std::path::{Path, PathBuf};

use chrono::{Datelike, NaiveDate};
use rusqlite::{Connection, OptionalExtension, params};
use serde::{Deserialize, Serialize};

use crate::fout::Veldfout;
use crate::{Fout, datum, geld};

/// Largest receipt accepted, in bytes.
const MAX_BON_BYTES: usize = 10 * 1024 * 1024;
const PNG_HANDTEKENING: &[u8] = b"\x89PNG\r\n\x1a\n";

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum BonType {
    Pdf,
    Jpg,
    Png,
}

impl BonType {
    /// Value stored in the `bon_type` column; also the file extension.
    pub fn als_tekst(self) -> &'static str {
        match self {
            BonType::Pdf => "pdf",
            BonType::Jpg => "jpg",
            BonType::Png => "png",
        }
    }

    fn van_tekst(tekst: &str) -> Result<Self, Fout> {
        match tekst {
            "pdf" => Ok(BonType::Pdf),
            "jpg" => Ok(BonType::Jpg),
            "png" => Ok(BonType::Png),
            ander => Err(Fout::OngeldigeOpslag(format!("bon_type {ander:?}"))),
        }
    }
}

/// A cost entry, formatted for display.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Kost {
    pub id: i64,
    pub datum: String,
    pub omschrijving: String,
    pub bedrag: String,
    /// The amount as it is typed, e.g. "12,50", to fill the form when changing.
    pub bedrag_invoer: String,
    pub bon: Option<BonType>,
}

/// A cost entry as typed in the form.
#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
pub struct KostInvoer {
    pub datum: String,
    pub omschrijving: String,
    pub bedrag: String,
}

/// The costs of one calendar year, newest first, with their total.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct KostenOverzicht {
    pub jaar: i32,
    pub kosten: Vec<Kost>,
    pub totaal: String,
}

pub fn overzicht(conn: &Connection, jaar: i32) -> Result<KostenOverzicht, Fout> {
    let mut stmt = conn.prepare(
        "SELECT id, datum, omschrijving, bedrag_centen, bon_type FROM kosten
         WHERE datum >= ?1 AND datum < ?2
         ORDER BY datum DESC, id DESC",
    )?;
    let rijen = stmt
        .query_map(
            params![format!("{jaar:04}-01-01"), format!("{:04}-01-01", jaar + 1)],
            |r| {
                Ok((
                    r.get::<_, i64>(0)?,
                    r.get::<_, String>(1)?,
                    r.get::<_, String>(2)?,
                    r.get::<_, i64>(3)?,
                    r.get::<_, Option<String>>(4)?,
                ))
            },
        )?
        .collect::<Result<Vec<_>, _>>()?;
    let totaal = geld::som(rijen.iter().map(|rij| rij.3))?;
    let kosten = rijen
        .into_iter()
        .map(|(id, datum_db, omschrijving, centen, bon_type)| {
            Ok(Kost {
                id,
                datum: datum::toon(datum::van_db(&datum_db)?),
                omschrijving,
                bedrag: geld::formatteer_bedrag(centen),
                bedrag_invoer: geld::bedrag_als_invoer(centen),
                bon: bon_type.as_deref().map(BonType::van_tekst).transpose()?,
            })
        })
        .collect::<Result<Vec<_>, Fout>>()?;
    Ok(KostenOverzicht {
        jaar,
        kosten,
        totaal: geld::formatteer_bedrag(totaal),
    })
}

/// Years that have costs, plus `huidig`, newest first.
pub fn jaren(conn: &Connection, huidig: i32) -> Result<Vec<i32>, Fout> {
    let mut stmt =
        conn.prepare("SELECT DISTINCT CAST(substr(datum, 1, 4) AS INTEGER) FROM kosten")?;
    let mut jaren = stmt
        .query_map([], |r| r.get::<_, i32>(0))?
        .collect::<Result<Vec<_>, _>>()?;
    jaren.push(huidig);
    jaren.sort_unstable_by(|a, b| b.cmp(a));
    jaren.dedup();
    Ok(jaren)
}

pub fn voeg_toe(conn: &Connection, invoer: &KostInvoer) -> Result<i64, Fout> {
    let (datum, omschrijving, bedrag) = controleer(invoer)?;
    conn.execute(
        "INSERT INTO kosten (datum, omschrijving, bedrag_centen) VALUES (?1, ?2, ?3)",
        params![datum::naar_db(datum), omschrijving, bedrag],
    )?;
    Ok(conn.last_insert_rowid())
}

/// Changes date, description and amount; the receipt stays.
pub fn wijzig(conn: &Connection, id: i64, invoer: &KostInvoer) -> Result<(), Fout> {
    let (datum, omschrijving, bedrag) = controleer(invoer)?;
    let gewijzigd = conn.execute(
        "UPDATE kosten SET datum = ?1, omschrijving = ?2, bedrag_centen = ?3 WHERE id = ?4",
        params![datum::naar_db(datum), omschrijving, bedrag, id],
    )?;
    vereis_gevonden(gewijzigd, id)
}

/// Calendar year of a cost entry, so the screen can show the year it was saved in.
pub fn jaar(conn: &Connection, id: i64) -> Result<i32, Fout> {
    let tekst: Option<String> = conn
        .query_row("SELECT datum FROM kosten WHERE id = ?1", [id], |rij| {
            rij.get(0)
        })
        .optional()?;
    let tekst = tekst.ok_or(Fout::NietGevonden {
        wat: "Kostenpost",
        id,
    })?;
    Ok(datum::van_db(&tekst)?.year())
}

/// Deletes a cost entry together with its receipt.
pub fn verwijder(conn: &Connection, id: i64) -> Result<(), Fout> {
    let gewijzigd = conn.execute("DELETE FROM kosten WHERE id = ?1", [id])?;
    vereis_gevonden(gewijzigd, id)
}

/// Recognises a PDF, JPEG or PNG receipt by its first bytes.
pub fn herken_bon(inhoud: &[u8]) -> Result<BonType, Fout> {
    let ongeldig = |melding: &str| Fout::Validatie(vec![Veldfout::nieuw("bon", melding)]);
    if inhoud.len() > MAX_BON_BYTES {
        return Err(ongeldig(
            "De bon is groter dan 10 MB. Kies een kleiner bestand.",
        ));
    }
    if inhoud.starts_with(b"%PDF-") {
        return Ok(BonType::Pdf);
    }
    if inhoud.starts_with(b"\xFF\xD8\xFF") {
        return Ok(BonType::Jpg);
    }
    if inhoud.starts_with(PNG_HANDTEKENING) {
        return Ok(BonType::Png);
    }
    Err(ongeldig("De bon moet een PDF-, JPG- of PNG-bestand zijn."))
}

/// Reads a receipt file and stores it with cost entry `id`, replacing any earlier one.
pub fn laad_bon(conn: &Connection, id: i64, pad: &Path) -> Result<BonType, Fout> {
    let inhoud = std::fs::read(pad).map_err(|bron| Fout::Bestand {
        pad: pad.to_path_buf(),
        bron,
    })?;
    let soort = herken_bon(&inhoud)?;
    let gewijzigd = conn.execute(
        "UPDATE kosten SET bon = ?1, bon_type = ?2 WHERE id = ?3",
        params![inhoud, soort.als_tekst(), id],
    )?;
    vereis_gevonden(gewijzigd, id)?;
    Ok(soort)
}

/// Writes the receipt of cost entry `id` to `map` as `bon-<id>.<type>`, for opening it
/// with the default program. Returns the file path.
pub fn schrijf_bon(conn: &Connection, id: i64, map: &Path) -> Result<PathBuf, Fout> {
    let (inhoud, soort): (Vec<u8>, String) = conn
        .query_row(
            "SELECT bon, bon_type FROM kosten WHERE id = ?1 AND bon IS NOT NULL",
            [id],
            |r| Ok((r.get(0)?, r.get(1)?)),
        )
        .optional()?
        .ok_or(Fout::NietGevonden { wat: "Bon", id })?;
    let pad = map.join(format!(
        "bon-{id}.{}",
        BonType::van_tekst(&soort)?.als_tekst()
    ));
    let bestandsfout = |bron| Fout::Bestand {
        pad: pad.clone(),
        bron,
    };
    std::fs::create_dir_all(map).map_err(bestandsfout)?;
    std::fs::write(&pad, inhoud).map_err(bestandsfout)?;
    Ok(pad)
}

pub fn verwijder_bon(conn: &Connection, id: i64) -> Result<(), Fout> {
    let gewijzigd = conn.execute(
        "UPDATE kosten SET bon = NULL, bon_type = NULL WHERE id = ?1",
        [id],
    )?;
    vereis_gevonden(gewijzigd, id)
}

fn vereis_gevonden(gewijzigd: usize, id: i64) -> Result<(), Fout> {
    if gewijzigd == 0 {
        return Err(Fout::NietGevonden {
            wat: "Kostenpost",
            id,
        });
    }
    Ok(())
}

fn controleer(invoer: &KostInvoer) -> Result<(NaiveDate, String, i64), Fout> {
    let mut fouten = Vec::new();
    let datum = datum::parse(&invoer.datum)
        .map_err(|melding| fouten.push(Veldfout::nieuw("datum", melding)))
        .ok();
    let omschrijving = invoer.omschrijving.trim().to_string();
    if omschrijving.is_empty() {
        fouten.push(Veldfout::nieuw("omschrijving", "Vul een omschrijving in."));
    }
    let bedrag = match geld::parse_bedrag(&invoer.bedrag) {
        Ok(0) => {
            fouten.push(Veldfout::nieuw("bedrag", "Het bedrag mag niet 0 zijn."));
            None
        }
        Ok(centen) => Some(centen),
        Err(melding) => {
            fouten.push(Veldfout::nieuw("bedrag", melding));
            None
        }
    };
    match (datum, bedrag) {
        (Some(datum), Some(bedrag)) if fouten.is_empty() => Ok((datum, omschrijving, bedrag)),
        _ => Err(Fout::Validatie(fouten)),
    }
}
