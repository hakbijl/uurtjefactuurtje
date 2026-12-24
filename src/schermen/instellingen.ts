// Instellingen: own details, invoice settings, data file. Each field saves itself
// when it changes.

import type { InstellingenInvoer, InstellingVeld } from "../api";
import { api, isFoutData } from "../api";
import { toonFout } from "../dialoog";
import { el, knop } from "../dom";
import { metToelichting, tekstvak, veld, zetVeldfout } from "../formulier";
import type { Navigatie } from "../navigatie";

export async function toonInstellingen(inhoud: HTMLElement, nav: Navigatie): Promise<void> {
  const [invoer, pad, versie] = await Promise.all([
    api.instellingenLezen(),
    api.databasePad(),
    api.appVersie(),
  ]);
  const { formulier, bewaren } = gegevensFormulier(invoer);
  nav.bewaakVerlaten(async () => {
    await bewaren();
    return true;
  });
  inhoud.replaceChildren(
    el(
      "header",
      { class: "kop" },
      el("h1", {}, "Instellingen"),
      el("p", { class: "toelichting" }, "Wijzigingen worden vanzelf bewaard."),
    ),
    formulier,
    el(
      "section",
      { class: "blok" },
      el("h2", {}, "Gegevens"),
      el("p", {}, "Al je gegevens staan in dit bestand:"),
      el("p", {}, el("code", {}, pad)),
    ),
    overBlok(versie),
  );
}

/** Version, licences and a link to the source code. */
function overBlok(versie: string): HTMLElement {
  return el(
    "section",
    { class: "blok over" },
    el("h2", {}, "Over Uurtje Factuurtje"),
    el("p", {}, `Versie ${versie}`),
    el("p", {}, "Vrije software, MIT-licentie. Lettertype Inter, SIL Open Font License."),
    el(
      "p",
      {},
      knop("Broncode op GitHub", "link", async () => {
        try {
          await api.openBroncode();
        } catch (fout) {
          await toonFout("Broncode niet geopend", fout);
        }
      }),
    ),
  );
}

/** The settings form; `bewaren` resolves once every change so far is saved. */
function gegevensFormulier(invoer: InstellingenInvoer): {
  formulier: HTMLFormElement;
  bewaren: () => Promise<void>;
} {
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
      veld("kvk", "KVK-nummer", invoer.kvk),
      el(
        "div",
        { class: "naast" },
        veld("iban", "IBAN", invoer.iban),
        veld("tenaamstelling", "Naam bij je rekening", invoer.tenaamstelling),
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
        veld("kor_grens", "Omzetgrens kleineondernemersregeling (KOR)", invoer.kor_grens),
      ),
      metToelichting(
        tekstvak("vrijstellingstekst", "Vrijstellingstekst", invoer.vrijstellingstekst),
        "Staat op elke factuur, omdat je geen btw rekent.",
      ),
      tekstvak("voettekst", "Voettekst", invoer.voettekst),
    ),
  );
  formulier.addEventListener("submit", (gebeurtenis) => gebeurtenis.preventDefault());

  // Saves run one after the other, in the order the fields changed.
  let rij: Promise<void> = Promise.resolve();
  formulier.addEventListener("change", (gebeurtenis) => {
    const invoerveld = gebeurtenis.target;
    if (!(invoerveld instanceof HTMLInputElement || invoerveld instanceof HTMLTextAreaElement)) {
      return;
    }
    const naam = invoerveld.name as InstellingVeld;
    const tekst = invoerveld.value;
    rij = rij.then(async () => {
      try {
        const bewaard = await api.instellingBewaren(naam, tekst);
        // Show the stored form, unless the field was edited again meanwhile.
        if (invoerveld.value === tekst) {
          invoerveld.value = bewaard;
        }
        zetVeldfout(invoerveld, null);
      } catch (fout) {
        if (isFoutData(fout) && fout.soort === "validatie") {
          zetVeldfout(invoerveld, fout.velden[0]?.melding ?? fout.melding);
        } else {
          await toonFout("Instelling niet bewaard", fout);
        }
      }
    });
  });
  const bewaren = (): Promise<void> => {
    // A field that still has focus has not sent its change event yet.
    if (document.activeElement instanceof HTMLElement && formulier.contains(document.activeElement)) {
      document.activeElement.blur();
    }
    return rij;
  };
  return { formulier, bewaren };
}
