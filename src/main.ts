// Entry point: navigation between the three screens.

import { databasePad } from "./api";
import { el, vind } from "./dom";

type Scherm = "facturen" | "klanten" | "instellingen";

const inhoud = vind("inhoud", HTMLElement);
const navigatie = vind("navigatie", HTMLElement);

async function toon(scherm: Scherm): Promise<void> {
  for (const knop of navigatie.querySelectorAll<HTMLButtonElement>("button")) {
    knop.setAttribute("aria-current", String(knop.dataset["scherm"] === scherm));
  }
  switch (scherm) {
    case "facturen":
      inhoud.replaceChildren(el("h1", {}, "Facturen"));
      break;
    case "klanten":
      inhoud.replaceChildren(el("h1", {}, "Klanten"));
      break;
    case "instellingen":
      inhoud.replaceChildren(
        el("h1", {}, "Instellingen"),
        el("p", {}, "Gegevensbestand: ", el("code", {}, await databasePad())),
      );
      break;
  }
}

function isScherm(waarde: string | undefined): waarde is Scherm {
  return waarde === "facturen" || waarde === "klanten" || waarde === "instellingen";
}

navigatie.addEventListener("click", (gebeurtenis) => {
  const knop = (gebeurtenis.target as Element).closest("button");
  const scherm = knop?.dataset["scherm"];
  if (isScherm(scherm)) {
    void toon(scherm);
  }
});

void toon("facturen");
