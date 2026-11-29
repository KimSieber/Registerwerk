//! Fehler der Leser (v0.1.7, Review A6-79373daf).
//!
//! Bis v0.1.6 meldeten die Leser Fehler als Text, und Aufrufer entschieden
//! nach Wörtern darin, wie es weitergeht: „verschlüsselt“, „zu groß“,
//! „abgebrochen“. Jetzt trägt jeder Fehler seine [`Art`]. Der Text bleibt,
//! wie er war: Er steht im Register und in der Oberfläche.
//!
//! Text wandelt sich in einen [`Lesefehler`] der Art [`Art::Unlesbar`] und
//! zurück. So können Hilfsfunktionen bei Text bleiben, solange die Art
//! nichts entscheidet.

use std::fmt;

/// Was für ein Fehler es ist. Entscheidet über das weitere Vorgehen, etwa
/// ob der grobe Rückfall läuft.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Art {
    /// beschädigt, unbekannter Aufbau oder ein anderer Lesefehler
    Unlesbar,
    /// mit Kennwort geschützt: Ein Rückfall liefert nur Zufallszeichen
    Verschluesselt,
    /// Format oder Fassung wird bewusst nicht gelesen
    NichtUnterstuetzt,
    /// über einer Grenze für Datei oder entpackten Inhalt (v0.1.5)
    ZuGross,
    /// auf Wunsch angehalten
    Abgebrochen,
}

/// Fehler eines Lesers: Art und Text.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Lesefehler {
    pub art: Art,
    pub meldung: String,
}

/// Text eines Fehlers der Art [`Art::Abgebrochen`].
pub const ABGEBROCHEN: &str = "abgebrochen";

impl Lesefehler {
    pub fn neu(art: Art, meldung: impl Into<String>) -> Self {
        Lesefehler { art, meldung: meldung.into() }
    }

    pub fn verschluesselt(meldung: impl Into<String>) -> Self {
        Self::neu(Art::Verschluesselt, meldung)
    }

    pub fn nicht_unterstuetzt(meldung: impl Into<String>) -> Self {
        Self::neu(Art::NichtUnterstuetzt, meldung)
    }

    /// Text beginnt wie bisher mit „zu groß“.
    pub fn zu_gross(meldung: impl fmt::Display) -> Self {
        Self::neu(Art::ZuGross, format!("zu groß: {meldung}"))
    }

    pub fn abgebrochen() -> Self {
        Self::neu(Art::Abgebrochen, ABGEBROCHEN)
    }

    pub fn ist(&self, art: Art) -> bool {
        self.art == art
    }
}

impl fmt::Display for Lesefehler {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.meldung)
    }
}

impl std::error::Error for Lesefehler {}

impl From<String> for Lesefehler {
    fn from(meldung: String) -> Self {
        Self::neu(Art::Unlesbar, meldung)
    }
}

impl From<&str> for Lesefehler {
    fn from(meldung: &str) -> Self {
        Self::neu(Art::Unlesbar, meldung)
    }
}

impl From<Lesefehler> for String {
    fn from(f: Lesefehler) -> Self {
        f.meldung
    }
}

/// Ergebnis eines Lesers.
pub type Gelesen<T> = Result<T, Lesefehler>;

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn text_und_art() {
        let f = Lesefehler::zu_gross("Datei hat mehr als 256 MB");
        assert_eq!((f.art, f.to_string().as_str()), (Art::ZuGross, "zu groß: Datei hat mehr als 256 MB"));
        assert!(Lesefehler::verschluesselt("x").ist(Art::Verschluesselt));
        assert!(Lesefehler::nicht_unterstuetzt("x").ist(Art::NichtUnterstuetzt));
        assert_eq!(Lesefehler::abgebrochen().meldung, ABGEBROCHEN);
    }

    #[test]
    fn wandelt_sich_in_text_und_zurueck() {
        let f: Lesefehler = "kaputt".into();
        assert_eq!(f.art, Art::Unlesbar);
        let f: Lesefehler = String::from("kaputt").into();
        assert_eq!(String::from(f), "kaputt");
        // Über `?` aus einer Funktion mit Text
        fn innen() -> Result<(), String> {
            Err("innen".into())
        }
        fn aussen() -> Gelesen<()> {
            innen()?;
            Ok(())
        }
        assert_eq!(aussen().unwrap_err(), Lesefehler::neu(Art::Unlesbar, "innen"));
    }
}
