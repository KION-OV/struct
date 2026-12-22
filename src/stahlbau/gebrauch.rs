//! Durchbiegung des Euler-Bernoulli-Stabs aus globalen Knotenverschiebungen
//! und der Krümmung des tatsächlichen Schnittmomentenverlaufs. Dadurch geht
//! die Verformung unter Linienlast auch bei nur einem Element nicht verloren.
use super::{gueltig, Modell, R};
use crate::{
    fem::{Fall, Netz, Punkt},
    stabschnitt,
    system::{minus, Körper},
};
use serde::{Deserialize, Serialize};

#[derive(Clone, Copy, Debug, Default, PartialEq, Serialize, Deserialize)]
pub(super) enum Bezug {
    #[default]
    Sehne,
    Absolut,
    EndeA,
    EndeB,
}

impl Bezug {
    pub fn titel(self) -> &'static str {
        match self {
            Self::Sehne => "Sehne A–B",
            Self::Absolut => "Unverformte Achse",
            Self::EndeA => "Verschiebung ab A",
            Self::EndeB => "Verschiebung ab B",
        }
    }
}

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub(super) struct Grenze {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub quer: Option<crate::querweg::Ziel>,
    pub aktiv: bool,
    pub bezug: Bezug,
    pub relativ: bool,
    pub y: f64,
    pub z: f64,
    pub drill_mrad: Option<f64>,
}
impl Grenze {
    pub fn pruefen(&self) -> R<()> {
        if let Some(q) = &self.quer {
            q.pruefen()?;
        }
        let min = if self.relativ { 1. } else { 1e-4 };
        if !gueltig(self.y, min, 1e6)
            || !gueltig(self.z, min, 1e6)
            || self.drill_mrad.is_some_and(|x| !gueltig(x, 1e-5, 500.))
        {
            return Err(
                "Positive Grenzen in beiden lokalen Richtungen und ggf. für Verdrehung angeben."
                    .into(),
            );
        }
        Ok(())
    }
}

#[derive(Debug, Default, Serialize)]
pub(super) struct Maximum {
    pub ort_m: f64,
    pub wert: f64,
    pub grenze: Option<f64>,
}
impl Maximum {
    fn neu(grenze: Option<f64>) -> Self {
        Self {
            grenze,
            ..Default::default()
        }
    }
    fn merke(&mut self, x: f64, wert: f64) {
        if self.wert.abs() < wert.abs() {
            self.ort_m = x;
            self.wert = wert;
        }
    }
    fn ausnutzung(&self) -> Option<f64> {
        self.grenze.map(|v| self.wert.abs() / v)
    }
}

#[derive(Debug, Serialize)]
pub(super) struct Gebrauch {
    pub quer: crate::querweg::Paar,
    pub fall: String,
    pub familie: String,
    pub bezug: Bezug,
    pub y_mm: Maximum,
    pub z_mm: Maximum,
    pub verdrehung_mrad: Maximum,
    pub drehbezug: Bezug,
    pub ausnutzung: Option<f64>,
}

fn dot(x: Punkt, y: Punkt) -> f64 {
    x.into_iter().zip(y).map(|(a, b)| a * b).sum()
}

fn bezug(u: f64, r: Bezug, a: f64, b: f64, s: f64) -> f64 {
    u - match r {
        Bezug::Sehne => a + (b - a) * s,
        Bezug::Absolut => 0.,
        Bezug::EndeA => a,
        Bezug::EndeB => b,
    }
}

// Für u(t)=p0+…+p4 t⁴ genügen die Randwerte und die reellen Nullstellen
// von u'. Die Nullstellen von u'' teilen u' in monotone Abschnitte.
// Alle Abschnittsgrenzen werden mitgeprüft, auch bei mehrfacher Nullstelle.
fn extremum(r: &mut Maximum, x: f64, l: f64, [p0, p1, p2, p3, p4]: [f64; 5]) {
    let (a, b, c, d) = (4. * p4, 3. * p3, 2. * p2, p1);
    let gerade = |s: f64| ((a * s + b) * s + c) * s + d;
    let u = |s: f64| (((p4 * s + p3) * s + p2) * s + p1) * s + p0;
    let mut grenze = vec![0., 1.];
    let mut add = |t: f64| {
        if t > 0. && t < 1. {
            grenze.push(t)
        }
    };
    if a == 0. {
        if b != 0. {
            add(-c / (2. * b));
        }
    } else {
        let det = b * b - 3. * a * c;
        if det >= 0. {
            let q = -b - det.sqrt().copysign(b);
            if q == 0. {
                add(-b / (3. * a));
            } else {
                add(q / (3. * a));
                add(c / q);
            }
        }
    }
    grenze.sort_by(f64::total_cmp);
    for &s in &grenze {
        r.merke(x + l * s, u(s));
    }
    for fenster in grenze.windows(2) {
        let (mut lo, mut hi) = (fenster[0], fenster[1]);
        let plus = gerade(lo) > 0.;
        if plus == (gerade(hi) > 0.) {
            continue;
        }
        for _ in 0..52 {
            let t = 0.5 * (lo + hi);
            if (gerade(t) > 0.) == plus {
                lo = t;
            } else {
                hi = t;
            }
        }
        let s = 0.5 * (lo + hi);
        r.merke(x + l * s, u(s));
    }
}

impl Gebrauch {
    pub fn pruefen(
        m: &Modell,
        t: &Körper,
        netz: &Netz,
        f: &Fall,
        fall: &stabschnitt::Fall,
        art: &str,
        d: &Grenze,
    ) -> R<Self> {
        let [a, b] = t.punkte.ok_or("Stabachse fehlt.")?;
        let basis = stabschnitt::achsen(minus(b, a));
        let ende_a = fall.samples.first().ok_or("Erste Station fehlt.")?;
        let ende_b = fall.samples.last().ok_or("Letzte Station fehlt.")?;
        let start = netz
            .staebe
            .get(ende_a.element_index)
            .ok_or("Stabanfang fehlt.")?
            .0;
        let ziel = netz
            .staebe
            .get(ende_b.element_index)
            .ok_or("Stabende fehlt.")?
            .1;
        let versch = |k: usize, j: usize| -> R<f64> {
            let v = if j == 0 {
                dot(*f.drehung.get(k).ok_or("Knotendrehung fehlt.")?, basis[0]) * 1000.
            } else {
                dot(*f.u.get(k).ok_or("Knotenverschiebung fehlt.")?, basis[j])
            };
            if !v.is_finite() {
                return Err("Ungültige Verschiebung im FEM-Lauf.".into());
            }
            Ok(v)
        };
        let grenze = |x: f64| {
            d.aktiv
                .then(|| if d.relativ { 1000. * m.laenge / x } else { x })
        };
        let mut y = Maximum::neu(grenze(d.y));
        let mut z = Maximum::neu(grenze(d.z));
        let mut drill = Maximum::neu(if d.aktiv { d.drill_mrad } else { None });
        // Die Translation der Sehne ist bei Torsion keine Bezugslinie.
        // Sonst würde eine konstante Torsion mit linearer Verdrehung verschwinden.
        let drehbezug = if d.bezug == Bezug::Sehne {
            Bezug::EndeA
        } else {
            d.bezug
        };
        let mut it = fall.samples.iter().peekable();
        let k = netz
            .faelle
            .iter()
            .position(|q| q == &fall.case)
            .ok_or("Stahl · FEM-Fall fehlt.")?;
        let mut quer = crate::querweg::Paar::default();
        while let Some(p) = it.next() {
            let mut q = p;
            while it
                .peek()
                .is_some_and(|k| k.element_index == p.element_index)
            {
                q = it.next().unwrap();
            }
            let l = q.x_m - p.x_m;
            if l <= 0. || p.side != "right" || q.side != "left" {
                return Err("Für die Durchbiegung fehlen die beiden Elementenden.".into());
            }
            let (u, w, ..) = netz
                .staebe
                .get(p.element_index)
                .ok_or("Stab im Rechenlauf fehlt.")?;
            let linie = crate::fem::biegelinie::Linie::neu(netz, f, k, p.element_index).ok_or(
                "Stahl · Elementenden und Tangenten des FEM-Biegefelds nicht verträglich.",
            )?;
            let mut pol = [[0.; 5]; 2];
            for j in 0..=2 {
                let (s0, s1) = (versch(start, j)?, versch(ziel, j)?);
                let ref_achse = if j == 0 { drehbezug } else { d.bezug };
                let u0 = bezug(versch(*u, j)?, ref_achse, s0, s1, p.x_m / m.laenge);
                let u1 = bezug(versch(*w, j)?, ref_achse, s0, s1, q.x_m / m.laenge);
                if j == 0 {
                    drill.merke(p.x_m, u0);
                    drill.merke(q.x_m, u1);
                    continue;
                }
                // Für s=x/l folgen die zweiten Ableitungen aus v''=Mz/EIz
                // und w''=-My/EIy. Mz'=-Vy, My'=Vz. Einheiten kNm→Nmm, m→mm.
                let (r, i, m0) = if j == 1 {
                    (&mut y, m.q.iz_mm4, p.values[5])
                } else {
                    (&mut z, m.q.iy_mm4, -p.values[4])
                };
                let faktor = l * l * 1e12 / (t.e_gpa * 1000. * i);
                let p2 = faktor * m0 / 2.;
                let p3 = -faktor * l * p.values[j] / 6.;
                let p4 = -faktor * l * (q.values[j] - p.values[j]) / 24.;
                let p1 = u1 - u0 - p2 - p3 - p4;
                let c = [u0, p1, p2, p3, p4];
                pol[j - 1] = c;
                extremum(r, p.x_m, l, c);
                let mut soll = linie.lokal(basis[j]);
                let a = bezug(0., ref_achse, s0, s1, p.x_m / m.laenge);
                soll[0] += a;
                soll[1] += bezug(0., ref_achse, s0, s1, q.x_m / m.laenge) - a;
                quer.abgleich_mm = quer.abgleich_mm.max(crate::querweg::abgleich(c, soll, l)?);
            }
            quer.merke(
                p.element_index,
                p.x_m,
                l,
                pol,
                if d.aktiv { d.quer.as_ref() } else { None },
                [y.grenze.unwrap_or(0.), z.grenze.unwrap_or(0.)],
            )?;
        }
        let ausnutzung = [
            y.ausnutzung(),
            z.ausnutzung(),
            drill.ausnutzung(),
            quer.eta(),
        ]
        .into_iter()
        .flatten()
        .reduce(f64::max);
        Ok(Self {
            quer,
            fall: fall.case.clone(),
            familie: art.into(),
            bezug: d.bezug,
            y_mm: y,
            z_mm: z,
            verdrehung_mrad: drill,
            drehbezug,
            ausnutzung,
        })
    }
}
