//! Invoices: concepts, finalising with gapless numbering, crediting and payments.

use std::collections::HashSet;

use chrono::{Datelike, NaiveDate};
use rusqlite::{Connection, OptionalExtension, TransactionBehavior, params};
use serde::{Deserialize, Serialize};

use crate::fout::Veldfout;
use crate::pagina::{Pagina, Verwijzing};
use crate::{Fout, datum, geld, instellingen, klanten, omzet};

/// Shown when making an invoice final would push annual turnover over the KOR threshold.
pub const KOR_MELDING: &str = "Met deze factuur kom je boven de KOR-grens. Meld je direct af \
voor de KOR. Over deze hele factuur moet je dan btw rekenen, en dat kan dit programma niet.";

/// The part of `KOR_MELDING` that links to opting out of the KOR.
const KOR_AFMELDEN: Verwijzing = Verwijzing {
    tekst: "Meld je direct af voor de KOR",
    pagina: Pagina::KorAfmelden,
};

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
    /// Part of `tekst` that links to a page with more information.
    pub link: Option<Verwijzing>,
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

/// A stored invoice line. On a concept, quantity, price and total may still be
/// missing; on a final invoice they are always present.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Regel {
    pub omschrijving: String,
    pub aantal_duizendsten: Option<i64>,
    pub stukprijs_centen: Option<i64>,
    pub regeltotaal_centen: Option<i64>,
}

/// Outcome of saving a concept: its id, and the fields whose input was not stored.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Bewaard {
    pub id: i64,
    pub fouten: Vec<Veldfout>,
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

/// Saves a concept as typed, and creates it when `id` is None. What can be read is
/// stored; what cannot is reported in `fouten` and left out: an unreadable date keeps
/// the stored date (`vandaag` for a new concept), and an unreadable quantity or price
/// stays empty. Blank lines are skipped.
pub fn bewaar_concept(
    conn: &mut Connection,
    id: Option<i64>,
    invoer: &ConceptInvoer,
    vandaag: NaiveDate,
) -> Result<Bewaard, Fout> {
    let mut fouten = Vec::new();
    let mut lees_datum = |veld: &str, tekst: &str| {
        datum::parse(tekst)
            .map_err(|melding| fouten.push(Veldfout::nieuw(veld, melding)))
            .ok()
    };
    let factuurdatum = lees_datum("factuurdatum", &invoer.factuurdatum);
    let leverdatum = lees_datum("leverdatum", &invoer.leverdatum);
    let regels = lees_regelinvoer(&invoer.regels, &mut fouten);
    let totaal = geld::som(regels.iter().filter_map(|r| r.regeltotaal_centen))?;

    let tx = conn.transaction()?;
    if let Some(klant_id) = invoer.klant_id {
        klanten::haal(&tx, klant_id)?;
    }
    let id = match id {
        Some(id) => {
            vereis_concept(&tx, id)?;
            tx.execute(
                "UPDATE facturen SET factuurdatum = coalesce(?1, factuurdatum),
                     leverdatum = coalesce(?2, leverdatum), klant_id = ?3, totaal_centen = ?4
                 WHERE id = ?5",
                params![
                    factuurdatum.map(datum::naar_db),
                    leverdatum.map(datum::naar_db),
                    invoer.klant_id,
                    totaal,
                    id
                ],
            )?;
            id
        }
        None => {
            tx.execute(
                "INSERT INTO facturen (factuurdatum, leverdatum, klant_id, totaal_centen)
                 VALUES (?1, ?2, ?3, ?4)",
                params![
                    datum::naar_db(factuurdatum.unwrap_or(vandaag)),
                    datum::naar_db(leverdatum.unwrap_or(vandaag)),
                    invoer.klant_id,
                    totaal
                ],
            )?;
            tx.last_insert_rowid()
        }
    };
    schrijf_regels(&tx, id, &regels)?;
    tx.commit()?;
    Ok(Bewaard { id, fouten })
}

/// Deletes an invoice. A concept can always be deleted. A final invoice only when it
/// has the highest number of its year: that number goes to the next invoice of the
/// year again, so the numbering keeps no gaps. An invoice that a credit invoice refers
/// to can only be deleted after that credit invoice.
pub fn verwijder(conn: &mut Connection, id: i64) -> Result<(), Fout> {
    let tx = conn.transaction_with_behavior(TransactionBehavior::Immediate)?;
    if let Some(blokkade) = verwijderblokkade(&tx, id)? {
        return Err(blokkade);
    }
    if let Some(nummer) = nummer(&tx, id)? {
        let (jaar, volgnummer) = ontleed_nummer(&nummer)?;
        tx.execute(
            "UPDATE nummerreeks SET volgende = ?1 WHERE jaar = ?2",
            params![volgnummer, jaar],
        )?;
    }
    tx.execute("DELETE FROM facturen WHERE id = ?1", [id])?;
    tx.commit()?;
    Ok(())
}

/// Whether [`verwijder`] would delete this invoice.
pub fn is_verwijderbaar(conn: &Connection, id: i64) -> Result<bool, Fout> {
    Ok(verwijderblokkade(conn, id)?.is_none())
}

/// Why an invoice cannot be deleted, or None when it can.
fn verwijderblokkade(conn: &Connection, id: i64) -> Result<Option<Fout>, Fout> {
    let heeft_credit: bool = conn.query_row(
        "SELECT EXISTS (SELECT 1 FROM facturen WHERE credit_van_id = ?1)",
        [id],
        |r| r.get(0),
    )?;
    if heeft_credit {
        return Ok(Some(Fout::HeeftCreditfactuur));
    }
    let Some(nummer) = nummer(conn, id)? else {
        return Ok(None);
    };
    let (jaar, volgnummer) = ontleed_nummer(&nummer)?;
    let hoogste: i64 = conn.query_row(
        "SELECT max(CAST(substr(nummer, 6) AS INTEGER)) FROM facturen
         WHERE status = 'definitief' AND substr(nummer, 1, 4) = ?1",
        [format!("{jaar:04}")],
        |r| r.get(0),
    )?;
    Ok((volgnummer != hoogste).then_some(Fout::NietLaatsteFactuur))
}

/// Number of an invoice; None for a concept.
fn nummer(conn: &Connection, id: i64) -> Result<Option<String>, Fout> {
    conn.query_row("SELECT nummer FROM facturen WHERE id = ?1", [id], |r| {
        r.get(0)
    })
    .optional()?
    .ok_or(Fout::NietGevonden { wat: "Factuur", id })
}

/// Year and sequence number of an invoice number "JJJJ-NNNN".
fn ontleed_nummer(nummer: &str) -> Result<(i32, i64), Fout> {
    let ongeldig = || Fout::OngeldigeOpslag(format!("factuurnummer {nummer:?}"));
    let (jaar, volgnummer) = nummer.split_once('-').ok_or_else(ongeldig)?;
    Ok((
        jaar.parse().map_err(|_| ongeldig())?,
        volgnummer.parse().map_err(|_| ongeldig())?,
    ))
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

    let mut ontbrekend = Vec::new();
    match klant_id {
        Some(klant_id) => ontbrekend.extend(klanten::ontbrekend_voor_factuur(&klanten::haal(
            conn, klant_id,
        )?)),
        None => ontbrekend.push("een klant".to_string()),
    }
    if regels.is_empty() {
        ontbrekend.push("minstens één factuurregel".to_string());
    }
    for (index, regel) in regels.iter().enumerate() {
        let mut delen = Vec::new();
        if regel.omschrijving.trim().is_empty() {
            delen.push("de omschrijving");
        }
        if regel.aantal_duizendsten.is_none() {
            delen.push("het aantal");
        }
        if regel.stukprijs_centen.is_none() {
            delen.push("de stukprijs");
        }
        if delen.is_empty() && regel.regeltotaal_centen.is_none() {
            delen.push("een kleiner regeltotaal");
        }
        if !delen.is_empty() {
            ontbrekend.push(format!("{} op regel {}", delen.join(" en "), index + 1));
        }
    }
    let ontbrekende_instellingen = instellingen::ontbrekend_voor_factuur(&instellingen);
    if !ontbrekend.is_empty() || !ontbrekende_instellingen.is_empty() {
        return Err(Fout::OntbrekendeGegevens {
            factuur: ontbrekend,
            instellingen: ontbrekende_instellingen,
        });
    }

    let totaal = geld::som(regels.iter().filter_map(|r| r.regeltotaal_centen))?;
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
/// Returns the assigned number, e.g. "2026-0001".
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
             eigen_btw_id = '', eigen_iban = i.iban,
             eigen_tenaamstelling = i.tenaamstelling, eigen_email = i.email,
             eigen_telefoon = i.telefoon, eigen_naam = i.naam,
             vrijstellingstekst = i.vrijstellingstekst, voettekst = i.voettekst
         FROM klanten AS k, instellingen AS i
         WHERE facturen.id = ?4 AND k.id = facturen.klant_id AND i.id = 1",
        params![nummer, datum::naar_db(vervaldatum), totaal, id],
    )?;
    if gewijzigd != 1 {
        return Err(Fout::OngeldigeOpslag(format!(
            "factuur {id} kon niet als verstuurd worden gemarkeerd"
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
            let onvolledig = || Fout::OngeldigeOpslag(format!("onvolledige regel op factuur {id}"));
            let aantal = regel
                .aantal_duizendsten
                .ok_or_else(onvolledig)?
                .checked_neg()
                .ok_or(Fout::TeGroot)?;
            let stukprijs = regel.stukprijs_centen.ok_or_else(onvolledig)?;
            Ok(Regel {
                aantal_duizendsten: Some(aantal),
                regeltotaal_centen: Some(geld::regeltotaal(aantal, stukprijs)?),
                ..regel
            })
        })
        .collect::<Result<Vec<_>, Fout>>()?;
    let totaal = geld::som(regels.iter().filter_map(|r| r.regeltotaal_centen))?;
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
         WHERE r.stukprijs_centen IS NOT NULL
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
fn volgend_nummer(conn: &Connection, jaar: i32) -> Result<i64, Fout> {
    let volgende: Option<i64> = conn
        .query_row(
            "SELECT volgende FROM nummerreeks WHERE jaar = ?1",
            [jaar],
            |r| r.get(0),
        )
        .optional()?;
    Ok(volgende.unwrap_or(1))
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

/// Invoice number "JJJJ-NNNN". Four digits, like Moneybird, so imported and new
/// numbers look the same.
fn factuurnummer(jaar: i32, volgnummer: i64) -> String {
    format!("{jaar}-{volgnummer:04}")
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
                    "De factuurdatum {} ligt vóór de datum van de laatste verstuurde factuur \
                     ({}). Klopt deze datum?",
                    datum::toon(factuurdatum),
                    datum::toon(laatste)
                ),
                link: None,
            });
        }
    }
    let omzet = omzet::jaaromzet(conn, factuurdatum.year())?;
    if totaal_centen > 0 && i128::from(omzet) + i128::from(totaal_centen) > i128::from(grens_centen)
    {
        meldingen.push(Melding {
            soort: Waarschuwing::KorGrens,
            tekst: KOR_MELDING.to_string(),
            link: Some(KOR_AFMELDEN),
        });
    }
    Ok(meldingen)
}

/// Reads the non-blank input lines. A quantity or price that cannot be read is left
/// empty and reported in `fouten` under a field name such as "regels.2.aantal" (index
/// of the input line).
fn lees_regelinvoer(invoer: &[RegelInvoer], fouten: &mut Vec<Veldfout>) -> Vec<Regel> {
    let mut regels = Vec::new();
    for (index, regel) in invoer.iter().enumerate() {
        if is_leeg(regel) {
            continue;
        }
        let veld = |naam: &str| format!("regels.{index}.{naam}");
        let mut lees = |naam: &str, tekst: &str, parse: fn(&str) -> Result<i64, String>| {
            if tekst.trim().is_empty() {
                return None;
            }
            parse(tekst)
                .map_err(|melding| fouten.push(Veldfout::nieuw(veld(naam), melding)))
                .ok()
        };
        let aantal = lees("aantal", &regel.aantal, geld::parse_aantal);
        let stukprijs = lees("stukprijs", &regel.stukprijs, geld::parse_bedrag);
        let regeltotaal = match (aantal, stukprijs) {
            (Some(aantal), Some(stukprijs)) => geld::regeltotaal(aantal, stukprijs)
                .map_err(|fout| fouten.push(Veldfout::nieuw(veld("stukprijs"), fout.to_string())))
                .ok(),
            _ => None,
        };
        regels.push(Regel {
            omschrijving: regel.omschrijving.trim().to_string(),
            aantal_duizendsten: aantal,
            stukprijs_centen: stukprijs,
            regeltotaal_centen: regeltotaal,
        });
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
