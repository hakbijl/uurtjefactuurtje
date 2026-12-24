// Modal dialogs built on <dialog>; never window.confirm or alert.

import { foutMelding } from "./api";
import { type Kind, el, nieuwId } from "./dom";

interface Keuze {
  tekst: string;
  klasse: string;
  waarde: string;
}

/** Shows a dialog; resolves with the value of the chosen button, or null on Esc. */
function kies(titel: string, inhoud: Node[], keuzes: Keuze[]): Promise<string | null> {
  return new Promise((resolve) => {
    const kop = el("h2", { id: nieuwId("dialoogtitel") }, titel);
    const dialoog = el("dialog", { "aria-labelledby": kop.id });
    const sluit = (waarde: string | null): void => {
      dialoog.close();
      dialoog.remove();
      resolve(waarde);
    };
    const knoppen = keuzes.map((keuze, index) => {
      const element = el("button", { type: "button", class: keuze.klasse }, keuze.tekst);
      // The first choice gets focus, also when the text above holds a link.
      element.autofocus = index === 0;
      element.addEventListener("click", () => sluit(keuze.waarde));
      return element;
    });
    dialoog.addEventListener("cancel", (gebeurtenis) => {
      gebeurtenis.preventDefault();
      sluit(null);
    });
    dialoog.append(kop, ...inhoud, el("div", { class: "knoppen" }, ...knoppen));
    document.body.append(dialoog);
    dialoog.showModal();
  });
}

/** Asks for confirmation. The cancel button has focus, so Enter does not confirm by accident. */
export async function bevestig(
  titel: string,
  teksten: Kind[],
  jaTekst: string,
): Promise<boolean> {
  const keuze = await kies(
    titel,
    teksten.map((tekst) => el("p", {}, tekst)),
    [
      { tekst: "Annuleren", klasse: "", waarde: "nee" },
      { tekst: jaTekst, klasse: "primair", waarde: "ja" },
    ],
  );
  return keuze === "ja";
}

export async function meld(titel: string, teksten: string[]): Promise<void> {
  await kies(
    titel,
    teksten.map((tekst) => el("p", {}, tekst)),
    [{ tekst: "OK", klasse: "primair", waarde: "ok" }],
  );
}

/** Shows an error; `titel` says what did not happen, e.g. "Instellingen niet opgeslagen". */
export function toonFout(titel: string, fout: unknown): Promise<void> {
  return meld(titel, [foutMelding(fout)]);
}

/**
 * Dialog with form fields. `opslaan` shows its own errors and returns true when the
 * dialog may close. Resolves with true when saved, false when cancelled.
 */
export function formulierDialoog(
  titel: string,
  velden: Node[],
  opslaanTekst: string,
  opslaan: (formulier: HTMLFormElement) => Promise<boolean>,
): Promise<boolean> {
  return new Promise((resolve) => {
    const kop = el("h2", { id: nieuwId("dialoogtitel") }, titel);
    const dialoog = el("dialog", { "aria-labelledby": kop.id });
    const opslaanKnop = el("button", { type: "submit", class: "primair" }, opslaanTekst);
    const annuleren = el("button", { type: "button" }, "Annuleren");
    const formulier = el(
      "form",
      { class: "dialoogformulier" },
      ...velden,
      el("div", { class: "knoppen" }, annuleren, opslaanKnop),
    );
    const sluit = (opgeslagen: boolean): void => {
      dialoog.close();
      dialoog.remove();
      resolve(opgeslagen);
    };
    annuleren.addEventListener("click", () => sluit(false));
    dialoog.addEventListener("cancel", (gebeurtenis) => {
      gebeurtenis.preventDefault();
      sluit(false);
    });
    formulier.addEventListener("submit", (gebeurtenis) => {
      gebeurtenis.preventDefault();
      opslaanKnop.disabled = true;
      void opslaan(formulier)
        .then((klaar) => {
          if (klaar) {
            sluit(true);
          }
        })
        .finally(() => {
          opslaanKnop.disabled = false;
        });
    });
    dialoog.append(kop, formulier);
    document.body.append(dialoog);
    dialoog.showModal();
  });
}
