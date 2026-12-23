// Typed wrappers around the Rust commands. All logic lives in Rust.

import { invoke } from "@tauri-apps/api/core";

export function databasePad(): Promise<string> {
  return invoke<string>("database_pad");
}
