//! Invoices: concepts, finalising with gapless numbering, crediting and payments.

use std::collections::HashSet;

use chrono::{Datelike, NaiveDate};
use rusqlite::{Connection, OptionalExtension, TransactionBehavior, params};
use serde::{Deserialize, Serialize};

use crate::fout::Veldfout;
use crate::{Fout, datum, geld, instellingen, klanten, omzet};

/// Shown when making an invoice final would push annual turnover over the KOR threshold.
pub const KOR_MELDING: &str = "Met deze factuur kom je boven de KOR-grens. Meld je direct af \
voor de KOR. Over deze hele factuur moet je dan btw rekenen, en dat kan dit programma niet.";

/// Maximum number of line suggestions returned.
const MAX_SUGGESTIES: usize = 10;

/// A situation that needs explicit confirmation before an invoice becomes final.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Waarschuwing {
    /// The invoice date lies before that of the last final invoice.
    EerdereDatum,
    /// Annual turnover would exceed the KOR threshold.
    KorGrens,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Melding {
    pub soort: Waarschuwing,
    pub tekst: String,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum Status {
    Concept,
    Definitief,
}

impl Status {
    /// Reads the value of the `status` column.
    pub(crate) fn van_tekst(tekst: &str) -> Result<Self, Fout> {
        match tekst {
            "concept" => Ok(Status::Concept),
            "definitief" => Ok(Status::Definitief),
            ander => Err(Fout::OngeldigeOpslag(format!("status {ander:?}"))),
        }
    }
}

/// An invoice line as typed: quantity and price are still text.
#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
pub struct RegelInvoer {
    pub omschrijving: String,
    pub aantal: String,
    pub stukprijs: String,
}

/// A concept invoice as typed in the editor.
#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
pub struct ConceptInvoer {
    pub klant_id: Option<i64>,
    pub factuurdatum: String,
    pub leverdatum: String,
    pub regels: Vec<RegelInvoer>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Regel {
    pub omschrijving: String,
    pub aantal_duizendsten: i64,
    pub stukprijs_centen: i64,
    pub regeltotaal_centen: i64,
}

/// Live calculation of the lines being typed, one outcome per input line.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Berekening {
    pub regels: Vec<RegelUitkomst>,
    pub totaal: String,
}

/// Formatted line total, or the reason it cannot be calculated; both empty for a blank line.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct RegelUitkomst {
    pub regeltotaal: Option<String>,
    pub fout: Option<String>,
}

/// A previously used line description with its most recent unit price.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Suggestie {
    pub omschrijving: String,
    /// As form input, e.g. "85,00".
    pub stukprijs: String,
    /// For display, e.g. "€ 85,00".
    pub stukprijs_tekst: String,
}

/// Next invoice number of a year, for the settings screen.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Nummerreeks {
    pub jaar: i32,
    /// The counter as form input, e.g. "1".
    pub volgende: String,
    /// The number the next final invoice of this year gets, e.g. "2026-001".
    pub volgend_nummer: String,
    pub instelbaar: bool,
}

/// A concept that passed validation.
struct Concept {
    klant_id: Option<i64>,
    factuurdatum: NaiveDate,
    leverdatum: NaiveDate,
    regels: Vec<Regel>,
    totaal_centen: i64,
}

/// Calculates line totals and the invoice total while typing. Blank lines are skipped;
/// lines with an invalid quantity or price do not count towards the total.
pub fn bereken(regels: &[RegelInvoer]) -> Result<Berekening, Fout> {
    let mut uitkomsten = Vec::with_capacity(regels.len());
    let mut totalen = Vec::new();
    for regel in regels {
        if is_leeg(regel) {
            uitkomsten.push(RegelUitkomst {
                regeltotaal: None,
                fout: None,
            });
            continue;
        }
        let uitkomst = match (
            geld::parse_aantal(&regel.aantal),
            geld::parse_bedrag(&regel.stukprijs),
        ) {
            (Ok(aantal), Ok(stukprijs)) => {
                let regeltotaal = geld::regeltotaal(aantal, stukprijs)?;
                totalen.push(regeltotaal);
                RegelUitkomst {
                    regeltotaal: Some(geld::formatteer_bedrag(regeltotaal)),
                    fout: None,
                }
            }
            (Err(melding), _) | (_, Err(melding)) => RegelUitkomst {
                regeltotaal: None,
                fout: Some(melding),
            },
        };
        uitkomsten.push(uitkomst);
    }
    Ok(Berekening {
        regels: uitkomsten,
        totaal: geld::formatteer_bedrag(geld::som(totalen)?),
    })
}

/// Stores a new concept invoice and returns its id.
pub fn maak_concept(conn: &mut Connection, invoer: &ConceptInvoer) -> Result<i64, Fout> {
    let concept = controleer_concept(invoer)?;
    let tx = conn.transaction()?;
    if let Some(klant_id) = concept.klant_id {
        klanten::haal(&tx, klant_id)?;
    }
    tx.execute(
        "INSERT INTO facturen (factuurdatum, leverdatum, klant_id, totaal_centen)
         VALUES (?1, ?2, ?3, ?4)",
        params![
            datum::naar_db(concept.factuurdatum),
            datum::naar_db(concept.leverdatum),
            concept.klant_id,
            concept.totaal_centen
        ],
    )?;
    let id = tx.last_insert_rowid();
    schrijf_regels(&tx, id, &concept.regels)?;
    tx.commit()?;
    Ok(id)
}

/// Replaces the details and lines of a concept invoice.
pub fn wijzig_concept(conn: &mut Connection, id: i64, invoer: &ConceptInvoer) -> Result<(), Fout> {
    let concept = controleer_concept(invoer)?;
    let tx = conn.transaction()?;
    vereis_concept(&tx, id)?;
    if let Some(klant_id) = concept.klant_id {
        klanten::haal(&tx, klant_id)?;
    }
    tx.execute(
        "UPDATE facturen SET factuurdatum = ?1, leverdatum = ?2, klant_id = ?3, totaal_centen = ?4
         WHERE id = ?5",
        params![
            datum::naar_db(concept.factuurdatum),
            datum::naar_db(concept.leverdatum),
            concept.klant_id,
            concept.totaal_centen,
            id
        ],
    )?;
    schrijf_regels(&tx, id, &concept.regels)?;
    tx.commit()?;
    Ok(())
}

/// Deletes a concept invoice. Concepts have no number, so this leaves no gap.
pub fn verwijder_concept(conn: &Connection, id: i64) -> Result<(), Fout> {
    vereis_concept(conn, id)?;
    conn.execute("DELETE FROM facturen WHERE id = ?1", [id])?;
    Ok(())
}

/// A concept that has all required details, with what finalising it needs.
struct Voorbereiding {
    factuurdatum: NaiveDate,
    vervaldatum: NaiveDate,
    totaal: i64,
    meldingen: Vec<Melding>,
}

/// Checks the required details of a concept and collects its warnings.
fn bereid_definitief_voor(conn: &Connection, id: i64) -> Result<Voorbereiding, Fout> {
    vereis_concept(conn, id)?;
    let (klant_id, factuurdatum): (Option<i64>, String) = conn.query_row(
        "SELECT klant_id, factuurdatum FROM facturen WHERE id = ?1",
        [id],
        |r| Ok((r.get(0)?, r.get(1)?)),
    )?;
    let factuurdatum = datum::van_db(&factuurdatum)?;
    let regels = lees_regels(conn, id)?;
    let instellingen = instellingen::lees(conn)?;

    let mut ontbrekend = instellingen::ontbrekend_voor_factuur(&instellingen);
    match klant_id {
        Some(klant_id) => ontbrekend.extend(klanten::ontbrekend_voor_factuur(&klanten::haal(
            conn, klant_id,
        )?)),
        None => ontbrekend.push("een klant".to_string()),
    }
    if regels.is_empty() {
        ontbrekend.push("minstens één factuurregel".to_string());
    }
    if !ontbrekend.is_empty() {
        return Err(Fout::OntbrekendeGegevens(ontbrekend));
    }

    let totaal = geld::som(regels.iter().map(|r| r.regeltotaal_centen))?;
    Ok(Voorbereiding {
        factuurdatum,
        vervaldatum: datum::plus_dagen(factuurdatum, instellingen.betaaltermijn_dagen)?,
        totaal,
        meldingen: waarschuwingen(conn, factuurdatum, totaal, instellingen.kor_grens_centen)?,
    })
}

/// Checks whether a concept can be made final, without changing anything. Fails when
/// a required detail is missing; otherwise returns the warnings the user must confirm.
pub fn controleer_definitief(conn: &Connection, id: i64) -> Result<Vec<Melding>, Fout> {
    Ok(bereid_definitief_voor(conn, id)?.meldingen)
}

/// Makes a concept final: checks the required details, asks for confirmation of
/// warnings not listed in `bevestigd`, assigns the next number of the invoice year and
/// fixes a snapshot of the client and own details. All in one transaction.
/// Returns the assigned number, e.g. "2026-001".
pub fn maak_definitief(
    conn: &mut Connection,
    id: i64,
    bevestigd: &[Waarschuwing],
) -> Result<String, Fout> {
    let tx = conn.transaction_with_behavior(TransactionBehavior::Immediate)?;
    let Voorbereiding {
        factuurdatum,
        vervaldatum,
        totaal,
        meldingen,
    } = bereid_definitief_voor(&tx, id)?;
    let onbevestigd: Vec<Melding> = meldingen
        .into_iter()
        .filter(|melding| !bevestigd.contains(&melding.soort))
        .collect();
    if !onbevestigd.is_empty() {
        return Err(Fout::BevestigingNodig(onbevestigd));
    }

    let jaar = factuurdatum.year();
    let volgnummer = volgend_nummer(&tx, jaar)?;
    let nummer = factuurnummer(jaar, volgnummer);
    tx.execute(
        "INSERT INTO nummerreeks (jaar, volgende) VALUES (?1, ?2)
         ON CONFLICT (jaar) DO UPDATE SET volgende = excluded.volgende",
        params![jaar, volgnummer + 1],
    )?;
    let gewijzigd = tx.execute(
        "UPDATE facturen SET
             status = 'definitief', nummer = ?1, vervaldatum = ?2, totaal_centen = ?3,
             klant_naam = k.naam, klant_tav = k.tav, klant_adres = k.adres,
             klant_postcode = k.postcode, klant_plaats = k.plaats,
             eigen_bedrijfsnaam = i.bedrijfsnaam, eigen_adres = i.adres,
             eigen_postcode = i.postcode, eigen_plaats = i.plaats, eigen_kvk = i.kvk,
             eigen_btw_id = i.btw_id, eigen_iban = i.iban,
             eigen_tenaamstelling = i.tenaamstelling, eigen_email = i.email,
             eigen_telefoon = i.telefoon, eigen_logo = i.logo, eigen_logo_type = i.logo_type,
             vrijstellingstekst = i.vrijstellingstekst, voettekst = i.voettekst
         FROM klanten AS k, instellingen AS i
         WHERE facturen.id = ?4 AND k.id = facturen.klant_id AND i.id = 1",
        params![nummer, datum::naar_db(vervaldatum), totaal, id],
    )?;
    if gewijzigd != 1 {
        return Err(Fout::OngeldigeOpslag(format!(
            "factuur {id} kon niet definitief worden gemaakt"
        )));
    }
    tx.commit()?;
    Ok(nummer)
}

/// Creates a concept credit invoice for a final invoice: same client and lines with
/// negated quantities, dated `factuurdatum`, delivery date of the original. Returns its id.
pub fn crediteer(conn: &mut Connection, id: i64, factuurdatum: NaiveDate) -> Result<i64, Fout> {
    let tx = conn.transaction()?;
    vereis_definitief(&tx, id)?;
    let (klant_id, leverdatum): (Option<i64>, String) = tx.query_row(
        "SELECT klant_id, leverdatum FROM facturen WHERE id = ?1",
        [id],
        |r| Ok((r.get(0)?, r.get(1)?)),
    )?;
    let regels = lees_regels(&tx, id)?
        .into_iter()
        .map(|regel| {
            let aantal = regel
                .aantal_duizendsten
                .checked_neg()
                .ok_or(Fout::TeGroot)?;
            Ok(Regel {
                aantal_duizendsten: aantal,
                regeltotaal_centen: geld::regeltotaal(aantal, regel.stukprijs_centen)?,
                ..regel
            })
        })
        .collect::<Result<Vec<_>, Fout>>()?;
    let totaal = geld::som(regels.iter().map(|r| r.regeltotaal_centen))?;
    tx.execute(
        "INSERT INTO facturen (factuurdatum, leverdatum, klant_id, credit_van_id, totaal_centen)
         VALUES (?1, ?2, ?3, ?4, ?5)",
        params![
            datum::naar_db(factuurdatum),
            leverdatum,
            klant_id,
            id,
            totaal
        ],
    )?;
    let credit_id = tx.last_insert_rowid();
    schrijf_regels(&tx, credit_id, &regels)?;
    tx.commit()?;
    Ok(credit_id)
}

/// Records the payment date (typed as dd-mm-jjjj) of a final invoice.
pub fn markeer_betaald(conn: &Connection, id: i64, betaald_op: &str) -> Result<(), Fout> {
    let betaald_op = datum::parse(betaald_op)
        .map_err(|melding| Fout::Validatie(vec![Veldfout::nieuw("betaald_op", melding)]))?;
    vereis_definitief(conn, id)?;
    conn.execute(
        "UPDATE facturen SET betaald_op = ?1 WHERE id = ?2",
        params![datum::naar_db(betaald_op), id],
    )?;
    Ok(())
}

pub fn maak_betaling_ongedaan(conn: &Connection, id: i64) -> Result<(), Fout> {
    vereis_definitief(conn, id)?;
    conn.execute("UPDATE facturen SET betaald_op = NULL WHERE id = ?1", [id])?;
    Ok(())
}

/// Previously used descriptions containing `tekst`, most recent first, each with the
/// unit price it was last used with.
pub fn regel_suggesties(conn: &Connection, tekst: &str) -> Result<Vec<Suggestie>, Fout> {
    let gezocht = tekst.trim().to_lowercase();
    let mut stmt = conn.prepare(
        "SELECT r.omschrijving, r.stukprijs_centen
         FROM factuurregels AS r JOIN facturen AS f ON f.id = r.factuur_id
         ORDER BY f.factuurdatum DESC, f.id DESC, r.volgorde DESC",
    )?;
    let rijen = stmt.query_map([], |r| Ok((r.get::<_, String>(0)?, r.get::<_, i64>(1)?)))?;
    let mut gezien = HashSet::new();
    let mut suggesties = Vec::new();
    for rij in rijen {
        let (omschrijving, stukprijs) = rij?;
        if !gezien.insert(omschrijving.clone()) {
            continue;
        }
        if omschrijving.to_lowercase().contains(&gezocht) {
            suggesties.push(Suggestie {
                omschrijving,
                stukprijs: geld::bedrag_als_invoer(stukprijs),
                stukprijs_tekst: geld::formatteer_bedrag(stukprijs),
            });
            if suggesties.len() == MAX_SUGGESTIES {
                break;
            }
        }
    }
    Ok(suggesties)
}

/// Next invoice number of a year (1 if no invoice was made final in that year yet).
pub fn volgend_nummer(conn: &Connection, jaar: i32) -> Result<i64, Fout> {
    let volgende: Option<i64> = conn
        .query_row(
            "SELECT volgende FROM nummerreeks WHERE jaar = ?1",
            [jaar],
            |r| r.get(0),
        )
        .optional()?;
    Ok(volgende.unwrap_or(1))
}

pub fn nummerreeks(conn: &Connection, jaar: i32) -> Result<Nummerreeks, Fout> {
    let volgende = volgend_nummer(conn, jaar)?;
    Ok(Nummerreeks {
        jaar,
        volgende: volgende.to_string(),
        volgend_nummer: factuurnummer(jaar, volgende),
        instelbaar: nummer_instelbaar(conn, jaar)?,
    })
}

/// Whether the next number of a year may still be set: only while that year has no
/// final invoice.
pub fn nummer_instelbaar(conn: &Connection, jaar: i32) -> Result<bool, Fout> {
    let definitief: i64 = conn.query_row(
        "SELECT count(*) FROM facturen
         WHERE status = 'definitief' AND factuurdatum >= ?1 AND factuurdatum < ?2",
        [format!("{jaar:04}-01-01"), format!("{:04}-01-01", jaar + 1)],
        |r| r.get(0),
    )?;
    Ok(definitief == 0)
}

/// Sets the next invoice number of a year, typed as text; refused once the year has a
/// final invoice, so numbers stay gapless.
pub fn stel_volgend_nummer_in(conn: &Connection, jaar: i32, volgende: &str) -> Result<(), Fout> {
    let volgende = match volgende.trim().parse::<u32>() {
        Ok(getal) if getal >= 1 => getal,
        _ => {
            return Err(Fout::Validatie(vec![Veldfout::nieuw(
                "volgend_nummer",
                "Vul een heel getal van 1 of hoger in.",
            )]));
        }
    };
    if !nummer_instelbaar(conn, jaar)? {
        return Err(Fout::NummerreeksVast { jaar });
    }
    conn.execute(
        "INSERT INTO nummerreeks (jaar, volgende) VALUES (?1, ?2)
         ON CONFLICT (jaar) DO UPDATE SET volgende = excluded.volgende",
        params![jaar, volgende],
    )?;
    Ok(())
}

pub fn status(conn: &Connection, id: i64) -> Result<Status, Fout> {
    let status: Option<String> = conn
        .query_row("SELECT status FROM facturen WHERE id = ?1", [id], |r| {
            r.get(0)
        })
        .optional()?;
    match status {
        Some(tekst) => Status::van_tekst(&tekst),
        None => Err(Fout::NietGevonden { wat: "Factuur", id }),
    }
}

/// Lines of an invoice in order.
pub fn lees_regels(conn: &Connection, factuur_id: i64) -> Result<Vec<Regel>, Fout> {
    let mut stmt = conn.prepare(
        "SELECT omschrijving, aantal_duizendsten, stukprijs_centen, regeltotaal_centen
         FROM factuurregels WHERE factuur_id = ?1 ORDER BY volgorde",
    )?;
    let regels = stmt
        .query_map([factuur_id], |r| {
            Ok(Regel {
                omschrijving: r.get(0)?,
                aantal_duizendsten: r.get(1)?,
                stukprijs_centen: r.get(2)?,
                regeltotaal_centen: r.get(3)?,
            })
        })?
        .collect::<Result<Vec<_>, _>>()?;
    Ok(regels)
}

/// Invoice number "JJJJ-NNN".
fn factuurnummer(jaar: i32, volgnummer: i64) -> String {
    format!("{jaar}-{volgnummer:03}")
}

fn waarschuwingen(
    conn: &Connection,
    factuurdatum: NaiveDate,
    totaal_centen: i64,
    grens_centen: i64,
) -> Result<Vec<Melding>, Fout> {
    let mut meldingen = Vec::new();
    let laatste: Option<String> = conn.query_row(
        "SELECT max(factuurdatum) FROM facturen WHERE status = 'definitief'",
        [],
        |r| r.get(0),
    )?;
    if let Some(laatste) = laatste {
        let laatste = datum::van_db(&laatste)?;
        if factuurdatum < laatste {
            meldingen.push(Melding {
                soort: Waarschuwing::EerdereDatum,
                tekst: format!(
                    "De factuurdatum {} ligt vóór de datum van de laatste definitieve factuur \
                     ({}). Klopt deze datum?",
                    datum::toon(factuurdatum),
                    datum::toon(laatste)
                ),
            });
        }
    }
    let omzet = omzet::jaaromzet(conn, factuurdatum.year())?;
    if totaal_centen > 0 && i128::from(omzet) + i128::from(totaal_centen) > i128::from(grens_centen)
    {
        meldingen.push(Melding {
            soort: Waarschuwing::KorGrens,
            tekst: KOR_MELDING.to_string(),
        });
    }
    Ok(meldingen)
}

fn controleer_concept(invoer: &ConceptInvoer) -> Result<Concept, Fout> {
    let mut fouten = Vec::new();
    let mut lees_datum = |veld: &str, tekst: &str| {
        datum::parse(tekst)
            .map_err(|melding| fouten.push(Veldfout::nieuw(veld, melding)))
            .ok()
    };
    let factuurdatum = lees_datum("factuurdatum", &invoer.factuurdatum);
    let leverdatum = lees_datum("leverdatum", &invoer.leverdatum);
    let regels = controleer_regels(&invoer.regels, &mut fouten);
    let (Some(factuurdatum), Some(leverdatum), true) =
        (factuurdatum, leverdatum, fouten.is_empty())
    else {
        return Err(Fout::Validatie(fouten));
    };
    let totaal_centen = geld::som(regels.iter().map(|r| r.regeltotaal_centen))?;
    Ok(Concept {
        klant_id: invoer.klant_id,
        factuurdatum,
        leverdatum,
        regels,
        totaal_centen,
    })
}

/// Parses the non-blank input lines; problems are added to `fouten` with field names
/// such as "regels.2.aantal" (index of the input line).
fn controleer_regels(invoer: &[RegelInvoer], fouten: &mut Vec<Veldfout>) -> Vec<Regel> {
    let mut regels = Vec::new();
    for (index, regel) in invoer.iter().enumerate() {
        if is_leeg(regel) {
            continue;
        }
        let veld = |naam: &str| format!("regels.{index}.{naam}");
        let omschrijving = regel.omschrijving.trim();
        if omschrijving.is_empty() {
            fouten.push(Veldfout::nieuw(
                veld("omschrijving"),
                "Vul een omschrijving in.",
            ));
        }
        let aantal = geld::parse_aantal(&regel.aantal)
            .map_err(|melding| fouten.push(Veldfout::nieuw(veld("aantal"), melding)))
            .ok();
        let stukprijs = geld::parse_bedrag(&regel.stukprijs)
            .map_err(|melding| fouten.push(Veldfout::nieuw(veld("stukprijs"), melding)))
            .ok();
        if let (Some(aantal), Some(stukprijs)) = (aantal, stukprijs) {
            match geld::regeltotaal(aantal, stukprijs) {
                Ok(regeltotaal) => regels.push(Regel {
                    omschrijving: omschrijving.to_string(),
                    aantal_duizendsten: aantal,
                    stukprijs_centen: stukprijs,
                    regeltotaal_centen: regeltotaal,
                }),
                Err(fout) => fouten.push(Veldfout::nieuw(veld("stukprijs"), fout.to_string())),
            }
        }
    }
    regels
}

fn is_leeg(regel: &RegelInvoer) -> bool {
    regel.omschrijving.trim().is_empty()
        && regel.aantal.trim().is_empty()
        && regel.stukprijs.trim().is_empty()
}

fn schrijf_regels(conn: &Connection, factuur_id: i64, regels: &[Regel]) -> Result<(), Fout> {
    conn.execute(
        "DELETE FROM factuurregels WHERE factuur_id = ?1",
        [factuur_id],
    )?;
    let mut stmt = conn.prepare(
        "INSERT INTO factuurregels (factuur_id, volgorde, omschrijving, aantal_duizendsten,
             stukprijs_centen, regeltotaal_centen)
         VALUES (?1, ?2, ?3, ?4, ?5, ?6)",
    )?;
    for (index, regel) in regels.iter().enumerate() {
        stmt.execute(params![
            factuur_id,
            index as i64 + 1,
            regel.omschrijving,
            regel.aantal_duizendsten,
            regel.stukprijs_centen,
            regel.regeltotaal_centen
        ])?;
    }
    Ok(())
}

fn vereis_concept(conn: &Connection, id: i64) -> Result<(), Fout> {
    match status(conn, id)? {
        Status::Concept => Ok(()),
        Status::Definitief => Err(Fout::Onveranderlijk),
    }
}

fn vereis_definitief(conn: &Connection, id: i64) -> Result<(), Fout> {
    match status(conn, id)? {
        Status::Definitief => Ok(()),
        Status::Concept => Err(Fout::NietDefinitief),
    }
}
