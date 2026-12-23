// Navigation between screens, implemented in main.ts and passed to each screen.

export interface Navigatie {
  facturen(): void;
  /** Opens an invoice, or a new one when `id` is null. */
  factuur(id: number | null): void;
  /** Registers a check that runs before the current screen is left. */
  bewaakVerlaten(magVerlaten: () => Promise<boolean>): void;
}
