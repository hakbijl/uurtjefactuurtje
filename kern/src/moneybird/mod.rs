//! Taking over clients, sales invoices and costs from yearly Moneybird exports.
//! Several years can be taken over at once; each year only while it is still empty.

mod blad;
mod export;
mod overnemen;

use std::path::PathBuf;

pub use export::Jaarexport;
pub use overnemen::{JaarVoorbeeld, Overgenomen, Voorbeeld, neem_over, voorbeeld};

use crate::Fout;

/// Reads the chosen exports, sorted by year. Reports the problems of all files at once,
/// and refuses a year chosen twice.
pub fn lees(paden: &[PathBuf]) -> Result<Vec<Jaarexport>, Fout> {
    let mut exports = Vec::new();
    let mut problemen = Vec::new();
    for pad in paden {
        match export::lees(pad) {
            Ok(gelezen) => exports.push(gelezen),
            Err(Fout::Moneybird(gevonden)) => problemen.extend(gevonden),
            Err(fout) => return Err(fout),
        }
    }
    exports.sort_by_key(|export| export.jaar);
    for paar in exports.windows(2) {
        if paar[0].jaar == paar[1].jaar {
            problemen.push(format!(
                "{} en {} zijn allebei van {}. Kies elk jaar één keer.",
                paar[0].bestand, paar[1].bestand, paar[0].jaar
            ));
        }
    }
    if problemen.is_empty() {
        Ok(exports)
    } else {
        Err(Fout::Moneybird(problemen))
    }
}
