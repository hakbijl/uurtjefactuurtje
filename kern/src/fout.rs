//! Error type with Dutch messages, shown to the user as-is.

use std::path::PathBuf;

use crate::facturen::Melding;

/// A validation problem with one input field. `veld` identifies the field for the UI,
/// e.g. "postcode" or "regels.2.aantal".
#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize)]
pub struct Veldfout {
    pub veld: String,
    pub melding: String,
}

impl Veldfout {
    pub fn nieuw(veld: impl Into<String>, melding: impl Into<String>) -> Self {
        Self {
            veld: veld.into(),
            melding: melding.into(),
        }
    }
}

#[derive(Debug, thiserror::Error)]
pub enum Fout {
    #[error("Databasefout: {0}")]
    Db(#[from] rusqlite::Error),

    #[error("Bijwerken van de database naar schemaversie {versie} is mislukt: {bron}")]
    Migratie {
        versie: i64,
        #[source]
        bron: rusqlite::Error,
    },

    #[error(
        "De database heeft schemaversie {gevonden}, maar dit programma kent maximaal versie {max}. \
         Gebruik een nieuwere versie van het programma."
    )]
    OnbekendeSchemaversie { gevonden: i64, max: i64 },

    #[error("Kon geen kopie van de database maken in {pad}: {bron}")]
    Kopie {
        pad: PathBuf,
        #[source]
        bron: rusqlite::Error,
    },

    #[error("Bestandsfout bij {pad}: {bron}")]
    Bestand {
        pad: PathBuf,
        #[source]
        bron: std::io::Error,
    },

    #[error("Controleer de invoer: {}", veldmeldingen(.0))]
    Validatie(Vec<Veldfout>),

    #[error("Je kunt deze factuur nog niet als verstuurd markeren. Ontbreekt: {}.", .0.join(", "))]
    OntbrekendeGegevens(Vec<String>),

    #[error("{}", waarschuwingen(.0))]
    BevestigingNodig(Vec<Melding>),

    #[error("Een verstuurde factuur kan niet worden gewijzigd.")]
    Onveranderlijk,

    #[error(
        "Alleen de laatste verstuurde factuur van een jaar kan worden verwijderd. \
         Draai deze factuur terug met een creditfactuur."
    )]
    NietLaatsteFactuur,

    #[error("Bij deze factuur hoort een creditfactuur. Verwijder die eerst.")]
    HeeftCreditfactuur,

    #[error("Dit kan alleen bij een verstuurde factuur.")]
    NietDefinitief,

    #[error("{wat} bestaat niet (meer) (id {id}).")]
    NietGevonden { wat: &'static str, id: i64 },

    #[error(
        "Deze klant staat op een factuur en kan niet worden verwijderd. \
         Archiveer de klant in plaats daarvan."
    )]
    KlantInGebruik,

    #[error("Het bedrag is te groot.")]
    TeGroot,

    #[error("Onverwachte waarde in de database: {0}")]
    OngeldigeOpslag(String),

    #[error("De pdf kon niet worden gemaakt: {0}")]
    Pdf(String),
    #[error("Deze factuur komt uit Moneybird. De pdf staat in Moneybird.")]
    UitMoneybird,
    #[error("De Moneybird-export kan niet worden overgenomen. {}", .0.join(" "))]
    Moneybird(Vec<String>),

    #[error("Interne fout: {0}. Start het programma opnieuw.")]
    Intern(String),
}

/// Sent to the interface as `{soort, melding, velden, waarschuwingen}`. `soort` is
/// "validatie" (see `velden`), "bevestiging_nodig" (see `waarschuwingen`) or "fout".
impl serde::Serialize for Fout {
    fn serialize<S: serde::Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        use serde::ser::SerializeStruct;
        let (soort, velden, meldingen): (&str, &[Veldfout], &[Melding]) = match self {
            Fout::Validatie(velden) => ("validatie", velden, &[]),
            Fout::BevestigingNodig(meldingen) => ("bevestiging_nodig", &[], meldingen),
            _ => ("fout", &[], &[]),
        };
        let mut uit = serializer.serialize_struct("Fout", 4)?;
        uit.serialize_field("soort", soort)?;
        uit.serialize_field("melding", &self.to_string())?;
        uit.serialize_field("velden", velden)?;
        uit.serialize_field("waarschuwingen", meldingen)?;
        uit.end()
    }
}

fn veldmeldingen(fouten: &[Veldfout]) -> String {
    let meldingen: Vec<&str> = fouten.iter().map(|f| f.melding.as_str()).collect();
    meldingen.join(" ")
}

fn waarschuwingen(meldingen: &[Melding]) -> String {
    let teksten: Vec<&str> = meldingen.iter().map(|m| m.tekst.as_str()).collect();
    teksten.join(" ")
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::facturen::Waarschuwing;

    #[test]
    fn vorm_voor_de_interface() {
        let validatie = Fout::Validatie(vec![Veldfout::nieuw("kor_grens", "Vul een bedrag in.")]);
        let json = serde_json::to_value(&validatie).unwrap();
        assert_eq!(json["soort"], "validatie");
        assert_eq!(json["velden"][0]["veld"], "kor_grens");
        assert_eq!(json["melding"], "Controleer de invoer: Vul een bedrag in.");

        let bevestiging = Fout::BevestigingNodig(vec![Melding {
            soort: Waarschuwing::KorGrens,
            tekst: "Boven de grens.".to_string(),
        }]);
        let json = serde_json::to_value(&bevestiging).unwrap();
        assert_eq!(json["soort"], "bevestiging_nodig");
        assert_eq!(json["waarschuwingen"][0]["soort"], "kor_grens");

        assert_eq!(
            serde_json::to_value(Fout::Onveranderlijk).unwrap()["soort"],
            "fout"
        );
    }
}
