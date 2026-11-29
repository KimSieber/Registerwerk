//! Öffnen und Zeigen im System (Finder, Explorer, xdg-open).

use registerwerk_core::anwendung::fehlermeldung::Antwort;

/// Öffnet eine Datei mit dem Standardprogramm des Systems oder zeigt sie im
/// Dateimanager. Eine "nur online"-Datei lädt der Cloud-Client dabei.
pub(crate) fn im_system(pfad: &std::path::Path, zeigen: bool) -> Antwort<()> {
    use std::process::Command;
    #[cfg(target_os = "macos")]
    let mut befehl = {
        let mut b = Command::new("open");
        if zeigen {
            b.arg("-R");
        }
        b.arg(pfad);
        b
    };
    #[cfg(target_os = "windows")]
    let mut befehl = {
        let mut b = Command::new("explorer");
        if zeigen {
            b.arg(format!("/select,{}", pfad.display()));
        } else {
            b.arg(pfad);
        }
        b
    };
    #[cfg(all(unix, not(target_os = "macos")))]
    let mut befehl = {
        let mut b = Command::new("xdg-open");
        b.arg(if zeigen { pfad.parent().unwrap_or(pfad) } else { pfad });
        b
    };
    befehl.spawn().map(|_| ()).map_err(|e| format!("Öffnen: {e}").into())
}
