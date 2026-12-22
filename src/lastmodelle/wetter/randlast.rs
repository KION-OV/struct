//! Einachsig spannende, einfach gestützte Füllung. Reaktion pro Längeneinheit
//! an beiden Auflagern durch Integration mit den Einflusslinien 1−s und s.
use super::*;
use crate::streckenlast::Linie;
pub(super) struct Anteil {
    pub start: usize,
    pub flaeche: Wrench,
    pub rand: Wrench,
    pub skala: Wrench,
}

struct Streifen {
    t: [f64; 2],
    s: [f64; 2],
    /// In die räumliche Ebene zurückgerechnete Druckdifferenz p(t,s).
    p: [f64; 3],
}
impl Streifen {
    fn wert(&self, t: f64, seite: usize) -> f64 {
        let [a, b] = self.s;
        let l = b - a;
        let mitte = (a + b) * 0.5;
        let delta = l / (12.0_f64.sqrt());
        let [q, r, h] = self.p;
        [mitte - delta, mitte + delta]
            .iter()
            .map(|&s| (q + r * t + h * s) * if seite == 0 { 1. - s } else { s })
            .sum::<f64>()
            * l
            * 0.5
    }
}
fn abschnitt(x: f64, d: f64, z: &Zone, k: usize) -> Option<[f64; 2]> {
    let a = (z.von[k] - x) / d;
    let b = (z.bis[k] - x) / d;
    let (a, b) = (a.min(b).max(0.), a.max(b).min(1.));
    (b - a > 1e-10).then_some([a, b])
}

pub(super) fn berechnen(
    o: &[Punkt],
    wahl: Loch,
    g: &Geometrie,
    e: &Ergebnis,
    id: &str,
    fall: &str,
    zeilen: &mut Vec<Last>,
) -> R<Anteil> {
    if o.len() != 4 {
        return Err("Für automatische Randreaktionen ist ein rechteckiges Feld mit vier Eckpunkten erforderlich.".into());
    }
    let start = zeilen.len();
    let i = usize::from(wahl == Loch::Rand24);
    let [a, b, c, d] = std::array::from_fn(|j| o[(i + j) % 4]);
    let u = minus(b, a);
    let v = minus(d, a);
    let breite = norm(v);
    let l = norm(u);
    if l < 1e-5
        || breite < 1e-5
        || norm(minus(c, plus(b, v))) > 1e-7
        || dot(u, v).abs() > 1e-8 * l * breite
    {
        return Err("Gegenüberliegende, rechtwinklige und parallele Ränder erforderlich.".into());
    }
    let a2 = g.xy(a);
    let du: [f64; 2] = std::array::from_fn(|j| dot(u, g.achsen[j]));
    let dv: [f64; 2] = std::array::from_fn(|j| dot(v, g.achsen[j]));
    let x = usize::from(du[1].abs() > du[0].abs());
    let y = 1 - x;
    let mut teil = vec![0., 1.];
    let mut streifen = vec![];
    for (z, w) in e.grenzen.iter().zip(&e.zonen) {
        if (0..2).any(|j| {
            let (lo, hi) = [a, b, c, d]
                .map(|p| g.xy(p)[j])
                .into_iter()
                .fold((f64::INFINITY, f64::NEG_INFINITY), |(a, b), c| {
                    (a.min(c), b.max(c))
                });
            z.von[j] >= hi - 1e-10 || z.bis[j] <= lo + 1e-10
        }) {
            continue;
        }
        if du[y].abs() > 1e-8 * l || dv[x].abs() > 1e-8 * breite {
            return Err("Bei geschnittenen Lastzonen Öffnungsachsen parallel zu den lokalen Flächenachsen führen oder Lasteinleitung gesondert berechnen.".into());
        }
        let Some(t) = abschnitt(a2[x], du[x], z, x) else {
            continue;
        };
        let Some(s) = abschnitt(a2[y], dv[y], z, y) else {
            continue;
        };
        let r = z.entlang_y as usize;
        let m = (w[1] - w[0]) / (z.bis[r] - z.von[r]);
        let p = [
            w[0] - e.grundwert + (a2[r] - z.von[r]) * m,
            m * du[r],
            m * dv[r],
        ];
        teil.extend(t);
        streifen.push(Streifen { t, s, p });
    }
    teil.sort_by(f64::total_cmp);
    teil.dedup_by(|a, b| (*a - *b).abs() < 1e-10);
    let mut aus = Anteil {
        start,
        flaeche: [0.; 6],
        rand: [0.; 6],
        skala: [0.; 6],
    };
    // Unabhängige Flächenintegration der tatsächlichen Zone auf der Füllung.
    for p in [[a, b, c], [a, c, d]] {
        let q = felder::druckdreieck(g, e, p);
        felder::summe(&mut aus.flaeche, q);
        felder::summe(&mut aus.skala, q.map(f64::abs));
    }
    for (seite, anfang) in [a, d].into_iter().enumerate() {
        let ort = |t: f64| plus(anfang, u.map(|v| t * v));
        for z in teil.windows(2) {
            let t = 0.5 * (z[0] + z[1]);
            let reaktion = |x: f64| {
                breite
                    * (0.5 * e.grundwert
                        + streifen
                            .iter()
                            .filter(|s| s.t[0] <= t && t <= s.t[1])
                            .map(|s| s.wert(x, seite))
                            .sum::<f64>())
            };
            let (mut a, mut b) = (ort(z[0]), ort(z[1]));
            let (mut q, mut w) = (reaktion(z[0]), reaktion(z[1]));
            // Faktor am Ende immer zwischen −1 und +1. Keine Division
            // durch Null am unbelasteten Ende einer Dreieckslast.
            if q.abs() < w.abs() {
                std::mem::swap(&mut q, &mut w);
                std::mem::swap(&mut a, &mut b);
            }
            if q.abs() < 1e-13 {
                continue;
            }
            if norm(minus(a, b)) < 1e-6 {
                return Err("Zonenbegrenzung erzeugt einen zu kurzen Randabschnitt.".into());
            }
            let kraft = e.richtung.map(|x| x * q);
            felder::linie(&mut aus.rand, a, b, kraft, e.richtung.map(|x| x * w));
            zeilen.push(Last {
                id: id.into(),
                fall: fall.into(),
                v: kraft,
                linie: Some(Linie {
                    a,
                    b,
                    faktor_b: w / q,
                }),
                ..Default::default()
            });
        }
    }
    Ok(aus)
}
