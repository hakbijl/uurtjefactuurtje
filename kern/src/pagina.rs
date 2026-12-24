//! Fixed web pages the interface may open in the browser. The addresses live here,
//! so the interface can only name one of these pages, never open any address.

use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Pagina {
    /// This program's source code.
    Broncode,
    /// What the kleineondernemersregeling (KOR) is.
    Kor,
    /// How to opt out of the KOR at the Belastingdienst.
    KorAfmelden,
}

impl Pagina {
    pub fn adres(self) -> &'static str {
        match self {
            Pagina::Broncode => "https://github.com/thendrich/uurtjefactuurtje",
            Pagina::Kor => {
                "https://ondernemersplein.overheid.nl/subsidies-en-regelingen/kleineondernemersregeling/"
            }
            Pagina::KorAfmelden => {
                "https://www.belastingdienst.nl/wps/wcm/connect/nl/btw/content/afmelden-kor"
            }
        }
    }
}

/// The part `tekst` of a message that links to `pagina`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
pub struct Verwijzing {
    pub tekst: &'static str,
    pub pagina: Pagina,
}
