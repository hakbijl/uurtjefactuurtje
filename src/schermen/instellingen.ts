// Instellingen: own details, invoice settings, data file.

import type { InstellingenInvoer } from "../api";
import { api } from "../api";
import { bevestig, toonFout } from "../dialoog";
import { el } from "../dom";
import { tekstvak, toonVeldfouten, veld, waarde } from "../formulier";
import type { Navigatie } from "../navigatie";

/** Shows the settings; `melding` is a status line under the save button, e.g. "Opgeslagen." */
export async function toonInstellingen(
  inhoud: HTMLElement,
  nav: Navigatie,
  melding: string,
): Promise<void> {
  const [invoer, pad] = await Promise.all([api.instellingenLezen(), api.databasePad()]);
  let gewijzigd = false;
  nav.bewaakVerlaten(
    async () =>
      !gewijzigd ||
      bevestig(
        "Wijzigingen niet opgeslagen",
        ["Je wijzigingen in de instellingen zijn nog niet opgeslagen. Wil je verder zonder op te slaan?"],
        "Verder zonder opslaan",
      ),
  );
  const gegevens = gegevensFormulier(invoer, melding, () =>
    toonInstellingen(inhoud, nav, "Opgeslagen."),
  );
  gegevens.addEventListener("input", () => {
    gewijzigd = true;
  });
  inhoud.replaceChildren(
    el("header", { class: "kop" }, el("h1", {}, "Instellingen")),
    gegevens,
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
          return toonFout("Instellingen niet opgeslagen", fout);
        }
        return undefined;
      });
  });
  formulier.addEventListener("input", () => {
    status.textContent = "";
  });
  return formulier;
}
