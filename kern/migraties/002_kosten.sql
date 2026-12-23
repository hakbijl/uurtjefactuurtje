-- Schema version 2: costs. Amounts include btw, because under the KOR btw cannot be
-- reclaimed. A receipt (PDF, JPEG or PNG) is kept in the database, so a back-up stays
-- one file.

CREATE TABLE kosten (
    id            INTEGER PRIMARY KEY,
    datum         TEXT    NOT NULL CHECK (datum IS date(datum)),
    omschrijving  TEXT    NOT NULL CHECK (trim(omschrijving) <> ''),
    bedrag_centen INTEGER NOT NULL CHECK (bedrag_centen <> 0),
    bon           BLOB,
    bon_type      TEXT    CHECK (bon_type IN ('pdf', 'jpg', 'png')),
    CHECK ((bon IS NULL) = (bon_type IS NULL))
);

CREATE INDEX kosten_datum ON kosten (datum);
