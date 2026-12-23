-- Schema version 1: settings, number series, clients, invoices and invoice lines.
-- Money is stored as whole cents, quantities as thousandths, dates as 'YYYY-MM-DD'.
-- Optional text is stored as '' rather than NULL; NULL in facturen means "not yet
-- fixed" (snapshot columns of a concept).

-- Marks the file as an Uurtje Factuurtje database; must match db::APPLICATION_ID ("UFFT").
PRAGMA application_id = 1430668884;

CREATE TABLE instellingen (
    id                  INTEGER PRIMARY KEY CHECK (id = 1),
    bedrijfsnaam        TEXT    NOT NULL DEFAULT '',
    adres               TEXT    NOT NULL DEFAULT '',
    postcode            TEXT    NOT NULL DEFAULT '',
    plaats              TEXT    NOT NULL DEFAULT '',
    kvk                 TEXT    NOT NULL DEFAULT '',
    btw_id              TEXT    NOT NULL DEFAULT '',
    iban                TEXT    NOT NULL DEFAULT '',
    tenaamstelling      TEXT    NOT NULL DEFAULT '',
    email               TEXT    NOT NULL DEFAULT '',
    telefoon            TEXT    NOT NULL DEFAULT '',
    logo                BLOB,
    logo_type           TEXT    CHECK (logo_type IN ('png', 'svg')),
    betaaltermijn_dagen INTEGER NOT NULL DEFAULT 30 CHECK (betaaltermijn_dagen > 0),
    voettekst           TEXT    NOT NULL DEFAULT '',
    vrijstellingstekst  TEXT    NOT NULL
        DEFAULT 'Vrijgesteld van btw op grond van de kleineondernemersregeling (KOR)'
        CHECK (trim(vrijstellingstekst) <> ''),
    kor_grens_centen    INTEGER NOT NULL DEFAULT 2000000 CHECK (kor_grens_centen > 0),
    CHECK ((logo IS NULL) = (logo_type IS NULL))
);

INSERT INTO instellingen (id) VALUES (1);

-- Next invoice number per calendar year; a missing row means 1.
CREATE TABLE nummerreeks (
    jaar     INTEGER PRIMARY KEY CHECK (jaar BETWEEN 1000 AND 9999),
    volgende INTEGER NOT NULL CHECK (volgende >= 1)
);

CREATE TABLE klanten (
    id           INTEGER PRIMARY KEY,
    naam         TEXT    NOT NULL CHECK (trim(naam) <> ''),
    tav          TEXT    NOT NULL DEFAULT '',
    adres        TEXT    NOT NULL,
    postcode     TEXT    NOT NULL,
    plaats       TEXT    NOT NULL,
    email        TEXT    NOT NULL DEFAULT '',
    gearchiveerd INTEGER NOT NULL DEFAULT 0 CHECK (gearchiveerd IN (0, 1))
);

CREATE TABLE facturen (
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
    eigen_logo           BLOB,
    eigen_logo_type      TEXT CHECK (eigen_logo_type IN ('png', 'svg')),
    vrijstellingstekst   TEXT,
    voettekst            TEXT,
    totaal_centen        INTEGER NOT NULL DEFAULT 0,
    -- A concept has no number; a final invoice always has one, in the year of its date.
    CHECK ((status = 'concept') = (nummer IS NULL)),
    CHECK (nummer IS NULL OR (nummer GLOB '[0-9][0-9][0-9][0-9]-[0-9][0-9][0-9]*'
                              AND substr(nummer, 1, 4) = substr(factuurdatum, 1, 4))),
    CHECK (status = 'concept' OR (vervaldatum IS NOT NULL
                                  AND klant_id IS NOT NULL
                                  AND klant_naam IS NOT NULL
                                  AND eigen_bedrijfsnaam IS NOT NULL
                                  AND vrijstellingstekst IS NOT NULL
                                  AND trim(vrijstellingstekst) <> '')),
    CHECK (status = 'definitief' OR betaald_op IS NULL),
    CHECK ((eigen_logo IS NULL) = (eigen_logo_type IS NULL))
);

CREATE TABLE factuurregels (
    id                 INTEGER PRIMARY KEY,
    factuur_id         INTEGER NOT NULL REFERENCES facturen (id) ON DELETE CASCADE,
    volgorde           INTEGER NOT NULL CHECK (volgorde >= 1),
    omschrijving       TEXT    NOT NULL,
    aantal_duizendsten INTEGER NOT NULL,
    stukprijs_centen   INTEGER NOT NULL,
    regeltotaal_centen INTEGER NOT NULL,
    UNIQUE (factuur_id, volgorde)
);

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
    OR NEW.eigen_logo IS NOT OLD.eigen_logo
    OR NEW.eigen_logo_type IS NOT OLD.eigen_logo_type
    OR NEW.vrijstellingstekst IS NOT OLD.vrijstellingstekst
    OR NEW.voettekst IS NOT OLD.voettekst
    OR NEW.totaal_centen IS NOT OLD.totaal_centen
)
BEGIN
    SELECT RAISE(ABORT, 'Een definitieve factuur kan niet worden gewijzigd.');
END;

CREATE TRIGGER facturen_definitief_niet_verwijderen
BEFORE DELETE ON facturen
WHEN OLD.status = 'definitief'
BEGIN
    SELECT RAISE(ABORT, 'Een definitieve factuur kan niet worden verwijderd.');
END;

CREATE TRIGGER factuurregels_definitief_niet_toevoegen
BEFORE INSERT ON factuurregels
WHEN (SELECT status FROM facturen WHERE id = NEW.factuur_id) = 'definitief'
BEGIN
    SELECT RAISE(ABORT, 'De regels van een definitieve factuur kunnen niet worden gewijzigd.');
END;

CREATE TRIGGER factuurregels_definitief_niet_wijzigen
BEFORE UPDATE ON factuurregels
WHEN (SELECT status FROM facturen WHERE id = OLD.factuur_id) = 'definitief'
  OR (SELECT status FROM facturen WHERE id = NEW.factuur_id) = 'definitief'
BEGIN
    SELECT RAISE(ABORT, 'De regels van een definitieve factuur kunnen niet worden gewijzigd.');
END;

CREATE TRIGGER factuurregels_definitief_niet_verwijderen
BEFORE DELETE ON factuurregels
WHEN (SELECT status FROM facturen WHERE id = OLD.factuur_id) = 'definitief'
BEGIN
    SELECT RAISE(ABORT, 'De regels van een definitieve factuur kunnen niet worden gewijzigd.');
END;
