// Typed wrappers around the Rust commands. All logic, formatting and validation
// live in Rust; these types mirror the serialised Rust structs.

import { invoke } from "@tauri-apps/api/core";

export type Waarschuwing = "eerdere_datum" | "kor_grens";

export interface Melding {
  soort: Waarschuwing;
  tekst: string;
}

export interface Veldfout {
  veld: string;
  melding: string;
}

/** Error as sent by Rust (`Fout`). */
export interface FoutData {
  soort: "validatie" | "bevestiging_nodig" | "fout";
  melding: string;
  velden: Veldfout[];
  waarschuwingen: Melding[];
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

export type LogoType = "png" | "svg";

export interface InstellingenInvoer {
  bedrijfsnaam: string;
  adres: string;
  postcode: string;
  plaats: string;
  kvk: string;
  btw_id: string;
  iban: string;
  tenaamstelling: string;
  email: string;
  telefoon: string;
  betaaltermijn_dagen: string;
  voettekst: string;
  vrijstellingstekst: string;
  kor_grens: string;
}

export interface Formulier {
  invoer: InstellingenInvoer;
  logo: LogoType | null;
}

export interface Nummerreeks {
  jaar: number;
  volgende: string;
  volgend_nummer: string;
  instelbaar: boolean;
}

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

export const api = {
  databasePad: () => invoke<string>("database_pad"),
  vandaag: () => invoke<string>("vandaag"),
  ditJaar: () => invoke<number>("dit_jaar"),

  instellingenLezen: () => invoke<Formulier>("instellingen_lezen"),
  instellingenBewaren: (invoer: InstellingenInvoer) =>
    invoke<void>("instellingen_bewaren", { invoer }),
  logoKiezen: () => invoke<LogoType | null>("logo_kiezen"),
  logoVerwijderen: () => invoke<void>("logo_verwijderen"),
  nummerreeksLezen: (jaar: number) => invoke<Nummerreeks>("nummerreeks_lezen", { jaar }),
  nummerreeksInstellen: (jaar: number, volgende: string) =>
    invoke<void>("nummerreeks_instellen", { jaar, volgende }),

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
  conceptMaken: (invoer: ConceptInvoer) => invoke<number>("concept_maken", { invoer }),
  conceptWijzigen: (id: number, invoer: ConceptInvoer) =>
    invoke<void>("concept_wijzigen", { id, invoer }),
  conceptVerwijderen: (id: number) => invoke<void>("concept_verwijderen", { id }),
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
  kostToevoegen: (invoer: KostInvoer) => invoke<number>("kost_toevoegen", { invoer }),
  kostWijzigen: (id: number, invoer: KostInvoer) =>
    invoke<number>("kost_wijzigen", { id, invoer }),
  kostVerwijderen: (id: number) => invoke<void>("kost_verwijderen", { id }),
  bonKiezen: (id: number) => invoke<BonType | null>("bon_kiezen", { id }),
  bonBekijken: (id: number) => invoke<void>("bon_bekijken", { id }),
  bonVerwijderen: (id: number) => invoke<void>("bon_verwijderen", { id }),
};
