//! Core of Uurtje Factuurtje: all calculation, validation, numbering, storage and pdf
//! generation. The Tauri shell only forwards commands to this crate.

pub mod datum;
pub mod db;
pub mod facturen;
pub mod fout;
pub mod geld;
pub mod instellingen;
pub mod klanten;
pub mod kosten;
pub mod moneybird;
pub mod omzet;
pub mod pagina;
pub mod pdf;
pub mod resultaat;
pub mod weergave;

pub use fout::Fout;
pub use rusqlite::Connection;
