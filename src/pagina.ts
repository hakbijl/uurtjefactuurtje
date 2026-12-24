// Links to fixed web pages. The addresses live in Rust, so the interface can only
// ask for one of these pages and needs no permission to open links.

import { api, type Pagina, type Verwijzing } from "./api";
import { toonFout } from "./dialoog";
import { type Kind, el } from "./dom";

/**
 * Link that opens `pagina` in the default browser. A real link, so it wraps with the
 * text around it; the page itself never navigates.
 */
export function paginaLink(tekst: string, pagina: Pagina): HTMLAnchorElement {
  const link = el("a", { href: "#" }, tekst);
  link.addEventListener("click", (gebeurtenis) => {
    gebeurtenis.preventDefault();
    api.openPagina(pagina).catch((fout: unknown) => toonFout("Pagina niet geopend", fout));
  });
  return link;
}

/** `tekst` with the part named by `link` shown as a link; plain text without one. */
export function metLink(tekst: string, link: Verwijzing | null): Kind {
  const begin = link === null ? -1 : tekst.indexOf(link.tekst);
  if (link === null || begin < 0) {
    return tekst;
  }
  const eind = begin + link.tekst.length;
  const deel = document.createElement("span");
  deel.append(tekst.slice(0, begin), paginaLink(link.tekst, link.pagina), tekst.slice(eind));
  return deel;
}
