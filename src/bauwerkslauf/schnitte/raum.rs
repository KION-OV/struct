//! Physischer Kontrollbereich im unveränderten Gesamtnetz.
//! Die räumliche Begrenzung ist der Schnitt von sechs Halbräumen.
//! Frei wählbare Lage. Die Momentenbilanz bezieht sich immer auf die Mitte.
use super::*;

pub(super) mod anteile;
pub(crate) mod aufloesung;
mod feld;
pub(crate) mod fluss;
pub(crate) use feld::{Feldbilanz, Umfang};
mod pfade;
mod sicht;
pub(crate) use sicht::{fallwahl, raum_eingabe, raum_zeigen};

/// Ein kurzlebiger Verweis in der 3D-Ansicht. Auch eine Kante des
/// Kontrollnetzes wird mit ihren eigenen Koordinaten markiert.
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct Kantenblick {
    pub raum: String,
    pub fall: String,
    pub id: String,
    pub ort: [Punkt; 2],
    pub art: Markierung,
}

#[derive(Clone, Debug, PartialEq)]
pub(crate) enum Markierung {
    Wirkung {
        netz: &'static str,
        knoten: [usize; 2],
        direkt: Kraft,
        ausgeglichen: Kraft,
    },
    Sprung {
        netz: &'static str,
        knoten: [usize; 2],
        q: f64,
        q_stern: Option<f64>,
    },
    Teilung {
        seite: &'static str,
        paar: aufloesung::Paar,
    },
}

impl Kantenblick {
    pub(crate) fn label(&self) -> String {
        match &self.art {
            Markierung::Sprung { netz, knoten, .. } | Markierung::Wirkung { netz, knoten, .. } => {
                format!("{netz} · K{}–{}", knoten[0], knoten[1])
            }
            Markierung::Teilung { seite, paar } => {
                format!("Seite {seite} · E{} → E{}", paar.faces[0], paar.faces[1])
            }
        }
    }
    pub(crate) fn beschreibung(&self) -> String {
        let art = match &self.art {
            Markierung::Wirkung{direkt,ausgeglichen,..}=>format!("Kantenbeitrag XYZ · kN und kNm\nDirekt {direkt:+.4?}\nMit Ausgleich {ausgeglichen:+.4?}"),
            Markierung::Sprung { q, q_stern, .. } => {
                let stern = q_stern.map_or_else(|| "offen".into(), |v| format!("{v:+.4} kN"));
                format!("Kantenanteil ΔQ {q:+.4} kN · ΔQ* {stern}")
            }
            Markierung::Teilung { paar, .. } => format!(
                "Elementbreite längs und quer zum Schnitt\nGrundnetz {:.5?} m · Kontrolle {:.5?} m",
                paar.reference_m, paar.refined_m
            ),
        };
        format!(
            "{} · {} · {}\n{} · unverformt\n{art}",
            self.raum,
            self.fall,
            self.id,
            self.label()
        )
    }
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Kasten {
    /// Halbe Ausdehnungen in den drei lokalen Richtungen.
    pub halb_m: Punkt,
    /// Die erste Achse ist die Normale des Schnitteintrags. Die zweite
    /// folgt der Projektion des angegebenen Vektors senkrecht zur ersten.
    pub quer: Punkt,
    pub grundlage: String,
}

#[derive(Clone, Copy, Debug)]
pub(crate) struct Raum {
    pub mitte: Punkt,
    pub achsen: [Punkt; 3],
    pub halb: Option<Punkt>,
    pub rand: bool,
}
impl Ebene {
    pub(crate) fn raum(&self) -> R<Raum> {
        let endlich = |p: Punkt| p.into_iter().all(|v| v.is_finite() && v.abs() <= 1e9);
        if !endlich(self.punkt) || !endlich(self.normale) || norm(self.normale) < EPS {
            return Err(format!(
                "{} · Bezugspunkt und von null verschiedene erste Achse angeben.",
                self.name
            ));
        }
        let (achsen, halb) = if let Some(k) = &self.kasten {
            if k.halb_m.into_iter().any(|w| !(1e-4..=1e6).contains(&w))
                || !endlich(k.quer)
                || norm(k.quer) < EPS
            {
                return Err(format!(
                    "{} · Drei positive Halbmaße in m und die zweite Richtung angeben.",
                    self.name
                ));
            }
            if k.grundlage.trim().chars().count() < 5 || k.grundlage.len() > 2000 {
                return Err(format!(
                    "{} · Lage und Abmessungen des Anschlussraums begründen.",
                    self.name
                ));
            }
            let x = einheit(self.normale);
            let z = kreuz(x, einheit(k.quer));
            if norm(z) < 1e-6 {
                return Err(format!(
                    "{} · Zweite Richtung darf nicht parallel zur ersten Achse sein.",
                    self.name
                ));
            }
            let z = einheit(z);
            ([x, kreuz(z, x), z], Some(k.halb_m))
        } else {
            (crate::stabschnitt::achsen(self.normale), None)
        };
        Ok(Raum {
            mitte: self.punkt,
            achsen,
            halb,
            rand: self.einschliessen,
        })
    }
}
/// Positive Abstände liegen außerhalb. Der Bezug auf die Mitte verhindert
/// die Subtraktion zweier großer Ebenenkonstanten bei Landeskoordinaten.
#[derive(Clone, Copy)]
pub(crate) struct Grenze {
    pub normal: Punkt,
    pub mitte: Punkt,
    pub h: f64,
}
impl Grenze {
    pub(crate) fn abstand(self, p: Punkt) -> f64 {
        let d = dot(minus(p, self.mitte), self.normal) - self.h;
        if d.abs() <= EPS {
            0.
        } else {
            d
        }
    }
}
#[derive(Clone, Copy, Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct Segment {
    pub face: usize,
    /// +X, −X, +Y, −Y, +Z, −Z des Kontrollraums, ab 0.
    pub side: usize,
    pub a_m: Punkt,
    pub b_m: Punkt,
    pub normal: Punkt,
}
impl Raum {
    pub(crate) fn grenzen(self) -> impl Iterator<Item = Grenze> {
        (0..if self.halb.is_some() { 6 } else { 1 }).map(move |j| Grenze {
            normal: mal(self.achsen[j / 2], if j % 2 == 0 { 1. } else { -1. }),
            mitte: self.mitte,
            h: self.halb.map_or(0., |h| h[j / 2]),
        })
    }
    pub(crate) fn innen(self, p: Punkt) -> bool {
        self.grenzen().all(|g| {
            let a = g.abstand(p);
            a < 0. || self.rand && a == 0.
        })
    }
    pub(crate) fn ecke(self, k: usize) -> Punkt {
        let h = self.halb.unwrap_or_default();
        (0..3).fold(self.mitte, |v, j| {
            plus(
                v,
                mal(self.achsen[j], if k & (1 << j) == 0 { -h[j] } else { h[j] }),
            )
        })
    }
    pub(crate) fn strecke(self, a: Punkt, b: Punkt) -> Option<[f64; 2]> {
        let (mut lo, mut hi) = (0_f64, 1_f64);
        for g in self.grenzen() {
            let (u, v) = (g.abstand(a), g.abstand(b));
            if u == 0. && v == 0. && !self.rand {
                return None;
            }
            if u > 0. && v > 0. {
                return None;
            }
            if u > 0. {
                lo = lo.max(u / (u - v))
            } else if v > 0. {
                hi = hi.min(u / (u - v))
            }
            if lo >= hi {
                return None;
            }
        }
        Some([lo, hi])
    }
    /// Auch ein Dreieck ohne eingeschlossenen Knoten kann den Kasten
    /// schneiden. Ein reiner Test der Vorzeichen an den Ecken reicht nicht.
    pub(crate) fn teilt(self, p: [Punkt; 3]) -> bool {
        let mut innen = true;
        let mut treffer = [true; 3];
        for g in self.grenzen() {
            let d = p.map(|a| g.abstand(a));
            if d.iter().all(|&x| x > 0.) {
                return false;
            }
            for j in 0..3 {
                treffer[j] &= d[j] <= 0.;
            }
            if d.iter().any(|&x| x >= 0.) {
                innen = false;
            }
        }
        if innen || treffer.contains(&true) || self.halb.is_none() {
            return !innen;
        }
        // Überlappende Projektionen auf die drei Kastenachsen allein
        // genügen nicht. An schrägen Rändern kann das Dreieck seitlich
        // vorbeilaufen, selbst wenn es auf einer Begrenzungsebene liegt.
        let mut schnitt = vec![[1., 0., 0.], [0., 1., 0.], [0., 0., 1.]];
        for g in self.grenzen() {
            schnitt = lastgrenze::clip(&schnitt, p.map(|x| g.abstand(x)));
            if schnitt.is_empty() {
                return false;
            }
        }
        true
    }
    pub(super) fn anzahl(self, m: &Netz) -> usize {
        m.schalen
            .iter()
            .filter(|(q, ..)| q.len() == 3 && self.teilt(std::array::from_fn(|j| m.punkte[q[j]])))
            .count()
    }
    /// Schnitt des Dreiecks mit jeder Wand des Kontrollraums. Nur das
    /// innere Dreieck liefert die Feldspur, auch auf einer Netzkante.
    pub(crate) fn segmente(self, m: &Netz, i: usize, mut ziel: impl FnMut(Segment)) -> R<()> {
        let (q, _, id) = &m.schalen[i];
        let q: [usize; 3] = q.as_slice().try_into().map_err(|_| {
            format!("{id} · Ebenes Dreiecksnetz für den Anschlussraum erforderlich.")
        })?;
        let p = q.map(|j| m.punkte[j]);
        if !self.teilt(p) {
            return Ok(());
        }
        let z = m
            .basis(i, id)
            .ok_or("Schalenbezug für die Kontrollfläche fehlt.")?[2];
        for (j, g) in self.grenzen().enumerate() {
            let d = p.map(|x| g.abstand(x));
            if d.iter().all(|&v| v == 0.) {
                return Err(format!("{id} · Eine Begrenzung liegt in der Schalenebene. Halbmaß oder Ausrichtung ändern."));
            }
            if !d.iter().any(|&v| v < 0.) || d.iter().all(|&v| v < 0.) {
                continue;
            }
            let mut enden = Vec::with_capacity(2);
            for k in 0..3 {
                let b = (k + 1) % 3;
                if d[k] == 0. {
                    enden.push(p[k]);
                } else if d[b] * d[k] < 0. {
                    enden.push(plus(p[k], mal(minus(p[b], p[k]), d[k] / (d[k] - d[b]))));
                }
            }
            let &[a, b] = enden.as_slice() else {
                continue;
            };
            // Die Strecke liegt auf der Schnittseite. Diese Seite nicht
            // noch einmal mit der Wahl für Knoten auf dem Rand beschneiden.
            let (mut lo, mut hi) = (0_f64, 1_f64);
            let mut kante = false;
            for (k, h) in self.grenzen().enumerate() {
                if j == k {
                    continue;
                }
                let (u, v) = (h.abstand(a), h.abstand(b));
                if u > 0. && v > 0. {
                    hi = -1.;
                    break;
                }
                if u > 0. {
                    lo = lo.max(u / (u - v))
                } else if v > 0. {
                    hi = hi.min(u / (u - v))
                } else if u == 0. && v == 0. {
                    kante = true;
                }
            }
            let delta = minus(b, a);
            if (hi - lo) * norm(delta) <= EPS {
                continue;
            }
            // Erst nach dem Zuschnitt ist klar, ob wirklich eine
            // Kante des Raums oder nur ihre Verlängerung betroffen ist.
            if kante {
                return Err(format!("{id} · Die Mittelfläche enthält eine Kante des Anschlussraums. Halbmaße ändern."));
            }
            let r = minus(g.normal, mal(z, dot(z, g.normal)));
            if norm(r) < EPS {
                return Err(format!("{id} · Streifender Schnitt. Orientierung prüfen."));
            }
            ziel(Segment {
                face: i,
                side: j,
                a_m: plus(a, mal(delta, lo)),
                b_m: plus(a, mal(delta, hi)),
                normal: einheit(r),
            });
        }
        Ok(())
    }
}

#[test]
fn schraeger_rand_und_echte_durchdringung_ohne_inneren_knoten() {
    let r = Raum {
        mitte: [0.; 3],
        achsen: [[1., 0., 0.], [0., 1., 0.], [0., 0., 1.]],
        halb: Some([1.; 3]),
        rand: false,
    };
    // Jede der drei Projektionen überlappt den Würfel. Das Dreieck in
    // der oberen Ebene liegt aber vollständig jenseits von x+y=2,2.
    assert!(!r.teilt([[0.9, 1.3, 1.], [1.3, 0.9, 1.], [1.4, 1.4, 1.]]));
    assert!(r.teilt([[-3., -2., 0.], [3., -2., 0.], [0., 4., 0.]]));
    assert!(!r.teilt([[0.; 3], [0.8, 0., 0.], [0., 0.8, 0.]]));
}
