//! Annual turnover against the KOR threshold.

use rusqlite::Connection;

use crate::{Fout, geld, instellingen};

/// Turnover summary for the invoice list.
#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize)]
pub struct KorOverzicht {
    pub jaar: i32,
    /// E.g. "€ 12.450,00 van € 20.000,00".
    pub tekst: String,
    /// True from 80 % of the threshold.
    pub waarschuwing: bool,
}

/// Turnover of a calendar year in cents: the sum of all final invoices dated in that
/// year. Credit invoices count negatively; payment does not matter.
pub fn jaaromzet(conn: &Connection, jaar: i32) -> Result<i64, Fout> {
    let omzet = conn.query_row(
        "SELECT coalesce(sum(totaal_centen), 0) FROM facturen
         WHERE status = 'definitief' AND factuurdatum >= ?1 AND factuurdatum < ?2",
        [format!("{jaar:04}-01-01"), format!("{:04}-01-01", jaar + 1)],
        |r| r.get(0),
    )?;
    Ok(omzet)
}

/// Years that have final invoices, plus `huidig`, newest first.
pub fn jaren(conn: &Connection, huidig: i32) -> Result<Vec<i32>, Fout> {
    let mut stmt = conn.prepare(
        "SELECT DISTINCT CAST(substr(factuurdatum, 1, 4) AS INTEGER) FROM facturen
         WHERE status = 'definitief'",
    )?;
    let mut jaren = stmt
        .query_map([], |r| r.get::<_, i32>(0))?
        .collect::<Result<Vec<_>, _>>()?;
    jaren.push(huidig);
    jaren.sort_unstable_by(|a, b| b.cmp(a));
    jaren.dedup();
    Ok(jaren)
}

/// Whether turnover has reached 80 % of the threshold.
pub fn boven_waarschuwingsgrens(omzet_centen: i64, grens_centen: i64) -> bool {
    i128::from(omzet_centen) * 5 >= i128::from(grens_centen) * 4
}

pub fn overzicht(conn: &Connection, jaar: i32) -> Result<KorOverzicht, Fout> {
    let omzet = jaaromzet(conn, jaar)?;
    let grens = instellingen::lees(conn)?.kor_grens_centen;
    Ok(KorOverzicht {
        jaar,
        tekst: format!(
            "{} van {}",
            geld::formatteer_bedrag(omzet),
            geld::formatteer_bedrag(grens)
        ),
        waarschuwing: boven_waarschuwingsgrens(omzet, grens),
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn waarschuwing_vanaf_80_procent() {
        assert!(!boven_waarschuwingsgrens(1_599_999, 2_000_000));
        assert!(boven_waarschuwingsgrens(1_600_000, 2_000_000));
    }
}
