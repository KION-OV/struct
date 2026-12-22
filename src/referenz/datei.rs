use super::*;
use std::io::{Read, Write};
use std::path::Path;

pub(super) fn lesen(p: &Path) -> R<String> {
    let f = std::fs::File::open(p).map_err(|e| e.to_string())?;
    if !f.metadata().map_err(|e| e.to_string())?.is_file() {
        return Err("Reguläre Datendatei erforderlich.".into());
    }
    let mut t = String::new();
    f.take(FMAX as u64 + 1)
        .read_to_string(&mut t)
        .map_err(|e| format!("UTF-8-Datei erforderlich · {e}"))?;
    if t.len() > FMAX {
        return Err("Referenzdatei über 16 MiB.".into());
    }
    Ok(t.trim_start_matches('\u{feff}').to_owned())
}
pub(super) fn anlegen(p: &Path, t: &str, ext: &str) -> R<()> {
    if t.len() > FMAX
        || !p
            .extension()
            .and_then(|x| x.to_str())
            .is_some_and(|x| x.eq_ignore_ascii_case(ext))
    {
        return Err(format!("Neue Datei .{ext} bis 16 MiB wählen."));
    }
    let mut file = std::fs::OpenOptions::new()
        .write(true)
        .create_new(true)
        .open(p)
        .map_err(|e| format!("Neue Datei wählen · {e}"))?;
    file.write_all(t.as_bytes())
        .and_then(|_| file.sync_all())
        .map_err(|e| e.to_string())
}
pub(super) fn import(p: &Path, b: &Bindung) -> R<Serie> {
    let mut q: Serie = serde_json::from_str(&lesen(p)?).map_err(|e| format!("JSON · {e}"))?;
    umfang(std::slice::from_ref(&q))?;
    if q.stand != *b {
        return Err("Die Datei gehört zu einem anderen Projekt, Modell, Quell- oder Rechenstand. Für diesen Lauf eine neue Vorlage ausgeben.".into());
    }
    q.zuordnung.clear();
    Ok(q)
}

const KOPF:&str="Bindung;Kennung;Fall;Messstelle;Bezug;XYZ_m;Station_m;Seite;Komponente;Einheit;Achsen_xyz;Wert;Absolut;Prozent";
fn spalten(serie: &Serie, q: &Punktwert) -> R<String> {
    let mut r = q.clone();
    r.wert = None;
    r.ziel = None;
    let key = hash(&(FORMAT, &serie.stand, &r));
    let spalten = [
        q.zeichen.clone(),
        q.fall.clone(),
        q.ort.titel().to_string(),
        q.name.clone(),
        q.punkt_m
            .map(|a| format!("{} / {} / {}", a[0], a[1], a[2]))
            .unwrap_or_default(),
        q.station_m.map(|x| x.to_string()).unwrap_or_default(),
        q.seite.map(|x| x.wert()).unwrap_or_default().into(),
        q.komponente.clone(),
        q.einheit.clone(),
    ];
    if !id(&q.zeichen)
        || spalten.iter().any(|w| {
            w.contains([';', '"', '\r', '\n'])
                || w.trim_start().starts_with(['=', '+', '@', '-'])
                    && w.split(" / ").any(|s| s.parse::<f64>().is_err())
        })
    {
        return Err("Für CSV eindeutige Kennungen, keine Steuerzeichen, Formeln, Anführungszeichen oder Semikola. Alternativ JSON verwenden.".into());
    }
    if q.ort == Ort::Lagersumme {
        return Err("Lagergruppen mit Koordinatenliste über die JSON-Vorlage vergleichen.".into());
    }
    let mut achsen = q
        .achsen
        .map(|a| format!("{a:?}"))
        .unwrap_or_else(|| "XYZ".into());
    if let Some([y, z]) = q.faser_yz_m {
        achsen.push_str(&format!(" · y={y} z={z} m"));
    }
    Ok(format!("{key};{};{achsen}", spalten.join(";")))
}
fn vorlage(q: &Serie) -> R<BTreeMap<String, usize>> {
    if q.punkte.is_empty() {
        return Err("Zuerst Messstellen festlegen.".into());
    }
    let mut map = BTreeMap::new();
    let mut namen = BTreeSet::new();
    for (i, p) in q.punkte.iter().enumerate() {
        if !namen.insert(&p.zeichen) {
            return Err("Kennungen müssen eindeutig sein.".into());
        }
        map.insert(spalten(q, p)?, i);
    }
    Ok(map)
}
pub(super) fn tabelle(q: &Serie) -> R<String> {
    let _ = vorlage(q)?;
    let mut s = format!("\u{feff}{KOPF}\r\n");
    for p in &q.punkte {
        s.push_str(&format!("{};;;\r\n", spalten(q, p)?))
    }
    Ok(s)
}
fn zahl(s: &str) -> R<f64> {
    s.trim()
        .replace(',', ".")
        .parse::<f64>()
        .ok()
        .filter(|x| x.is_finite() && x.abs() <= 1e16)
        .ok_or_else(|| "Endliche Dezimalzahl ohne Tausendertrennzeichen erforderlich.".into())
}
pub(super) fn ergaenzen(q: &Serie, text: &str) -> R<Serie> {
    let mut erk = vorlage(q)?;
    let mut t = text.trim_start_matches('\u{feff}').lines();
    if t.next() != Some(KOPF) {
        return Err("Kopfzeile der STRUCT-Vorlage unverändert lassen.".into());
    }
    let mut neu = q.clone();
    for (j, z) in t.enumerate() {
        let mut sp = z.rsplitn(4, ';');
        let mut feld = || {
            sp.next()
                .ok_or_else(|| format!("Spalte in Zeile {} fehlt.", j + 2))
        };
        let prozent = feld()?;
        let absolut = feld()?;
        let wert = feld()?;
        let i = erk.remove(feld()?).ok_or_else(|| {
            format!(
                "Zeile {} · anderer Stand, Kennung doppelt oder Messort verändert.",
                j + 2
            )
        })?;
        let x = &mut neu.punkte[i];
        x.wert = Some(zahl(wert).map_err(|e| format!("{} · {e}", x.zeichen))?);
        x.ziel = if absolut.is_empty() && prozent.is_empty() {
            None
        } else {
            let z = Ziel {
                absolut: zahl(absolut)?,
                prozent: zahl(prozent)?,
            };
            if z.absolut < 0. || !(0.0..=100.).contains(&z.prozent) {
                return Err(format!("{} · Ungültige Toleranz.", x.zeichen));
            }
            Some(z)
        };
    }
    if !erk.is_empty() {
        return Err(format!("{} Messstellen fehlen.", erk.len()));
    }
    neu.zuordnung.clear();
    Ok(neu)
}
