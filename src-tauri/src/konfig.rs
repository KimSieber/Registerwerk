//! Konfiguration dieses Geräts und Orte zur Laufzeit (über
//! `registerwerk_core::orte`): Konfigurationsdatei, PDFium, Sprachdaten,
//! `onlineonly`,
//! Register-Ordner, Schlüssel aus dem Schlüsselbund.

use std::path::PathBuf;

use registerwerk_core::{Konfiguration, Regeln};
use registerwerk_core::anwendung::fehlermeldung::{Antwort, Fehlermeldung};
use registerwerk_core::anwendung::konfig;
use registerwerk_core::orte::{self, Betrieb};
use tauri::{AppHandle, Manager};

use crate::schluesselbund;
use crate::zustand::leser_zuruecksetzen;

/// Läuft das Programm über `tauri dev` (Entwicklung) oder als gebautes
/// Programm? Nur in der Entwicklung sucht es im Projektordner und liest
/// Umgebungsvariablen (v0.1.6, `registerwerk_core::orte`). `tauri build`
/// schaltet das Feature `custom-protocol` ein, dann ist `is_dev()` falsch.
pub(crate) fn betrieb() -> Betrieb {
    let programm = std::env::current_exe().ok();
    let arbeitsordner = std::env::current_dir().ok();
    Betrieb::bestimmen(tauri::is_dev(), programm.as_deref(), arbeitsordner.as_deref())
}

/// Umgebungsvariable als Pfad. Gelesen wird sie nur in der Entwicklung.
pub(crate) fn umgebung(name: &str) -> Option<PathBuf> {
    std::env::var_os(name).map(PathBuf::from)
}

/// Konfiguration dieses Geräts (`orte::konfiguration`). Im gebauten
/// Programm nur im Konfigurationsordner der Anwendung.
pub(crate) fn konfig_pfad(app: &AppHandle) -> Option<PathBuf> {
    let ordner = app.path().app_config_dir().ok();
    orte::konfiguration(&betrieb(), &umgebung, ordner.as_deref())
}

/// Name dieses Geräts, wie ihn das System nennt.
pub(crate) fn geraetename() -> String {
    use std::process::Command;
    let aus = |programm: &str, args: &[&str]| {
        Command::new(programm)
            .args(args)
            .output()
            .ok()
            .map(|a| String::from_utf8_lossy(&a.stdout).trim().to_string())
            .filter(|s| !s.is_empty())
    };
    let name = if cfg!(target_os = "macos") { aus("scutil", &["--get", "ComputerName"]) } else { None };
    name.or_else(|| std::env::var("COMPUTERNAME").ok().filter(|s| !s.is_empty()))
        .or_else(|| aus("hostname", &[]))
        .unwrap_or_else(|| "Gerät".into())
}

/// Was die Hülle über das Gerät weiß, für `anwendung::konfig`.
pub(crate) fn umgebung_von(app: &AppHandle) -> konfig::Umgebung<'static> {
    konfig::Umgebung {
        datei: konfig_pfad(app),
        konfig_ordner: app.path().app_config_dir().ok(),
        daten_ordner: app.path().app_data_dir().ok(),
        geraetename: &geraetename,
        schluessel_laden: &schluessel_laden,
    }
}

/// Lädt die Konfiguration dieses Geräts (`anwendung::konfig::laden`).
/// Nach der einmaligen Umstellung auf Äste öffnet die Suche das Register neu.
pub(crate) fn konfig_laden(app: &AppHandle) -> Antwort<(PathBuf, Konfiguration)> {
    let geladen = konfig::laden(&umgebung_von(app)).map_err(Fehlermeldung::from)?;
    if geladen.umgestellt {
        leser_zuruecksetzen(app);
    }
    Ok((geladen.datei, geladen.konfig))
}

/// Ändert die Konfiguration dieses Geräts und schreibt sie.
pub(crate) fn konfig_aendern<T>(
    app: &AppHandle,
    aenderung: impl FnOnce(&mut Konfiguration) -> registerwerk_core::Ergebnis<T>,
) -> Antwort<T> {
    let (geladen, ergebnis) = konfig::aendern(&umgebung_von(app), aenderung).map_err(Fehlermeldung::from)?;
    if geladen.umgestellt {
        leser_zuruecksetzen(app);
    }
    Ok(ergebnis)
}

/// Ordner mit der PDFium-Bibliothek (`orte::pdfium`). Im gebauten Programm
/// nur `pdfium` in den Ressourcen des Pakets.
pub(crate) fn pdfium_ordner(app: &AppHandle) -> Option<PathBuf> {
    let ressourcen = app.path().resource_dir().ok();
    orte::pdfium(&betrieb(), &umgebung, ressourcen.as_deref())
}

/// Wie `pdfium_ordner`, fehlt die Bibliothek, mit Hinweis für die Oberfläche.
pub(crate) fn pdfium_noetig(app: &AppHandle) -> Antwort<PathBuf> {
    pdfium_ordner(app).ok_or_else(|| orte::pdfium_fehlt(&betrieb()).into())
}

/// Ordner mit den Sprachdaten (`orte::tessdata`). Im gebauten Programm nur
/// `tessdata/<Satz>` in den Ressourcen des Pakets.
pub(crate) fn tessdata_ordner(app: &AppHandle) -> Option<PathBuf> {
    let ressourcen = app.path().resource_dir().ok();
    orte::tessdata(&betrieb(), &umgebung, ressourcen.as_deref())
}

/// Wie `tessdata_ordner`, fehlen die Sprachdaten, mit Hinweis für die Oberfläche.
pub(crate) fn tessdata_noetig(app: &AppHandle) -> Antwort<PathBuf> {
    tessdata_ordner(app).ok_or_else(|| orte::tessdata_fehlt(&betrieb()).into())
}

/// Das Werkzeug `onlineonly` neben dem Programm (`orte::onlineonly`, v0.2.0),
/// fehlt es, der Hinweis für die Oberfläche.
pub(crate) fn onlineonly() -> Result<PathBuf, String> {
    let programm = std::env::current_exe().ok();
    orte::onlineonly(programm.as_deref()).ok_or_else(|| orte::onlineonly_fehlt(&betrieb()))
}

pub(crate) fn register_ordner(app: &AppHandle, konfig: &Konfiguration) -> Antwort<PathBuf> {
    konfig::register_ordner(&umgebung_von(app), konfig).map_err(Fehlermeldung::from)
}

/// Holt den Schlüssel des Registers einmal aus dem Schlüsselbund und
/// hinterlegt ihn im Kern (v0.1.0). Ohne Eintrag geschieht nichts, dann
/// bleiben verschlüsselte Dateien unlesbar, bis Kim den Schlüssel eingibt.
pub(crate) fn schluessel_laden(ordner: &std::path::Path) {
    if let Err(f) = schluesselbund::SCHLUESSEL.laden(ordner) {
        eprintln!("Schlüsselbund: {f}");
    }
}

pub(crate) fn regeln_laden(konfig: &Konfiguration, ordner: &std::path::Path) -> Antwort<Regeln> {
    registerwerk_core::regeln_laden(konfig, ordner).map_err(Fehlermeldung::from)
}

/// Ordner für die Kopien des Probelaufs (`orte::probelauf`). Im gebauten
/// Programm im Datenordner der Anwendung.
pub(crate) fn probelauf_ordner(app: &AppHandle) -> Antwort<PathBuf> {
    let daten = app.path().app_data_dir().map_err(|e| e.to_string())?;
    Ok(orte::probelauf(&betrieb(), &daten))
}
