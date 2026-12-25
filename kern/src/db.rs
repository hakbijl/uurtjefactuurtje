//! Opening the database and applying schema migrations.

use std::path::{Path, PathBuf};

use rusqlite::backup::NO_PROGRESS;
use rusqlite::{Connection, MAIN_DB};

use crate::Fout;

/// Value of `PRAGMA application_id` that marks an Uurtje Factuurtje database ("UFFT").
pub const APPLICATION_ID: i32 = 0x5546_4654;

/// Schema migrations; the migration at index `i` brings the schema to version `i + 1`.
const MIGRATIES: &[&str] = &[
    include_str!("../migraties/001_init.sql"),
    include_str!("../migraties/002_kosten.sql"),
    include_str!("../migraties/003_zelf_bewaren.sql"),
    include_str!("../migraties/004_moneybird.sql"),
    include_str!("../migraties/005_korte_nummers.sql"),
    include_str!("../migraties/006_naam.sql"),
];

/// Schema version written by this program.
pub fn laatste_schemaversie() -> i64 {
    MIGRATIES.len() as i64
}

/// Opens or creates the database file at `pad` and brings its schema up to date.
/// Before each migration of a database that already has a schema, a copy is written
/// to `kopiemap`.
pub fn open(pad: &Path, kopiemap: &Path) -> Result<Connection, Fout> {
    if let Some(map) = pad.parent() {
        maak_map(map)?;
    }
    let mut conn = Connection::open(pad)?;
    configureer(&conn)?;
    migreer(&mut conn, kopiemap)?;
    Ok(conn)
}

/// Creates a fresh in-memory database with the full schema, for tests.
pub fn open_in_geheugen() -> Result<Connection, Fout> {
    let mut conn = Connection::open_in_memory()?;
    configureer(&conn)?;
    for (index, sql) in MIGRATIES.iter().enumerate() {
        pas_toe(&mut conn, index as i64 + 1, sql)?;
    }
    Ok(conn)
}

/// Applies all pending migrations. Before each migration of a database that already
/// has a schema (version > 0), a copy is written to `kopiemap`.
pub fn migreer(conn: &mut Connection, kopiemap: &Path) -> Result<(), Fout> {
    migreer_met(conn, kopiemap, MIGRATIES)
}

/// Current schema version (`PRAGMA user_version`); 0 for an empty database.
pub fn schemaversie(conn: &Connection) -> Result<i64, Fout> {
    Ok(conn.pragma_query_value(None, "user_version", |rij| rij.get(0))?)
}

/// Writes a consistent copy of the open database to `kopiemap/<voorvoegsel>-<tijd>.sqlite`
/// with the SQLite backup API and returns its path. Never overwrites an existing file.
pub fn maak_kopie(conn: &Connection, kopiemap: &Path, voorvoegsel: &str) -> Result<PathBuf, Fout> {
    maak_map(kopiemap)?;
    let tijd = chrono::Local::now().format("%Y%m%d-%H%M%S");
    let mut doel = kopiemap.join(format!("{voorvoegsel}-{tijd}.sqlite"));
    let mut volgnummer = 2;
    while doel.exists() {
        doel = kopiemap.join(format!("{voorvoegsel}-{tijd}-{volgnummer}.sqlite"));
        volgnummer += 1;
    }
    conn.backup(MAIN_DB, &doel, NO_PROGRESS)
        .map_err(|bron| Fout::Kopie {
            pad: doel.clone(),
            bron,
        })?;
    Ok(doel)
}

fn migreer_met(conn: &mut Connection, kopiemap: &Path, migraties: &[&str]) -> Result<(), Fout> {
    let huidig = schemaversie(conn)?;
    let max = migraties.len() as i64;
    if huidig > max {
        return Err(Fout::OnbekendeSchemaversie {
            gevonden: huidig,
            max,
        });
    }
    for (index, sql) in migraties.iter().enumerate().skip(huidig as usize) {
        let doel = index as i64 + 1;
        // A database created just now holds no data worth copying.
        if huidig > 0 {
            maak_kopie(conn, kopiemap, &format!("voor-migratie-naar-v{doel}"))?;
        }
        pas_toe(conn, doel, sql)?;
    }
    Ok(())
}

fn configureer(conn: &Connection) -> Result<(), Fout> {
    conn.pragma_update(None, "foreign_keys", true)?;
    Ok(())
}

/// Runs migration `versie` in one transaction, with foreign keys off: a migration may
/// rebuild a table, and dropping a table that others refer to would otherwise delete
/// or block their rows (SQLite's procedure for schema changes). Before committing, every
/// reference must still hold.
fn pas_toe(conn: &mut Connection, versie: i64, sql: &str) -> Result<(), Fout> {
    let migratiefout = |bron| Fout::Migratie { versie, bron };
    // PRAGMA foreign_keys has no effect inside a transaction, so it is set around it.
    conn.pragma_update(None, "foreign_keys", false)
        .map_err(migratiefout)?;
    let uitkomst = pas_toe_zonder_verwijzingen(conn, versie, sql);
    conn.pragma_update(None, "foreign_keys", true)
        .map_err(migratiefout)?;
    uitkomst
}

fn pas_toe_zonder_verwijzingen(conn: &mut Connection, versie: i64, sql: &str) -> Result<(), Fout> {
    let migratiefout = |bron| Fout::Migratie { versie, bron };
    let tx = conn.transaction().map_err(migratiefout)?;
    tx.execute_batch(sql).map_err(migratiefout)?;
    let gebroken: i64 = tx
        .query_row("SELECT count(*) FROM pragma_foreign_key_check", [], |r| {
            r.get(0)
        })
        .map_err(migratiefout)?;
    if gebroken > 0 {
        return Err(Fout::Intern(format!(
            "migratie naar versie {versie} laat {gebroken} verwijzingen kapot"
        )));
    }
    tx.pragma_update(None, "user_version", versie)
        .map_err(migratiefout)?;
    tx.commit().map_err(migratiefout)?;
    Ok(())
}

fn maak_map(map: &Path) -> Result<(), Fout> {
    std::fs::create_dir_all(map).map_err(|bron| Fout::Bestand {
        pad: map.to_path_buf(),
        bron,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn bestanden_in(map: &Path) -> Vec<PathBuf> {
        if !map.exists() {
            return Vec::new();
        }
        std::fs::read_dir(map)
            .unwrap()
            .map(|e| e.unwrap().path())
            .collect()
    }

    #[test]
    fn nieuwe_database_krijgt_volledig_schema() {
        let map = tempfile::tempdir().unwrap();
        let kopiemap = map.path().join("kopieen");
        let conn = open(&map.path().join("data").join("db.sqlite"), &kopiemap).unwrap();

        assert_eq!(schemaversie(&conn).unwrap(), laatste_schemaversie());
        let app_id: i32 = conn
            .pragma_query_value(None, "application_id", |r| r.get(0))
            .unwrap();
        assert_eq!(app_id, APPLICATION_ID);
        let (termijn, grens, tekst): (i64, i64, String) = conn
            .query_row(
                "SELECT betaaltermijn_dagen, kor_grens_centen, vrijstellingstekst FROM instellingen",
                [],
                |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?)),
            )
            .unwrap();
        assert_eq!(termijn, 30);
        assert_eq!(grens, 2_000_000);
        assert_eq!(
            tekst,
            "Vrijgesteld van btw op grond van de kleineondernemersregeling (KOR)"
        );
        assert!(
            bestanden_in(&kopiemap).is_empty(),
            "a new database needs no copy"
        );
    }

    #[test]
    fn foreign_keys_staan_aan() {
        let conn = open_in_geheugen().unwrap();
        let aan: bool = conn
            .pragma_query_value(None, "foreign_keys", |r| r.get(0))
            .unwrap();
        assert!(aan);
    }

    #[test]
    fn heropenen_migreert_niet_opnieuw() {
        let map = tempfile::tempdir().unwrap();
        let pad = map.path().join("db.sqlite");
        let kopiemap = map.path().join("kopieen");
        drop(open(&pad, &kopiemap).unwrap());
        let conn = open(&pad, &kopiemap).unwrap();
        assert_eq!(schemaversie(&conn).unwrap(), laatste_schemaversie());
        assert!(bestanden_in(&kopiemap).is_empty());
    }

    #[test]
    fn korte_nummers_migreren_met_bestaande_facturen() {
        let map = tempfile::tempdir().unwrap();
        let pad = map.path().join("db.sqlite");
        let kopiemap = map.path().join("kopieen");
        let mut conn = Connection::open(&pad).unwrap();
        migreer_met(&mut conn, &kopiemap, &MIGRATIES[..4]).unwrap();
        conn.execute_batch(
            "INSERT INTO klanten (id, naam, adres, postcode, plaats)
                 VALUES (1, 'Koor', 'Straat 1', '1234 AB', 'Ergens');
             INSERT INTO facturen (id, factuurdatum, leverdatum, vervaldatum, klant_id,
                                   klant_naam, eigen_bedrijfsnaam, vrijstellingstekst,
                                   totaal_centen)
                 VALUES (1, '2025-01-30', '2025-01-30', '2025-02-13', 1, 'Koor', 'Ik',
                         'Vrijgesteld', 8500);
             INSERT INTO factuurregels (factuur_id, volgorde, omschrijving,
                                        aantal_duizendsten, stukprijs_centen,
                                        regeltotaal_centen)
                 VALUES (1, 1, 'Les', 1000, 8500, 8500);
             UPDATE facturen SET status = 'definitief', nummer = '2025-0001' WHERE id = 1;
             INSERT INTO moneybird_klanten (klant_id, moneybird_id) VALUES (1, 'k1');
             INSERT INTO moneybird_facturen (factuur_id, moneybird_id) VALUES (1, 'f1');",
        )
        .unwrap();

        migreer_met(&mut conn, &kopiemap, MIGRATIES).unwrap();

        let tel = |sql: &str| -> i64 { conn.query_row(sql, [], |r| r.get(0)).unwrap() };
        assert_eq!(
            tel("SELECT count(*) FROM factuurregels WHERE factuur_id = 1"),
            1
        );
        assert_eq!(
            tel("SELECT count(*) FROM moneybird_facturen WHERE factuur_id = 1"),
            1
        );
        assert_eq!(tel("PRAGMA foreign_keys"), 1);
        assert!(
            conn.execute("UPDATE facturen SET totaal_centen = 1 WHERE id = 1", [])
                .is_err(),
            "a final invoice stays immutable"
        );
        assert!(
            conn.execute("DELETE FROM factuurregels WHERE factuur_id = 1", [])
                .is_err()
        );
        conn.execute_batch(
            "INSERT INTO facturen (id, factuurdatum, leverdatum, vervaldatum, klant_id,
                                   klant_naam, eigen_bedrijfsnaam, vrijstellingstekst)
                 VALUES (2, '2020-03-01', '2020-03-01', '2020-03-31', 1, 'Koor', 'Ik',
                         'Vrijgesteld');
             INSERT INTO factuurregels (factuur_id, volgorde, omschrijving,
                                        aantal_duizendsten, stukprijs_centen,
                                        regeltotaal_centen)
                 VALUES (2, 1, 'Les', 1000, 100, 100);
             UPDATE facturen SET status = 'definitief', nummer = '2020-01' WHERE id = 2;",
        )
        .expect("a number with two digits is accepted");
        assert!(
            conn.execute(
                "UPDATE facturen SET status = 'definitief', nummer = '2020-' WHERE id = 2",
                []
            )
            .is_err()
        );
    }

    #[test]
    fn kopie_voor_migratie_van_bestaande_database() {
        let map = tempfile::tempdir().unwrap();
        let pad = map.path().join("db.sqlite");
        let kopiemap = map.path().join("kopieen");
        {
            let conn = open(&pad, &kopiemap).unwrap();
            conn.execute(
                "INSERT INTO klanten (naam, adres, postcode, plaats)
                 VALUES ('Oud', 'Straat 1', '1234 AB', 'Ergens')",
                [],
            )
            .unwrap();
        }

        let mut conn = Connection::open(&pad).unwrap();
        let mut migraties = MIGRATIES.to_vec();
        migraties.push("CREATE TABLE extra (x INTEGER);");
        migreer_met(&mut conn, &kopiemap, &migraties).unwrap();
        assert_eq!(schemaversie(&conn).unwrap(), laatste_schemaversie() + 1);

        let kopieen = bestanden_in(&kopiemap);
        assert_eq!(kopieen.len(), 1);
        let kopie = Connection::open(&kopieen[0]).unwrap();
        assert_eq!(schemaversie(&kopie).unwrap(), laatste_schemaversie());
        let klanten: i64 = kopie
            .query_row("SELECT count(*) FROM klanten", [], |r| r.get(0))
            .unwrap();
        assert_eq!(klanten, 1);
    }

    #[test]
    fn nieuwere_schemaversie_wordt_geweigerd() {
        let map = tempfile::tempdir().unwrap();
        let pad = map.path().join("db.sqlite");
        Connection::open(&pad)
            .unwrap()
            .pragma_update(None, "user_version", 99)
            .unwrap();
        let fout = open(&pad, &map.path().join("kopieen")).unwrap_err();
        assert!(matches!(
            fout,
            Fout::OnbekendeSchemaversie { gevonden: 99, .. }
        ));
    }

    #[test]
    fn kopieen_overschrijven_elkaar_niet() {
        let map = tempfile::tempdir().unwrap();
        let conn = open_in_geheugen().unwrap();
        let eerste = maak_kopie(&conn, map.path(), "test").unwrap();
        let tweede = maak_kopie(&conn, map.path(), "test").unwrap();
        assert_ne!(eerste, tweede);
        assert_eq!(bestanden_in(map.path()).len(), 2);
    }
}
