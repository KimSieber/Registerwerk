//! Was eine Oberfläche über dem Kern braucht (v0.1.7).
//!
//! Bis v0.1.6 stand das in der Tauri-Hülle (`src-tauri/src/main.rs`) und
//! hatte keine Tests. Hier liegt es ohne Tauri-Typen: heute für die
//! Tauri-Anwendung, später auch für eine Web-Oberfläche (Konzept,
//! Abschnitt 4). Die Hülle reicht nur noch Aufrufe durch.

pub mod baum;
pub mod belegung;
pub mod drossel;
pub mod fehlermeldung;
pub mod kennzahlen;
pub mod konfig;
pub mod ordner;
pub mod pfade;
pub mod register_wahl;
pub mod schluessel;

pub use belegung::{Beleg, Belegung};
pub use drossel::Drossel;
