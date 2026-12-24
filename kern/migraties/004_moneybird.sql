-- Clients and invoices taken over from a Moneybird export, by their Moneybird id.
-- Separate tables, so the triggers on facturen stay as they are.
CREATE TABLE moneybird_klanten (
    klant_id     INTEGER PRIMARY KEY REFERENCES klanten (id) ON DELETE CASCADE,
    moneybird_id TEXT    NOT NULL UNIQUE
);

CREATE TABLE moneybird_facturen (
    factuur_id   INTEGER PRIMARY KEY REFERENCES facturen (id) ON DELETE CASCADE,
    moneybird_id TEXT    NOT NULL UNIQUE
);
