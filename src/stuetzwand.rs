//! Winkelstützwand im gemeinsamen, revisionsgebundenen Schalennetz.
use crate::{
    fem::{norm, Lauf, Netz, Punkt},
    system::{kreuz, minus, plus, System, R},
};
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use std::collections::{BTreeMap, BTreeSet};
pub(crate) mod last;
mod nachweis;
mod sicht;
pub use sicht::Sicht;
#[cfg(test)]
mod test;
const Z: Punkt = [0., 0., 1.];
fn mal(p: Punkt, f: f64) -> Punkt {
    p.map(|x| x * f)
}
fn dot(a: Punkt, b: Punkt) -> f64 {
    (0..3).map(|i| a[i] * b[i]).sum()
}
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
struct Schicht {
    d: f64,
    feucht: f64,
    satt: f64,
    phi: f64,
    k0: f64,
    quelle: String,
}
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
struct Saeule {
    beleg: String,
    hoehe: f64,
    satt: f64,
    differenz: f64,
    dest: f64,
    stb: f64,
}
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct Eingabe {
    hyd: Vec<Saeule>,
    wand: String,
    sohle: String,
    ursprung: Punkt,
    winkel: f64,
    laenge: f64,
    vorn: f64,
    hinten: f64,
    profil: Vec<Schicht>,
    front: f64,
    aktiv: bool,
    passiv: f64,
    q: f64,
    wasser: [f64; 2],
    gw: f64,
    land: String,
    region: String,
    regel: String,
    gutachten: String,
    situation: String,
    mobilisierung: String,
    faelle: [String; 5],
    geo: Vec<String>,
    upl: Vec<String>,
    delta: f64,
    gamma_r: f64,
    qr: f64,
    s_max: f64,
    u_max: f64,
    stahl: [[f64; 2]; 2],
    rand: [f64; 2],
    fck: f64,
    fcd: f64,
    fyd: f64,
    vrd: [f64; 2],
    sigma: [f64; 2],
    beton: String,
}
impl Eingabe {
    fn h(&self) -> f64 {
        self.profil.iter().map(|x| x.d).sum()
    }
    fn x(&self) -> Punkt {
        let (s, c) = self.winkel.to_radians().sin_cos();
        [c, s, 0.]
    }
    fn y(&self) -> Punkt {
        kreuz(Z, self.x())
    }
    fn ort(&self, x: f64, y: f64, z: f64) -> Punkt {
        plus(
            self.ursprung,
            plus(mal(self.x(), x), plus(mal(self.y(), y), mal(Z, z))),
        )
    }
    pub(crate) fn kennungen(&self) -> (&str, &str) {
        (&self.wand, &self.sohle)
    }
    pub(crate) fn faelle(&self) -> Vec<String> {
        self.faelle
            .iter()
            .enumerate()
            .filter(|(i, _)| match i {
                2 => self.q > 0.,
                3 => self.wasser.iter().any(|w| *w > 0.),
                4 => self.passiv > 0.,
                _ => true,
            })
            .map(|(_, x)| x.clone())
            .collect()
    }
    fn teile<'a>(&self, s: &'a System) -> R<[&'a crate::system::Körper; 2]> {
        let t = |id: &str| {
            s.teile
                .iter()
                .find(|t| t.id == id)
                .ok_or_else(|| format!("Schale {id} zuordnen"))
        };
        Ok([t(&self.wand)?, t(&self.sohle)?])
    }
    pub(crate) fn pruefen(&self, s: &System) -> R<()> {
        let n = s
            .norm
            .as_ref()
            .ok_or("Stützwand braucht EN-1990-Einwirkungen.")?;
        if n.generation != 1
            || !matches!(self.land.as_str(), "AT" | "DE")
            || self.land != n.country
            || self.region.trim().is_empty()
            || self.region != n.region
        {
            return Err("Stützwand · Land, Region und erste Normgeneration abgleichen.".into());
        }
        for name in self.faelle() {
            let a = n
                .aktionen
                .get(&name)
                .ok_or_else(|| format!("{name} in Einwirkungen zuordnen"))?;
            let art = if self.q > 0. && name == self.faelle[2] {
                crate::norm::Art::Q
            } else {
                crate::norm::Art::G
            };
            if a.art != art {
                return Err(format!("{name} · erwartet {art:?}"));
            }
        }
        self.bänder(s).map(|_| ())
    }
    fn bänder(&self, s: &System) -> R<Vec<last::Band>> {
        let [w, b] = self.teile(s)?;
        let f = self.faelle();
        if f.iter().collect::<BTreeSet<_>>().len() != f.len()
            || f.iter().any(|x| x.trim().is_empty() || x.trim() != x)
            || s.lasten.iter().any(|l| {
                f.contains(&l.fall)
                    || ([&w.id, &b.id].contains(&&l.id) && (l.eigengewicht || l.punkt.is_none()))
            })
        {
            return Err("Eigene eindeutige Basisfälle reservieren. Keine zweite Flächenlast oder Eigenlast auf Wand und Sohle.".into());
        }
        if [
            &self.gutachten,
            &self.mobilisierung,
            &self.situation,
            &self.regel,
        ]
        .iter()
        .any(|x| x.trim().len() < 8)
        {
            return Err(
                "Gutachten, Situation, EC7-Ausgabe mit Abschnitt und Mobilisierung belegen.".into(),
            );
        }
        let h = self.h();
        if self.profil.is_empty()
            || self.profil.len() > 64
            || self.profil.iter().any(|l| {
                !(0.001..=50.).contains(&l.d)
                    || !(1. ..=35.).contains(&l.feucht)
                    || !(l.feucht..=40.).contains(&l.satt)
                    || l.satt <= self.gw
                    || !(0. ..=50.).contains(&l.phi)
                    || (!self.aktiv && !(0.01..=3.).contains(&l.k0))
                    || l.quelle.trim().len() < 5
            })
        {
            return Err("Schichten von oben nach unten mit Mächtigkeit, Wichten, φ′, ggf. K₀ und Beleg eingeben.".into());
        }
        if !(0. ..=h).contains(&self.front)
            || !(0. ..=1.).contains(&self.passiv)
            || self.passiv > 0. && self.front == 0.
            || !(9. ..=13.).contains(&self.gw)
            || !(0. ..=1000.).contains(&self.q)
            || !(0. ..=self.front + b.b).contains(&self.wasser[0])
            || !(0. ..=h + b.b).contains(&self.wasser[1])
        {
            return Err("Wasserhöhen ab UK Sohle bis Gelände, Auflast, Vorland oder passiven Anteil prüfen.".into());
        }
        if w.id == b.id
            || b.bettung.is_none()
            || w.bettung.is_some()
            || !(0.1..=500.).contains(&self.laenge)
            || [self.vorn, self.hinten]
                .iter()
                .any(|a| !(w.b / 2. + 0.001..=100.).contains(a))
            || !self.winkel.is_finite()
            || !self.ursprung.iter().all(|x| x.is_finite())
        {
            return Err(
                "Wand und gebettete Sohle getrennt zuordnen, Achse und Abmessungen prüfen.".into(),
            );
        }
        for (i, t) in [w, b].iter().enumerate() {
            let (a, c, z) = if i == 0 {
                (0., 0., h + b.b / 2.)
            } else {
                (-self.vorn, self.hinten, 0.)
            };
            let pts = [
                self.ort(0., a, 0.),
                self.ort(self.laenge, a, 0.),
                self.ort(self.laenge, c, z),
                self.ort(0., c, z),
            ];
            if !t.flaeche
                || t.rolle != crate::bilanz::Rolle::Tragend
                || t.versatz != Some([0.; 3])
                || !t.aussparungen.is_empty()
                || !t.loecher.is_empty()
                || t.kontur.len() != 4
                || pts
                    .iter()
                    .any(|p| !t.kontur.iter().any(|q| norm(minus(*p, *q)) < 1e-6))
                || !(0.08..=5.).contains(&t.b)
                || !(1. ..=40.).contains(&t.wichte.unwrap_or_default())
            {
                return Err(format!("{} · Rechteckkontur, Nullversatz, Dicke und Wichte mit Achse und Profil abgleichen. Sollpunkte {pts:?}",t.id));
            }
        }
        Ok(self.lasten(w.b, b.b, w.wichte.unwrap(), b.wichte.unwrap()))
    }
}

pub use nachweis::ausgabe;
