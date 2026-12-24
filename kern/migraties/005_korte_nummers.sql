-- Schema version 5.
-- * Invoice numbers taken over from Moneybird can have fewer than three digits after
--   the year ("2020-01"). The number check now accepts one or more digits. SQLite
--   cannot change a CHECK in place, so facturen is rebuilt; foreign keys are off
--   during migrations (see db.rs), and its triggers, and those on factuurregels that
--   refer to it, are recreated unchanged.

DROP TRIGGER facturen_definitief_niet_wijzigen;
DROP TRIGGER facturen_alleen_volledig_definitief;
DROP TRIGGER facturen_alleen_laatste_verwijderen;
DROP TRIGGER factuurregels_definitief_niet_toevoegen;
DROP TRIGGER factuurregels_definitief_niet_wijzigen;
DROP TRIGGER factuurregels_definitief_niet_verwijderen;

CREATE TABLE facturen_nieuw (
    id                   INTEGER PRIMARY KEY,
    status               TEXT    NOT NULL DEFAULT 'concept' CHECK (status IN ('concept', 'definitief')),
    nummer               TEXT    UNIQUE,
    factuurdatum         TEXT    NOT NULL CHECK (factuurdatum IS date(factuurdatum)),
    leverdatum           TEXT    NOT NULL CHECK (leverdatum IS date(leverdatum)),
    vervaldatum          TEXT    CHECK (vervaldatum IS date(vervaldatum)),
    betaald_op           TEXT    CHECK (betaald_op IS date(betaald_op)),
    klant_id             INTEGER REFERENCES klanten (id) ON DELETE RESTRICT,
    credit_van_id        INTEGER REFERENCES facturen (id) ON DELETE RESTRICT,
    -- Snapshot of client and own details, written when the invoice becomes final.
    klant_naam           TEXT,
    klant_tav            TEXT,
    klant_adres          TEXT,
    klant_postcode       TEXT,
    klant_plaats         TEXT,
    eigen_bedrijfsnaam   TEXT,
    eigen_adres          TEXT,
    eigen_postcode       TEXT,
    eigen_plaats         TEXT,
    eigen_kvk            TEXT,
    eigen_btw_id         TEXT,
    eigen_iban           TEXT,
    eigen_tenaamstelling TEXT,
    eigen_email          TEXT,
    eigen_telefoon       TEXT,
    vrijstellingstekst   TEXT,
    voettekst            TEXT,
    totaal_centen        INTEGER NOT NULL DEFAULT 0,
    -- A concept has no number; a final invoice always has one, in the year of its date.
    CHECK ((status = 'concept') = (nummer IS NULL)),
    CHECK (nummer IS NULL OR (nummer GLOB '[0-9][0-9][0-9][0-9]-[0-9]*'
                              AND substr(nummer, 1, 4) = substr(factuurdatum, 1, 4))),
    CHECK (status = 'concept' OR (vervaldatum IS NOT NULL
                                  AND klant_id IS NOT NULL
                                  AND klant_naam IS NOT NULL
                                  AND eigen_bedrijfsnaam IS NOT NULL
                                  AND vrijstellingstekst IS NOT NULL
                                  AND trim(vrijstellingstekst) <> '')),
    CHECK (status = 'definitief' OR betaald_op IS NULL)
);
INSERT INTO facturen_nieuw SELECT * FROM facturen;
DROP TABLE facturen;
ALTER TABLE facturen_nieuw RENAME TO facturen;

-- A final invoice is immutable except for its payment date.
-- Every column of facturen except betaald_op must be listed here.
CREATE TRIGGER facturen_definitief_niet_wijzigen
BEFORE UPDATE ON facturen
WHEN OLD.status = 'definitief' AND (
       NEW.id IS NOT OLD.id
    OR NEW.status IS NOT OLD.status
    OR NEW.nummer IS NOT OLD.nummer
    OR NEW.factuurdatum IS NOT OLD.factuurdatum
    OR NEW.leverdatum IS NOT OLD.leverdatum
    OR NEW.vervaldatum IS NOT OLD.vervaldatum
    OR NEW.klant_id IS NOT OLD.klant_id
    OR NEW.credit_van_id IS NOT OLD.credit_van_id
    OR NEW.klant_naam IS NOT OLD.klant_naam
    OR NEW.klant_tav IS NOT OLD.klant_tav
    OR NEW.klant_adres IS NOT OLD.klant_adres
    OR NEW.klant_postcode IS NOT OLD.klant_postcode
    OR NEW.klant_plaats IS NOT OLD.klant_plaats
    OR NEW.eigen_bedrijfsnaam IS NOT OLD.eigen_bedrijfsnaam
    OR NEW.eigen_adres IS NOT OLD.eigen_adres
    OR NEW.eigen_postcode IS NOT OLD.eigen_postcode
    OR NEW.eigen_plaats IS NOT OLD.eigen_plaats
    OR NEW.eigen_kvk IS NOT OLD.eigen_kvk
    OR NEW.eigen_btw_id IS NOT OLD.eigen_btw_id
    OR NEW.eigen_iban IS NOT OLD.eigen_iban
    OR NEW.eigen_tenaamstelling IS NOT OLD.eigen_tenaamstelling
    OR NEW.eigen_email IS NOT OLD.eigen_email
    OR NEW.eigen_telefoon IS NOT OLD.eigen_telefoon
    OR NEW.vrijstellingstekst IS NOT OLD.vrijstellingstekst
    OR NEW.voettekst IS NOT OLD.voettekst
    OR NEW.totaal_centen IS NOT OLD.totaal_centen
)
BEGIN
    SELECT RAISE(ABORT, 'Een verstuurde factuur kan niet worden gewijzigd.');
END;

-- Only a concept whose lines are all complete can become final.
CREATE TRIGGER facturen_alleen_volledig_definitief
BEFORE UPDATE OF status ON facturen
WHEN OLD.status = 'concept' AND NEW.status = 'definitief' AND (
       NOT EXISTS (SELECT 1 FROM factuurregels WHERE factuur_id = NEW.id)
    OR EXISTS (SELECT 1 FROM factuurregels
               WHERE factuur_id = NEW.id
                 AND (regeltotaal_centen IS NULL OR trim(omschrijving) = ''))
)
BEGIN
    SELECT RAISE(ABORT, 'Een factuur zonder regels of met een onvolledige regel kan niet worden verstuurd.');
END;

-- Only the final invoice with the highest number of its year may be deleted.
-- Numbers are compared as integers: '2026-1000' comes after '2026-999'.
CREATE TRIGGER facturen_alleen_laatste_verwijderen
BEFORE DELETE ON facturen
WHEN OLD.status = 'definitief' AND EXISTS (
    SELECT 1 FROM facturen AS f
    WHERE f.status = 'definitief'
      AND substr(f.nummer, 1, 4) = substr(OLD.nummer, 1, 4)
      AND CAST(substr(f.nummer, 6) AS INTEGER) > CAST(substr(OLD.nummer, 6) AS INTEGER)
)
BEGIN
    SELECT RAISE(ABORT, 'Alleen de laatste verstuurde factuur van een jaar kan worden verwijderd.');
END;

-- The lines of a final invoice are fixed. Deleting the invoice itself removes its
-- lines through ON DELETE CASCADE; the invoice row is gone by then, so the delete
-- trigger below does not fire for them.
CREATE TRIGGER factuurregels_definitief_niet_toevoegen
BEFORE INSERT ON factuurregels
WHEN (SELECT status FROM facturen WHERE id = NEW.factuur_id) = 'definitief'
BEGIN
    SELECT RAISE(ABORT, 'De regels van een verstuurde factuur kunnen niet worden gewijzigd.');
END;

CREATE TRIGGER factuurregels_definitief_niet_wijzigen
BEFORE UPDATE ON factuurregels
WHEN (SELECT status FROM facturen WHERE id = OLD.factuur_id) = 'definitief'
  OR (SELECT status FROM facturen WHERE id = NEW.factuur_id) = 'definitief'
BEGIN
    SELECT RAISE(ABORT, 'De regels van een verstuurde factuur kunnen niet worden gewijzigd.');
END;

CREATE TRIGGER factuurregels_definitief_niet_verwijderen
BEFORE DELETE ON factuurregels
WHEN (SELECT status FROM facturen WHERE id = OLD.factuur_id) = 'definitief'
BEGIN
    SELECT RAISE(ABORT, 'De regels van een verstuurde factuur kunnen niet worden gewijzigd.');
END;
