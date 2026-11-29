//! Text aus Office- und Textdateien (v0.0.6).
//!
//! Gelesen wird ohne fremdes Programm: Word, Excel, PowerPoint und
//! OpenDocument sind ZIP-Archive mit XML darin.
//!
//! | Format | Seiten im Register |
//! |---|---|
//! | Word (docx, docm, dotx, dotm), OpenDocument (odt, ods, odp) | eine Seite mit dem ganzen Text |
//! | Excel (xlsx, xlsm, xltx, xltm) | eine Seite je Tabellenblatt, Zellen mit Tab, Zeilen mit Zeilenumbruch |
//! | PowerPoint (pptx, pptm) | eine Seite je Folie |
//! | Text (txt, md) | eine Seite, UTF-8, sonst Latin-1 |
//! | Pages, Keynote (ab 2013) | eine Seite mit dem ganzen Text |
//!
//! Pages und Keynote speichern ihren Inhalt als Snappy-komprimierte
//! Protobuf-Archive (IWA). Gelesen werden nur die Textspeicher (Typ 2001,
//! `TSWP.StorageArchive`), ohne Bibliothek für das ganze Format.
//!
//! Die alten Binärformate (doc, xls, ppt) liest `altoffice.rs` (v0.0.7).
//! Numbers und Pages vor 2013 werden nicht gelesen, sie bleiben bei Name und
//! Datum. Der Text einer Seite ist auf
//! [`MAX_ZEICHEN`] begrenzt, damit große Tabellen den Suchindex nicht sprengen.

use crate::lesefehler::{Art, Gelesen, Lesefehler};
use std::collections::HashMap;
use std::io::Read;
use std::path::Path;

use quick_xml::events::{BytesRef, BytesStart, Event};
use quick_xml::Reader;

use crate::pdf::{Inhalt, Seite};

/// Höchstzahl der Zeichen je Seite. **Annahme**
pub const MAX_ZEICHEN: usize = 500_000;

/// Von Textdateien wird nur der Anfang gelesen (v0.1.5). Mehr als
/// [`MAX_ZEICHEN`] Zeichen kommen ohnehin nicht ins Register.
pub const MAX_TEXTDATEI: u64 = 8 * 1024 * 1024;
/// Höchstgröße eines entpackten Eintrags in Office-, OpenDocument- und
/// iWork-Dateien und Höchstgröße alter Office-Dateien (v0.1.5). Schützt vor
/// Dateien, die beim Entpacken den Speicher füllen.
pub const MAX_ENTPACKT: u64 = 256 * 1024 * 1024;
/// Hinweis für Textdateien über [`MAX_TEXTDATEI`] (v0.1.5).
pub const GEKUERZT: &str = "Text gekürzt: Datei größer als 8 MB, nur der Anfang gelesen";

/// Liest den Text einer Office- oder Textdatei.
///
/// Scheitert der Leser an einem alten Office-Format, zieht der grobe
/// Rückfall lesbare Zeichenfolgen aus der Datei (v0.0.9). Das Ergebnis trägt
/// dann den Hinweis [`crate::textformate::GROB`].
pub fn lesen(pfad: &Path) -> Gelesen<Inhalt> {
    // Ein Fehler im Leser einer einzelnen Datei darf den Lauf nicht beenden
    // (v0.0.9): Die Datei bekommt dann einen Lesefehler.
    std::panic::catch_unwind(|| lesen_innen(pfad))
        .unwrap_or_else(|_| Err("Lesefehler: Der Leser ist an dieser Datei gescheitert".into()))
}

fn lesen_innen(pfad: &Path) -> Gelesen<Inhalt> {
    let endung = pfad.extension().map(|e| e.to_string_lossy().to_lowercase()).unwrap_or_default();
    match genau(pfad, &endung) {
        Ok(inhalt) => Ok(inhalt),
        // Verschlüsselte Dateien liefern nur Zufallszeichen, kein grober Text
        // Zu große Dateien auch nicht: Der Rückfall läse die ganze Datei
        Err(meldung)
            if GROB_ERLAUBT.contains(&endung.as_str())
                && !meldung.ist(Art::Verschluesselt)
                && !meldung.ist(Art::ZuGross) =>
        {
            // Der Rückfall liest die ganze Datei, große Pakete mit Medien nicht
            if groesse_pruefen(pfad, MAX_ENTPACKT).is_err() {
                return Err(meldung);
            }
            let daten = roh(pfad)?;
            match crate::textformate::grob(&daten) {
                Some(text) => Ok(Inhalt {
                    seiten: vec![Seite { nr: 1, text: kuerzen(text), bildanteil: 0.0 }],
                    erstellt: None,
                    hinweis: Some(crate::textformate::GROB),
                }),
                None => Err(meldung),
            }
        }
        Err(meldung) => Err(meldung),
    }
}

/// Formate, für die der grobe Rückfall gilt: die alten Office-Formate und
/// iWork. PDFs, Bilder und die XML-Formate haben eigene, verlässliche Leser.
const GROB_ERLAUBT: &[&str] = &["doc", "dot", "xls", "xlt", "ppt", "pps", "pages", "key"];

/// Liest die alten Office-Endungen. Hinter ihnen steckt im Archiv vieles:
/// neue Formate, RTF, HTML, Text, Excel 2–5, Lotus 1-2-3, Word 2 (v0.0.9).
fn alt_office(pfad: &Path, endung: &str) -> Gelesen<Vec<String>> {
    use crate::textformate as t;
    groesse_pruefen(pfad, MAX_ENTPACKT)?;
    let daten = roh(pfad)?;
    let word = matches!(endung, "doc" | "dot");
    let tabelle = matches!(endung, "xls" | "xlt");
    if daten.starts_with(&crate::ole::KENNUNG) {
        return Ok(match endung {
            "doc" | "dot" => vec![crate::altoffice::word(pfad)?],
            "xls" | "xlt" => crate::altoffice::excel(pfad)?,
            _ => vec![crate::altoffice::powerpoint(pfad)?],
        });
    }
    if daten.starts_with(b"PK\x03\x04") {
        let mut zip = oeffnen(pfad)?;
        return if word {
            Ok(vec![xml_text(&eintrag(&mut zip, "word/document.xml")?, &WORD)?])
        } else if tabelle {
            excel(&mut zip)
        } else {
            Err("PowerPoint im neuen Format mit alter Endung wird nicht gelesen".into())
        };
    }
    if t::ist_rtf(&daten) {
        return Ok(vec![t::rtf(&daten)]);
    }
    if t::ist_html(&daten) {
        return Ok(vec![t::html(&daten)]);
    }
    if tabelle && crate::biff::ist_lotus(&daten) {
        return crate::biff::lotus(&daten);
    }
    if tabelle && crate::biff::ist_biff(&daten) {
        return crate::biff::excel_alt(&daten);
    }
    if word && crate::altoffice::ist_word2(&daten) {
        return Ok(vec![crate::altoffice::word2(&daten)?]);
    }
    if t::ist_text(&daten) {
        return Ok(vec![text_datei(&daten)]);
    }
    Err(Lesefehler::nicht_unterstuetzt(crate::altoffice::VOR_97))
}

fn genau(pfad: &Path, endung: &str) -> Gelesen<Inhalt> {
    let mut hinweis = None;
    // Textformate: nur der Anfang, mit Hinweis, wenn gekürzt (v0.1.5)
    let mut anfang = || -> Gelesen<Vec<u8>> {
        let (daten, gekuerzt) = roh_anfang(pfad, MAX_TEXTDATEI)?;
        if gekuerzt {
            hinweis = Some(GEKUERZT);
        }
        Ok(daten)
    };
    let seiten: Vec<String> = match endung {
        "txt" | "md" | "csv" | "tsv" | "log" => vec![text_datei(&anfang()?)],
        "rtf" => vec![crate::textformate::rtf(&anfang()?)],
        "htm" | "html" => vec![crate::textformate::html(&anfang()?)],
        "vcf" => vec![crate::textformate::vcf(&anfang()?)],
        "docx" | "docm" | "dotx" | "dotm" => {
            let mut zip = oeffnen(pfad)?;
            vec![xml_text(&eintrag(&mut zip, "word/document.xml")?, &WORD)?]
        }
        "pptx" | "pptm" => {
            let mut zip = oeffnen(pfad)?;
            let mut folien: Vec<(u32, String)> = zip
                .file_names()
                .filter_map(Result::ok)
                .filter_map(|n| nummer(&n, "ppt/slides/slide", ".xml").map(|z| (z, n.to_string())))
                .collect();
            folien.sort();
            folien.iter().map(|(_, n)| xml_text(&eintrag(&mut zip, n)?, &FOLIE)).collect::<Result<_, _>>()?
        }
        "xlsx" | "xlsm" | "xltx" | "xltm" => excel(&mut oeffnen(pfad)?)?,
        "pages" | "key" => vec![iwork(&mut oeffnen(pfad)?)?],
        "doc" | "dot" | "xls" | "xlt" | "ppt" | "pps" => alt_office(pfad, endung)?,
        "odt" | "ods" | "odp" => {
            let mut zip = oeffnen(pfad)?;
            vec![xml_text(&eintrag(&mut zip, "content.xml")?, &OPEN_DOCUMENT)?]
        }
        andere => return Err(Lesefehler::nicht_unterstuetzt(format!("Format {andere} wird nicht gelesen"))),
    };
    Ok(Inhalt {
        seiten: seiten
            .into_iter()
            .enumerate()
            .map(|(i, text)| Seite { nr: i as u32 + 1, text: kuerzen(text.trim().to_string()), bildanteil: 0.0 })
            .collect(),
        erstellt: None,
        hinweis,
    })
}

type Zip = zip::ZipArchive<std::fs::File>;

/// Inhalt einer Datei, Fehler als Text.
fn roh(pfad: &Path) -> Gelesen<Vec<u8>> {
    Ok(std::fs::read(pfad).map_err(|e| e.to_string())?)
}

/// Höchstens `grenze` Bytes vom Anfang einer Datei, dazu ob gekürzt wurde.
/// Ein beim Kürzen zerschnittenes UTF-8-Zeichen am Ende fällt weg, sonst
/// hielte [`text_datei`] den ganzen Text für Latin-1.
fn roh_anfang(pfad: &Path, grenze: u64) -> Gelesen<(Vec<u8>, bool)> {
    let datei = std::fs::File::open(pfad).map_err(|e| e.to_string())?;
    let mut daten = Vec::new();
    datei.take(grenze + 1).read_to_end(&mut daten).map_err(|e| e.to_string())?;
    if daten.len() as u64 <= grenze {
        return Ok((daten, false));
    }
    daten.truncate(grenze as usize);
    if let Err(f) = std::str::from_utf8(&daten) {
        // Nur ein unvollständiges Zeichen ganz am Ende abschneiden
        if f.error_len().is_none() {
            daten.truncate(f.valid_up_to());
        }
    }
    Ok((daten, true))
}

/// Fehler, wenn die Datei größer als `grenze` ist (v0.1.5).
fn groesse_pruefen(pfad: &Path, grenze: u64) -> Gelesen<()> {
    let groesse = std::fs::metadata(pfad).map_err(|e| e.to_string())?.len();
    if groesse > grenze {
        return Err(Lesefehler::zu_gross(format!("Datei hat mehr als {} MB", grenze / (1024 * 1024))));
    }
    Ok(())
}

/// Meldung eines Fehlers im XML eines Dokuments.
fn xml_fehler(e: impl std::fmt::Display) -> String {
    format!("XML: {e}")
}

fn oeffnen(pfad: &Path) -> Gelesen<Zip> {
    let datei = std::fs::File::open(pfad).map_err(|e| e.to_string())?;
    zip::ZipArchive::new(datei).map_err(|e| format!("kein gültiges Office-Dokument: {e}").into())
}

fn eintrag(zip: &mut Zip, name: &str) -> Gelesen<Vec<u8>> {
    eintrag_begrenzt(zip, name, MAX_ENTPACKT)
}

/// Ein Eintrag des Archivs, entpackt höchstens `grenze` Bytes. Gelesen wird
/// über `take`, nicht nach der Größe im Verzeichnis des Archivs: Die kann
/// falsch sein (v0.1.5).
fn eintrag_begrenzt(zip: &mut Zip, name: &str, grenze: u64) -> Gelesen<Vec<u8>> {
    let e = zip.by_name(name).map_err(|_| format!("{name} fehlt im Dokument"))?;
    let mut daten = Vec::new();
    e.take(grenze + 1).read_to_end(&mut daten).map_err(|e| e.to_string())?;
    if daten.len() as u64 > grenze {
        return Err(Lesefehler::zu_gross(format!("{name} hat entpackt mehr als {} MB", grenze / (1024 * 1024))));
    }
    Ok(daten)
}

/// Nummer in einem Namen wie `ppt/slides/slide12.xml`.
fn nummer(name: &str, vorn: &str, hinten: &str) -> Option<u32> {
    name.strip_prefix(vorn)?.strip_suffix(hinten)?.parse().ok()
}

fn kuerzen(mut text: String) -> String {
    if text.len() > MAX_ZEICHEN {
        let mut ende = MAX_ZEICHEN;
        while !text.is_char_boundary(ende) {
            ende -= 1;
        }
        text.truncate(ende);
    }
    text
}

/// Text einer Textdatei: UTF-8, sonst Latin-1 (ältere Windows-Dateien).
fn text_datei(daten: &[u8]) -> String {
    let daten = daten.strip_prefix(b"\xEF\xBB\xBF").unwrap_or(daten);
    match std::str::from_utf8(daten) {
        Ok(s) => s.to_string(),
        Err(_) => daten.iter().map(|&b| b as char).collect(),
    }
}

/// Welche Elemente Text tragen und wie Absätze, Tabulatoren und Umbrüche
/// aussehen. Verglichen wird der Name ohne Namensraum.
struct Regeln {
    /// Text zählt nur innerhalb dieser Elemente. Leer: überall.
    text_in: &'static [&'static str],
    absatz: &'static [&'static str],
    tab: &'static [&'static str],
    umbruch: &'static [&'static str],
}

const WORD: Regeln = Regeln { text_in: &["t"], absatz: &["p", "tr"], tab: &["tab", "tc"], umbruch: &["br", "cr"] };
const FOLIE: Regeln = Regeln { text_in: &["t"], absatz: &["p"], tab: &["tab"], umbruch: &["br"] };
const IWORK_09: Regeln =
    Regeln { text_in: &["text-body"], absatz: &["p"], tab: &["tab"], umbruch: &["br", "lnbr", "pgbr"] };
const OPEN_DOCUMENT: Regeln =
    Regeln { text_in: &["body"], absatz: &["p", "h", "table-row"], tab: &["tab", "table-cell"], umbruch: &["line-break"] };

fn xml_text(xml: &[u8], r: &Regeln) -> Gelesen<String> {
    let mut leser = Reader::from_reader(xml);
    let mut puffer = Vec::new();
    let mut text = String::new();
    let mut innen = 0usize;
    let leer = |e: &BytesStart, text: &mut String| {
        let name = e.local_name();
        let n = name.as_ref();
        if r.tab.contains(&n) {
            text.push('\t');
        } else if r.umbruch.contains(&n) || r.absatz.contains(&n) {
            text.push('\n');
        } else if n == "s" {
            // OpenDocument: mehrere Leerzeichen
            let anzahl = e
                .try_get_attribute("text:c")
                .ok()
                .flatten()
                .and_then(|a| a.value.parse().ok())
                .unwrap_or(1usize);
            text.push_str(&" ".repeat(anzahl.min(100)));
        }
    };
    loop {
        match leser.read_event_into(&mut puffer).map_err(xml_fehler)? {
            Event::Start(e) => {
                let n = e.local_name();
                if r.text_in.contains(&n.as_ref()) {
                    innen += 1;
                }
                if r.tab.contains(&n.as_ref()) && n.as_ref() != "tc" && n.as_ref() != "table-cell" {
                    text.push('\t');
                }
            }
            Event::Empty(e) => leer(&e, &mut text),
            Event::End(e) => {
                let n = e.local_name();
                if r.text_in.contains(&n.as_ref()) {
                    innen = innen.saturating_sub(1);
                }
                if r.absatz.contains(&n.as_ref()) {
                    text.push('\n');
                } else if n.as_ref() == "tc" || n.as_ref() == "table-cell" {
                    text.push('\t');
                }
            }
            Event::Text(t) if innen > 0 || r.text_in.is_empty() => text.push_str(&t.xml10_content()),
            Event::GeneralRef(g) if innen > 0 || r.text_in.is_empty() => text.push_str(&referenz(&g)),
            Event::CData(t) if innen > 0 => text.push_str(&t.xml10_content()),
            Event::Eof => break,
            _ => {}
        }
        if text.len() > MAX_ZEICHEN {
            break;
        }
        puffer.clear();
    }
    Ok(text)
}

/// Pages und Keynote: Text aller Textspeicher in den IWA-Archiven unter
/// `Index/`, ohne Stilvorlagen und Verwaltungsdaten.
fn iwork(zip: &mut Zip) -> Gelesen<String> {
    let mut namen: Vec<String> = zip
        .file_names()
        .filter_map(Result::ok)
        .filter(|n| n.starts_with("Index/") && n.ends_with(".iwa"))
        .filter(|n| !["Stylesheet", "ViewState", "Metadata", "Annotation", "CalculationEngine"].iter().any(|x| n.contains(x)))
        .map(|n| n.into_owned())
        .collect();
    if namen.is_empty() {
        return iwork_09(zip);
    }
    // Document.iwa zuerst, der Rest in Namensfolge
    namen.sort_by_key(|n| (!n.ends_with("/Document.iwa"), n.clone()));
    let mut text = String::new();
    for n in namen {
        let daten = iwa_entpacken(&eintrag(zip, &n)?)?;
        for t in iwa_texte(&daten)? {
            text.push_str(&t);
            text.push('\n');
            if text.len() > MAX_ZEICHEN {
                return Ok(text);
            }
        }
    }
    Ok(text.replace(['\u{2028}', '\u{2029}'], "\n").replace('\u{fffc}', ""))
}

/// Pages und Keynote vor 2013 (iWork '09): Der Text steht als XML in
/// `index.xml` (Pages) oder `index.apxl` (Keynote), wahlweise gepackt (v0.0.9).
fn iwork_09(zip: &mut Zip) -> Gelesen<String> {
    for name in ["index.xml", "index.apxl", "index.xml.gz", "index.apxl.gz"] {
        let daten = match eintrag(zip, name) {
            Ok(d) => d,
            Err(e) if e.ist(Art::ZuGross) => return Err(e),
            Err(_) => continue,
        };
        let xml = if name.ends_with(".gz") {
            let mut aus = Vec::new();
            flate2::read::GzDecoder::new(&daten[..])
                .take(MAX_ENTPACKT + 1)
                .read_to_end(&mut aus)
                .map_err(|e| format!("iWork '09: {e}"))?;
            if aus.len() as u64 > MAX_ENTPACKT {
                return Err(Lesefehler::zu_gross(format!("{name} hat entpackt mehr als {} MB", MAX_ENTPACKT / (1024 * 1024))));
            }
            aus
        } else {
            daten
        };
        return xml_text(&xml, &IWORK_09);
    }
    Err("Pages/Keynote vor 2013 ohne lesbaren Text".into())
}

/// IWA: Blöcke aus 1 Byte Typ, 3 Byte Länge (little endian) und Snappy-Daten ohne Rahmen.
fn iwa_entpacken(daten: &[u8]) -> Gelesen<Vec<u8>> {
    iwa_entpacken_begrenzt(daten, MAX_ENTPACKT)
}

/// Wie [`iwa_entpacken`], insgesamt höchstens `grenze` Bytes. Die Größe
/// jedes Blocks steht in seinem Kopf und wird vor dem Entpacken geprüft.
fn iwa_entpacken_begrenzt(daten: &[u8], grenze: u64) -> Gelesen<Vec<u8>> {
    let mut aus = Vec::new();
    let mut i = 0;
    while i + 4 <= daten.len() {
        let n = daten[i + 1] as usize | (daten[i + 2] as usize) << 8 | (daten[i + 3] as usize) << 16;
        let block = daten.get(i + 4..i + 4 + n).ok_or("IWA: Block abgeschnitten")?;
        let laenge = snap::raw::decompress_len(block).map_err(|e| format!("IWA: {e}"))?;
        if (aus.len() + laenge) as u64 > grenze {
            return Err(Lesefehler::zu_gross(format!("IWA hat entpackt mehr als {} MB", grenze / (1024 * 1024))));
        }
        aus.extend(snap::raw::Decoder::new().decompress_vec(block).map_err(|e| format!("IWA: {e}"))?);
        i += 4 + n;
    }
    Ok(aus)
}

fn varint(b: &[u8], i: &mut usize) -> Gelesen<u64> {
    let mut wert = 0u64;
    for schiebe in (0..64).step_by(7) {
        let c = *b.get(*i).ok_or("IWA: Daten abgeschnitten")?;
        *i += 1;
        wert |= ((c & 0x7f) as u64) << schiebe;
        if c < 0x80 {
            return Ok(wert);
        }
    }
    Err("IWA: Zahl zu lang".into())
}

/// Felder einer Protobuf-Nachricht: (Nummer, Zahl, Bytes). Bei Zahlen sind die
/// Bytes leer, bei Bytes die Zahl 0.
type Feld<'a> = (u64, u64, &'a [u8]);

fn felder(b: &[u8]) -> Gelesen<Vec<Feld<'_>>> {
    let (mut liste, mut i) = (Vec::new(), 0);
    while i < b.len() {
        let schluessel = varint(b, &mut i)?;
        let (nr, art) = (schluessel >> 3, schluessel & 7);
        match art {
            0 => liste.push((nr, varint(b, &mut i)?, &b[0..0])),
            1 => i += 8,
            5 => i += 4,
            2 => {
                let n = varint(b, &mut i)? as usize;
                liste.push((nr, 0, b.get(i..i + n).ok_or("IWA: Feld abgeschnitten")?));
                i += n;
            }
            _ => return Err(format!("IWA: unbekannte Feldart {art}").into()),
        }
    }
    Ok(liste)
}

/// Texte der Textspeicher (Typ 2001, Feld 3) in einem entpackten Archiv. Das
/// Archiv ist eine Folge aus Länge, `ArchiveInfo` und den Nachrichten, deren
/// Typ und Länge in `ArchiveInfo.message_infos` (Feld 2) stehen.
fn iwa_texte(b: &[u8]) -> Gelesen<Vec<String>> {
    let (mut texte, mut i) = (Vec::new(), 0);
    while i < b.len() {
        let n = varint(b, &mut i)? as usize;
        let info = b.get(i..i + n).ok_or("IWA: Kopf abgeschnitten")?;
        i += n;
        for (nr, _, nachricht) in felder(info)? {
            if nr != 2 {
                continue;
            }
            let angaben = felder(nachricht)?;
            let typ = angaben.iter().find(|f| f.0 == 1).map(|f| f.1).unwrap_or(0);
            let laenge = angaben.iter().find(|f| f.0 == 3).map(|f| f.1 as usize).unwrap_or(0);
            let inhalt = b.get(i..i + laenge).ok_or("IWA: Nachricht abgeschnitten")?;
            i += laenge;
            if typ == 2001 {
                for (nr, _, t) in felder(inhalt)? {
                    if nr == 3 {
                        texte.push(String::from_utf8_lossy(t).into_owned());
                    }
                }
            }
        }
    }
    Ok(texte)
}

/// Excel: eine Seite je Tabellenblatt, beginnend mit dem Namen des Blatts.
fn excel(zip: &mut Zip) -> Gelesen<Vec<String>> {
    let geteilt = match eintrag(zip, "xl/sharedStrings.xml") {
        Ok(xml) => geteilte_texte(&xml)?,
        Err(_) => Vec::new(),
    };
    // Blätter in der Reihenfolge der Arbeitsmappe, Datei über die Beziehungen
    let blaetter = blaetter(&eintrag(zip, "xl/workbook.xml")?)?;
    let ziele = beziehungen(&eintrag(zip, "xl/_rels/workbook.xml.rels").unwrap_or_default())?;
    let mut seiten = Vec::new();
    for (name, rid) in blaetter {
        let Some(ziel) = ziele.get(&rid) else { continue };
        let pfad = match ziel.strip_prefix('/') {
            Some(absolut) => absolut.to_string(),
            None => format!("xl/{ziel}"),
        };
        let Ok(xml) = eintrag(zip, &pfad) else { continue };
        seiten.push(format!("{name}\n{}", blatt(&xml, &geteilt)?));
    }
    Ok(seiten)
}

fn attribut(e: &BytesStart, name: &str) -> Option<String> {
    e.try_get_attribute(name)
        .ok()
        .flatten()
        .and_then(|a| a.normalized_value(quick_xml::XmlVersion::Implicit1_0).ok().map(|v| v.into_owned()))
}

/// Text einer Referenz im XML (`&amp;`, `&#8364;`). Seit quick-xml 0.38 kommen
/// Referenzen als eigenes Ereignis und nicht mehr im Text. Unbekannte Namen
/// bleiben als `&name;` stehen, damit nichts still verloren geht (v0.1.5).
fn referenz(g: &BytesRef) -> String {
    if let Ok(Some(c)) = g.resolve_char_ref() {
        return c.to_string();
    }
    let name: &str = g;
    match quick_xml::escape::resolve_predefined_entity(name) {
        Some(t) => t.to_string(),
        None if g.is_char_ref() => String::new(),
        None => format!("&{name};"),
    }
}

fn geteilte_texte(xml: &[u8]) -> Gelesen<Vec<String>> {
    let mut leser = Reader::from_reader(xml);
    let mut puffer = Vec::new();
    let (mut liste, mut aktuell, mut in_t) = (Vec::new(), String::new(), false);
    loop {
        match leser.read_event_into(&mut puffer).map_err(xml_fehler)? {
            Event::Start(e) if e.local_name().as_ref() == "t" => in_t = true,
            Event::End(e) if e.local_name().as_ref() == "t" => in_t = false,
            Event::End(e) if e.local_name().as_ref() == "si" => liste.push(std::mem::take(&mut aktuell)),
            Event::Text(t) if in_t => aktuell.push_str(&t.xml10_content()),
            Event::GeneralRef(g) if in_t => aktuell.push_str(&referenz(&g)),
            Event::Eof => break,
            _ => {}
        }
        puffer.clear();
    }
    Ok(liste)
}

/// Name und Beziehungs-Id der Blätter aus `workbook.xml`.
fn blaetter(xml: &[u8]) -> Gelesen<Vec<(String, String)>> {
    let mut leser = Reader::from_reader(xml);
    let mut puffer = Vec::new();
    let mut liste = Vec::new();
    loop {
        match leser.read_event_into(&mut puffer).map_err(xml_fehler)? {
            Event::Start(e) | Event::Empty(e) if e.local_name().as_ref() == "sheet" => {
                if let (Some(name), Some(rid)) = (attribut(&e, "name"), attribut(&e, "r:id")) {
                    liste.push((name, rid));
                }
            }
            Event::Eof => break,
            _ => {}
        }
        puffer.clear();
    }
    Ok(liste)
}

/// Beziehungen Id → Ziel aus einer `.rels`-Datei.
fn beziehungen(xml: &[u8]) -> Gelesen<HashMap<String, String>> {
    let mut leser = Reader::from_reader(xml);
    let mut puffer = Vec::new();
    let mut ziele = HashMap::new();
    loop {
        match leser.read_event_into(&mut puffer).map_err(xml_fehler)? {
            Event::Start(e) | Event::Empty(e) if e.local_name().as_ref() == "Relationship" => {
                if let (Some(id), Some(ziel)) = (attribut(&e, "Id"), attribut(&e, "Target")) {
                    ziele.insert(id, ziel);
                }
            }
            Event::Eof => break,
            _ => {}
        }
        puffer.clear();
    }
    Ok(ziele)
}

/// Zellen eines Blatts: Zellen mit Tab, Zeilen mit Zeilenumbruch.
fn blatt(xml: &[u8], geteilt: &[String]) -> Gelesen<String> {
    let mut leser = Reader::from_reader(xml);
    let mut puffer = Vec::new();
    let mut text = String::new();
    let (mut typ, mut wert, mut in_wert, mut zellen) = (String::new(), String::new(), false, Vec::<String>::new());
    loop {
        match leser.read_event_into(&mut puffer).map_err(xml_fehler)? {
            Event::Start(e) => match e.local_name().as_ref() {
                "c" => {
                    typ = attribut(&e, "t").unwrap_or_default();
                    wert.clear();
                }
                "v" | "t" => in_wert = true,
                _ => {}
            },
            Event::End(e) => match e.local_name().as_ref() {
                "v" | "t" => in_wert = false,
                "c" => {
                    let w = match typ.as_str() {
                        "s" => wert.trim().parse::<usize>().ok().and_then(|i| geteilt.get(i)).cloned().unwrap_or_default(),
                        "b" => String::new(),
                        _ => wert.clone(),
                    };
                    if !w.trim().is_empty() {
                        zellen.push(w);
                    }
                }
                "row" if !zellen.is_empty() => {
                    text.push_str(&zellen.join("\t"));
                    text.push('\n');
                    zellen.clear();
                }
                _ => {}
            },
            Event::Text(t) if in_wert => wert.push_str(&t.xml10_content()),
            Event::GeneralRef(g) if in_wert => wert.push_str(&referenz(&g)),
            Event::Eof => break,
            _ => {}
        }
        if text.len() > MAX_ZEICHEN {
            break;
        }
        puffer.clear();
    }
    Ok(text)
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::Write;

    fn zip_schreiben(pfad: &Path, eintraege: &[(&str, &str)]) {
        let mut z = zip::ZipWriter::new(std::fs::File::create(pfad).unwrap());
        for (name, inhalt) in eintraege {
            z.start_file(*name, zip::write::SimpleFileOptions::default()).unwrap();
            z.write_all(inhalt.as_bytes()).unwrap();
        }
        z.finish().unwrap();
    }

    fn texte(i: &Inhalt) -> Vec<&str> {
        i.seiten.iter().map(|s| s.text.as_str()).collect()
    }

    #[test]
    fn word() {
        let tmp = tempfile::tempdir().unwrap();
        let p = tmp.path().join("Brief.docx");
        zip_schreiben(
            &p,
            &[(
                "word/document.xml",
                r#"<w:document xmlns:w="w"><w:body>
                   <w:p><w:r><w:t>Sehr geehrte</w:t></w:r><w:r><w:t xml:space="preserve"> Damen &amp; Herren,</w:t></w:r></w:p>
                   <w:p><w:r><w:instrText>PAGE</w:instrText><w:t>Betrag</w:t><w:tab/><w:t>12,00 &#8364; &#x2013; &lt;netto&gt;</w:t></w:r></w:p>
                   </w:body></w:document>"#,
            )],
        );
        let i = lesen(&p).unwrap();
        assert_eq!(texte(&i), ["Sehr geehrte Damen & Herren,\nBetrag\t12,00 € – <netto>"]);
    }

    #[test]
    fn excel_je_blatt() {
        let tmp = tempfile::tempdir().unwrap();
        let p = tmp.path().join("Haushalt.xlsm");
        zip_schreiben(
            &p,
            &[
                (
                    "xl/workbook.xml",
                    r#"<workbook xmlns:r="r"><sheets><sheet name="Strom &amp; W&#228;rme" sheetId="1" r:id="rId1"/><sheet name="Gas" sheetId="2" r:id="rId2"/></sheets></workbook>"#,
                ),
                (
                    "xl/_rels/workbook.xml.rels",
                    r#"<Relationships><Relationship Id="rId2" Target="worksheets/sheet2.xml"/><Relationship Id="rId1" Target="/xl/worksheets/sheet1.xml"/></Relationships>"#,
                ),
                ("xl/sharedStrings.xml", r#"<sst><si><t>EnBW &amp; Co</t></si><si><r><t>Abschlag </t></r><r><t>Juli</t></r></si></sst>"#),
                (
                    "xl/worksheets/sheet1.xml",
                    r#"<worksheet><sheetData><row><c t="s"><v>0</v></c><c t="s"><v>1</v></c><c><v>89.5</v></c></row>
                       <row><c t="inlineStr"><is><t>Summe</t></is></c><c t="b"><v>1</v></c></row></sheetData></worksheet>"#,
                ),
                ("xl/worksheets/sheet2.xml", r#"<worksheet><sheetData><row><c t="str"><v>Stadtwerke &quot;Nord&quot;</v></c></row></sheetData></worksheet>"#),
            ],
        );
        let i = lesen(&p).unwrap();
        assert_eq!(texte(&i), ["Strom & Wärme\nEnBW & Co\tAbschlag Juli\t89.5\nSumme", "Gas\nStadtwerke \"Nord\""]);
        assert_eq!(i.seiten[1].nr, 2);
    }

    #[test]
    fn powerpoint_je_folie_in_reihenfolge() {
        let tmp = tempfile::tempdir().unwrap();
        let p = tmp.path().join("Vortrag.pptx");
        zip_schreiben(
            &p,
            &[
                ("ppt/slides/slide10.xml", r#"<p:sld><a:p><a:t>Zehn</a:t></a:p></p:sld>"#),
                ("ppt/slides/slide2.xml", r#"<p:sld><a:p><a:t>Zwei</a:t></a:p><a:p><a:t>b</a:t></a:p></p:sld>"#),
            ],
        );
        assert_eq!(texte(&lesen(&p).unwrap()), ["Zwei\nb", "Zehn"]);
    }

    #[test]
    fn open_document_und_text() {
        let tmp = tempfile::tempdir().unwrap();
        let p = tmp.path().join("Notiz.odt");
        zip_schreiben(
            &p,
            &[(
                "content.xml",
                r#"<office:document-content><office:automatic-styles><style:style/></office:automatic-styles>
                   <office:body><office:text><text:h>Titel</text:h><text:p>a<text:s text:c="2"/>b<text:span>c</text:span></text:p></office:text></office:body></office:document-content>"#,
            )],
        );
        assert_eq!(texte(&lesen(&p).unwrap()), ["Titel\na  bc"]);

        let t = tmp.path().join("alt.txt");
        std::fs::write(&t, b"Gr\xfc\xdfe").unwrap();
        assert_eq!(texte(&lesen(&t).unwrap()), ["Grüße"]);
        let m = tmp.path().join("neu.md");
        std::fs::write(&m, "\u{feff}# Überschrift\n").unwrap();
        assert_eq!(texte(&lesen(&m).unwrap()), ["# Überschrift"]);
    }

    /// Baut ein IWA-Archiv mit einem Textspeicher und einer anderen Nachricht.
    fn iwa(texte: &[&str]) -> Vec<u8> {
        fn v(mut n: u64, aus: &mut Vec<u8>) {
            loop {
                let b = (n & 0x7f) as u8;
                n >>= 7;
                if n == 0 {
                    aus.push(b);
                    break;
                }
                aus.push(b | 0x80);
            }
        }
        let mut speicher = Vec::new();
        for t in texte {
            speicher.push(3 << 3 | 2);
            v(t.len() as u64, &mut speicher);
            speicher.extend_from_slice(t.as_bytes());
        }
        let anderes = b"\x08\x05".to_vec();
        let info_fuer = |typ: u64, laenge: usize| {
            let mut m = Vec::new();
            m.push(1 << 3);
            v(typ, &mut m);
            m.push(3 << 3);
            v(laenge as u64, &mut m);
            m
        };
        let mut info = Vec::new();
        for m in [info_fuer(2001, speicher.len()), info_fuer(7, anderes.len())] {
            info.push(2 << 3 | 2);
            v(m.len() as u64, &mut info);
            info.extend(m);
        }
        let mut roh = Vec::new();
        v(info.len() as u64, &mut roh);
        roh.extend(info);
        roh.extend(speicher);
        roh.extend(anderes);
        let gepackt = snap::raw::Encoder::new().compress_vec(&roh).unwrap();
        let mut datei = vec![0u8, gepackt.len() as u8, (gepackt.len() >> 8) as u8, (gepackt.len() >> 16) as u8];
        datei.extend(gepackt);
        datei
    }

    #[test]
    fn pages() {
        let tmp = tempfile::tempdir().unwrap();
        let p = tmp.path().join("Brief.pages");
        let mut z = zip::ZipWriter::new(std::fs::File::create(&p).unwrap());
        for (name, daten) in [
            ("Index/Document.iwa", iwa(&["Sehr geehrte\u{2028}Damen\u{fffc}", "Fußzeile"])),
            ("Index/DocumentStylesheet-1.iwa", iwa(&["Stilname"])),
        ] {
            z.start_file(name, zip::write::SimpleFileOptions::default()).unwrap();
            z.write_all(&daten).unwrap();
        }
        z.finish().unwrap();
        assert_eq!(texte(&lesen(&p).unwrap()), ["Sehr geehrte\nDamen\nFußzeile"]);
    }

    fn schreiben(dir: &Path, name: &str, daten: &[u8]) -> std::path::PathBuf {
        let p = dir.join(name);
        std::fs::write(&p, daten).unwrap();
        p
    }

    /// Hinter alten Endungen steckt vieles (v0.0.9), geprüft in v0.1.2.
    #[test]
    fn alte_endungen_mit_anderem_inhalt() {
        let tmp = tempfile::tempdir().unwrap();
        let d = tmp.path();
        // Neues Format mit alter Endung
        let doc = d.join("neu.doc");
        zip_schreiben(&doc, &[("word/document.xml", r#"<w:document><w:body><w:p><w:r><w:t>Neu als doc</w:t></w:r></w:p></w:body></w:document>"#)]);
        assert_eq!(texte(&lesen(&doc).unwrap()), ["Neu als doc"]);
        let xls = d.join("neu.xls");
        zip_schreiben(
            &xls,
            &[
                ("xl/workbook.xml", r#"<workbook><sheets><sheet name="Blatt" r:id="rId1"/></sheets></workbook>"#),
                ("xl/_rels/workbook.xml.rels", r#"<Relationships><Relationship Id="rId1" Target="worksheets/s.xml"/></Relationships>"#),
                ("xl/worksheets/s.xml", r#"<worksheet><sheetData><row><c t="str"><v>Zelle</v></c></row></sheetData></worksheet>"#),
            ],
        );
        assert_eq!(texte(&lesen(&xls).unwrap()), ["Blatt\nZelle"]);
        // PowerPoint im neuen Format mit alter Endung: kein Leser, höchstens grob
        let ppt = d.join("neu.ppt");
        zip_schreiben(&ppt, &[("ppt/slides/slide1.xml", "<p:sld/>")]);
        match lesen(&ppt) {
            Ok(i) => assert_eq!(i.hinweis, Some(crate::textformate::GROB)),
            Err(f) => assert!(f.meldung.contains("PowerPoint"), "{f}"),
        }
        // RTF, HTML und Text mit alter Endung
        let rtf = schreiben(d, "rtf.doc", br"{\rtf1\ansi Hallo aus RTF\par}");
        assert_eq!(texte(&lesen(&rtf).unwrap()), ["Hallo aus RTF"]);
        let html = schreiben(d, "html.xls", b"<html><body><p>Tabelle als HTML</p></body></html>");
        assert!(texte(&lesen(&html).unwrap())[0].contains("Tabelle als HTML"));
        let text = schreiben(d, "daten.doc", "Name;Ort\nKim;Stuttgart\n".as_bytes());
        assert_eq!(texte(&lesen(&text).unwrap()), ["Name;Ort\nKim;Stuttgart"]);
        // Fremdes Binärformat ohne lesbaren Text
        let fremd = schreiben(d, "fremd.doc", &[0u8, 1, 2, 3, 0xFF, 0xFE, 7, 0, 9, 1]);
        assert_eq!(lesen(&fremd).unwrap_err().meldung, crate::altoffice::VOR_97);
    }

    /// Scheitert jeder Leser, kommen lesbare Zeichenfolgen ins Register (v0.0.9).
    #[test]
    fn grober_rueckfall() {
        let tmp = tempfile::tempdir().unwrap();
        let mut daten = vec![0u8, 1, 2, 3];
        for satz in ["Rechnung der Stadtwerke Stuttgart", "Abschlag fuer den Monat Juli", "Kundennummer und Vertragskonto"] {
            daten.extend_from_slice(satz.as_bytes());
            daten.extend_from_slice(&[0, 0, 1, 2]);
        }
        let i = lesen(&schreiben(tmp.path(), "alt.doc", &daten)).unwrap();
        assert_eq!(i.hinweis, Some(crate::textformate::GROB));
        assert!(i.seiten[0].text.contains("Stadtwerke Stuttgart"), "{:?}", i.seiten[0].text);
        // Andere Endungen bekommen keinen Rückfall
        assert!(lesen(&schreiben(tmp.path(), "alt.docx", &daten)).is_err());
    }

    #[test]
    fn weitere_textformate_nach_endung() {
        let tmp = tempfile::tempdir().unwrap();
        let d = tmp.path();
        assert_eq!(texte(&lesen(&schreiben(d, "a.rtf", br"{\rtf1 Brief\par}")).unwrap()), ["Brief"]);
        assert_eq!(texte(&lesen(&schreiben(d, "a.csv", b"a;b\n1;2\n")).unwrap()), ["a;b\n1;2"]);
        assert_eq!(texte(&lesen(&schreiben(d, "a.log", b"Start\n")).unwrap()), ["Start"]);
        assert!(texte(&lesen(&schreiben(d, "a.htm", b"<html><body>Seite</body></html>")).unwrap())[0].contains("Seite"));
        assert!(texte(&lesen(&schreiben(d, "a.vcf", b"BEGIN:VCARD\r\nFN:Kim Sieber\r\nEND:VCARD\r\n")).unwrap())[0]
            .contains("Kim Sieber"));
        assert_eq!(lesen(&schreiben(d, "a.abc", b"x")).unwrap_err().meldung, "Format abc wird nicht gelesen");
    }

    #[test]
    fn word_mit_tabelle_und_cdata() {
        let tmp = tempfile::tempdir().unwrap();
        let p = tmp.path().join("Tabelle.docx");
        zip_schreiben(
            &p,
            &[(
                "word/document.xml",
                r#"<w:document><w:body><w:tbl><w:tr><w:tc><w:p><w:r><w:t>A1</w:t></w:r></w:p></w:tc><w:tc><w:p><w:r><w:t><![CDATA[B1]]></w:t></w:r></w:p></w:tc></w:tr></w:tbl><w:p><w:r><w:t>X</w:t><w:br/><w:t>Y</w:t></w:r></w:p></w:body></w:document>"#,
            )],
        );
        let t = lesen(&p).unwrap().seiten[0].text.clone();
        assert!(t.contains("A1") && t.contains("B1") && t.contains('\t'), "{t:?}");
        assert!(t.ends_with("X\nY"), "{t:?}");
        let kaputt = tmp.path().join("kaputt.docx");
        zip_schreiben(&kaputt, &[("word/document.xml", "<w:document><w:t>a</w:x>")]);
        assert!(lesen(&kaputt).unwrap_err().meldung.starts_with("XML"));
        let ohne = tmp.path().join("ohne.docx");
        zip_schreiben(&ohne, &[("anderes.xml", "<a/>")]);
        assert!(lesen(&ohne).unwrap_err().meldung.contains("fehlt im Dokument"));
    }

    /// Pages und Keynote vor 2013: XML in `index.xml` oder gepackt (v0.0.9).
    #[test]
    fn iwork_09() {
        let tmp = tempfile::tempdir().unwrap();
        let xml = r#"<sl:document><sl:stylesheet>Stil</sl:stylesheet><sf:text-body><sf:p>Hallo<sf:tab/>Welt<sf:br/>Zeile</sf:p></sf:text-body></sl:document>"#;
        let pages = tmp.path().join("alt.pages");
        zip_schreiben(&pages, &[("index.xml", xml)]);
        assert_eq!(texte(&lesen(&pages).unwrap()), ["Hallo\tWelt\nZeile"]);

        let key = tmp.path().join("alt.key");
        let mut gz = flate2::write::GzEncoder::new(Vec::new(), flate2::Compression::default());
        gz.write_all(xml.as_bytes()).unwrap();
        let gepackt = gz.finish().unwrap();
        let mut z = zip::ZipWriter::new(std::fs::File::create(&key).unwrap());
        z.start_file("index.apxl.gz", zip::write::SimpleFileOptions::default()).unwrap();
        z.write_all(&gepackt).unwrap();
        z.finish().unwrap();
        assert_eq!(texte(&lesen(&key).unwrap()), ["Hallo\tWelt\nZeile"]);

        // Kein Text: höchstens grob, sonst die Meldung
        let leer = tmp.path().join("leer.pages");
        zip_schreiben(&leer, &[("x", "")]);
        match lesen(&leer) {
            Ok(i) => assert_eq!(i.hinweis, Some(crate::textformate::GROB)),
            Err(f) => assert!(f.meldung.contains("vor 2013"), "{f}"),
        }
    }

    #[test]
    fn iwa_fehler() {
        // Block länger als die Daten
        assert!(iwa_entpacken(&[0, 10, 0, 0, 1, 2]).unwrap_err().meldung.contains("abgeschnitten"));
        // Zahl ohne Ende, zu lang, abgeschnitten
        let mut i = 0;
        assert!(varint(&[0xFF; 11], &mut i).unwrap_err().meldung.contains("zu lang"));
        i = 0;
        assert!(varint(&[0x80], &mut i).unwrap_err().meldung.contains("abgeschnitten"));
        // Feldarten: 1 (8 Byte) und 5 (4 Byte) werden übersprungen, 3 ist unbekannt
        let f = felder(&[1 << 3 | 1, 0, 0, 0, 0, 0, 0, 0, 0, 2 << 3 | 5, 0, 0, 0, 0, 3 << 3, 7]).unwrap();
        assert_eq!(f, vec![(3, 7, &[][..])]);
        assert!(felder(&[1 << 3 | 3]).unwrap_err().meldung.contains("Feldart"));
        assert!(felder(&[1 << 3 | 2, 5, 1]).unwrap_err().meldung.contains("Feld abgeschnitten"));
        assert!(iwa_texte(&[5, 1]).unwrap_err().meldung.contains("Kopf"));
    }

    /// Fehlerpfade beim Lesen (v0.1.2): fehlende Dateien, kaputte Archive.
    #[test]
    fn fehlende_und_kaputte_dateien() {
        let tmp = tempfile::tempdir().unwrap();
        for name in ["fehlt.txt", "fehlt.rtf", "fehlt.csv", "fehlt.htm", "fehlt.vcf", "fehlt.docx"] {
            assert!(lesen(&tmp.path().join(name)).is_err(), "{name}");
        }
        // iWork '09 gepackt, aber kein gzip
        let gz = tmp.path().join("kaputt.pages");
        zip_schreiben(&gz, &[("index.xml.gz", "kein gzip")]);
        match lesen(&gz) {
            Ok(i) => assert_eq!(i.hinweis, Some(crate::textformate::GROB)),
            Err(f) => assert!(f.meldung.starts_with("iWork '09"), "{f}"),
        }
        // IWA mit kaputtem Snappy-Block
        let iwa_kaputt = tmp.path().join("kaputt.key");
        let mut z = zip::ZipWriter::new(std::fs::File::create(&iwa_kaputt).unwrap());
        z.start_file("Index/Document.iwa", zip::write::SimpleFileOptions::default()).unwrap();
        z.write_all(&[0, 3, 0, 0, 0xFF, 0xFF, 0xFF]).unwrap();
        z.finish().unwrap();
        match lesen(&iwa_kaputt) {
            Ok(i) => assert_eq!(i.hinweis, Some(crate::textformate::GROB)),
            Err(f) => assert!(f.meldung.starts_with("IWA"), "{f}"),
        }
    }

    /// Mehrere Archive: Document.iwa zuerst, dann nach Namen (v0.1.2).
    #[test]
    fn pages_mit_mehreren_archiven() {
        let tmp = tempfile::tempdir().unwrap();
        let p = tmp.path().join("Bericht.pages");
        let mut z = zip::ZipWriter::new(std::fs::File::create(&p).unwrap());
        for (name, daten) in [
            ("Index/Tables/Tile-2.iwa", iwa(&["Zelle B"])),
            ("Index/Tables/Tile-1.iwa", iwa(&["Zelle A"])),
            ("Index/Document.iwa", iwa(&["Haupttext"])),
        ] {
            z.start_file(name, zip::write::SimpleFileOptions::default()).unwrap();
            z.write_all(&daten).unwrap();
        }
        z.finish().unwrap();
        assert_eq!(texte(&lesen(&p).unwrap()), ["Haupttext\nZelle A\nZelle B"]);
    }

    #[test]
    fn fehler_und_grenzen() {
        let tmp = tempfile::tempdir().unwrap();
        let p = tmp.path().join("kaputt.docx");
        std::fs::write(&p, b"kein zip").unwrap();
        assert!(lesen(&p).unwrap_err().meldung.contains("kein gültiges Office-Dokument"));
        assert!(lesen(Path::new("x.doc")).is_err());
        assert_eq!(kuerzen("ä".repeat(MAX_ZEICHEN)).len(), MAX_ZEICHEN);
    }

    #[test]
    fn grosse_textdatei_wird_gekuerzt_mit_hinweis() {
        // v0.1.5: nur der Anfang, das Register vermerkt die Kürzung
        let tmp = tempfile::tempdir().unwrap();
        let p = tmp.path().join("gross.log");
        let zeile = "2026-11-28 12:00:00 Eintrag mit Umlaut ä\n";
        let anzahl = MAX_TEXTDATEI as usize / zeile.len() + 100;
        std::fs::write(&p, zeile.repeat(anzahl)).unwrap();
        let i = lesen(&p).unwrap();
        assert_eq!(i.hinweis, Some(GEKUERZT));
        assert!(i.seiten[0].text.starts_with("2026-11-28") && i.seiten[0].text.len() <= MAX_ZEICHEN);
        // Klein: kein Hinweis
        let k = tmp.path().join("klein.log");
        std::fs::write(&k, zeile).unwrap();
        assert_eq!(lesen(&k).unwrap().hinweis, None);
    }

    #[test]
    fn kuerzen_schneidet_kein_zeichen_an() {
        let tmp = tempfile::tempdir().unwrap();
        let p = tmp.path().join("t.txt");
        std::fs::write(&p, "abcä").unwrap();
        // ä ist 2 Byte: nach 4 Byte zerschnitten, fällt also weg
        assert_eq!(roh_anfang(&p, 4).unwrap(), (b"abc".to_vec(), true));
        assert_eq!(roh_anfang(&p, 5).unwrap(), ("abcä".as_bytes().to_vec(), false));
        // Kein UTF-8: bleibt, wie es ist
        std::fs::write(&p, b"ab\xe4\xe4cd").unwrap();
        assert_eq!(roh_anfang(&p, 4).unwrap(), (b"ab\xe4\xe4".to_vec(), true));
    }

    #[test]
    fn entpackte_eintraege_sind_begrenzt() {
        let tmp = tempfile::tempdir().unwrap();
        let p = tmp.path().join("bombe.docx");
        zip_schreiben(&p, &[("word/document.xml", &"x".repeat(5000))]);
        let mut zip = oeffnen(&p).unwrap();
        let fehler = eintrag_begrenzt(&mut zip, "word/document.xml", 1000).unwrap_err();
        assert!(fehler.ist(Art::ZuGross) && fehler.meldung.starts_with("zu groß: "), "{fehler}");
        assert_eq!(eintrag_begrenzt(&mut zip, "word/document.xml", 5000).unwrap().len(), 5000);
        // IWA: die Größe jedes Blocks wird vor dem Entpacken geprüft
        let daten = iwa(&["Text"]);
        assert!(iwa_entpacken_begrenzt(&daten, 3).unwrap_err().ist(Art::ZuGross));
        assert!(iwa_entpacken_begrenzt(&daten, 1000).is_ok());
    }

    #[test]
    fn verschluesselte_alte_datei_ohne_groben_rueckfall() {
        // Excel 5 mit Kennwortschutz (FILEPASS): Der grobe Rückfall läse nur
        // Zufallszeichen. Entschieden wird an der Art, nicht am Text (v0.1.7).
        let satz = |art: u16, inhalt: &[u8]| {
            let mut s = art.to_le_bytes().to_vec();
            s.extend((inhalt.len() as u16).to_le_bytes());
            s.extend(inhalt);
            s
        };
        let mut d = satz(0x0809, &[0, 5, 5, 0, 0, 0, 0, 0]);
        d.extend(satz(0x002F, &[0, 0, 0, 0]));
        d.extend(satz(0x000A, &[]));
        // Lesbarer Text in einem weiteren Datensatz: Ihn fände der Rückfall
        d.extend(satz(0x0099, b"Lesbarer Text, den der Rueckfall sonst finden wuerde"));
        let tmp = tempfile::tempdir().unwrap();
        let p = tmp.path().join("geschuetzt.xls");
        std::fs::write(&p, d).unwrap();
        let f = lesen(&p).unwrap_err();
        assert!(f.ist(Art::Verschluesselt), "{f}");
    }

    #[test]
    fn zu_grosse_alte_dateien_ohne_groben_rueckfall() {
        // Dünn belegte Dateien: groß laut Dateisystem, ohne Platz zu kosten
        let tmp = tempfile::tempdir().unwrap();
        for name in ["riesig.doc", "riesig.pages"] {
            let p = tmp.path().join(name);
            std::fs::File::create(&p).unwrap().set_len(MAX_ENTPACKT + 1).unwrap();
            let fehler = lesen(&p).unwrap_err();
            assert!(!fehler.meldung.is_empty(), "{name}");
            if name.ends_with(".doc") {
                assert!(fehler.ist(Art::ZuGross) && fehler.meldung.starts_with("zu groß: "), "{fehler}");
            }
        }
    }
}
