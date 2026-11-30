//! Orte, an denen die Anwendung ihre Konfiguration, PDFium, die Sprachdaten,
//! das Werkzeug `onlineonly` und die Kopien des Probelaufs sucht (v0.1.6,
//! `onlineonly` seit v0.2.0).
//!
//! Ein gebautes Programm ([`Betrieb::Programm`]) kennt den Projektordner
//! nicht. Es sucht nur in seinem Paket (Ressourcen) und in seinen eigenen
//! Ordnern im Benutzerprofil. Umgebungsvariablen und der Projektordner gelten
//! nur in der Entwicklung ([`Betrieb::Entwicklung`], `tauri dev`). So läuft
//! ein installiertes Programm ohne Projektordner und liest auch dann nichts
//! daraus, wenn einer auf dem Gerät liegt. Bis v0.1.5 suchte jedes Programm
//! ab Arbeitsverzeichnis und Programmdatei aufwärts nach dem Projektordner.

use std::path::{Path, PathBuf};

use crate::{konfiguration, ocr, pdf};

/// Umgebungsvariable für eine Konfiguration an anderem Ort (nur Entwicklung).
pub const VAR_KONFIG: &str = "REGISTERWERK_CONFIG";
/// Umgebungsvariable für den Ordner der PDFium-Bibliothek (nur Entwicklung).
pub const VAR_PDFIUM: &str = "REGISTERWERK_PDFIUM";
/// Umgebungsvariable für den Ordner der Sprachdaten (nur Entwicklung).
pub const VAR_TESSDATA: &str = "REGISTERWERK_TESSDATA";

/// Dateiname des Werkzeugs `onlineonly` neben dem Programm (v0.2.0).
pub const ONLINEONLY: &str = "onlineonly";

/// Unterordner für die Kopien des Probelaufs der Textebene.
const PROBELAUF: &str = "textebene_probelauf";

/// Wie die Anwendung läuft.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Betrieb {
    /// `tauri dev`: zuerst die Umgebungsvariablen, dann der Projektordner,
    /// gesucht ab diesen Orten aufwärts, zuletzt Paket und Benutzerprofil.
    Entwicklung { start: Vec<PathBuf> },
    /// Gebautes Programm: nur Paket und Benutzerprofil.
    Programm,
}

impl Betrieb {
    /// Bestimmt den Betrieb. `entwicklung` kommt vom Aufrufer (`tauri::is_dev()`).
    /// Liegt die Programmdatei in einem macOS-Paket (`….app/Contents/MacOS`),
    /// gilt immer [`Betrieb::Programm`], als zweite Sicherung.
    pub fn bestimmen(entwicklung: bool, programm: Option<&Path>, arbeitsordner: Option<&Path>) -> Self {
        if !entwicklung || programm.is_some_and(im_paket) {
            return Betrieb::Programm;
        }
        let start = [arbeitsordner, programm].into_iter().flatten().map(Path::to_path_buf).collect();
        Betrieb::Entwicklung { start }
    }

    /// Wert einer Umgebungsvariablen, nur in der Entwicklung.
    fn variable(&self, umgebung: &dyn Fn(&str) -> Option<PathBuf>, name: &str) -> Option<PathBuf> {
        match self {
            Betrieb::Entwicklung { .. } => umgebung(name),
            Betrieb::Programm => None,
        }
    }

    /// Erster Treffer im Projektordner, nur in der Entwicklung.
    fn im_projekt(&self, suche: impl Fn(&Path) -> Option<PathBuf>) -> Option<PathBuf> {
        match self {
            Betrieb::Entwicklung { start } => start.iter().find_map(|s| suche(s)),
            Betrieb::Programm => None,
        }
    }
}

/// Liegt `programm` in einem macOS-Paket?
fn im_paket(programm: &Path) -> bool {
    let teile: Vec<_> = programm.components().map(|t| t.as_os_str().to_string_lossy().into_owned()).collect();
    teile.windows(3).any(|w| w[0].ends_with(".app") && w[1] == "Contents" && w[2] == "MacOS")
}

/// Konfiguration dieses Geräts. `None`: Es gibt noch keine, sie entsteht im
/// Konfigurationsordner der Anwendung (`konfig_ordner`).
pub fn konfiguration(betrieb: &Betrieb, umgebung: &dyn Fn(&str) -> Option<PathBuf>, konfig_ordner: Option<&Path>) -> Option<PathBuf> {
    betrieb
        .variable(umgebung, VAR_KONFIG)
        .or_else(|| betrieb.im_projekt(konfiguration::Konfiguration::suchen_ab))
        .or_else(|| konfig_ordner.map(|o| o.join(konfiguration::DATEINAME)).filter(|p| p.is_file()))
}

/// Ordner mit der PDFium-Bibliothek: Variable und Projektordner (nur
/// Entwicklung), sonst `pdfium` in den Ressourcen des Pakets.
pub fn pdfium(betrieb: &Betrieb, umgebung: &dyn Fn(&str) -> Option<PathBuf>, ressourcen: Option<&Path>) -> Option<PathBuf> {
    betrieb
        .variable(umgebung, VAR_PDFIUM)
        .or_else(|| ressourcen.map(|r| r.join("pdfium")).filter(|o| pdf::bibliothek_in(o).is_file()))
        .or_else(|| betrieb.im_projekt(pdf::suchen_ab))
}

/// Ordner mit den Sprachdaten des Satzes [`ocr::MODELLE`]: Variable und
/// Projektordner (nur Entwicklung), sonst `tessdata/<Satz>` in den Ressourcen.
pub fn tessdata(betrieb: &Betrieb, umgebung: &dyn Fn(&str) -> Option<PathBuf>, ressourcen: Option<&Path>) -> Option<PathBuf> {
    betrieb
        .variable(umgebung, VAR_TESSDATA)
        .map(|b| b.join(ocr::MODELLE))
        .or_else(|| {
            ressourcen.map(|r| r.join("tessdata").join(ocr::MODELLE)).filter(|o| ocr::tessdata_vollstaendig(o))
        })
        .or_else(|| betrieb.im_projekt(|s| ocr::tessdata_suchen_ab(s, ocr::MODELLE)))
}

/// Ordner für die Kopien des Probelaufs: `target/textebene_probelauf` im
/// Projektordner (nur Entwicklung), sonst im Datenordner der Anwendung.
/// Projektordner ist der erste Ordner aufwärts mit `Cargo.lock` und `bibliotheken`.
pub fn probelauf(betrieb: &Betrieb, daten_ordner: &Path) -> PathBuf {
    betrieb
        .im_projekt(|s| {
            s.ancestors()
                .find(|o| o.join("Cargo.lock").is_file() && o.join("bibliotheken").is_dir())
                .map(|p| p.join("target").join(PROBELAUF))
        })
        .unwrap_or_else(|| daten_ordner.join(PROBELAUF))
}

/// Das Werkzeug `onlineonly` (v0.2.0): nur neben dem Programm. Es kommt als
/// Sidecar ins Paket (`bundle.externalBin`), im macOS-Paket nach
/// `Contents/MacOS`. Auch in der Entwicklung legt der Bau es neben das
/// Programm (`tauri-build` aus `bibliotheken/onlineonly`, siehe
/// `tools/onlineonly_holen.sh`). Homebrew, `PATH` und andere installierte
/// Fassungen gelten nicht mehr, so läuft immer die geprüfte Version.
pub fn onlineonly(programm: Option<&Path>) -> Option<PathBuf> {
    programm.and_then(Path::parent).map(|o| o.join(ONLINEONLY)).filter(|p| p.is_file())
}

/// Hinweis, wenn `onlineonly` fehlt.
pub fn onlineonly_fehlt(betrieb: &Betrieb) -> String {
    match betrieb {
        Betrieb::Entwicklung { .. } => {
            "onlineonly nicht gefunden. Bitte im Projektordner ausführen: bash tools/onlineonly_holen.sh, dann neu starten.".into()
        }
        Betrieb::Programm => "onlineonly fehlt im Programmpaket. Bitte Registerwerk neu installieren.".into(),
    }
}

/// Hinweis, wenn PDFium fehlt: in der Entwicklung der Befehl, im Programm das Paket.
pub fn pdfium_fehlt(betrieb: &Betrieb) -> String {
    match betrieb {
        Betrieb::Entwicklung { .. } => "PDFium nicht gefunden. Bitte im Projektordner ausführen: bash tools/pdfium_holen.sh".into(),
        Betrieb::Programm => "PDFium fehlt im Programmpaket. Bitte Registerwerk neu installieren.".into(),
    }
}

/// Hinweis, wenn die Sprachdaten fehlen.
pub fn tessdata_fehlt(betrieb: &Betrieb) -> String {
    match betrieb {
        Betrieb::Entwicklung { .. } => {
            "Sprachdaten nicht gefunden. Bitte im Projektordner ausführen: bash tools/tesseract_holen.sh".into()
        }
        Betrieb::Programm => "Die Sprachdaten fehlen im Programmpaket. Bitte Registerwerk neu installieren.".into(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Ein vollständiger Projektordner mit Konfiguration, PDFium, Sprachdaten,
    /// `Cargo.lock` und einem Unterordner als Arbeitsordner.
    fn projekt(basis: &Path) -> PathBuf {
        std::fs::write(basis.join(konfiguration::DATEINAME), "geraet = \"Projekt\"\n").unwrap();
        std::fs::write(basis.join("Cargo.lock"), "").unwrap();
        let pdfium = basis.join(pdf::ENTWICKLUNGS_ORDNER);
        std::fs::create_dir_all(&pdfium).unwrap();
        std::fs::write(pdf::bibliothek_in(&pdfium), "").unwrap();
        sprachdaten(&basis.join(ocr::ENTWICKLUNGS_ORDNER).join(ocr::MODELLE));
        let arbeit = basis.join("src-tauri");
        std::fs::create_dir_all(&arbeit).unwrap();
        arbeit
    }

    fn sprachdaten(ordner: &Path) {
        std::fs::create_dir_all(ordner).unwrap();
        for s in ocr::SPRACHEN.split('+') {
            std::fs::write(ordner.join(format!("{s}.traineddata")), "").unwrap();
        }
    }

    /// Ressourcen eines Pakets mit PDFium und Sprachdaten.
    fn ressourcen(basis: &Path) -> PathBuf {
        let r = basis.join("Resources");
        std::fs::create_dir_all(r.join("pdfium")).unwrap();
        std::fs::write(pdf::bibliothek_in(&r.join("pdfium")), "").unwrap();
        sprachdaten(&r.join("tessdata").join(ocr::MODELLE));
        r
    }

    /// Jede Umgebungsvariable zeigt in den Projektordner.
    fn alle_variablen(ziel: PathBuf) -> impl Fn(&str) -> Option<PathBuf> {
        move |_| Some(ziel.clone())
    }

    fn keine_variablen(_: &str) -> Option<PathBuf> {
        None
    }

    /// Kernforderung: Das gebaute Programm findet nichts im Projektordner,
    /// auch wenn es darin läuft und alle Variablen dorthin zeigen.
    #[test]
    fn programm_kennt_den_projektordner_nicht() {
        let tmp = tempfile::tempdir().unwrap();
        let arbeit = projekt(tmp.path());
        let programm = arbeit.join("target/release/registerwerk");
        let betrieb = Betrieb::bestimmen(false, Some(&programm), Some(&arbeit));
        assert_eq!(betrieb, Betrieb::Programm);
        let leer = tmp.path().join("leer");
        std::fs::create_dir_all(&leer).unwrap();
        let umgebung = alle_variablen(tmp.path().to_path_buf());
        assert_eq!(konfiguration(&betrieb, &umgebung, Some(&leer)), None);
        assert_eq!(konfiguration(&betrieb, &umgebung, None), None);
        assert_eq!(pdfium(&betrieb, &umgebung, Some(&leer)), None);
        assert_eq!(pdfium(&betrieb, &umgebung, None), None);
        assert_eq!(tessdata(&betrieb, &umgebung, Some(&leer)), None);
        assert_eq!(probelauf(&betrieb, &leer), leer.join(PROBELAUF));
        assert!(pdfium_fehlt(&betrieb).contains("Programmpaket"));
        assert!(tessdata_fehlt(&betrieb).contains("Programmpaket"));
        assert!(onlineonly_fehlt(&betrieb).contains("Programmpaket"));
    }

    /// `onlineonly` nur neben dem Programm, nie aus dem Projektordner (v0.2.0).
    #[test]
    fn onlineonly_nur_neben_dem_programm() {
        let tmp = tempfile::tempdir().unwrap();
        let macos = tmp.path().join("Registerwerk.app/Contents/MacOS");
        std::fs::create_dir_all(&macos).unwrap();
        let programm = macos.join("registerwerk");
        assert_eq!(onlineonly(Some(&programm)), None);
        assert_eq!(onlineonly(None), None);
        std::fs::write(macos.join(ONLINEONLY), "").unwrap();
        assert_eq!(onlineonly(Some(&programm)), Some(macos.join(ONLINEONLY)));
        // Ein Ordner gleichen Namens ist kein Werkzeug
        let anderer = tmp.path().join("anders");
        std::fs::create_dir_all(anderer.join(ONLINEONLY)).unwrap();
        assert_eq!(onlineonly(Some(&anderer.join("registerwerk"))), None);
        let entwicklung = Betrieb::Entwicklung { start: vec![] };
        assert!(onlineonly_fehlt(&entwicklung).contains("tools/onlineonly_holen.sh"));
    }

    /// Das gebaute Programm nimmt Paket und Benutzerprofil.
    #[test]
    fn programm_nimmt_paket_und_profil() {
        let tmp = tempfile::tempdir().unwrap();
        let r = ressourcen(tmp.path());
        let profil = tmp.path().join("profil");
        std::fs::create_dir_all(&profil).unwrap();
        std::fs::write(profil.join(konfiguration::DATEINAME), "").unwrap();
        let b = Betrieb::Programm;
        assert_eq!(konfiguration(&b, &keine_variablen, Some(&profil)), Some(profil.join(konfiguration::DATEINAME)));
        assert_eq!(pdfium(&b, &keine_variablen, Some(&r)), Some(r.join("pdfium")));
        assert_eq!(tessdata(&b, &keine_variablen, Some(&r)), Some(r.join("tessdata").join(ocr::MODELLE)));
    }

    /// In einem macOS-Paket gilt immer der Betrieb als Programm.
    #[test]
    fn paket_ist_immer_programm() {
        let programm = Path::new("/Applications/Registerwerk.app/Contents/MacOS/registerwerk");
        assert_eq!(Betrieb::bestimmen(true, Some(programm), Some(Path::new("/"))), Betrieb::Programm);
        assert!(!im_paket(Path::new("/x/target/cargo/release/registerwerk")));
        assert!(!im_paket(Path::new("/x/Registerwerk.app/registerwerk")));
    }

    /// Entwicklung: Variable vor Projektordner vor Paket und Profil.
    #[test]
    fn entwicklung_sucht_variable_projekt_dann_paket() {
        let tmp = tempfile::tempdir().unwrap();
        let arbeit = projekt(tmp.path());
        let r = ressourcen(tmp.path());
        let profil = tmp.path().join("profil");
        let b = Betrieb::bestimmen(true, None, Some(&arbeit));
        assert_eq!(b, Betrieb::Entwicklung { start: vec![arbeit.clone()] });

        // ohne Variablen: Projektordner
        assert_eq!(konfiguration(&b, &keine_variablen, Some(&profil)), Some(tmp.path().join(konfiguration::DATEINAME)));
        assert_eq!(pdfium(&b, &keine_variablen, None), Some(tmp.path().join(pdf::ENTWICKLUNGS_ORDNER)));
        assert_eq!(
            tessdata(&b, &keine_variablen, None),
            Some(tmp.path().join(ocr::ENTWICKLUNGS_ORDNER).join(ocr::MODELLE))
        );
        assert_eq!(probelauf(&b, &profil), tmp.path().join("target").join(PROBELAUF));
        assert!(pdfium_fehlt(&b).contains("pdfium_holen.sh"));
        assert!(tessdata_fehlt(&b).contains("tesseract_holen.sh"));
        // Ressourcen des Pakets gehen dem Projektordner vor (wie bisher)
        assert_eq!(pdfium(&b, &keine_variablen, Some(&r)), Some(r.join("pdfium")));

        // Variablen gewinnen
        let anders = tmp.path().join("anders");
        let umgebung = alle_variablen(anders.clone());
        assert_eq!(konfiguration(&b, &umgebung, None), Some(anders.clone()));
        assert_eq!(pdfium(&b, &umgebung, Some(&r)), Some(anders.clone()));
        assert_eq!(tessdata(&b, &umgebung, Some(&r)), Some(anders.join(ocr::MODELLE)));
    }

    /// Entwicklung ohne Projektordner: Profil und Datenordner.
    #[test]
    fn entwicklung_ohne_projekt() {
        let tmp = tempfile::tempdir().unwrap();
        let b = Betrieb::bestimmen(true, Some(&tmp.path().join("prog")), None);
        assert_eq!(b, Betrieb::Entwicklung { start: vec![tmp.path().join("prog")] });
        assert_eq!(konfiguration(&b, &keine_variablen, Some(tmp.path())), None);
        assert_eq!(pdfium(&b, &keine_variablen, None), None);
        assert_eq!(tessdata(&b, &keine_variablen, None), None);
        assert_eq!(probelauf(&b, tmp.path()), tmp.path().join(PROBELAUF));
    }
}
