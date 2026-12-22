//! Vollständige lokale Prüfmappe. Erst die zuletzt geschriebene und
//! gegengelesene Inhaltsliste schließt eine Ausgabe ab.
use super::{seq, R, V};
use crate::plan::Plan;
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use std::collections::BTreeSet;
use std::fs::{File, OpenOptions};
use std::io::{BufWriter, Read, Write};
use std::path::{Path, PathBuf};
mod tabellen;
#[cfg(test)]
mod tests;

const VERSION: &str = "kionov.struct-dossier/1";
const INDEX: &str = "Inhalt.json";
const HTML: &str = "Statik.html";
const JSON: &str = "Rechendaten.json";
const BLOCK: usize = 900000;
#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct Inhalt {
    schema: String,
    run: String,
    subject: String,
    source: crate::plan::Bezug,
    tables: String,
    approved: bool,
    files: Vec<Datei>,
}
#[derive(Serialize, Deserialize, PartialEq, Eq)]
#[serde(deny_unknown_fields)]
struct Datei {
    path: String,
    rows: Option<usize>,
    bytes: u64,
    sha256: String,
}
struct Zaehler {
    file: File,
    hash: Sha256,
    bytes: u64,
}
impl Write for Zaehler {
    fn write(&mut self, buf: &[u8]) -> std::io::Result<usize> {
        let n = self.file.write(buf)?;
        self.hash.update(&buf[..n]);
        self.bytes += n as u64;
        Ok(n)
    }
    fn flush(&mut self) -> std::io::Result<()> {
        self.file.flush()
    }
}
fn fehler(e: impl ToString) -> String {
    e.to_string()
}
fn neu(path: &Path) -> R<File> {
    OpenOptions::new()
        .create_new(true)
        .write(true)
        .open(path)
        .map_err(|e| format!("{} · {e}", path.display()))
}
fn erstellen(path: &Path, name: &str) -> R<BufWriter<Zaehler>> {
    Ok(BufWriter::with_capacity(
        256 * 1024,
        Zaehler {
            file: neu(&path.join(name))?,
            hash: Sha256::new(),
            bytes: 0,
        },
    ))
}
fn abschliessen(w: BufWriter<Zaehler>, name: String, rows: Option<usize>) -> R<Datei> {
    let a = w.into_inner().map_err(fehler)?;
    a.file.sync_all().map_err(fehler)?;
    Ok(Datei {
        path: name,
        rows,
        bytes: a.bytes,
        sha256: format!("sha256:{:x}", a.hash.finalize()),
    })
}
fn ausgeben(path: &Path, name: &str, v: impl FnOnce(&mut dyn Write) -> R<()>) -> R<Datei> {
    let mut f = erstellen(path, name)?;
    v(&mut f)?;
    abschliessen(f, name.to_owned(), None)
}
struct Tabelle<'a> {
    root: &'a Path,
    files: &'a mut Vec<Datei>,
    titel: &'static str,
    spalten: &'static str,
    anzahl: usize,
    name: String,
    block: usize,
    zeilen: usize,
    puffer: String,
    ausgabe: Option<BufWriter<Zaehler>>,
}
impl<'a> Tabelle<'a> {
    fn neu(
        root: &'a Path,
        files: &'a mut Vec<Datei>,
        titel: &'static str,
        spalten: &'static str,
    ) -> Self {
        Self {
            root,
            files,
            titel,
            spalten,
            anzahl: spalten.split(';').count(),
            name: String::new(),
            block: 0,
            zeilen: 0,
            puffer: String::new(),
            ausgabe: None,
        }
    }
    fn anfang(&mut self) -> R<()> {
        if self.zeilen == BLOCK {
            self.ende()?;
        }
        if self.ausgabe.is_none() {
            self.block += 1;
            self.name = format!("{}-{:02}.csv", self.titel, self.block);
            let mut a = erstellen(self.root, &self.name)?;
            write!(a, "\u{feff}{}\r\n", self.spalten).map_err(fehler)?;
            self.ausgabe = Some(a);
        }
        Ok(())
    }
    fn zeile(&mut self, werte: &[&V], mehr: &[(&V, usize)]) -> R<()> {
        self.anfang()?;
        self.puffer.clear();
        let mut i = 0;
        let mut zelle = |v: &V| {
            if i > 0 {
                self.puffer.push(';');
            }
            i += 1;
            match v {
                V::Null => {}
                V::Number(n) => self.puffer.push_str(&n.to_string().replace('.', ",")),
                V::String(y) => feld(&mut self.puffer, y),
                V::Bool(b) => self.puffer.push_str(if *b { "ja" } else { "nein" }),
                _ => feld(&mut self.puffer, &v.to_string()),
            }
        };
        for x in werte {
            zelle(x)
        }
        for &(liste, n) in mehr {
            if seq(liste).len() != n {
                return Err(format!("{} · Unvollständiger Vektor.", self.name));
            }
            for x in seq(liste) {
                if !x.is_number() {
                    return Err(format!("{} · Zahlenwert fehlt.", self.name));
                }
                zelle(x);
            }
        }
        if i != self.anzahl {
            return Err(format!("{} · Spaltenanzahl stimmt nicht.", self.name));
        }
        self.puffer.push_str("\r\n");
        self.ausgabe
            .as_mut()
            .unwrap()
            .write_all(self.puffer.as_bytes())
            .map_err(fehler)?;
        self.zeilen += 1;
        Ok(())
    }
    fn ende(&mut self) -> R<()> {
        if let Some(a) = self.ausgabe.take() {
            self.files
                .push(abschliessen(a, self.name.clone(), Some(self.zeilen))?);
            self.zeilen = 0;
        }
        Ok(())
    }
}
fn feld(s: &mut String, text: &str) {
    s.push('"');
    if text.trim_start().starts_with(['=', '+', '-', '@']) || text.starts_with(['\t', '\n', '\r']) {
        s.push('\'');
    }
    for c in text.chars() {
        if c == '"' {
            s.push(c)
        }
        s.push(if c.is_control() { ' ' } else { c });
    }
    s.push('"');
}
pub(crate) fn schreiben(ziel: &Path, d: &V, p: &Plan) -> R<()> {
    p.aktuell()?;
    let run = d["run"]
        .as_str()
        .filter(|x| x.starts_with("sha256:"))
        .ok_or("Kein aktueller Lauf.")?;
    if d["source"] != serde_json::to_value(&p.bezug).map_err(fehler)?
        || d["designApproved"] != false
        || seq(&d["cases"]).is_empty()
        || seq(&d["cases"]).len() != seq(&d["results"]).len()
    {
        return Err("Unvollständige oder abweichende Rechendaten.".into());
    }
    let mut html = super::html(d)?;
    std::fs::create_dir(ziel).map_err(|e| format!("Neuen Ausgabeordner wählen · {e}"))?;
    let mut files = vec![ausgeben(ziel, JSON, |w| {
        serde_json::to_writer(w, d).map_err(fehler)
    })?];
    tabellen::erstellen(ziel, d, &mut files)?;
    let anker = "<main id='anfang'>";
    let stellen = html.find(anker).ok_or("Berichtsanfang fehlt.")? + anker.len();
    let mut links=String::from("<nav><a href='Inhalt.json'>Dateiverzeichnis</a> · <a href='Rechendaten.json' download>Rechendaten</a></nav><details><summary>Tabellen aus diesem Rechenlauf</summary><p>UTF-8 · Dezimalkomma · Trennzeichen Semikolon · Indizes ab 0. Die Endkräfte sind Elementkräfte. Für Stabschnitte gilt das positive x-Ufer. Bei gemeinsamen Knoten beide Grenzwerte beachten. Kraftvektoren in kN, Momente in kNm.</p><ul>");
    for a in &files {
        if let Some(n) = a.rows {
            let name = super::esc(&a.path);
            links.push_str(&format!(
                "<li><a href='{name}' download>{name}</a> · {n} Zeilen</li>"
            ));
        }
    }
    links.push_str("</ul></details>");
    html.insert_str(stellen, &links);
    files.push(ausgeben(ziel, HTML, |w| {
        w.write_all(html.as_bytes()).map_err(fehler)
    })?);
    drop(html);
    p.aktuell()?;
    let liste=Inhalt{schema:VERSION.into(),run:run.into(),subject:d["system"]["name"].as_str().unwrap_or("").into(),source:p.bezug.clone(),approved:false,
        tables:"UTF-8 mit BOM · Semikolon · Dezimalkomma · fortlaufende Dateien bis 900000 Zeilen · Indizes ab 0 · JSON-Vektoren in Textfeldern mit Dezimalpunkt. CSV-Texte mit Formelpräfix sind maskiert. Vollständige Originalangaben in Rechendaten.json. Prüfsummen belegen Dateikonsistenz, keine Unterschrift.".into(),files};
    kontrolliere(ziel, &liste)?;
    p.aktuell()?;
    let v = serde_json::to_vec_pretty(&liste).map_err(fehler)?;
    let target = ziel.join(INDEX);
    let mut out = neu(&target)?;
    out.write_all(&v)
        .and_then(|_| out.sync_all())
        .map_err(fehler)?;
    drop(out);
    if std::fs::read(target).map_err(fehler)? != v {
        return Err("Verzeichnis konnte nicht bestätigt werden.".into());
    }
    Ok(())
}
fn ds(p: &Path) -> R<File> {
    let meta = std::fs::symlink_metadata(p).map_err(|e| format!("{} · {e}", p.display()))?;
    if !meta.file_type().is_file() {
        return Err(format!("Keine reguläre Datei · {}", p.display()));
    }
    File::open(p).map_err(fehler)
}
fn kontrolliere(ziel: &Path, v: &Inhalt) -> R<()> {
    if v.schema != VERSION || v.approved || v.files.len() > 2048 || !v.run.starts_with("sha256:") {
        return Err("Format der Prüfmappe ungültig.".into());
    }
    let mut namen = BTreeSet::new();
    let mut buf = vec![0u8; 256 * 1024];
    for a in &v.files {
        let name = a.path.as_str();
        let csv = name.ends_with(".csv")
            && name.len() <= 96
            && name.starts_with(|x: char| x.is_ascii_digit())
            && name
                .bytes()
                .all(|x| x.is_ascii_alphanumeric() || b"_-.".contains(&x))
            && a.rows.is_some_and(|x| x > 0 && x <= BLOCK);
        if !(csv || ((name == HTML || name == JSON) && a.rows.is_none())) || !namen.insert(name) {
            return Err("Ungültiger oder doppelter Dateiname in der Prüfmappe.".into());
        }
        let mut f = ds(&ziel.join(name))?;
        let mut h = Sha256::new();
        let (mut bytes, mut rows) = (0u64, 0usize);
        loop {
            let n = f.read(&mut buf).map_err(fehler)?;
            if n == 0 {
                break;
            }
            bytes += n as u64;
            if csv {
                rows += buf[..n].iter().filter(|x| **x == b'\n').count();
            }
            h.update(&buf[..n]);
        }
        if bytes != a.bytes
            || format!("sha256:{:x}", h.finalize()) != a.sha256
            || a.rows.is_some_and(|x| x + 1 != rows)
        {
            return Err(format!("{name} · Länge oder Prüfwert weicht ab."));
        }
    }
    if !namen.contains(HTML)
        || !namen.contains(JSON)
        || !namen.contains("01-Faelle-01.csv")
        || !namen.contains("02-Knoten-01.csv")
    {
        return Err("Kernbestand der Prüfmappe fehlt.".into());
    }
    Ok(())
}
pub(crate) fn pruefen(ziel: &Path) -> R<String> {
    let mut a = vec![];
    ds(&ziel.join(INDEX))?
        .take(2_000_001)
        .read_to_end(&mut a)
        .map_err(fehler)?;
    if a.len() > 2_000_000 {
        return Err("Verzeichnis der Prüfmappe zu groß.".into());
    }
    let q: Inhalt = serde_json::from_slice(&a).map_err(fehler)?;
    kontrolliere(ziel, &q)?;
    #[derive(Deserialize)]
    #[serde(rename_all = "camelCase")]
    struct Kern {
        source: crate::plan::Bezug,
        run: String,
        system: Gegenstand,
        design_approved: bool,
    }
    #[derive(Deserialize)]
    struct Gegenstand {
        name: String,
    }
    let f = std::io::BufReader::with_capacity(256 * 1024, ds(&ziel.join(JSON))?);
    let kopf: Kern = serde_json::from_reader(f).map_err(fehler)?;
    if kopf.run != q.run
        || kopf.source != q.source
        || kopf.design_approved
        || kopf.system.name != q.subject
    {
        return Err(
            "Quelle, System, Freigabestatus oder Lauf widersprechen dem Verzeichnis.".into(),
        );
    }
    let mut namen = q
        .files
        .iter()
        .map(|f| PathBuf::from(&f.path))
        .collect::<BTreeSet<_>>();
    namen.insert(INDEX.into());
    for x in std::fs::read_dir(ziel).map_err(fehler)? {
        let path = x.map_err(fehler)?.file_name();
        if !namen.contains(&PathBuf::from(&path)) {
            return Err(format!(
                "Zusätzliche Datei ohne Bezug zum Lauf · {}",
                path.to_string_lossy()
            ));
        }
    }
    Ok(format!(
        "{} Dateien stimmen mit dem Verzeichnis überein · {} · {} · keine fachliche Freigabe",
        q.files.len(),
        q.subject,
        q.run
    ))
}
