//! Einheitliche Schnittnummern und Maßketten aus den exportierten Bügelachsen.
use crate::{
    ausgabe::html,
    fach::{Feld, Layout},
};
use std::{collections::BTreeMap, fmt::Write};
pub struct Eintrag<'a> {
    pub schnitt: usize,
    pub marke: &'a str,
    pub ort: &'a str,
    pub durchmesser: i32,
    pub lager: bool,
}
pub type Achsen<'a> = BTreeMap<i32, Eintrag<'a>>;
pub fn achsen<'a>(f: &'a Feld, z: &Layout, payload: &'a serde_json::Value) -> Achsen<'a> {
    let mut out = BTreeMap::new();
    let mut bars = payload["bars"].as_array().unwrap().iter();
    for (i, row) in payload["schedule"].as_array().unwrap().iter().enumerate() {
        for bar in bars.by_ref().take(row["count"].as_u64().unwrap() as usize) {
            let x = bar["axisMm"].as_i64().unwrap() as i32;
            let (ort, lager, v) = f.bereich(&f.entwurf, z.stellen[&x].0);
            out.insert(
                x,
                Eintrag {
                    schnitt: i + 1,
                    marke: bar["mark"].as_str().unwrap(),
                    ort,
                    durchmesser: v.diameter,
                    lager,
                },
            );
        }
    }
    out
}
pub fn kurz(s: &str, n: usize) -> String {
    if s.trim().is_empty() {
        return "offen".into();
    }
    let mut t = s.chars().take(n).collect::<String>();
    if t.len() < s.len() {
        t.push('…')
    }
    html(&t)
}
// Bereichsband unter der abgewickelten Ansicht. Blattstöße zählen nur auf dem Folgeblatt.
pub fn band(page: &mut String, achsen: &Achsen, start: i32, end: i32, len: i32, m: f64) {
    let at = |x: i32| 26. + (x - start) as f64 / m;
    let mut spur = [-40.; 3];
    let mut texte = String::new();
    let mut daten = achsen
        .range(start..=if end < len { end - 1 } else { end })
        .peekable();
    while let Some((&x, a)) = daten.next() {
        let mut bis = x;
        let mut letzter = a.schnitt;
        let mut anzahl = 1;
        let mut schritt = None;
        while let Some(&(&y, b)) = daten.peek() {
            if a.ort != b.ort
                || a.lager != b.lager
                || a.durchmesser != b.durchmesser
                || !(b.schnitt == letzter || b.schnitt == letzter + 1)
                || schritt.is_some_and(|s| s != y - bis)
            {
                break;
            }
            schritt = Some(y - bis);
            bis = y;
            letzter = b.schnitt;
            anzahl += 1;
            daten.next();
        }
        let links = at(x);
        let rechts = at(bis);
        let mitte = (links + rechts) / 2.;
        let farbe = if a.lager { "#87450a" } else { "#006576" };
        let dash = if a.lager {
            "stroke-dasharray='1 0.6'"
        } else {
            ""
        };
        write!(page,"<path d='M{links} 168 v6 M{links} 171 H{rechts} M{rechts} 168 v6' stroke='{farbe}' stroke-width='.45' {dash}/>").unwrap();
        let center = mitte.clamp(40., 350.);
        let Some((j, last)) = spur
            .iter_mut()
            .enumerate()
            .find(|(_, s)| **s + 68. < center)
        else {
            continue;
        };
        *last = center;
        let y = 180 + j * 11;
        let ab = schritt.map(|s| format!(" / {s}")).unwrap_or_default();
        let pos = if letzter == a.schnitt {
            kurz(a.marke, 11)
        } else {
            format!("bis S{letzter}")
        };
        write!(
            page,
            "<path d='M{mitte} 171 L{center} {}' stroke='{farbe}' stroke-width='.22'/>",
            y - 4
        )
        .unwrap();
        write!(texte,"<g fill='{farbe}'><rect x='{}' y='{}' width='66' height='9.5' fill='white'/><ellipse cx='{}' cy='{}' rx='7' ry='3.7' stroke='{farbe}' stroke-width='.35' fill='none'/><text x='{}' y='{y}' text-anchor='middle'>S{}</text><text x='{}' y='{y}' font-weight='bold'>{pos} · {anzahl} Ø {}{ab}</text><text x='{}' y='{}' font-size='3'>{} · {x}–{bis}</text></g>",center-33.,y-4,center-25.,y-1,center-25.,a.schnitt,center-16.,a.durchmesser,center-16.,y+4,kurz(a.ort,10)).unwrap();
    }
    page.push_str(&texte);
}
pub fn tabellen(pages: &mut Vec<String>, achsen: &Achsen) {
    let mut rows = vec![];
    let mut iter = achsen.iter().peekable();
    let mut vorher = None;
    while let Some((&x, a)) = iter.next() {
        let luecke = vorher.map_or_else(|| format!("{x} ab 0"), |p: i32| (x - p).to_string());
        let mut y = x;
        let mut n = 1;
        let mut ab = None;
        while let Some(&(&next, b)) = iter.peek() {
            if a.schnitt != b.schnitt || ab.is_some_and(|s| s != next - y) {
                break;
            }
            ab = Some(next - y);
            y = next;
            n += 1;
            iter.next();
        }
        vorher = Some(y);
        rows.push([
            format!("S{}", a.schnitt),
            kurz(a.marke, 17),
            kurz(a.ort, 15),
            format!("{} Ø {}", n, a.durchmesser),
            x.to_string(),
            y.to_string(),
            luecke,
            ab.map_or("—".into(), |s| format!("{} × {s}", n - 1)),
            if a.lager {
                "Auflager".into()
            } else {
                "Feld".into()
            },
        ]);
    }
    for teil in rows.chunks(19) {
        let mut page=String::from("<text x='11' y='30' font-size='5' font-weight='bold'>Verlegeanweisung · Bügel ab Trägeranfang</text><text x='11' y='38'>Abstände in mm entlang der Achse · Teilmenge je Reihe · gemeinsame Randbügel nur einmal gezählt · S verweist auf den Schnitt</text>");
        let kopf = [
            "Schnitt",
            "Position",
            "Bereich",
            "Anzahl / Ø",
            "Erste Achse",
            "Letzte Achse",
            "Ab Vorachse",
            "Teilung",
            "Lage",
        ]
        .map(String::from);
        for (i, row) in std::iter::once(&kopf).chain(teil).enumerate() {
            let y = 51 + 9 * i;
            if i % 2 == 0 {
                write!(
                    page,
                    "<rect x='10' y='{}' width='369' height='9' fill='#e7eff3'/>",
                    y - 6
                )
                .unwrap()
            }
            for (x, val) in [13, 38, 96, 150, 192, 226, 260, 300, 346].iter().zip(row) {
                write!(page, "<text x='{x}' y='{y}'>{val}</text>").unwrap()
            }
        }
        pages.push(page)
    }
}
