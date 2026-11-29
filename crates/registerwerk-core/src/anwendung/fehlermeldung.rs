//! Fehler für die Oberfläche: Code und Text (v0.1.7, Review A6-79373daf).
//!
//! Bis v0.1.6 kam jeder Fehler als Text an, und die Oberfläche suchte darin
//! nach Wörtern wie „läuft“ oder „gibt es schon“. Jetzt trägt er einen Code,
//! den Namen der Variante von [`Fehler`]. Entschieden wird nach dem Code, der
//! Text ist nur für Kim.

use serde::Serialize;

use crate::lesefehler::Lesefehler;
use crate::Fehler;

/// Code für Fehler ohne eigene Variante, etwa aus Tauri oder dem System.
pub const ALLGEMEIN: &str = "Allgemein";

/// Ein Fehler, wie ihn die Oberfläche bekommt.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Fehlermeldung {
    pub code: String,
    pub meldung: String,
}

impl Fehlermeldung {
    /// Fehler ohne eigene Variante.
    pub fn allgemein(meldung: impl Into<String>) -> Self {
        Fehlermeldung { code: ALLGEMEIN.into(), meldung: meldung.into() }
    }
}

impl std::fmt::Display for Fehlermeldung {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(&self.meldung)
    }
}

impl From<Fehler> for Fehlermeldung {
    fn from(f: Fehler) -> Self {
        Fehlermeldung { code: f.code().into(), meldung: f.to_string() }
    }
}

impl From<String> for Fehlermeldung {
    fn from(meldung: String) -> Self {
        Self::allgemein(meldung)
    }
}

impl From<&str> for Fehlermeldung {
    fn from(meldung: &str) -> Self {
        Self::allgemein(meldung)
    }
}

impl From<std::io::Error> for Fehlermeldung {
    fn from(e: std::io::Error) -> Self {
        Fehler::from(e).into()
    }
}

impl From<Lesefehler> for Fehlermeldung {
    fn from(f: Lesefehler) -> Self {
        Self::allgemein(f.meldung)
    }
}

/// Ergebnis eines Befehls für die Oberfläche.
pub type Antwort<T> = Result<T, Fehlermeldung>;

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn code_ist_der_name_der_variante() {
        let m = Fehlermeldung::from(Fehler::VorgangLaeuft);
        assert_eq!((m.code.as_str(), m.meldung.as_str()), ("VorgangLaeuft", "Es läuft bereits ein Vorgang."));
        let m = Fehlermeldung::from(Fehler::AstVergeben("Dropbox".into()));
        assert_eq!(m.code, "AstVergeben");
        assert_eq!(m.to_string(), "Einen Ast \"Dropbox\" gibt es schon. Bitte einen anderen Namen wählen.");
    }

    #[test]
    fn text_und_fremde_fehler_sind_allgemein() {
        assert_eq!(Fehlermeldung::from("x").code, ALLGEMEIN);
        assert_eq!(Fehlermeldung::from(String::from("x")).code, ALLGEMEIN);
        assert_eq!(Fehlermeldung::from(Lesefehler::abgebrochen()).meldung, "abgebrochen");
        let io = std::io::Error::new(std::io::ErrorKind::NotFound, "weg");
        assert_eq!(Fehlermeldung::from(io).code, "EinAusgabe");
    }

    #[test]
    fn als_json() {
        let json = serde_json::to_string(&Fehlermeldung::from(Fehler::PruefungAngehalten)).unwrap();
        assert_eq!(json, r#"{"code":"PruefungAngehalten","meldung":"Prüfung angehalten."}"#);
    }

    /// Jede Variante hat einen eigenen Code, gleich ihrem Namen.
    #[test]
    fn codes_sind_eindeutig_und_gleich_dem_namen() {
        let alle = [
            Fehler::Konfiguration(String::new()),
            Fehler::EinAusgabe(std::io::Error::other("x")),
            Fehler::Datenbank(rusqlite::Error::InvalidQuery),
            Fehler::Pdf(String::new()),
            Fehler::SchluesselFehlt,
            Fehler::SchluesselFalsch,
            Fehler::Unverschluesselt(String::new()),
            Fehler::SchluesselUngueltig(String::new()),
            Fehler::VorgangLaeuft,
            Fehler::VorgangLaeuftAbwarten,
            Fehler::PruefungDauert,
            Fehler::OrdnerFehlt(Default::default()),
            Fehler::DateiFehlt(Default::default()),
            Fehler::AstFehlt(String::new()),
            Fehler::PfadUnzulaessig(String::new()),
            Fehler::NichtImRegister,
            Fehler::KeinOrdner,
            Fehler::Schluesselbund(String::new()),
            Fehler::AstNameUngueltig(String::new()),
            Fehler::AstVergeben(String::new()),
            Fehler::PruefungAngehalten,
            Fehler::BestaetigungFalsch,
            Fehler::KeinRegister,
        ];
        let mut codes: Vec<&str> = alle.iter().map(Fehler::code).collect();
        for (f, code) in alle.iter().zip(&codes) {
            let name = format!("{f:?}");
            assert!(name.starts_with(code), "{name} hat Code {code}");
        }
        codes.sort();
        codes.dedup();
        assert_eq!(codes.len(), alle.len());
    }
}
