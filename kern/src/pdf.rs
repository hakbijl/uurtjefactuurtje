//! Invoice pdf, rendered with Typst as a library. The template is fixed; the invoice
//! reaches it only as JSON data (`/factuur.json`), so user text is never parsed as
//! Typst markup. Fonts are embedded; nothing is read from disk or the network.

use std::sync::LazyLock;

use rusqlite::Connection;
use typst::diag::{FileError, FileResult, SourceDiagnostic};
use typst::foundations::{Bytes, Datetime, Duration};
use typst::syntax::{FileId, RootedPath, Source, VirtualPath, VirtualRoot};
use typst::text::{Font, FontBook};
use typst::utils::LazyHash;
use typst::{Library, LibraryExt, World};
use typst_layout::PagedDocument;
use typst_pdf::PdfOptions;

use crate::Fout;
use crate::weergave::{self, FactuurWeergave};

const SJABLOON: &str = include_str!("factuur.typ");
const SJABLOON_PAD: &str = "/factuur.typ";
const GEGEVENS_PAD: &str = "/factuur.json";

/// Characters Windows does not allow in file names.
const VERBODEN_TEKENS: &[char] = &['<', '>', ':', '"', '/', '\\', '|', '?', '*'];

static BIBLIOTHEEK: LazyLock<LazyHash<Library>> =
    LazyLock::new(|| LazyHash::new(<Library as LibraryExt>::default()));

static LETTERTYPEN: LazyLock<(LazyHash<FontBook>, Vec<Font>)> = LazyLock::new(|| {
    // Inter fills in for characters Geist lacks.
    let fonts: Vec<Font> = [
        &include_bytes!("../fonts/Geist-Regular.ttf")[..],
        &include_bytes!("../fonts/Geist-Medium.ttf")[..],
        &include_bytes!("../fonts/Geist-SemiBold.ttf")[..],
        &include_bytes!("../fonts/Inter-Regular.ttf")[..],
        &include_bytes!("../fonts/Inter-SemiBold.ttf")[..],
    ]
    .into_iter()
    .flat_map(|data| Font::iter(Bytes::new(data)))
    .collect();
    (LazyHash::new(FontBook::from_fonts(&fonts)), fonts)
});

/// Renders invoice `id` as a pdf.
pub fn maak(conn: &Connection, id: i64) -> Result<Vec<u8>, Fout> {
    render(&weergave::haal(conn, id)?)
}

/// Renders an invoice view as a pdf. A concept carries the word "CONCEPT" on every page.
pub fn render(factuur: &FactuurWeergave) -> Result<Vec<u8>, Fout> {
    let gegevens = serde_json::to_vec(factuur)
        .map_err(|fout| Fout::Intern(format!("factuurgegevens niet te coderen: {fout}")))?;
    let wereld = Wereld {
        sjabloon: Source::new(bestand(SJABLOON_PAD), SJABLOON.to_string()),
        gegevens_id: bestand(GEGEVENS_PAD),
        gegevens: Bytes::new(gegevens),
    };
    let document: PagedDocument = typst::compile(&wereld).output.map_err(pdf_fout)?;
    typst_pdf::pdf(&document, &PdfOptions::default()).map_err(pdf_fout)
}

/// Suggested file name, e.g. "Factuur 2026-0001 Koor De Lijster.pdf"; a concept gets
/// "CONCEPT" instead of a number. Characters Windows does not allow are left out.
pub fn bestandsnaam(factuur: &FactuurWeergave) -> String {
    let nummer = factuur.nummer.as_deref().unwrap_or("CONCEPT");
    let klant = factuur
        .klant
        .as_ref()
        .map_or("", |klant| klant.naam.as_str());
    let ruw = format!("Factuur {nummer} {klant}");
    let toegestaan: String = ruw
        .chars()
        .filter(|teken| !teken.is_control() && !VERBODEN_TEKENS.contains(teken))
        .collect();
    let woorden: Vec<&str> = toegestaan.split_whitespace().collect();
    // Avoid "B.V..pdf".
    format!("{}.pdf", woorden.join(" ").trim_end_matches('.'))
}

fn bestand(pad: &str) -> FileId {
    let pad = VirtualPath::new(pad).expect("fixed virtual path is valid");
    RootedPath::new(VirtualRoot::Project, pad).intern()
}

fn pdf_fout(diagnosen: impl IntoIterator<Item = SourceDiagnostic>) -> Fout {
    let meldingen: Vec<String> = diagnosen
        .into_iter()
        .map(|diagnose| diagnose.message.to_string())
        .collect();
    Fout::Pdf(meldingen.join("; "))
}

/// The files Typst can see: the template and the invoice data.
struct Wereld {
    sjabloon: Source,
    gegevens_id: FileId,
    gegevens: Bytes,
}

impl World for Wereld {
    fn library(&self) -> &LazyHash<Library> {
        &BIBLIOTHEEK
    }

    fn book(&self) -> &LazyHash<FontBook> {
        &LETTERTYPEN.0
    }

    fn main(&self) -> FileId {
        self.sjabloon.id()
    }

    fn source(&self, id: FileId) -> FileResult<Source> {
        if id == self.sjabloon.id() {
            Ok(self.sjabloon.clone())
        } else {
            Err(niet_gevonden(id))
        }
    }

    fn file(&self, id: FileId) -> FileResult<Bytes> {
        if id == self.gegevens_id {
            Ok(self.gegevens.clone())
        } else {
            Err(niet_gevonden(id))
        }
    }

    fn font(&self, index: usize) -> Option<Font> {
        LETTERTYPEN.1.get(index).cloned()
    }

    /// The template does not use the current date.
    fn today(&self, _offset: Option<Duration>) -> Option<Datetime> {
        None
    }
}

fn niet_gevonden(id: FileId) -> FileError {
    FileError::NotFound(id.vpath().get_with_slash().into())
}
