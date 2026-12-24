// Entry point: navigation between the screens and the global error display.

import { toonFout } from "./dialoog";
import { vind } from "./dom";
import type { Navigatie } from "./navigatie";
import { toonFactuur } from "./schermen/factuur";
import { toonFacturen } from "./schermen/facturen";
import { toonInstellingen } from "./schermen/instellingen";
import { toonKlanten } from "./schermen/klanten";
import { toonKosten } from "./schermen/kosten";
import { toonResultaat } from "./schermen/resultaat";

type Onderdeel = "facturen" | "klanten" | "kosten" | "resultaat" | "instellingen";

const inhoud = vind("inhoud", HTMLElement);
const menu = vind("navigatie", HTMLElement);

// Errors no screen handles itself are shown to the user, never swallowed.
window.addEventListener("unhandledrejection", (gebeurtenis) => {
  gebeurtenis.preventDefault();
  void toonFout("Dat lukte niet", gebeurtenis.reason);
});

const altijd = async (): Promise<boolean> => true;
let magVerlaten = altijd;

/** Leaves the current screen (if allowed) and shows another. */
async function ga(onderdeel: Onderdeel, toon: () => Promise<void>): Promise<void> {
  if (!(await magVerlaten())) {
    return;
  }
  magVerlaten = altijd;
  for (const knop of menu.querySelectorAll<HTMLButtonElement>("button")) {
    knop.setAttribute("aria-current", String(knop.dataset["scherm"] === onderdeel));
  }
  await toon();
  inhoud.scrollTop = 0;
}

const nav: Navigatie = {
  facturen: () => void ga("facturen", () => toonFacturen(inhoud, nav)),
  factuur: (id, melding) => void ga("facturen", () => toonFactuur(inhoud, nav, id, melding ?? "")),
  instellingen: () => void ga("instellingen", () => toonInstellingen(inhoud, nav)),
  bewaakVerlaten: (controle) => {
    magVerlaten = controle;
  },
};

function isOnderdeel(waarde: string | undefined): waarde is Onderdeel {
  return (
    waarde === "facturen" ||
    waarde === "klanten" ||
    waarde === "kosten" ||
    waarde === "resultaat" ||
    waarde === "instellingen"
  );
}

menu.addEventListener("click", (gebeurtenis) => {
  const onderdeel = (gebeurtenis.target as Element).closest("button")?.dataset["scherm"];
  if (!isOnderdeel(onderdeel)) {
    return;
  }
  switch (onderdeel) {
    case "facturen":
      nav.facturen();
      break;
    case "klanten":
      void ga("klanten", () => toonKlanten(inhoud));
      break;
    case "kosten":
      void ga("kosten", () => toonKosten(inhoud));
      break;
    case "resultaat":
      void ga("resultaat", () => toonResultaat(inhoud));
      break;
    case "instellingen":
      nav.instellingen();
      break;
  }
});

nav.facturen();
