-- The entrepreneur's own name, shown on invoices next to the business name.
-- Invoices made final before this version keep an empty name.

ALTER TABLE instellingen ADD COLUMN naam TEXT NOT NULL DEFAULT '';
ALTER TABLE facturen ADD COLUMN eigen_naam TEXT NOT NULL DEFAULT '';

CREATE TRIGGER facturen_definitief_naam_niet_wijzigen
BEFORE UPDATE OF eigen_naam ON facturen
WHEN OLD.status = 'definitief' AND NEW.eigen_naam IS NOT OLD.eigen_naam
BEGIN
    SELECT RAISE(ABORT, 'Een verstuurde factuur kan niet worden gewijzigd.');
END;
