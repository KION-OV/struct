//! Endliche vertikale Auflager auf horizontalen Mittelflächen.
//! Keine zusätzlichen CAD-Knoten, kein Verschieben auf den nächsten Knoten.
//! Überdeckung, Steifigkeit, Kontakt und Druckauswertung verwenden dasselbe Polygon.
use crate::{
    bilanz::Rolle,
    fem::{Fall, Lauf, Netz, Punkt},
    polygon::dot,
    system::{minus, plus, System, R},
};
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, BTreeSet};

mod ergebnis;
mod sicht;
#[cfg(test)]
pub(crate) mod tests;
pub(crate) use ergebnis::{abgrenzen, bericht, bild, elementanteile, Daten};
pub(crate) use sicht::{editor, eingabe, zeigen};

#[derive(Clone, Copy, Debug, Serialize, Deserialize, PartialEq, Eq)]
pub(crate) enum Wirkung {
    ZugUndDruck,
    NurDruck,
}
#[derive(Clone, Default, Debug, Serialize, Deserialize, PartialEq)]
#[serde(deny_unknown_fields)]
pub(crate) struct Auflager {
    pub name: String,
    pub id: String,
    pub mitte: Punkt,
    pub laenge_m: f64,
    pub breite_m: f64,
    pub winkel_grad: f64,
    pub ks_mn_m3: f64,
    pub wirkung: Option<Wirkung>,
    pub beleg: String,
}
impl Auflager {
    fn achsen(&self) -> [Punkt; 2] {
        let (s, c) = self.winkel_grad.to_radians().sin_cos();
        [[c, s, 0.], [-s, c, 0.]]
    }
    pub fn ecken(&self) -> Option<[Punkt; 4]> {
        if self.mitte.iter().any(|a| !a.is_finite() || a.abs() > 1e6)
            || !self.winkel_grad.is_finite()
            || ![self.laenge_m, self.breite_m]
                .iter()
                .all(|v| (1e-5..=1e5).contains(v))
        {
            return None;
        }
        let [a, b] = self.achsen();
        Some([[-1., -1.], [1., -1.], [1., 1.], [-1., 1.]].map(|[x, y]| {
            std::array::from_fn(|i| {
                self.mitte[i] + 0.5 * (self.laenge_m * x * a[i] + self.breite_m * y * b[i])
            })
        }))
    }
    pub fn text(&self) -> &'static str {
        match self.wirkung {
            Some(Wirkung::NurDruck) => "nur Druck",
            Some(Wirkung::ZugUndDruck) => "Zug und Druck",
            None => "Kontakt offen",
        }
    }
    fn pruefen(&self, s: &System) -> R<()> {
        if self.name.trim().is_empty()
            || self.name.trim() != self.name
            || self.name.len() > 160
            || self.id.is_empty()
        {
            return Err("Auflagerfläche · Name und tragende Platte fehlen.".into());
        }
        let err = |e: &str| format!("Auflagerfläche {} · {e}", self.name);
        if self.ecken().is_none() {
            return Err(err(
                "Mitte in m, Länge und Breite in m und Drehwinkel um +Z prüfen.",
            ));
        }
        if self.wirkung.is_none()
            || self.beleg.trim().chars().count() < 8
            || self.beleg.len() > 4096
            || !self.ks_mn_m3.is_finite()
            || self.ks_mn_m3 <= 0.
        {
            return Err(err("Wirkung, positiver Flächenmodul in MN/m³ und Beleg für Lagergeometrie, Steifigkeit und Zugübertragung erforderlich."));
        }
        let t = s
            .teile
            .iter()
            .find(|t| t.id == self.id)
            .ok_or_else(|| err("Zuordnung zur Platte fehlt."))?;
        if !t.flaeche || t.rolle != Rolle::Tragend || t.bogen.is_some() || t.bettung.is_some() {
            return Err(err(
                "Waagrechte Tragschale ohne weitere vollflächige Bettung wählen.",
            ));
        }
        Ok(())
    }
}
type Matrix3 = [[f64; 3]; 3];
const EPS: f64 = 1e-8;
/// Weltlage und baryzentrische Gewichte im ungeschnittenen Dreieck.
#[derive(Clone, Copy, Debug)]
struct Ecke {
    p: Punkt,
    n: Punkt,
}
impl Ecke {
    fn zwischen(self, b: Self, t: f64) -> Self {
        let teile = |x: Punkt, y: Punkt| plus(x, minus(y, x).map(|d| t * d));
        Self {
            p: teile(self.p, b.p),
            n: teile(self.n, b.n),
        }
    }
}
/// Polygon gegen die positive Halbebene einschließlich der Grenze schneiden.
fn schneide(raum: &[Ecke], abstand: impl Fn(Ecke) -> f64) -> Vec<Ecke> {
    let Some(mut a) = raum.last().copied() else {
        return vec![];
    };
    let mut u = abstand(a);
    let mut r = Vec::with_capacity(raum.len() + 1);
    for &b in raum {
        let v = abstand(b);
        if (u > 0. && v < 0.) || (v > 0. && u < 0.) {
            r.push(a.zwischen(b, u / (u - v)));
        }
        if v >= 0. {
            r.push(b)
        }
        a = b;
        u = v;
    }
    r
}
fn flaeche([a, b, c]: [Ecke; 3]) -> f64 {
    let v = minus(b.p, a.p);
    let w = minus(c.p, a.p);
    0.5 * (v[0] * w[1] - v[1] * w[0]).abs()
}
fn faecher(r: &[Ecke]) -> impl Iterator<Item = [Ecke; 3]> + '_ {
    r.windows(2).skip(1).map(|w| [r[0], w[0], w[1]])
}
fn integral(r: &[Ecke]) -> (f64, Matrix3) {
    // M_ij = ∫ N_i N_j dA, auch auf Restpolygonen quadratisch exakt.
    let mut m = [[0.; 3]; 3];
    let mut a = 0.;
    for q in faecher(r) {
        let f = flaeche(q);
        a += f;
        let s = plus(plus(q[0].n, q[1].n), q[2].n);
        for i in 0..3 {
            for j in 0..=i {
                m[i][j] += f / 12. * (s[i] * s[j] + q.iter().map(|p| p.n[i] * p.n[j]).sum::<f64>());
                m[j][i] = m[i][j];
            }
        }
    }
    (a, m)
}
#[derive(Clone, Debug)]
pub(crate) struct Zelle {
    face: usize,
    pub knoten: [usize; 3],
    pub k: Matrix3,
    ecken: Vec<Ecke>,
}
impl Zelle {
    fn wirksam(&self, weg: Punkt, nur_druck: bool) -> Vec<Ecke> {
        if nur_druck {
            schneide(&self.ecken, |e| -dot(e.n, weg))
        } else {
            self.ecken.clone()
        }
    }
}
#[derive(Clone, Debug)]
pub(crate) struct Feld {
    pub index: usize,
    pub einseitig: bool,
    pub zellen: Vec<Zelle>,
    pub knoten: BTreeSet<usize>,
    name: String,
    ks: f64,
    pub flaeche: f64,
}
fn steifigkeit(m: Matrix3, ks: f64) -> Matrix3 {
    m.map(|z| z.map(|x| x * ks))
}
impl Feld {
    /// Beim Aufstellen von B müssen die gleichen FE-Freiheitsgrade und die
    /// gleiche gekoppelte Tangente auch als gleiche Lagerung erkannt werden.
    pub fn gleich(&self, b: &Self) -> bool {
        self.einseitig == b.einseitig
            && self.zellen.len() == b.zellen.len()
            && self.zellen.iter().zip(&b.zellen).all(|(x, y)| {
                x.knoten == y.knoten
                    && x.k
                        .iter()
                        .flatten()
                        .zip(y.k.iter().flatten())
                        .all(|(v, w)| (v - w).abs() <= 1e-10 * (1. + v.abs() + w.abs()))
            })
    }
    fn neu(v: &Auflager, index: usize, m: &Netz) -> R<Self> {
        let mut f = Self {
            index,
            einseitig: v.wirkung == Some(Wirkung::NurDruck),
            zellen: vec![],
            knoten: BTreeSet::new(),
            name: v.name.clone(),
            ks: v.ks_mn_m3 * 1000.,
            flaeche: 0.,
        };
        let axes = v.achsen();
        let soll = v.laenge_m * v.breite_m;
        let mut moment = [0.; 3];
        let fehler = |e: &str| format!("Auflagerfläche {} · {e}", v.name);
        for (face, (q, _, id)) in m.schalen.iter().enumerate() {
            if id != &v.id {
                continue;
            }
            let &[a, b, c] = q.as_slice() else {
                return Err(fehler("Dreiecksnetz erforderlich."));
            };
            let knoten = [a, b, c];
            let mut r = (0..3)
                .map(|j| Ecke {
                    p: m.punkte[knoten[j]],
                    n: std::array::from_fn(|i| if i == j { 1. } else { 0. }),
                })
                .collect::<Vec<_>>();
            if r.iter().any(|e| (e.p[2] - v.mitte[2]).abs() > EPS) {
                return Err(fehler(
                    "Mitte auf die tatsächliche, waagrechte Mittelfläche der Platte legen.",
                ));
            }
            for (richtung, l) in axes.into_iter().zip([v.laenge_m, v.breite_m]) {
                for sign in [-1., 1.] {
                    let grenze = |e: Ecke| l / 2. + sign * dot(minus(e.p, v.mitte), richtung);
                    if r.iter().any(|&e| grenze(e) < 0.) {
                        r = schneide(&r, grenze);
                    }
                    if r.len() < 3 {
                        break;
                    }
                }
                if r.len() < 3 {
                    break;
                }
            }
            let (area, w) = integral(&r);
            if area <= soll * 1e-15 {
                continue;
            }
            let k = steifigkeit(w, f.ks);
            if k.iter().flatten().any(|x| !x.is_finite()) {
                return Err(fehler("Nicht endliche Auflagersteifigkeit."));
            }
            for i in 0..3 {
                let p = minus(m.punkte[knoten[i]], v.mitte);
                moment = plus(moment, p.map(|x| x * w[i].iter().sum::<f64>()));
            }
            f.flaeche += area;
            f.knoten.extend(knoten);
            f.zellen.push(Zelle {
                face,
                knoten,
                k,
                ecken: r,
            });
        }
        if f.zellen.is_empty()
            || (f.flaeche - soll).abs() > 1e-7 * soll
            || crate::fem::norm(moment) > 1e-7 * soll * (1. + v.laenge_m + v.breite_m)
        {
            return Err(fehler(&format!("Nur {:.8} von {soll:.8} m² oder abweichender Schwerpunkt. Plattenrand, Öffnungen und Höhe kontrollieren.",f.flaeche)));
        }
        Ok(f)
    }

    /// Die aktive Fläche der einseitigen Feder ergibt sich aus der tatsächlichen
    /// Nullgeraden der linearen Verschiebung. Im Newton-Schritt verschwindet
    /// der Randterm, da an der wandernden Grenze der Druck null ist.
    pub fn aktualisieren(&mut self, u_mm: &[Punkt], status: &mut Vec<String>) -> R<(f64, bool)> {
        let mut rest = 0.;
        let mut aktiv = 0.;
        let mut wechsel = false;
        for z in &mut self.zellen {
            let u = z.knoten.map(|i| u_mm[i][2] * 0.001);
            let r = z.wirksam(u, true);
            let (a, t) = integral(&r);
            aktiv += a;
            let k = steifigkeit(t, self.ks);
            // Bei vollständigem Kontaktverlust eines Teils muss die geänderte
            // Tangente selbst dann regulär sein, wenn die Restkraft klein ist.
            wechsel |= (z.k.iter().flatten().any(|&a| a > 0.)) != (a > 0.);
            for (a, b) in z.k.iter().zip(k) {
                rest += dot(minus(*a, b), u).abs();
            }
            z.k = k;
        }
        if !rest.is_finite() || !aktiv.is_finite() {
            return Err(format!("{} · Ungültige Kontaktfläche.", self.name));
        }
        status.push(format!(
            "{} · aktive Fläche {:.6} von {:.6} m² · Kontaktrest {:.3e} kN",
            self.name, aktiv, self.flaeche, rest
        ));
        Ok((rest, wechsel))
    }
}

pub(crate) fn einsetzen(s: &System, m: &mut Netz) -> R<()> {
    m.polster.clear();
    if s.auflagerflaechen.len() > 128 {
        return Err("Bis zu 128 getrennte Auflagerflächen pro Gebäude.".into());
    }
    let mut namen = BTreeSet::new();
    let mut belegt = BTreeSet::new();
    for (index, v) in s.auflagerflaechen.iter().enumerate() {
        v.pruefen(s)?;
        if !namen.insert(v.name.to_lowercase()) {
            return Err(format!("Auflagerfläche {} · Name doppelt.", v.name));
        }
        let f = Feld::neu(v, index, m)?;
        for &i in &f.knoten {
            if !belegt.insert(i)
                || m.fix.get(&i).is_some_and(|x| x[2])
                || m.federn.get(&i).is_some_and(|x| x[2] != 0.)
            {
                return Err(format!("{} · Zwei vertikale Lager wirken im selben FE-Knoten K{i}. Doppelansatz ausschließen oder zwischen getrennten Lagerflächen das Netz verdichten.",v.name));
            }
            if m.arme.iter().any(|a| a.ende == i) {
                return Err(format!(
                    "{} · Abhängiger Knoten K{i} im Auflagerfeld.",
                    v.name
                ));
            }
            m.lager.insert(i);
            m.fix.entry(i).or_default();
            m.federn.entry(i).or_default();
        }
        m.polster.push(f);
    }
    Ok(())
}

/// Ein einzelner Formfunktionsanteil ist keine physische Auflagerkraft.
pub(crate) fn zusammen(m: &Netz, gruppe: &BTreeMap<usize, Punkt>) -> R<()> {
    for feld in &m.polster {
        let n = feld
            .knoten
            .iter()
            .filter(|k| gruppe.contains_key(*k))
            .count();
        if n > 0 && n != feld.knoten.len() {
            return Err(format!("{} · Nur {n} von {} Einflussknoten gewählt. Die gesamte Auflagerfläche mit allen Hebelarmen zuordnen.",feld.name,feld.knoten.len()));
        }
    }
    Ok(())
}
pub(crate) fn einzelwert(m: &Netz, i: usize) -> R<()> {
    if let Some(f) = m.polster.iter().find(|f| f.knoten.contains(&i)) {
        return Err(format!("K{i} · Nur ein FE-Anteil der Auflagerfläche {}. Die Resultierende mitsamt Angriffspunkt auswerten.",f.name));
    }
    Ok(())
}
pub(crate) fn gruppieren(
    ui: &mut eframe::egui::Ui,
    m: &Netz,
    gruppe: &mut BTreeMap<usize, Punkt>,
) -> bool {
    let mut neu = false;
    for f in &m.polster {
        let mut an = f.knoten.iter().all(|k| gruppe.contains_key(k));
        if ui
            .checkbox(
                &mut an,
                format!("{} · alle {} FE-Anteile", f.name, f.knoten.len()),
            )
            .changed()
        {
            for &k in &f.knoten {
                if an {
                    gruppe.insert(k, m.punkte[k]);
                } else {
                    gruppe.remove(&k);
                }
            }
            neu = true;
        }
    }
    neu
}
