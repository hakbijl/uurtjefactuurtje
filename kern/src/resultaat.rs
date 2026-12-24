//! Result per calendar year: turnover minus costs.

use std::collections::BTreeMap;

use rusqlite::Connection;
use serde::Serialize;

use crate::{Fout, geld};

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Jaarresultaat {
    pub jaar: i32,
    pub omzet: String,
    pub kosten: String,
    pub resultaat: String,
}

/// The years with sent invoices or costs, newest first, and their total.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct ResultaatOverzicht {
    /// E.g. "Resultaat van 2020 tot en met 2026".
    pub kop: String,
    pub totaal: String,
    pub jaren: Vec<Jaarresultaat>,
}

pub fn overzicht(conn: &Connection) -> Result<ResultaatOverzicht, Fout> {
    // Turnover as in `omzet::jaaromzet`: final invoices by invoice date, credit
    // invoices negative.
    let omzet = per_jaar(
        conn,
        "SELECT CAST(substr(factuurdatum, 1, 4) AS INTEGER), sum(totaal_centen)
         FROM facturen WHERE status = 'definitief' GROUP BY 1",
    )?;
    let kosten = per_jaar(
        conn,
        "SELECT CAST(substr(datum, 1, 4) AS INTEGER), sum(bedrag_centen)
         FROM kosten GROUP BY 1",
    )?;

    let mut jaren: Vec<i32> = omzet.keys().chain(kosten.keys()).copied().collect();
    jaren.sort_unstable_by(|a, b| b.cmp(a));
    jaren.dedup();

    let mut resultaten = Vec::with_capacity(jaren.len());
    let mut totaal = 0_i64;
    for &jaar in &jaren {
        let omzet = omzet.get(&jaar).copied().unwrap_or(0);
        let kosten = kosten.get(&jaar).copied().unwrap_or(0);
        let resultaat = omzet.checked_sub(kosten).ok_or(Fout::TeGroot)?;
        totaal = geld::som([totaal, resultaat])?;
        resultaten.push(Jaarresultaat {
            jaar,
            omzet: geld::formatteer_bedrag(omzet),
            kosten: geld::formatteer_bedrag(kosten),
            resultaat: geld::formatteer_bedrag(resultaat),
        });
    }

    let kop = match (jaren.last(), jaren.first()) {
        (Some(eerste), Some(laatste)) if eerste != laatste => {
            format!("Resultaat van {eerste} tot en met {laatste}")
        }
        (Some(jaar), _) => format!("Resultaat in {jaar}"),
        (None, _) => "Resultaat".to_string(),
    };
    Ok(ResultaatOverzicht {
        kop,
        totaal: geld::formatteer_bedrag(totaal),
        jaren: resultaten,
    })
}

/// Runs a query that returns (year, cents) rows.
fn per_jaar(conn: &Connection, sql: &str) -> Result<BTreeMap<i32, i64>, Fout> {
    let mut stmt = conn.prepare(sql)?;
    let rijen = stmt
        .query_map([], |r| Ok((r.get::<_, i32>(0)?, r.get::<_, i64>(1)?)))?
        .collect::<Result<BTreeMap<_, _>, _>>()?;
    Ok(rijen)
}
