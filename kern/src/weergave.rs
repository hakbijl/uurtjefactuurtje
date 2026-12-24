//! Display-ready views for the interface: the invoice list and a single invoice.
//! Amounts and dates are formatted here, so the interface only shows text.

use rusqlite::{Connection, OptionalExtension, Row};
use serde::{Deserialize, Serialize};

use crate::facturen::{self, Status};
use crate::{Fout, datum, geld, instellingen, klanten};

/// Status filter of the invoice list.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Filter {
    Alle,
    Concept,
    /// Final and not paid.
    Openstaand,
    Betaald,
}

/// One row of the invoice list.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct FactuurSamenvatting {
    pub id: i64,
    pub nummer: Option<String>,
    pub datum: String,
    pub klant: String,
    pub totaal: String,
    pub status: Status,
    /// "Concept", "Niet betaald" or "Betaald op dd-mm-jjjj".
    pub status_tekst: String,
    pub credit: bool,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Adres {
    pub naam: String,
    pub tav: String,
    pub adres: String,
    pub postcode: String,
    pub plaats: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct EigenGegevens {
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
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct RegelWeergave {
    pub omschrijving: String,
    /// E.g. "1,5".
    pub aantal: String,
    /// E.g. "€ 85,00".
    pub stukprijs: String,
    /// E.g. "85,00", for the editor.
    pub stukprijs_invoer: String,
    pub regeltotaal: String,
}

/// A single invoice. A final invoice shows its snapshot; a concept shows the current
/// client and own details, and the due date it would get if made final today.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct FactuurWeergave {
    pub id: i64,
    pub status: Status,
    pub nummer: Option<String>,
    /// Number of the invoice this one credits.
    pub credit_van: Option<String>,
    pub klant_id: Option<i64>,
    pub klant: Option<Adres>,
    pub eigen: EigenGegevens,
    pub factuurdatum: String,
    pub leverdatum: String,
    pub vervaldatum: String,
    pub betaald_op: Option<String>,
    /// Whether `facturen::verwijder` would delete this invoice.
    pub verwijderbaar: bool,
    /// Taken over from Moneybird: its pdf is in Moneybird, not here.
    pub overgenomen: bool,
    pub regels: Vec<RegelWeergave>,
    pub totaal: String,
    pub vrijstellingstekst: String,
    pub voettekst: String,
}

/// Invoices matching `filter`, newest first.
pub fn lijst(conn: &Connection, filter: Filter) -> Result<Vec<FactuurSamenvatting>, Fout> {
    let voorwaarde = match filter {
        Filter::Alle => "1",
        Filter::Concept => "f.status = 'concept'",
        Filter::Openstaand => "f.status = 'definitief' AND f.betaald_op IS NULL",
        Filter::Betaald => "f.betaald_op IS NOT NULL",
    };
    let mut stmt = conn.prepare(&format!(
        "SELECT f.id, f.nummer, f.factuurdatum,
                CASE WHEN f.status = 'definitief' THEN f.klant_naam ELSE coalesce(k.naam, '') END,
                f.totaal_centen, f.status, f.betaald_op, f.credit_van_id IS NOT NULL
         FROM facturen AS f LEFT JOIN klanten AS k ON k.id = f.klant_id
         WHERE {voorwaarde}
         ORDER BY f.factuurdatum DESC, f.id DESC"
    ))?;
    let rijen = stmt
        .query_map([], |r| {
            Ok((
                r.get::<_, i64>(0)?,
                r.get::<_, Option<String>>(1)?,
                r.get::<_, String>(2)?,
                r.get::<_, String>(3)?,
                r.get::<_, i64>(4)?,
                r.get::<_, String>(5)?,
                r.get::<_, Option<String>>(6)?,
                r.get::<_, bool>(7)?,
            ))
        })?
        .collect::<Result<Vec<_>, _>>()?;
    rijen
        .into_iter()
        .map(
            |(id, nummer, factuurdatum, klant, totaal, status, betaald_op, credit)| {
                let status = Status::van_tekst(&status)?;
                let status_tekst = match (status, betaald_op) {
                    (Status::Concept, _) => "Concept".to_string(),
                    (Status::Definitief, None) => "Niet betaald".to_string(),
                    (Status::Definitief, Some(op)) => {
                        format!("Betaald op {}", datum::toon(datum::van_db(&op)?))
                    }
                };
                Ok(FactuurSamenvatting {
                    id,
                    nummer,
                    datum: toon_db_datum(&factuurdatum)?,
                    klant,
                    totaal: geld::formatteer_bedrag(totaal),
                    status,
                    status_tekst,
                    credit,
                })
            },
        )
        .collect()
}

pub fn haal(conn: &Connection, id: i64) -> Result<FactuurWeergave, Fout> {
    let kop = conn
        .query_row(
            "SELECT f.status, f.nummer, f.factuurdatum, f.leverdatum, f.betaald_op,
                    f.klant_id, c.nummer, f.totaal_centen,
                    EXISTS (SELECT 1 FROM moneybird_facturen WHERE factuur_id = f.id)
             FROM facturen AS f LEFT JOIN facturen AS c ON c.id = f.credit_van_id
             WHERE f.id = ?1",
            [id],
            |r| {
                Ok((
                    r.get::<_, String>(0)?,
                    r.get::<_, Option<String>>(1)?,
                    r.get::<_, String>(2)?,
                    r.get::<_, String>(3)?,
                    r.get::<_, Option<String>>(4)?,
                    r.get::<_, Option<i64>>(5)?,
                    r.get::<_, Option<String>>(6)?,
                    r.get::<_, i64>(7)?,
                    r.get::<_, bool>(8)?,
                ))
            },
        )
        .optional()?
        .ok_or(Fout::NietGevonden { wat: "Factuur", id })?;
    let (
        status,
        nummer,
        factuurdatum,
        leverdatum,
        betaald_op,
        klant_id,
        credit_van,
        totaal,
        overgenomen,
    ) = kop;
    let status = Status::van_tekst(&status)?;
    let regels = facturen::lees_regels(conn, id)?
        .into_iter()
        .map(|regel| RegelWeergave {
            omschrijving: regel.omschrijving,
            aantal: regel
                .aantal_duizendsten
                .map(geld::formatteer_aantal)
                .unwrap_or_default(),
            stukprijs: regel
                .stukprijs_centen
                .map(geld::formatteer_bedrag)
                .unwrap_or_default(),
            stukprijs_invoer: regel
                .stukprijs_centen
                .map(geld::bedrag_als_invoer)
                .unwrap_or_default(),
            regeltotaal: regel
                .regeltotaal_centen
                .map(geld::formatteer_bedrag)
                .unwrap_or_default(),
        })
        .collect();
    let gegevens = match status {
        Status::Definitief => momentopname(conn, id)?,
        Status::Concept => actuele_gegevens(conn, klant_id, &factuurdatum)?,
    };
    Ok(FactuurWeergave {
        id,
        status,
        nummer,
        credit_van,
        klant_id,
        klant: gegevens.klant,
        eigen: gegevens.eigen,
        factuurdatum: toon_db_datum(&factuurdatum)?,
        leverdatum: toon_db_datum(&leverdatum)?,
        vervaldatum: gegevens.vervaldatum,
        betaald_op: betaald_op.as_deref().map(toon_db_datum).transpose()?,
        verwijderbaar: facturen::is_verwijderbaar(conn, id)?,
        overgenomen,
        regels,
        totaal: geld::formatteer_bedrag(totaal),
        vrijstellingstekst: gegevens.vrijstellingstekst,
        voettekst: gegevens.voettekst,
    })
}

/// Client and own details of an invoice, from the snapshot or from the current data.
struct Gegevens {
    klant: Option<Adres>,
    eigen: EigenGegevens,
    /// Stored for a final invoice; for a concept the date it would get now.
    vervaldatum: String,
    vrijstellingstekst: String,
    voettekst: String,
}

fn momentopname(conn: &Connection, id: i64) -> Result<Gegevens, Fout> {
    let gegevens = conn.query_row(
        "SELECT klant_naam, klant_tav, klant_adres, klant_postcode, klant_plaats,
                eigen_bedrijfsnaam, eigen_adres, eigen_postcode, eigen_plaats, eigen_kvk,
                eigen_btw_id, eigen_iban, eigen_tenaamstelling, eigen_email, eigen_telefoon,
                vrijstellingstekst, voettekst, vervaldatum
         FROM facturen WHERE id = ?1",
        [id],
        |r: &Row<'_>| {
            Ok(Gegevens {
                klant: Some(Adres {
                    naam: r.get(0)?,
                    tav: r.get(1)?,
                    adres: r.get(2)?,
                    postcode: r.get(3)?,
                    plaats: r.get(4)?,
                }),
                eigen: EigenGegevens {
                    bedrijfsnaam: r.get(5)?,
                    adres: r.get(6)?,
                    postcode: r.get(7)?,
                    plaats: r.get(8)?,
                    kvk: r.get(9)?,
                    btw_id: r.get(10)?,
                    iban: r.get(11)?,
                    tenaamstelling: r.get(12)?,
                    email: r.get(13)?,
                    telefoon: r.get(14)?,
                },
                vervaldatum: r.get(17)?,
                vrijstellingstekst: r.get(15)?,
                voettekst: r.get(16)?,
            })
        },
    )?;
    Ok(Gegevens {
        vervaldatum: toon_db_datum(&gegevens.vervaldatum)?,
        ..gegevens
    })
}

fn actuele_gegevens(
    conn: &Connection,
    klant_id: Option<i64>,
    factuurdatum: &str,
) -> Result<Gegevens, Fout> {
    let klant = klant_id
        .map(|klant_id| klanten::haal(conn, klant_id))
        .transpose()?
        .map(|k| Adres {
            naam: k.naam,
            tav: k.tav,
            adres: k.adres,
            postcode: k.postcode,
            plaats: k.plaats,
        });
    let i = instellingen::lees(conn)?;
    let vervaldatum = datum::plus_dagen(datum::van_db(factuurdatum)?, i.betaaltermijn_dagen)?;
    Ok(Gegevens {
        klant,
        eigen: EigenGegevens {
            bedrijfsnaam: i.bedrijfsnaam,
            adres: i.adres,
            postcode: i.postcode,
            plaats: i.plaats,
            kvk: i.kvk,
            btw_id: String::new(),
            iban: i.iban,
            tenaamstelling: i.tenaamstelling,
            email: i.email,
            telefoon: i.telefoon,
        },
        vervaldatum: datum::toon(vervaldatum),
        vrijstellingstekst: i.vrijstellingstekst,
        voettekst: i.voettekst,
    })
}

fn toon_db_datum(tekst: &str) -> Result<String, Fout> {
    Ok(datum::toon(datum::van_db(tekst)?))
}
