//! Kern von Registerwerk.
//!
//! Enthält alles, was keine Oberfläche braucht: Konfiguration, Durchlauf des
//! Dateibaums, Lesen der PDFs, Vorschauen, OCR und das Register (SQLite). Die Tauri-Anwendung ist nur eine Hülle
//! darüber. Der lesende Teil soll sich später für eine Web-Oberfläche
//! wiederverwenden lassen (Konzept, Abschnitt 4).

pub mod ablauf;
pub mod anwendung;
pub mod altoffice;
pub mod bild;
pub mod biff;
pub mod dateibaum;
pub mod datum;
pub mod dokumente;
pub mod formate;
pub mod guete;
pub mod inhalte;
pub mod konfiguration;
pub mod lesefehler;
pub mod ole;
pub mod orte;
pub mod ocr;
pub mod pdf;
pub mod pruefstand;
pub mod regeln;
pub mod register;
pub mod scheiben;
pub mod suche;
pub mod vorschau;
pub mod textbild;
pub mod textebene;
pub mod textformate;
#[cfg(test)]
pub(crate) mod testumgebung;
pub mod verschluesselung;
pub mod vorschauen;
pub mod woerter;

use std::path::Path;

use lesefehler::Lesefehler;
use std::sync::atomic::AtomicBool;

pub use ablauf::{AblaufErgebnis, Delta, DeltaDatei, DeltaUebersicht, Meldung, Schritt};
pub use inhalte::{Fortschritt, InhaltErgebnis};
pub use konfiguration::Konfiguration;
pub use ocr::{OcrErgebnis, OcrStand, SeitenText};
pub use dateibaum::{OrdnerEintrag, OrdnerPruefung};
pub use regeln::{Regeln, Stufe};
pub use register::{LaufErgebnis, OnlineOrdner, OrdnerBestand, Register, RegisterStand};
pub use scheiben::{AufteilErgebnis, DateiVorschau, VorschauStand};
pub use suche::{Anfrage, Bereich, DateiDetails, SuchErgebnis, SucheAngaben, SucheAufbau, Treffer, Zaehler};
pub use textebene::{TextebeneErgebnis, TextebeneStand};
pub use verschluesselung::{Schluessel, UmstellErgebnis, VerschluesselungStand};
pub use vorschauen::{Messung, VorschauErgebnis};

/// Fehler des Kerns.
#[derive(Debug, thiserror::Error)]
pub enum Fehler {
    #[error("Konfiguration: {0}")]
    Konfiguration(String),
    #[error("Dateizugriff: {0}")]
    EinAusgabe(#[from] std::io::Error),
    #[error("Register: {0}")]
    Datenbank(#[from] rusqlite::Error),
    #[error("{0}")]
    Pdf(String),
    /// Das Register ist verschlüsselt, für seinen Ordner ist kein Schlüssel hinterlegt (v0.1.0).
    #[error("Das Register ist verschlüsselt. Auf diesem Gerät ist noch kein Schlüssel hinterlegt.")]
    SchluesselFehlt,
    #[error("Der Schlüssel passt nicht zum Register.")]
    SchluesselFalsch,
    /// Eine Datei des Registers ist unverschlüsselt, obwohl auf diesem Gerät
    /// ein Schlüssel hinterlegt ist (v0.1.4).
    #[error("{0} ist nicht verschlüsselt, obwohl auf diesem Gerät ein Schlüssel für das Register hinterlegt ist.")]
    Unverschluesselt(String),
    #[error("Schlüssel ungültig: {0}")]
    SchluesselUngueltig(String),
    /// Ein anderer Vorgang hält das Register belegt (v0.1.7, bis dahin Text der Hülle).
    #[error("Es läuft bereits ein Vorgang.")]
    VorgangLaeuft,
    /// Wie `VorgangLaeuft`, für Schritte, die nur warten müssen.
    #[error("Es läuft gerade ein Vorgang. Bitte erst abwarten.")]
    VorgangLaeuftAbwarten,
    #[error("Die Prüfung des Dateibaums dauert ungewöhnlich lange. Bitte später erneut versuchen.")]
    PruefungDauert,
    #[error("Ordner nicht gefunden: {}", .0.display())]
    OrdnerFehlt(std::path::PathBuf),
    #[error("Datei nicht gefunden: {}", .0.display())]
    DateiFehlt(std::path::PathBuf),
    /// Den Ast eines Pfads aus dem Register gibt es auf diesem Gerät nicht.
    #[error("Das Original liegt auf diesem Gerät nicht vor: Den Ast „{0}“ gibt es hier nicht.")]
    AstFehlt(String),
    /// Ein Pfad aus dem Register führt aus seinem Ast hinaus (v0.1.7).
    #[error("Der Pfad „{0}“ führt aus seinem Ast hinaus und wird nicht geöffnet.")]
    PfadUnzulaessig(String),
    #[error("Die Datei steht nicht mehr im Register.")]
    NichtImRegister,
    #[error("Kein Ordner angegeben.")]
    KeinOrdner,
    /// Fehler des Schlüsselbunds des Systems, Text der Hülle.
    #[error("{0}")]
    Schluesselbund(String),
    /// Name eines Astes leer, `.`, `..` oder mit Trenner (v0.1.7, bis dahin `Konfiguration`).
    #[error("\"{0}\" ist kein gültiger Name für einen Ast")]
    AstNameUngueltig(String),
    /// Den Namen trägt schon ein Ast an einem anderen Ort (v0.1.7, bis dahin `Konfiguration`).
    #[error("Einen Ast \"{0}\" gibt es schon. Bitte einen anderen Namen wählen.")]
    AstVergeben(String),
    /// Die Prüfung des Dateibaums wurde angehalten (v0.1.7, bis dahin Text der Hülle).
    #[error("Prüfung angehalten.")]
    PruefungAngehalten,
    /// Zweite Eingabe des Schlüssels weicht vom hinterlegten ab (v0.1.7, bis dahin Text der Hülle).
    #[error("Die Bestätigung stimmt nicht mit dem hinterlegten Schlüssel überein.")]
    BestaetigungFalsch,
    /// Im Register-Ordner liegt noch kein Register (v0.1.7, bis dahin Text der Hülle).
    #[error("Noch kein Register vorhanden.")]
    KeinRegister,
}

/// Code eines Fehlers für die Oberfläche (v0.1.7): der Name der Variante
/// von [`Fehler`], dazu [`Fehlercode::Allgemein`] für Fehler ohne eigene
/// Variante. In TypeScript eine feste Liste von Texten: Ein falsch
/// geschriebener Code fällt schon beim Übersetzen der Oberfläche auf.
#[derive(Debug, Clone, Copy, PartialEq, Eq, serde::Serialize, specta::Type)]
pub enum Fehlercode {
    Konfiguration,
    EinAusgabe,
    Datenbank,
    Pdf,
    SchluesselFehlt,
    SchluesselFalsch,
    Unverschluesselt,
    SchluesselUngueltig,
    VorgangLaeuft,
    VorgangLaeuftAbwarten,
    PruefungDauert,
    OrdnerFehlt,
    DateiFehlt,
    AstFehlt,
    PfadUnzulaessig,
    NichtImRegister,
    KeinOrdner,
    Schluesselbund,
    AstNameUngueltig,
    AstVergeben,
    PruefungAngehalten,
    BestaetigungFalsch,
    KeinRegister,
    /// Fehler ohne eigene Variante, etwa aus Tauri oder dem System.
    Allgemein,
}

impl Fehler {
    /// Code des Fehlers für die Oberfläche. Die Oberfläche entscheidet nach
    /// dem Code, nie nach dem Text.
    pub fn code(&self) -> Fehlercode {
        match self {
            Fehler::Konfiguration(_) => Fehlercode::Konfiguration,
            Fehler::EinAusgabe(_) => Fehlercode::EinAusgabe,
            Fehler::Datenbank(_) => Fehlercode::Datenbank,
            Fehler::Pdf(_) => Fehlercode::Pdf,
            Fehler::SchluesselFehlt => Fehlercode::SchluesselFehlt,
            Fehler::SchluesselFalsch => Fehlercode::SchluesselFalsch,
            Fehler::Unverschluesselt(_) => Fehlercode::Unverschluesselt,
            Fehler::SchluesselUngueltig(_) => Fehlercode::SchluesselUngueltig,
            Fehler::VorgangLaeuft => Fehlercode::VorgangLaeuft,
            Fehler::VorgangLaeuftAbwarten => Fehlercode::VorgangLaeuftAbwarten,
            Fehler::PruefungDauert => Fehlercode::PruefungDauert,
            Fehler::OrdnerFehlt(_) => Fehlercode::OrdnerFehlt,
            Fehler::DateiFehlt(_) => Fehlercode::DateiFehlt,
            Fehler::AstFehlt(_) => Fehlercode::AstFehlt,
            Fehler::PfadUnzulaessig(_) => Fehlercode::PfadUnzulaessig,
            Fehler::NichtImRegister => Fehlercode::NichtImRegister,
            Fehler::KeinOrdner => Fehlercode::KeinOrdner,
            Fehler::Schluesselbund(_) => Fehlercode::Schluesselbund,
            Fehler::AstNameUngueltig(_) => Fehlercode::AstNameUngueltig,
            Fehler::AstVergeben(_) => Fehlercode::AstVergeben,
            Fehler::PruefungAngehalten => Fehlercode::PruefungAngehalten,
            Fehler::BestaetigungFalsch => Fehlercode::BestaetigungFalsch,
            Fehler::KeinRegister => Fehlercode::KeinRegister,
        }
    }
}

pub type Ergebnis<T> = Result<T, Fehler>;

/// Lädt die Ordnerregeln aus dem Register-Ordner. Gibt es dort noch keine
/// `regeln.toml`, entsteht sie aus der früheren Liste `verzeichnisse` der
/// Konfiguration (bis v0.0.6), jeder Ordner mit der Stufe Voll.
pub fn regeln_laden(konfig: &Konfiguration, register_ordner: &Path) -> Ergebnis<Regeln> {
    if let Some(regeln) = Regeln::laden(register_ordner)? {
        return Ok(regeln);
    }
    let regeln = match &konfig.alter_ast {
        Some(ast) => Regeln::voll(&konfig.verzeichnisse.iter().map(|v| format!("{ast}/{v}")).collect::<Vec<_>>()),
        None => Regeln::default(),
    };
    regeln.speichern(register_ordner)?;
    Ok(regeln)
}

/// Einmalige Umstellung auf Äste (v0.0.7). Bis dahin gab es einen
/// Cloud-Ordner, und Regeln und Register nannten ihre Pfade relativ dazu.
/// Der Cloud-Ordner ist jetzt ein Ast (`Konfiguration::alter_ast`): Jeder
/// Pfad in `regeln.toml` und im Register bekommt dessen Namen davor. Nichts
/// wird neu gelesen. Liefert, ob das Register umgestellt wurde.
///
/// Darf beliebig oft laufen: Die Regeln werden nur ergänzt, wo der Name
/// fehlt, das Register merkt sich die Umstellung.
pub fn umstellen_auf_aeste(konfig: &Konfiguration, register_ordner: &Path) -> Ergebnis<bool> {
    let Some(ast) = &konfig.alter_ast else { return Ok(false) };
    if !register_ordner.join(register::DATEINAME).is_file() {
        // Noch kein Register: Die Regeln entstehen in `regeln_laden` gleich
        // mit dem Namen des Astes.
        return Ok(false);
    }
    let mut register = Register::oeffnen(register_ordner)?;
    if register.merkmal("pfade_mit_ast")?.is_some() {
        return Ok(false);
    }
    if let Some(alt) = Regeln::laden(register_ordner)? {
        let mut neu = Regeln::default();
        for (ordner, stufe) in alt.eintraege() {
            let schon = ordner == ast || ordner.starts_with(&format!("{ast}/"));
            let pfad = if schon { ordner.to_string() } else { format!("{ast}/{ordner}") };
            neu.setzen(&pfad, Some(stufe))?;
        }
        neu.speichern(register_ordner)?;
    }
    register.pfade_voranstellen(ast)
}

/// Liest den Dateibaum der Ordner mit Regel und gleicht ihn mit dem Register
/// ab. Liest nur Metadaten, öffnet keine Datei und löst damit keinen Download
/// von "nur online"-Dateien aus.
///
/// Würde der Abgleich Einträge entfernen oder auf den Namen kürzen, ändert er
/// ohne `bestaetigt` nichts und liefert nur, was er entfernen würde
/// (`LaufErgebnis::probe`).
pub fn dateibaum_einlesen(
    konfig: &Konfiguration,
    regeln: &Regeln,
    register: &mut Register,
    bestaetigt: bool,
) -> Ergebnis<LaufErgebnis> {
    let durchlauf = dateibaum::durchlaufen(konfig, regeln);
    if !bestaetigt {
        let probe = register.abgleich_pruefen(&durchlauf)?;
        if probe.bestaetigung_noetig() {
            return Ok(probe);
        }
    }
    register.abgleichen(&durchlauf)
}

/// Prüft, was ansteht (v0.0.8): Dateibaum als Probe, dazu je Datei die
/// anstehenden Schritte. Das Register bleibt unverändert.
pub fn delta_pruefen(konfig: &Konfiguration, regeln: &Regeln, register: &mut Register) -> Ergebnis<Delta> {
    let durchlauf = dateibaum::durchlaufen(konfig, regeln);
    register.delta_pruefen(&durchlauf)
}

/// So lange wartet das Laden höchstens, ohne dass eine neue Datei aus der
/// Cloud ankommt. Danach geht es mit den vorhandenen weiter.
pub const LADEN_WARTEN: std::time::Duration = std::time::Duration::from_secs(120);

/// Delta-Lauf (v0.0.8): nimmt neue und geänderte Dateien auf, entfernt mit
/// `entfernen` alles Wegfallende außer `ausgeschlossen` (v0.1.1, vorher ein
/// eigener Schritt), lädt die "nur online"-Dateien der Auswahl und führt die
/// Auswahl durch Inhalte, Vorschauen, Texterkennung und Textebene. Zuletzt
/// stellt er alles, was Registerwerk auf diesem Gerät angefordert hat und
/// fertig ist, wieder auf "nur online" (v0.1.2: auch aus früheren Läufen). Die
/// Auswahl sind alle Dateien mit anstehendem Schritt außer `ausgeschlossen`
/// (Dateien und Ordner als Pfad im Register), mit `ohne_online` auch ohne
/// die "nur online"-Dateien. Mit `weiter` wird nicht länger auf die Cloud
/// gewartet. Angehalten wird nach dem laufenden Schritt der aktuellen Datei.
///
/// Seit v0.1.8 nimmt der Lauf mit `pruefung` den Durchlauf der Prüfung, die
/// Kim gesehen hat, statt den Dateibaum neu zu lesen. Die Dateien des Deltas
/// werden dabei einzeln nachgesehen ([`pruefstand::Pruefstand::nachsehen`]).
/// Ob die Prüfung noch gilt, entscheidet der Aufrufer vorher mit
/// [`pruefstand::Pruefstand::gilt`]. Ohne `pruefung` wird der Dateibaum gelesen,
/// angehalten endet der Lauf dann, bevor etwas geschrieben ist.
#[allow(clippy::too_many_arguments)]
pub fn verarbeiten(
    konfig: &Konfiguration,
    regeln: &Regeln,
    register: &mut Register,
    pdfium_ordner: &Path,
    tessdata: &Path,
    ausgeschlossen: &[String],
    ohne_online: bool,
    entfernen: bool,
    pruefung: Option<&pruefstand::Pruefstand>,
    mut melden: impl FnMut(&Meldung),
    weiter: &AtomicBool,
    abbrechen: &AtomicBool,
) -> Ergebnis<AblaufErgebnis> {
    use ablauf::Schritt as S;
    let start = std::time::Instant::now();
    let mut e = AblaufErgebnis::default();
    let als_meldung = |schritt: S| {
        move |f: &Fortschritt| Meldung { schritt, erledigt: f.erledigt, gesamt: f.gesamt, datei: f.datei.clone() }
    };

    melden(&Meldung { schritt: S::Aufnehmen, erledigt: 0, gesamt: 1, datei: String::new() });
    let (durchlauf, unberuehrt) = match pruefung {
        Some(p) => p.nachsehen(konfig),
        None => match dateibaum::durchlaufen_abbrechbar(konfig, regeln, abbrechen) {
            Some(d) => (d, Vec::new()),
            None => {
                e.abgebrochen = true;
                e.dauer_ms = start.elapsed().as_millis() as u64;
                return Ok(e);
            }
        },
    };
    e.mit_pruefung = pruefung.is_some();
    e.unberuehrt = unberuehrt.len() as u64;
    // Was seit der Prüfung verschwunden oder wieder da ist, bleibt diesmal
    // unberührt wie Abgewähltes
    let ausgeschlossen: Vec<String> = ausgeschlossen.iter().cloned().chain(unberuehrt).collect();
    let ausgeschlossen = ausgeschlossen.as_slice();
    // Entfernen ist seit v0.1.1 Teil des Laufs: außer dem Abgewählten, oder
    // gar nichts mit `entfernen == false`
    e.aufgenommen = if entfernen {
        register.abgleichen_behalten(&durchlauf, ausgeschlossen)?
    } else {
        // `aufnehmen` zählt in `entfernt`, was wegfiele. Hier bleibt es alles.
        let mut r = register.aufnehmen(&durchlauf)?;
        r.behalten = r.entfernt;
        r.entfernt = 0;
        r
    };
    melden(&Meldung { schritt: S::Aufnehmen, erledigt: 1, gesamt: 1, datei: String::new() });

    let gesehen: std::collections::HashSet<&str> = durchlauf.dateien.iter().map(|d| d.pfad.as_str()).collect();
    let (auswahl, online) = register.auswahl_bilden(ausgeschlossen, ohne_online, Some(&gesehen))?;
    e.ausgewaehlt = auswahl.len() as u64;
    register.auswahl_setzen(Some(auswahl));
    // Jeder Schritt meldet seinen Beginn, auch ohne Dateien. Sonst bekommt er
    // in der Oberfläche keinen Haken (v0.1.2).
    let beginnt = |schritt: S| Meldung { schritt, erledigt: 0, gesamt: 0, datei: String::new() };
    let lauf = (|| -> Ergebnis<()> {
        melden(&beginnt(S::Laden));
        let m = als_meldung(S::Laden);
        e.laden = ablauf::laden(konfig, register, &online, LADEN_WARTEN, |f| melden(&m(f)), weiter, abbrechen)?;
        if abbrechen.load(std::sync::atomic::Ordering::SeqCst) {
            return Ok(());
        }
        melden(&beginnt(S::Inhalte));
        let m = als_meldung(S::Inhalte);
        e.inhalte = inhalte_lesen(konfig, register, pdfium_ordner, |f| melden(&m(f)), abbrechen)?;
        if abbrechen.load(std::sync::atomic::Ordering::SeqCst) {
            return Ok(());
        }
        melden(&beginnt(S::Vorschauen));
        let m = als_meldung(S::Vorschauen);
        e.vorschauen = vorschauen_erzeugen(konfig, register, pdfium_ordner, |f| melden(&m(f)), abbrechen)?;
        if abbrechen.load(std::sync::atomic::Ordering::SeqCst) {
            return Ok(());
        }
        melden(&beginnt(S::Erkennen));
        let m = als_meldung(S::Erkennen);
        e.ocr = ocr_ausfuehren(konfig, register, pdfium_ordner, tessdata, |f| melden(&m(f)), abbrechen)?;
        if abbrechen.load(std::sync::atomic::Ordering::SeqCst) {
            return Ok(());
        }
        melden(&beginnt(S::Textebene));
        let m = als_meldung(S::Textebene);
        e.textebene = textebene_schreiben(konfig, register, pdfium_ordner, None, None, |f| melden(&m(f)), abbrechen)?;
        if abbrechen.load(std::sync::atomic::Ordering::SeqCst) {
            return Ok(());
        }
        // Was Registerwerk auf diesem Gerät aus der Cloud geholt hat und
        // fertig ist, wieder auf "nur online", auch aus früheren Läufen (v0.1.2)
        melden(&beginnt(S::Auslagern));
        let m = als_meldung(S::Auslagern);
        let liste = ablauf::auszulagern(konfig, register)?;
        e.auslagern = ablauf::auslagern(konfig, register, &liste, |f| melden(&m(f)), abbrechen)?;
        Ok(())
    })();
    // Die Auswahl gilt nur für diesen Lauf, auch nach einem Fehler
    register.auswahl_setzen(None);
    lauf?;
    e.abgebrochen = abbrechen.load(std::sync::atomic::Ordering::SeqCst);
    e.dauer_ms = start.elapsed().as_millis() as u64;
    Ok(e)
}

/// Liest die Inhalte aller ausstehenden PDFs mit PDFium aus `pdfium_ordner`
/// ins Register. Öffnet nur lokal vorhandene Dateien und verändert keine.
pub fn inhalte_lesen(
    konfig: &Konfiguration,
    register: &mut Register,
    pdfium_ordner: &Path,
    fortschritt: impl FnMut(&Fortschritt),
    abbrechen: &AtomicBool,
) -> Ergebnis<InhaltErgebnis> {
    let pdfium = pdf::einbinden(pdfium_ordner)?;
    inhalte::lesen(
        konfig,
        register,
        |pfad| {
            if formate::ist_dokument(pfad) {
                dokumente::lesen(pfad).map_err(String::from)
            } else if formate::ist_bild(pfad) {
                Ok(bild::inhalt())
            } else {
                pdf::lesen(pdfium, pfad)
            }
        },
        fortschritt,
        abbrechen,
    )
}

/// Erzeugt die Vorschauen aller ausstehenden PDFs mit PDFium aus
/// `pdfium_ordner`. Kodiert auf allen Kernen. Öffnet nur lokal vorhandene
/// Dateien und verändert keine.
pub fn vorschauen_erzeugen(
    konfig: &Konfiguration,
    register: &mut Register,
    pdfium_ordner: &Path,
    fortschritt: impl FnMut(&Fortschritt),
    abbrechen: &AtomicBool,
) -> Ergebnis<VorschauErgebnis> {
    let pdfium = pdf::einbinden(pdfium_ordner)?;
    let faeden = std::thread::available_parallelism().map(|n| n.get()).unwrap_or(1);
    vorschauen::erzeugen(
        konfig,
        register,
        |pfad, seite| {
            if formate::ist_bild(pfad) {
                // Ein Bild ist eine Seite
                let bild = bild::laden(pfad)?;
                if !seite(bild) {
                    return Err(Lesefehler::abgebrochen());
                }
                Ok(1)
            } else if formate::ist_text(pfad) {
                // Eine Textdatei ist eine gezeichnete Seite
                let text = dokumente::lesen(pfad)?.seiten.into_iter().next().map(|s| s.text).unwrap_or_default();
                if !seite(textbild::zeichnen(&text)) {
                    return Err(Lesefehler::abgebrochen());
                }
                Ok(1)
            } else {
                vorschau::pdf_rendern_je_seite(pdfium, pfad, seite)
            }
        },
        |bild| vorschau::erzeugen(bild, Some(1)),
        faeden,
        fortschritt,
        abbrechen,
    )
}

/// Version der eingebauten Tesseract-Bibliothek.
pub fn ocr_version() -> String {
    registerwerk_ocr::version()
}

/// Erkennt den Text aller Seiten ohne Text mit Tesseract, samt Lage der
/// Wörter. Rendert mit PDFium aus `pdfium_ordner`, die Sprachdaten liegen in
/// `tessdata`. Erkennt auf allen Kernen. Schreibt nur ins Register, die
/// PDFs bleiben unverändert.
pub fn ocr_ausfuehren(
    konfig: &Konfiguration,
    register: &mut Register,
    pdfium_ordner: &Path,
    tessdata: &Path,
    fortschritt: impl FnMut(&Fortschritt),
    abbrechen: &AtomicBool,
) -> Ergebnis<OcrErgebnis> {
    let pdfium = pdf::einbinden(pdfium_ordner)?;
    let faeden = std::thread::available_parallelism().map(|n| n.get()).unwrap_or(1);
    ocr::erkennen(
        konfig,
        register,
        |pfad, nummern, seite| {
            if formate::ist_bild(pfad) {
                // Ein Bild hat nur Seite 1, erkannt mit 300 dpi angenommen
                if nummern.contains(&1) && !seite(1, bild::fuer_ocr(pfad)?, ocr::DPI) {
                    return Err(Lesefehler::abgebrochen());
                }
                Ok(())
            } else {
                ocr::pdf_rendern(pdfium, pfad, nummern, seite)
            }
        },
        || {
            let mut erkenner = registerwerk_ocr::Erkenner::neu(tessdata, ocr::SPRACHEN)?;
            Ok(Box::new(move |bild: &ocr::Graubild, dpi: u32| {
                erkenner
                    .erkennen(&bild.grau, bild.breite, bild.hoehe, dpi)
                    .map(|e| ocr::Erkannt {
                        woerter: woerter::aus_tesseract(&e.woerter, bild.breite, bild.hoehe),
                        text: e.text,
                        konfidenz: e.konfidenz,
                    })
            }) as ocr::ErkennerFn)
        },
        faeden,
        fortschritt,
        abbrechen,
    )
}

/// Schreibt den erkannten Text als unsichtbare Textebene in die Scans
/// (v0.0.5). Prüft jede neue Fassung mit PDFium aus `pdfium_ordner`, bevor
/// sie das Original ersetzt. Mit `probelauf` entstehen nur Kopien in diesem
/// Ordner, Originale und Register bleiben unberührt. Mit `hoechstens` endet
/// der Lauf nach so vielen geschriebenen Dateien. Das Protokoll liegt neben
/// dem Register.
pub fn textebene_schreiben(
    konfig: &Konfiguration,
    register: &mut Register,
    pdfium_ordner: &Path,
    probelauf: Option<&Path>,
    hoechstens: Option<u64>,
    fortschritt: impl FnMut(&Fortschritt),
    abbrechen: &AtomicBool,
) -> Ergebnis<TextebeneErgebnis> {
    let pdfium = pdf::einbinden(pdfium_ordner)?;
    let protokoll = register.ordner().map(|o| o.join(textebene::PROTOKOLL));
    textebene::schreiben(
        konfig,
        register,
        &|alt: &Path, neu: &Path, seiten: &[u32]| pdf::textebene_pruefen(pdfium, alt, neu, seiten),
        probelauf,
        protokoll.as_deref(),
        hoechstens,
        fortschritt,
        abbrechen,
    )
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::testumgebung::{pdfium_ordner, tessdata, test_pdf, SCAN_TEXT};
    use std::sync::atomic::Ordering;

    /// Ein Ast "A" mit der Test-PDF als `A/Belege/Beleg.pdf`, Regel Voll,
    /// Register im Ordner `register`.
    fn archiv() -> (tempfile::TempDir, Konfiguration, Regeln, Register) {
        let tmp = tempfile::tempdir().unwrap();
        let ast = tmp.path().join("Archiv");
        std::fs::create_dir_all(ast.join("Belege")).unwrap();
        std::fs::copy(test_pdf(), ast.join("Belege/Beleg.pdf")).unwrap();
        let mut konfig = Konfiguration::mit_ast("A", &ast);
        konfig.geraet = "Notebook".into();
        let reg = tmp.path().join("register");
        std::fs::create_dir_all(&reg).unwrap();
        let register = Register::oeffnen(&reg).unwrap();
        (tmp, konfig, Regeln::voll(&["A"]), register)
    }

    fn lauf(
        konfig: &Konfiguration,
        regeln: &Regeln,
        register: &mut Register,
        abbrechen: bool,
    ) -> (AblaufErgebnis, Vec<Schritt>) {
        lauf_mit(konfig, regeln, register, None, abbrechen)
    }

    fn lauf_mit(
        konfig: &Konfiguration,
        regeln: &Regeln,
        register: &mut Register,
        pruefung: Option<&pruefstand::Pruefstand>,
        abbrechen: bool,
    ) -> (AblaufErgebnis, Vec<Schritt>) {
        let mut schritte: Vec<Schritt> = Vec::new();
        let e = verarbeiten(
            konfig,
            regeln,
            register,
            &pdfium_ordner(),
            &tessdata(),
            &[],
            false,
            true,
            pruefung,
            |m| {
                if schritte.last() != Some(&m.schritt) {
                    schritte.push(m.schritt);
                }
            },
            &AtomicBool::new(false),
            &AtomicBool::new(abbrechen),
        )
        .unwrap();
        (e, schritte)
    }

    /// Der ganze Delta-Lauf mit PDFium und Tesseract an der Test-PDF (v0.1.2).
    #[test]
    fn verarbeitet_eine_pdf_durch_alle_schritte() {
        let (tmp, konfig, regeln, mut register) = archiv();
        let datei = tmp.path().join("Archiv/Belege/Beleg.pdf");
        let vorher = std::fs::metadata(&datei).unwrap();

        let (e, schritte) = lauf(&konfig, &regeln, &mut register, false);
        // Jeder Schritt meldet sich, auch ohne Dateien (Laden, Auslagern)
        use Schritt as S;
        assert_eq!(schritte, [S::Aufnehmen, S::Laden, S::Inhalte, S::Vorschauen, S::Erkennen, S::Textebene, S::Auslagern]);
        assert!(!e.abgebrochen);
        assert_eq!((e.aufgenommen.neu, e.ausgewaehlt, e.laden.geladen), (1, 1, 0));
        assert_eq!((e.inhalte.gelesen, e.inhalte.seiten, e.inhalte.fehler), (1, 2, 0));
        assert_eq!((e.vorschauen.seiten, e.vorschauen.fehler), (2, 0));
        // Nur die Scan-Seite wird erkannt und in die PDF geschrieben
        assert_eq!((e.ocr.seiten, e.ocr.uebernommen, e.ocr.fehler), (1, 1, 0));
        assert_eq!((e.textebene.geschrieben, e.textebene.seiten, e.textebene.fehler), (1, 1, 0));
        assert_eq!(e.auslagern.ausgelagert, 0);

        // Die PDF hat jetzt Text auf der Scan-Seite, Änderungsdatum unverändert
        let nachher = std::fs::metadata(&datei).unwrap();
        assert!(nachher.len() > vorher.len());
        assert_eq!(nachher.modified().unwrap(), vorher.modified().unwrap());
        let inhalt = pdf::lesen(crate::testumgebung::pdfium(), &datei).unwrap();
        for wort in SCAN_TEXT {
            assert!(inhalt.seiten[1].text.contains(wort), "{wort} fehlt: {:?}", inhalt.seiten[1].text);
        }
        assert!(register.ordner().unwrap().join(textebene::PROTOKOLL).is_file());

        // Dokumentdatum aus den Metadaten der PDF
        let (datum, quelle): (String, String) = register
            .db
            .query_row("SELECT datum_dokument, datum_quelle FROM datei", [], |z| Ok((z.get(0)?, z.get(1)?)))
            .unwrap();
        assert_eq!(datum, "2024-03-15");
        assert_eq!(quelle, datum::QUELLE_PDF);

        // Gefunden über den eingebetteten und den erkannten Text
        register.suche_aktualisieren(|_| {}, &AtomicBool::new(false)).unwrap();
        for wort in ["Rechnung 4711", "Kontoauszug Testbank"] {
            let t = register.suchen(&Anfrage { text: wort.into(), ..Default::default() }).unwrap();
            assert_eq!(t.treffer.iter().map(|t| t.name.as_str()).collect::<Vec<_>>(), ["Beleg.pdf"], "{wort}");
        }

        // Der nächste Lauf findet nichts mehr: Das Schreiben der Textebene ist keine Änderung
        let (e, _) = lauf(&konfig, &regeln, &mut register, false);
        assert_eq!((e.aufgenommen.neu, e.aufgenommen.geaendert, e.aufgenommen.unveraendert), (0, 0, 1));
        assert_eq!((e.ausgewaehlt, e.inhalte.gelesen, e.ocr.seiten, e.textebene.geschrieben), (0, 0, 0, 0));
    }

    /// Mit der Prüfung nimmt der Lauf auf, auch wenn er gleich angehalten
    /// wird (v0.1.8). Ohne Prüfung endet er im Dateibaum und schreibt nichts.
    #[test]
    fn angehaltener_lauf_nimmt_nur_auf() {
        let (_tmp, konfig, regeln, mut register) = archiv();
        let ordner = register.ordner().unwrap().to_path_buf();
        let abbrechen = AtomicBool::new(false);
        let p = pruefstand::pruefen(&konfig, &regeln, &mut register, &ordner, &abbrechen).unwrap().unwrap();
        assert!(p.gilt(&konfig, &regeln, &ordner));
        let (e, schritte) = lauf_mit(&konfig, &regeln, &mut register, Some(&p), true);
        assert!(e.abgebrochen && e.mit_pruefung);
        assert_eq!((e.aufgenommen.neu, e.unberuehrt), (1, 0));
        assert_eq!(schritte, [Schritt::Aufnehmen, Schritt::Laden]);
        assert_eq!(e.inhalte.gelesen, 0);
        // Das Register ist beschrieben, die Prüfung gilt nicht mehr
        assert!(!p.gilt(&konfig, &regeln, &ordner));
        // Danach steht die Datei weiter an
        let d = pruefstand::pruefen(&konfig, &regeln, &mut register, &ordner, &abbrechen).unwrap().unwrap();
        assert_eq!(d.delta.dateien.len(), 1);
        abbrechen.store(true, Ordering::SeqCst);
        assert!(pruefstand::pruefen(&konfig, &regeln, &mut register, &ordner, &abbrechen).unwrap().is_none());
    }

    #[test]
    fn angehalten_im_dateibaum_schreibt_nichts() {
        let (_tmp, konfig, regeln, mut register) = archiv();
        let (e, schritte) = lauf(&konfig, &regeln, &mut register, true);
        assert!(e.abgebrochen && !e.mit_pruefung);
        assert_eq!(e.aufgenommen.neu, 0);
        assert_eq!(schritte, [Schritt::Aufnehmen]);
        let n: i64 = register.db.query_row("SELECT count(*) FROM datei", [], |z| z.get(0)).unwrap();
        assert_eq!(n, 0);
    }

    #[test]
    fn stellt_regeln_und_register_auf_aeste_um() {
        let tmp = tempfile::tempdir().unwrap();
        let cloud = tmp.path().join("Meine Cloud");
        std::fs::create_dir_all(cloud.join("Archiv/Alles")).unwrap();
        std::fs::write(cloud.join("Archiv/Alles/a.pdf"), b"x").unwrap();
        let reg = tmp.path().join("register");
        let alt = Konfiguration::aus_text(&format!(
            "cloud_ordner = {:?}\nverzeichnisse = [\"Archiv/Alles\"]\n",
            cloud.to_string_lossy()
        ))
        .unwrap();

        // Stand von v0.0.6: Regeln und Pfade ohne Ast
        Regeln::voll(&["Archiv/Alles"]).speichern(&reg).unwrap();
        {
            let mut register = Register::oeffnen(&reg).unwrap();
            let mut ohne_ast = Konfiguration::mit_ast("Archiv", &cloud.join("Archiv"));
            ohne_ast.geraet = "Notebook".into();
            dateibaum_einlesen(&ohne_ast, &Regeln::voll(&["Archiv/Alles"]), &mut register, true).unwrap();
            // als wäre die Umstellung noch nicht gelaufen
            register.sql_ausfuehren("DELETE FROM ordner_gesehen").unwrap();
        }

        assert!(umstellen_auf_aeste(&alt, &reg).unwrap());
        assert!(!umstellen_auf_aeste(&alt, &reg).unwrap());
        let regeln = regeln_laden(&alt, &reg).unwrap();
        assert_eq!(regeln.eintraege().collect::<Vec<_>>(), vec![("Meine Cloud/Archiv/Alles", Stufe::Voll)]);

        // Danach findet der Abgleich dieselbe Datei wieder: nichts neu, nichts entfernt
        let mut register = Register::oeffnen(&reg).unwrap();
        let e = dateibaum_einlesen(&alt, &regeln, &mut register, false).unwrap();
        assert_eq!((e.neu, e.entfernt, e.unveraendert, e.probe), (0, 0, 1, false));

        // Ohne Register entstehen die Regeln gleich mit dem Ast
        let neu = tmp.path().join("neu");
        assert!(!umstellen_auf_aeste(&alt, &neu).unwrap());
        let regeln = regeln_laden(&alt, &neu).unwrap();
        assert_eq!(regeln.eintraege().next().unwrap().0, "Meine Cloud/Archiv/Alles");
    }
}
