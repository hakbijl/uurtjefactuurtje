//! Writes yearly Moneybird exports into the database, all in one transaction.

use std::collections::{BTreeSet, HashMap, HashSet};
use std::path::Path;

use chrono::Datelike;
use rusqlite::{Connection, OptionalExtension, TransactionBehavior, params};
use serde::Serialize;

use super::export::{Factuur, Jaarexport, Klant};
use super::{Afgewezen, Keuze, sorteer};
use crate::klanten::{self, KlantInvoer};
use crate::{Fout, datum, db, geld, instellingen};

/// What taking over would add, per year.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct JaarVoorbeeld {
    pub jaar: i32,
    pub facturen: usize,
    /// Sum of the invoices, e.g. "€ 14.410,84".
    pub omzet: String,
    pub kosten: usize,
    pub kostenbedrag: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Voorbeeld {
    /// The years that can be taken over.
    pub jaren: Vec<JaarVoorbeeld>,
    /// The files that cannot be taken over, with the reasons.
    pub afgewezen: Vec<Afgewezen>,
    /// Clients not yet in the program, over the years that can be taken over.
    pub nieuwe_klanten: usize,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Overgenomen {
    pub klanten: usize,
    pub facturen: usize,
    pub kosten: usize,
}

/// What taking over `keuze` would add. A year that already has invoices or costs here
/// is set apart. Returns the preview and the exports that can be taken over. Fails when
/// own details are missing, as `neem_over` does.
pub fn voorbeeld(conn: &Connection, keuze: Keuze) -> Result<(Voorbeeld, Vec<Jaarexport>), Fout> {
    controleer_eigen_gegevens(conn)?;
    let Keuze {
        exports: gekozen,
        mut afgewezen,
    } = keuze;
    let mut exports = Vec::new();
    for export in gekozen {
        let redenen = bezet(conn, &export)?;
        if redenen.is_empty() {
            exports.push(export);
        } else {
            afgewezen.push(Afgewezen {
                jaar: Some(export.jaar),
                bestand: export.bestand.clone(),
                redenen,
            });
        }
    }
    sorteer(&mut afgewezen);
    let mut gezien = HashSet::new();
    let mut nieuwe_klanten = 0;
    for klant in exports.iter().flat_map(|export| &export.klanten) {
        if gezien.insert(&klant.moneybird_id) && bestaande_klant(conn, klant)?.is_none() {
            nieuwe_klanten += 1;
        }
    }
    let jaren = exports
        .iter()
        .map(|export| {
            Ok(JaarVoorbeeld {
                jaar: export.jaar,
                facturen: export.facturen.len(),
                omzet: geld::formatteer_bedrag(geld::som(
                    export.facturen.iter().map(|f| f.totaal_centen),
                )?),
                kosten: export.kosten.len(),
                kostenbedrag: geld::formatteer_bedrag(geld::som(
                    export.kosten.iter().map(|k| k.bedrag_centen),
                )?),
            })
        })
        .collect::<Result<_, Fout>>()?;
    Ok((
        Voorbeeld {
            jaren,
            afgewezen,
            nieuwe_klanten,
        },
        exports,
    ))
}

/// Takes over the exports: their clients (an existing client with the same name is
/// reused), sent invoices with their own numbers, and costs. The invoice numbering of
/// each year continues after the highest number taken over. A copy of the database is
/// made first, in `kopiemap`. Fails, taking over nothing, when own details are missing
/// (they go on the pdf of every invoice taken over) or a year is no longer empty.
pub fn neem_over(
    conn: &mut Connection,
    kopiemap: &Path,
    exports: &[Jaarexport],
) -> Result<Overgenomen, Fout> {
    db::maak_kopie(conn, kopiemap, "voor-moneybird")?;
    let tx = conn.transaction_with_behavior(TransactionBehavior::Immediate)?;
    controleer_eigen_gegevens(&tx)?;
    let mut problemen = Vec::new();
    for export in exports {
        problemen.extend(bezet(&tx, export)?);
    }
    if !problemen.is_empty() {
        return Err(Fout::Moneybird(problemen));
    }
    let mut klant_ids: HashMap<&str, i64> = HashMap::new();
    let mut uitkomst = Overgenomen {
        klanten: 0,
        facturen: 0,
        kosten: 0,
    };
    for export in exports {
        for klant in &export.klanten {
            if klant_ids.contains_key(klant.moneybird_id.as_str()) {
                continue;
            }
            let id = match bestaande_klant(&tx, klant)? {
                Some(id) => id,
                None => {
                    uitkomst.klanten += 1;
                    voeg_klant_toe(&tx, klant)?
                }
            };
            tx.execute(
                "INSERT OR IGNORE INTO moneybird_klanten (klant_id, moneybird_id) VALUES (?1, ?2)",
                params![id, klant.moneybird_id],
            )?;
            klant_ids.insert(&klant.moneybird_id, id);
        }
        for factuur in &export.facturen {
            let klant_id = klant_ids
                .get(factuur.klant.as_str())
                .copied()
                .ok_or_else(|| {
                    Fout::Intern(format!("klant van factuur {} ontbreekt", factuur.nummer))
                })?;
            voeg_factuur_toe(&tx, factuur, klant_id)?;
        }
        uitkomst.facturen += export.facturen.len();
        zet_nummerreeks(&tx, export)?;
        for kost in &export.kosten {
            tx.execute(
                "INSERT INTO kosten (datum, omschrijving, bedrag_centen) VALUES (?1, ?2, ?3)",
                params![
                    datum::naar_db(kost.datum),
                    kost.omschrijving,
                    kost.bedrag_centen
                ],
            )?;
        }
        uitkomst.kosten += export.kosten.len();
    }
    tx.commit()?;
    Ok(uitkomst)
}

/// The invoices taken over get a snapshot of the own details, like any sent invoice,
/// so they must be complete first.
fn controleer_eigen_gegevens(conn: &Connection) -> Result<(), Fout> {
    let ontbrekend = instellingen::ontbrekend_voor_factuur(&instellingen::lees(conn)?);
    if ontbrekend.is_empty() {
        Ok(())
    } else {
        Err(Fout::Moneybird(vec![format!(
            "Vul eerst je eigen gegevens in; ze komen op de pdf van elke overgenomen \
             factuur. Ontbreekt: {}.",
            ontbrekend.join(", ")
        )]))
    }
}

/// Why `export` cannot be taken over here: its year already has sent invoices (when
/// the export has invoices) or costs (when the export has costs). Empty when it can.
/// This keeps anything from being taken over twice and any number from being used twice.
fn bezet(conn: &Connection, export: &Jaarexport) -> Result<Vec<String>, Fout> {
    let mut problemen = Vec::new();
    let jaar = export.jaar;
    let heeft_facturen: bool = conn.query_row(
        "SELECT EXISTS (SELECT 1 FROM facturen
         WHERE status = 'definitief' AND substr(factuurdatum, 1, 4) = ?1)",
        [jaar.to_string()],
        |r| r.get(0),
    )?;
    if !export.facturen.is_empty() && heeft_facturen {
        problemen.push(format!(
            "In {jaar} staan al verstuurde facturen. Facturen overnemen kan alleen voor een \
             jaar zonder verstuurde facturen."
        ));
    }
    let kostenjaren: BTreeSet<i32> = export.kosten.iter().map(|k| k.datum.year()).collect();
    for kostenjaar in kostenjaren {
        let heeft_kosten: bool = conn.query_row(
            "SELECT EXISTS (SELECT 1 FROM kosten WHERE substr(datum, 1, 4) = ?1)",
            [kostenjaar.to_string()],
            |r| r.get(0),
        )?;
        if heeft_kosten {
            problemen.push(format!(
                "In {kostenjaar} staan al kosten. Kosten overnemen kan alleen voor een jaar \
                 zonder kosten."
            ));
        }
    }
    Ok(problemen)
}

/// The client taken over before from the same Moneybird contact, or else a client
/// with the same name that was not taken over from another contact.
fn bestaande_klant(conn: &Connection, klant: &Klant) -> Result<Option<i64>, Fout> {
    let gekoppeld = conn
        .query_row(
            "SELECT klant_id FROM moneybird_klanten WHERE moneybird_id = ?1",
            [&klant.moneybird_id],
            |r| r.get(0),
        )
        .optional()?;
    if gekoppeld.is_some() {
        return Ok(gekoppeld);
    }
    Ok(conn
        .query_row(
            "SELECT id FROM klanten
             WHERE lower(trim(naam)) = lower(trim(?1))
               AND id NOT IN (SELECT klant_id FROM moneybird_klanten)
             ORDER BY id LIMIT 1",
            [&klant.naam],
            |r| r.get(0),
        )
        .optional()?)
}

fn voeg_klant_toe(conn: &Connection, klant: &Klant) -> Result<i64, Fout> {
    let id = klanten::voeg_toe(
        conn,
        &KlantInvoer {
            naam: klant.naam.clone(),
            tav: klant.tav.clone(),
            adres: klant.adres.clone(),
            postcode: klant.postcode.clone(),
            plaats: klant.plaats.clone(),
            email: klant.email.clone(),
        },
    )?;
    if klant.gearchiveerd {
        klanten::archiveer(conn, id)?;
    }
    Ok(id)
}

/// Stores a sent invoice: first as a concept with its lines, then made final with its
/// Moneybird number, as the database only accepts lines on a concept. The own details
/// are the current ones; Moneybird's are not in the export.
fn voeg_factuur_toe(conn: &Connection, factuur: &Factuur, klant_id: i64) -> Result<(), Fout> {
    conn.execute(
        "INSERT INTO facturen (factuurdatum, leverdatum, vervaldatum, klant_id,
             klant_naam, klant_tav, klant_adres, klant_postcode, klant_plaats,
             eigen_bedrijfsnaam, eigen_adres, eigen_postcode, eigen_plaats, eigen_kvk,
             eigen_btw_id, eigen_iban, eigen_tenaamstelling, eigen_email, eigen_telefoon,
             vrijstellingstekst, voettekst, totaal_centen, eigen_naam)
         SELECT ?1, ?1, ?2, ?3, ?4, '', ?5, ?6, ?7,
                i.bedrijfsnaam, i.adres, i.postcode, i.plaats, i.kvk, '', i.iban,
                i.tenaamstelling, i.email, i.telefoon, i.vrijstellingstekst, i.voettekst, ?8, i.naam
         FROM instellingen AS i WHERE i.id = 1",
        params![
            datum::naar_db(factuur.factuurdatum),
            datum::naar_db(factuur.vervaldatum),
            klant_id,
            factuur.klant_naam,
            factuur.klant_adres,
            factuur.klant_postcode,
            factuur.klant_plaats,
            factuur.totaal_centen,
        ],
    )?;
    let id = conn.last_insert_rowid();
    let mut regel = conn.prepare(
        "INSERT INTO factuurregels (factuur_id, volgorde, omschrijving, aantal_duizendsten,
             stukprijs_centen, regeltotaal_centen)
         VALUES (?1, ?2, ?3, ?4, ?5, ?6)",
    )?;
    for (index, r) in factuur.regels.iter().enumerate() {
        regel.execute(params![
            id,
            index as i64 + 1,
            r.omschrijving,
            r.aantal_duizendsten,
            r.stukprijs_centen,
            r.regeltotaal_centen
        ])?;
    }
    conn.execute(
        "UPDATE facturen SET status = 'definitief', nummer = ?1, betaald_op = ?2 WHERE id = ?3",
        params![factuur.nummer, factuur.betaald_op.map(datum::naar_db), id],
    )?;
    conn.execute(
        "INSERT INTO moneybird_facturen (factuur_id, moneybird_id) VALUES (?1, ?2)",
        params![id, factuur.moneybird_id],
    )?;
    Ok(())
}

/// Lets the numbering of the year continue after the highest number taken over.
fn zet_nummerreeks(conn: &Connection, export: &Jaarexport) -> Result<(), Fout> {
    let hoogste = export
        .facturen
        .iter()
        .filter_map(|f| f.nummer.split_once('-')?.1.parse::<i64>().ok())
        .max();
    if let Some(hoogste) = hoogste {
        conn.execute(
            "INSERT INTO nummerreeks (jaar, volgende) VALUES (?1, ?2)
             ON CONFLICT (jaar) DO UPDATE SET volgende = max(volgende, excluded.volgende)",
            params![export.jaar, hoogste + 1],
        )?;
    }
    Ok(())
}
