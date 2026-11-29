//! „Über Registerwerk“ (v0.1.9): Angaben für den Dialog, Ziele seiner
//! Verweise und der Eintrag im Programm-Menü von macOS.
//!
//! Webseite, E-Mail und Quelltext stehen nur hier. Die Oberfläche öffnet sie
//! über `ueber_oeffnen` mit einem festen Ziel, nie mit einer beliebigen
//! Adresse.

use registerwerk_core::anwendung::fehlermeldung::Antwort;
use serde::{Deserialize, Serialize};
use tauri::{AppHandle, Manager};

use crate::system::im_system;
use crate::zustand::blockierend;

/// Webseite zum Projekt.
pub(crate) const WEBSEITE: &str = "https://registerwerk.sieber-bw.de/";
/// Kontakt für Fragen, Fehler und Wünsche.
pub(crate) const EMAIL: &str = "Registerwerk@sieber-bw.de";
/// Quelltext auf GitHub.
pub(crate) const QUELLTEXT: &str = "https://github.com/KimSieber/Registerwerk";
/// Lizenz des Projekts (MIT), im Programm eingebettet.
const LIZENZ: &str = include_str!("../../LICENSE");
/// Lizenzhinweise der Fremdbibliotheken in den Ressourcen des Pakets
/// (`tools/lizenzen_erzeugen.sh`, `bundle.resources` in tauri.conf.json).
const HINWEISE: &str = "lizenzen/drittanbieter.html";

/// Id des Eintrags „Über Registerwerk“ im Programm-Menü von macOS.
#[cfg_attr(not(target_os = "macos"), allow(dead_code))]
pub(crate) const MENUE_UEBER: &str = "ueber";
/// Ereignis an die Oberfläche: Dialog „Über Registerwerk“ zeigen.
pub(crate) const EREIGNIS_UEBER: &str = "ueber-zeigen";

#[derive(Serialize, specta::Type)]
pub(crate) struct Ueber {
    pub(crate) version: &'static str,
    /// Copyright-Zeile aus der Lizenz, etwa „© 2026 Kim Sieber“.
    pub(crate) copyright: String,
    pub(crate) webseite: &'static str,
    pub(crate) email: &'static str,
    pub(crate) quelltext: &'static str,
    /// Vollständiger Text der MIT-Lizenz.
    pub(crate) lizenz: &'static str,
}

/// Ziele der Verweise im Dialog.
#[derive(Deserialize, specta::Type, Clone, Copy)]
#[serde(rename_all = "snake_case")]
pub(crate) enum UeberZiel {
    Webseite,
    Email,
    Quelltext,
    // Lizenzhinweise der Fremdbibliotheken, im Browser
    Lizenzhinweise,
}

/// Macht aus „Copyright (c) 2026 Kim Sieber“ in der Lizenz „© 2026 Kim Sieber“.
fn copyright(lizenz: &str) -> String {
    lizenz
        .lines()
        .map(str::trim)
        .find_map(|z| z.strip_prefix("Copyright"))
        .map(|rest| {
            let rest = rest.trim_start();
            let rest = rest.strip_prefix("(c)").or_else(|| rest.strip_prefix("(C)")).unwrap_or(rest);
            format!("© {}", rest.trim())
        })
        .unwrap_or_default()
}

/// Adresse für eine Mail an den Kontakt, mit Programm und Version im Betreff.
fn mail_adresse(version: &str) -> String {
    format!("mailto:{EMAIL}?subject=Registerwerk%20{version}")
}

/// Angaben für den Dialog „Über Registerwerk“.
#[tauri::command]
#[specta::specta]
pub(crate) fn ueber_info() -> Ueber {
    Ueber {
        version: env!("CARGO_PKG_VERSION"),
        copyright: copyright(LIZENZ),
        webseite: WEBSEITE,
        email: EMAIL,
        quelltext: QUELLTEXT,
        lizenz: LIZENZ,
    }
}

/// Öffnet ein Ziel des Dialogs im Browser bzw. im Mail-Programm des Systems.
#[tauri::command]
#[specta::specta]
pub(crate) async fn ueber_oeffnen(app: AppHandle, ziel: UeberZiel) -> Antwort<()> {
    let adresse = match ziel {
        UeberZiel::Webseite => WEBSEITE.to_string(),
        UeberZiel::Email => mail_adresse(env!("CARGO_PKG_VERSION")),
        UeberZiel::Quelltext => QUELLTEXT.to_string(),
        UeberZiel::Lizenzhinweise => {
            let datei = app
                .path()
                .resource_dir()
                .map(|r| r.join(HINWEISE))
                .map_err(|e| format!("Lizenzhinweise: {e}"))?;
            if !datei.is_file() {
                return Err(format!("Die Lizenzhinweise fehlen im Programm: {}", datei.display()).into());
            }
            datei.display().to_string()
        }
    };
    blockierend(move || im_system(std::path::Path::new(&adresse), false)).await
}

/// Menü von macOS: wie das Standardmenü von Tauri, nur führt „Über
/// Registerwerk“ zum eigenen Dialog statt zum knappen Fenster des Systems.
#[cfg(target_os = "macos")]
pub(crate) fn menue(app: &AppHandle) -> tauri::Result<tauri::menu::Menu<tauri::Wry>> {
    use tauri::menu::{Menu, MenuItem};
    let menue = Menu::default(app)?;
    let eintraege = menue.items()?;
    if let Some(programm) = eintraege.first().and_then(|e| e.as_submenu()) {
        programm.remove_at(0)?;
        let ueber = MenuItem::with_id(app, MENUE_UEBER, "Über Registerwerk", true, None::<&str>)?;
        programm.insert(&ueber, 0)?;
    }
    Ok(menue)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn copyright_aus_der_lizenz() {
        assert_eq!(copyright(LIZENZ), "© 2026 Kim Sieber");
        assert_eq!(copyright("MIT\n\n  Copyright (C) 2025 A. B.\n"), "© 2025 A. B.");
        assert_eq!(copyright("Copyright 2024 X"), "© 2024 X");
        assert_eq!(copyright("ohne"), "");
    }

    #[test]
    fn lizenz_ist_mit() {
        assert!(LIZENZ.starts_with("MIT License"));
    }

    #[test]
    fn mail_mit_version_im_betreff() {
        assert_eq!(mail_adresse("0.1.9"), "mailto:Registerwerk@sieber-bw.de?subject=Registerwerk%200.1.9");
    }
}
