// Instellingen: own details, invoice settings, logo, next invoice number, data file.

import type { InstellingenInvoer, LogoType } from "../api";
import { api } from "../api";
import { toonFout } from "../dialoog";
import { el, knop } from "../dom";
import { tekstvak, toonVeldfouten, veld, waarde } from "../formulier";

/** Shows the settings; `melding` is a status line under the save button, e.g. "Opgeslagen." */
export async function toonInstellingen(inhoud: HTMLElement, melding: string): Promise<void> {
  const [formulier, pad, jaar] = await Promise.all([
    api.instellingenLezen(),
    api.databasePad(),
    api.ditJaar(),
  ]);
  const opnieuw = (): Promise<void> => toonInstellingen(inhoud, "");
  inhoud.replaceChildren(
    el("header", { class: "kop" }, el("h1", {}, "Instellingen")),
    gegevensFormulier(formulier.invoer, melding, () => toonInstellingen(inhoud, "Opgeslagen.")),
    logoSectie(formulier.logo, opnieuw),
    await nummeringSectie(jaar, opnieuw),
    el(
      "section",
      { class: "blok" },
      el("h2", {}, "Gegevens"),
      el("p", {}, "Al je gegevens staan in dit bestand:"),
      el("p", {}, el("code", {}, pad)),
    ),
  );
}

function gegevensFormulier(
  invoer: InstellingenInvoer,
  melding: string,
  opgeslagen: () => Promise<void>,
): HTMLFormElement {
  const status = el("p", { class: "status", role: "status" }, melding);
  const formulier = el(
    "form",
    { class: "blok" },
    el(
      "fieldset",
      {},
      el("legend", {}, "Eigen gegevens"),
      veld("bedrijfsnaam", "Bedrijfsnaam", invoer.bedrijfsnaam),
      veld("adres", "Adres", invoer.adres),
      el(
        "div",
        { class: "naast" },
        veld("postcode", "Postcode", invoer.postcode),
        veld("plaats", "Plaats", invoer.plaats),
      ),
      el(
        "div",
        { class: "naast" },
        veld("kvk", "KVK-nummer", invoer.kvk),
        veld("btw_id", "Btw-id (optioneel)", invoer.btw_id),
      ),
      el(
        "div",
        { class: "naast" },
        veld("iban", "IBAN", invoer.iban),
        veld("tenaamstelling", "Tenaamstelling rekening", invoer.tenaamstelling),
      ),
      el(
        "div",
        { class: "naast" },
        veld("email", "E-mail", invoer.email),
        veld("telefoon", "Telefoon", invoer.telefoon),
      ),
    ),
    el(
      "fieldset",
      {},
      el("legend", {}, "Factuur"),
      el(
        "div",
        { class: "naast" },
        veld("betaaltermijn_dagen", "Betaaltermijn in dagen", invoer.betaaltermijn_dagen),
        veld("kor_grens", "KOR-omzetgrens in euro", invoer.kor_grens),
      ),
      tekstvak("vrijstellingstekst", "Vrijstellingstekst", invoer.vrijstellingstekst),
      tekstvak("voettekst", "Voettekst", invoer.voettekst),
    ),
    el("div", { class: "knoppen" }, el("button", { type: "submit", class: "primair" }, "Opslaan"), status),
  );
  formulier.addEventListener("submit", (gebeurtenis) => {
    gebeurtenis.preventDefault();
    status.textContent = "";
    const lees = (naam: keyof InstellingenInvoer): string => waarde(formulier, naam);
    const nieuw: InstellingenInvoer = {
      bedrijfsnaam: lees("bedrijfsnaam"),
      adres: lees("adres"),
      postcode: lees("postcode"),
      plaats: lees("plaats"),
      kvk: lees("kvk"),
      btw_id: lees("btw_id"),
      iban: lees("iban"),
      tenaamstelling: lees("tenaamstelling"),
      email: lees("email"),
      telefoon: lees("telefoon"),
      betaaltermijn_dagen: lees("betaaltermijn_dagen"),
      vrijstellingstekst: lees("vrijstellingstekst"),
      voettekst: lees("voettekst"),
      kor_grens: lees("kor_grens"),
    };
    void api
      .instellingenBewaren(nieuw)
      // Reload to show normalised values, such as the IBAN in groups of four.
      .then(opgeslagen)
      .catch((fout: unknown) => {
        if (!toonVeldfouten(formulier, fout)) {
          return toonFout(fout);
        }
        return undefined;
      });
  });
  formulier.addEventListener("input", () => {
    status.textContent = "";
  });
  return formulier;
}

function logoSectie(logo: LogoType | null, opnieuw: () => Promise<void>): HTMLElement {
  const sectie = el(
    "section",
    { class: "blok" },
    el("h2", {}, "Logo (optioneel)"),
    el(
      "p",
      {},
      logo === null
        ? "Er is geen logo ingesteld."
        : `Er is een logo ingesteld (${logo.toUpperCase()}). Het staat op nieuwe facturen.`,
    ),
  );
  const knoppen = el(
    "div",
    { class: "knoppen" },
    knop(logo === null ? "Logo kiezen…" : "Ander logo kiezen…", "", async () => {
      const gekozen = await api.logoKiezen();
      if (gekozen !== null) {
        await opnieuw();
      }
    }),
  );
  if (logo !== null) {
    knoppen.append(
      knop("Logo verwijderen", "gevaar", async () => {
        await api.logoVerwijderen();
        await opnieuw();
      }),
    );
  }
  sectie.append(knoppen);
  return sectie;
}

async function nummeringSectie(jaar: number, opnieuw: () => Promise<void>): Promise<HTMLElement> {
  const reeks = await api.nummerreeksLezen(jaar);
  const sectie = el(
    "section",
    { class: "blok" },
    el("h2", {}, "Factuurnummer"),
    el("p", {}, `De eerstvolgende definitieve factuur van ${reeks.jaar} krijgt nummer ${reeks.volgend_nummer}.`),
  );
  if (!reeks.instelbaar) {
    sectie.append(
      el(
        "p",
        { class: "toelichting" },
        `Dit nummer ligt vast, want er is al een definitieve factuur in ${reeks.jaar}.`,
      ),
    );
    return sectie;
  }
  const formulier = el(
    "form",
    { class: "inline" },
    veld("volgend_nummer", `Eerstvolgende volgnummer in ${reeks.jaar}`, reeks.volgende),
    el("button", { type: "submit" }, "Instellen"),
  );
  formulier.addEventListener("submit", (gebeurtenis) => {
    gebeurtenis.preventDefault();
    void api
      .nummerreeksInstellen(reeks.jaar, waarde(formulier, "volgend_nummer"))
      .then(opnieuw)
      .catch((fout: unknown) => {
        if (!toonVeldfouten(formulier, fout)) {
          return toonFout(fout);
        }
        return undefined;
      });
  });
  sectie.append(
    el(
      "p",
      { class: "toelichting" },
      "Alleen nodig als je dit jaar al facturen met een ander programma hebt gemaakt. Je kunt dit wijzigen zolang er dit jaar nog geen definitieve factuur is.",
    ),
    formulier,
  );
  return sectie;
}
