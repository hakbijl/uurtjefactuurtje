// Typed wrappers around the Rust commands. All logic, formatting and validation
// live in Rust; these types mirror the serialised Rust structs.

import { invoke } from "@tauri-apps/api/core";

export type Waarschuwing = "eerdere_datum" | "kor_grens";

/** A fixed web page; Rust holds the address. */
export type Pagina = "broncode" | "kor" | "kor_afmelden";

/** Part of a text (`tekst`) that links to a page. */
export interface Verwijzing {
  tekst: string;
  pagina: Pagina;
}

export interface Melding {
  soort: Waarschuwing;
  tekst: string;
  link: Verwijzing | null;
}

export interface Veldfout {
  veld: string;
  melding: string;
}

/** A date as shown (dd-mm-jjjj) and as the native date picker wants it (JJJJ-MM-DD). */
export interface DatumInvoer {
  tekst: string;
  iso: string;
}

/** Error as sent by Rust (`Fout`). */
export interface FoutData {
  soort: "validatie" | "bevestiging_nodig" | "fout";
  melding: string;
  velden: Veldfout[];
  waarschuwingen: Melding[];
  /** True when own details in Instellingen are missing for an invoice. */
  instellingen_ontbreken: boolean;
}

export function isFoutData(waarde: unknown): waarde is FoutData {
  return (
    typeof waarde === "object" &&
    waarde !== null &&
    "soort" in waarde &&
    "melding" in waarde &&
    typeof waarde.melding === "string"
  );
}

/** Dutch message for any error a command can throw. */
export function foutMelding(fout: unknown): string {
  return isFoutData(fout) ? fout.melding : String(fout);
}

export interface InstellingenInvoer {
  bedrijfsnaam: string;
  naam: string;
  adres: string;
  postcode: string;
  plaats: string;
  kvk: string;
  iban: string;
  tenaamstelling: string;
  email: string;
  telefoon: string;
  betaaltermijn_dagen: string;
  voettekst: string;
  vrijstellingstekst: string;
  kor_grens: string;
}

export type InstellingVeld = keyof InstellingenInvoer;

export interface KlantInvoer {
  naam: string;
  tav: string;
  adres: string;
  postcode: string;
  plaats: string;
  email: string;
}

export interface Klant extends KlantInvoer {
  id: number;
  gearchiveerd: boolean;
  in_gebruik: boolean;
}

export type Filter = "alle" | "concept" | "openstaand" | "betaald";
export type Status = "concept" | "definitief";

export interface FactuurSamenvatting {
  id: number;
  nummer: string | null;
  datum: string;
  klant: string;
  totaal: string;
  status: Status;
  status_tekst: string;
  credit: boolean;
}

export interface Adres {
  naam: string;
  tav: string;
  adres: string;
  postcode: string;
  plaats: string;
}

export interface RegelWeergave {
  omschrijving: string;
  aantal: string;
  stukprijs: string;
  stukprijs_invoer: string;
  regeltotaal: string;
}

export interface FactuurWeergave {
  id: number;
  status: Status;
  nummer: string | null;
  credit_van: string | null;
  klant_id: number | null;
  klant: Adres | null;
  factuurdatum: string;
  leverdatum: string;
  vervaldatum: string;
  betaald_op: string | null;
  verwijderbaar: boolean;
  /** Taken over from Moneybird: its pdf is in Moneybird, not here. */
  regels: RegelWeergave[];
  totaal: string;
}

export interface RegelInvoer {
  omschrijving: string;
  aantal: string;
  stukprijs: string;
}

export interface ConceptInvoer {
  klant_id: number | null;
  factuurdatum: string;
  leverdatum: string;
  regels: RegelInvoer[];
}

/** Result of saving a concept: its id and the input that could not be stored. */
export interface Bewaard {
  id: number;
  fouten: Veldfout[];
}

export interface Berekening {
  regels: { regeltotaal: string | null; fout: string | null }[];
  totaal: string;
}

export interface Suggestie {
  omschrijving: string;
  stukprijs: string;
  stukprijs_tekst: string;
}

export interface KorOverzicht {
  jaar: number;
  tekst: string;
  waarschuwing: boolean;
}

export type BonType = "pdf" | "jpg" | "png";

export interface KostInvoer {
  datum: string;
  omschrijving: string;
  bedrag: string;
}

export interface Kost {
  id: number;
  datum: string;
  omschrijving: string;
  bedrag: string;
  bedrag_invoer: string;
  bon: BonType | null;
}

export interface KostenOverzicht {
  jaar: number;
  kosten: Kost[];
  totaal: string;
}

export interface Jaarresultaat {
  jaar: number;
  omzet: string;
  kosten: string;
  resultaat: string;
}

export interface ResultaatOverzicht {
  /** E.g. "Resultaat van 2020 tot en met 2026". */
  kop: string;
  totaal: string;
  jaren: Jaarresultaat[];
}

export interface JaarVoorbeeld {
  jaar: number;
  facturen: number;
  omzet: string;
  kosten: number;
  kostenbedrag: string;
}

/** A chosen Moneybird file that is not taken over, with the reasons. */
export interface Afgewezen {
  jaar: number | null;
  bestand: string;
  redenen: string[];
}

export interface Voorbeeld {
  /** The years that can be taken over. */
  jaren: JaarVoorbeeld[];
  afgewezen: Afgewezen[];
  nieuwe_klanten: number;
}

export interface PdfOpgeslagen {
  pad: string;
  /** Whether the system viewer could open it. */
  geopend: boolean;
}

export interface Overgenomen {
  klanten: number;
  facturen: number;
  kosten: number;
}

export const api = {
  databasePad: () => invoke<string>("database_pad"),
  vandaag: () => invoke<string>("vandaag"),
  /** Reads a typed or picked date; null when it is not a date. */
  datumLezen: (tekst: string) => invoke<DatumInvoer | null>("datum_lezen", { tekst }),
  appVersie: () => invoke<string>("app_versie"),
  openPagina: (pagina: Pagina) => invoke<void>("open_pagina", { pagina }),
  /** The amount in standard notation ("1.000,00"), or null when it is no amount. */
  bedragLezen: (tekst: string) => invoke<string | null>("bedrag_lezen", { tekst }),
  ditJaar: () => invoke<number>("dit_jaar"),

  instellingenLezen: () => invoke<InstellingenInvoer>("instellingen_lezen"),
  /** Stores one setting; returns it as the form should show it. */
  instellingBewaren: (veld: InstellingVeld, waarde: string) =>
    invoke<string>("instelling_bewaren", { veld, waarde }),

  klantenLijst: () => invoke<Klant[]>("klanten_lijst"),
  klantenZoeken: (tekst: string) => invoke<Klant[]>("klanten_zoeken", { tekst }),
  klantToevoegen: (invoer: KlantInvoer) => invoke<Klant>("klant_toevoegen", { invoer }),
  klantWijzigen: (id: number, invoer: KlantInvoer) =>
    invoke<void>("klant_wijzigen", { id, invoer }),
  klantArchiveren: (id: number) => invoke<void>("klant_archiveren", { id }),
  klantUitArchief: (id: number) => invoke<void>("klant_uit_archief", { id }),
  klantVerwijderen: (id: number) => invoke<void>("klant_verwijderen", { id }),

  facturenLijst: (filter: Filter) => invoke<FactuurSamenvatting[]>("facturen_lijst", { filter }),
  korOverzicht: (jaar: number) => invoke<KorOverzicht>("kor_overzicht", { jaar }),
  jaren: () => invoke<number[]>("jaren"),
  factuurHaal: (id: number) => invoke<FactuurWeergave>("factuur_haal", { id }),
  bereken: (regels: RegelInvoer[]) => invoke<Berekening>("bereken", { regels }),
  conceptBewaren: (id: number | null, invoer: ConceptInvoer) =>
    invoke<Bewaard>("concept_bewaren", { id, invoer }),
  factuurVerwijderen: (id: number) => invoke<void>("factuur_verwijderen", { id }),
  definitiefControleren: (id: number) => invoke<Melding[]>("definitief_controleren", { id }),
  definitiefMaken: (id: number, bevestigd: Waarschuwing[]) =>
    invoke<string>("definitief_maken", { id, bevestigd }),
  crediteren: (id: number) => invoke<number>("crediteren", { id }),
  betaaldMarkeren: (id: number, datum: string) =>
    invoke<void>("betaald_markeren", { id, datum }),
  betalingOngedaan: (id: number) => invoke<void>("betaling_ongedaan", { id }),
  regelSuggesties: (tekst: string) => invoke<Suggestie[]>("regel_suggesties", { tekst }),

  kostenOverzicht: (jaar: number) => invoke<KostenOverzicht>("kosten_overzicht", { jaar }),
  kostenJaren: () => invoke<number[]>("kosten_jaren"),
  resultaatOverzicht: () => invoke<ResultaatOverzicht>("resultaat_overzicht"),
  kostToevoegen: (invoer: KostInvoer) => invoke<number>("kost_toevoegen", { invoer }),
  kostWijzigen: (id: number, invoer: KostInvoer) =>
    invoke<number>("kost_wijzigen", { id, invoer }),
  kostVerwijderen: (id: number) => invoke<void>("kost_verwijderen", { id }),
  /** Returns the saved path, or null when the save dialog was cancelled. */
  pdfOpslaan: (id: number) => invoke<PdfOpgeslagen | null>("pdf_opslaan", { id }),
  bonKiezen: (id: number) => invoke<BonType | null>("bon_kiezen", { id }),
  bonBekijken: (id: number) => invoke<void>("bon_bekijken", { id }),
  bonVerwijderen: (id: number) => invoke<void>("bon_verwijderen", { id }),

  /** Returns what would be taken over, or null when the dialog was cancelled. */
  moneybirdKiezen: () => invoke<Voorbeeld | null>("moneybird_kiezen"),
  moneybirdOvernemen: () => invoke<Overgenomen>("moneybird_overnemen"),
};
