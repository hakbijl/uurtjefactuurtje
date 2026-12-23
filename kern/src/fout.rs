//! Error type with Dutch messages, shown to the user as-is.

use std::path::PathBuf;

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
}
