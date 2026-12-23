//! Core of Uurtje Factuurtje: all calculation, validation, numbering, storage and pdf
//! generation. The Tauri shell only forwards commands to this crate.

pub mod db;
pub mod fout;

pub use fout::Fout;
pub use rusqlite::Connection;
