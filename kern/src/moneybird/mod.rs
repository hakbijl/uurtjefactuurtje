//! Taking over clients, sales invoices and costs from yearly Moneybird exports.
//! Several years can be taken over at once; each year only while it is still empty.

mod blad;
mod export;
mod overnemen;

use std::collections::HashMap;
use std::path::PathBuf;

use serde::Serialize;

pub use export::{EERSTE_JAAR, Jaarexport};
pub use overnemen::{JaarVoorbeeld, Overgenomen, Voorbeeld, neem_over, voorbeeld};

/// A chosen file that is not taken over, with the reasons.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Afgewezen {
    /// The year in the file name, if it has one.
    pub jaar: Option<i32>,
    pub bestand: String,
    pub redenen: Vec<String>,
}

/// The chosen files: the exports that were read, and the files set apart.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Keuze {
    /// Sorted by year.
    pub exports: Vec<Jaarexport>,
    pub afgewezen: Vec<Afgewezen>,
}

/// Reads the chosen exports. A file that cannot be taken over is set apart with its
/// reasons; the other files can still be taken over. Files of a year chosen more than
/// once are all set apart.
pub fn lees(paden: &[PathBuf]) -> Keuze {
    let mut gelezen = Vec::new();
    let mut afgewezen = Vec::new();
    for pad in paden {
        match export::lees(pad) {
            Ok(export) => gelezen.push(export),
            Err(redenen) => afgewezen.push(afwijzing(&export::bestandsnaam(pad), redenen)),
        }
    }
    let mut per_jaar: HashMap<i32, usize> = HashMap::new();
    for export in &gelezen {
        *per_jaar.entry(export.jaar).or_default() += 1;
    }
    let mut exports = Vec::new();
    for export in gelezen {
        if per_jaar[&export.jaar] > 1 {
            afgewezen.push(afwijzing(
                &export.bestand,
                vec![format!(
                    "Je koos meer dan één bestand van {}. Kies elk jaar één keer.",
                    export.jaar
                )],
            ));
        } else {
            exports.push(export);
        }
    }
    exports.sort_by_key(|export| export.jaar);
    sorteer(&mut afgewezen);
    Keuze { exports, afgewezen }
}

fn afwijzing(bestand: &str, redenen: Vec<String>) -> Afgewezen {
    Afgewezen {
        jaar: export::jaar_uit_naam(bestand),
        bestand: bestand.to_string(),
        redenen,
    }
}

/// Sorts by year, then file name; files without a year first.
fn sorteer(afgewezen: &mut [Afgewezen]) {
    afgewezen.sort_by(|a, b| (a.jaar, &a.bestand).cmp(&(b.jaar, &b.bestand)));
}
