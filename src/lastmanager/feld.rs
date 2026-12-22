//! Horizontale Projektion und konsistente Dreiecksgewichte. Wir schneiden
//! in Welt-XY und heben jeden Schnittpunkt auf die reale Mittelfläche an.
use super::{Pos, Stempel, XY};
use crate::{
    fem::{Netz, Punkt},
    polygon::{ringe, Rand},
    system::{Körper, R},
};
use std::collections::BTreeMap;
const EPS: f64 = 1e-10;
type Tri = [XY; 3];

fn xy([x, y, _]: Punkt) -> XY {
    [x, y]
}
fn kreuz(a: XY, b: XY, p: XY) -> f64 {
    (b[0] - a[0]) * (p[1] - a[1]) - (b[1] - a[1]) * (p[0] - a[0])
}
fn det([a, b, c]: Tri) -> f64 {
    kreuz(a, b, c)
}
pub(crate) fn gewichte([a, b, c]: Tri, p: XY) -> Punkt {
    let d = kreuz(a, b, c);
    [kreuz(b, c, p) / d, kreuz(c, a, p) / d, kreuz(a, b, p) / d]
}
pub(crate) fn schneide(t: Tri, clip: Tri, mut f: impl FnMut(Tri, f64)) {
    if (0..2).any(|j| {
        t.iter().map(|p| p[j]).fold(f64::NEG_INFINITY, f64::max)
            <= clip.iter().map(|p| p[j]).fold(f64::INFINITY, f64::min)
            || clip.iter().map(|p| p[j]).fold(f64::NEG_INFINITY, f64::max)
                <= t.iter().map(|p| p[j]).fold(f64::INFINITY, f64::min)
    }) {
        return;
    }
    let richtung = det(clip).signum();
    let mut ring = t.to_vec();
    for j in 0..3 {
        let (a, b) = (clip[j], clip[(j + 1) % 3]);
        let mut neu = Vec::with_capacity(7);
        let mut u = *ring.last().unwrap();
        let mut du = richtung * kreuz(a, b, u);
        for &v in &ring {
            let dv = richtung * kreuz(a, b, v);
            if (du < 0.) != (dv < 0.) {
                let w = du / (du - dv);
                neu.push([u[0] + w * (v[0] - u[0]), u[1] + w * (v[1] - u[1])]);
            }
            if dv >= 0. {
                neu.push(v)
            }
            u = v;
            du = dv;
        }
        if neu.len() < 3 {
            return;
        }
        ring = neu;
    }
    for k in 2..ring.len() {
        let teil = [ring[0], ring[k - 1], ring[k]];
        let a = det(teil).abs() * 0.5;
        if a > 1e-14 {
            f(teil, a)
        }
    }
}
pub(super) fn toleranz(a: f64) -> f64 {
    1e-7 * (1. + a.abs())
}
#[derive(Clone)]
pub(crate) struct Gebiet {
    teile: Vec<Tri>,
    pub flaeche: f64,
}
impl Gebiet {
    pub fn neu(ring: &[XY]) -> R<Self> {
        if !(3..=512).contains(&ring.len())
            || ring
                .iter()
                .flatten()
                .any(|z| !z.is_finite() || z.abs() > 1e6)
        {
            return Err("Raumkontur braucht 3 bis 512 verschiedene Eckpunkte in m.".into());
        }
        let xyz: Vec<Punkt> = ring.iter().map(|&[x, y]| [x, y, 0.]).collect();
        let r = Rand::neu(&[xyz], &[], &[]).map_err(|e| format!("Kontur der Lastfläche · {e}"))?;
        Self::aus(&r)
    }
    fn aus(r: &Rand) -> R<Self> {
        let teile: Vec<_> = r
            .dreiecke
            .iter()
            .map(|t| t.map(|i| xy(r.punkte[i])))
            .collect();
        let flaeche = teile.iter().map(|t| 0.5 * det(*t).abs()).sum::<f64>();
        if flaeche < 1e-6
            || !flaeche.is_finite()
            || (flaeche - r.netto * r.achsen[2][2].abs()).abs() > toleranz(flaeche)
        {
            return Err("Projizierte Nettofläche ist zu klein oder nicht eindeutig.".into());
        }
        Ok(Self { teile, flaeche })
    }
    pub fn enthaelt(&self, p: XY) -> bool {
        self.teile
            .iter()
            .any(|&t| gewichte(t, p).iter().all(|v| *v >= -EPS && *v <= 1. + EPS))
    }
    pub(crate) fn schnitt(&self, t: Tri, mut f: impl FnMut(Tri, f64)) {
        for &b in &self.teile {
            schneide(t, b, &mut f)
        }
    }
    pub(super) fn aufwand(&self, other: &Self) -> usize {
        self.teile.len().saturating_mul(other.teile.len())
    }
    pub fn gemeinsam(&self, other: &Self) -> f64 {
        let mut a = 0.;
        for &t in &other.teile {
            self.schnitt(t, |_, s| a += s)
        }
        a
    }
}
pub(crate) struct Platte {
    innen: Gebiet,
    pub(super) rand: Vec<Vec<Punkt>>,
    o: Punkt,
    n: Punkt,
}
impl Platte {
    pub fn neu(t: &Körper) -> R<Self> {
        if !t.flaeche
            || t.bogen.is_some()
            || t.rolle != crate::bilanz::Rolle::Tragend
            || t.versatz.is_none()
        {
            return Err(format!(
                "{} · ebene tragende Platte samt Achsversatz festlegen.",
                t.id
            ));
        }
        let rand = ringe(t)?;
        let r = Rand::neu(&rand, &[], &[])?;
        let n = r.achsen[2];
        if n[2].abs() < 0.5 {
            return Err(format!(
                "{} · horizontale oder um höchstens 60° geneigte Platte wählen.",
                t.id
            ));
        }
        Ok(Self {
            innen: Gebiet::aus(&r)?,
            o: r.punkte[0],
            n,
            rand,
        })
    }
    pub fn neigung(&self) -> f64 {
        self.n[2].abs()
    }
    pub fn heben(&self, [x, y]: XY) -> Punkt {
        [
            x,
            y,
            self.o[2] - ((x - self.o[0]) * self.n[0] + (y - self.o[1]) * self.n[1]) / self.n[2],
        ]
    }
    pub fn punkt(&self, p: XY) -> bool {
        self.innen.enthaelt(p)
            && self
                .rand
                .iter()
                .skip(1)
                .all(|loch| !crate::polygon::innen_xy(loch, self.heben(p)))
    }
    pub fn netto(&self) -> f64 {
        self.innen.flaeche
    }
    pub fn grundriss(&self) -> Vec<XY> {
        self.rand[0].iter().copied().map(xy).collect()
    }
    pub fn schnitt(&self, g: &Gebiet) -> Option<(Gebiet, Pos)> {
        let mut teile = Vec::new();
        let mut a = 0.;
        let mut s = [0.; 2];
        for &t in &self.innen.teile {
            g.schnitt(t, |q, f| {
                teile.push(q);
                a += f;
                for p in q {
                    for j in 0..2 {
                        s[j] += (p[j] - self.o[j]) * (f / 3.);
                    }
                }
            })
        }
        (a > 1e-8).then(|| {
            let mitte = self.heben(std::array::from_fn(|j| self.o[j] + s[j] / a));
            (
                Gebiet { teile, flaeche: a },
                Pos {
                    flaeche: a,
                    schwerpunkt: mitte,
                },
            )
        })
    }
    pub fn flaechen(&self, g: &Gebiet) -> Vec<[Punkt; 3]> {
        self.schnitt(g)
            .map(|(q, _)| {
                q.teile
                    .into_iter()
                    .map(|t| t.map(|p| self.heben(p)))
                    .collect()
            })
            .unwrap_or_default()
    }
}
/// Integral der linearen Formfunktionen über das geschnittene Dreieck.
/// Der Schwerpunkt jedes Teildreiecks liefert das exakte Integral. Die
/// anschließende Kontrolle benutzt die unabhängige Konturzerlegung.
pub(super) fn gewichte_fem(st: &Stempel, id: &str, m: &Netz) -> R<BTreeMap<usize, f64>> {
    let gebiet = Gebiet::neu(&st.kontur)?;
    let mut out = BTreeMap::new();
    for (ids, _, bauteil) in &m.schalen {
        if bauteil != id {
            continue;
        }
        let k: [usize; 3] = ids
            .as_slice()
            .try_into()
            .map_err(|_| "Raumlast benötigt ein Dreiecksnetz")?;
        let t = k.map(|i| xy(m.punkte[i]));
        if det(t).abs() < 1e-14 {
            return Err(format!("{id} · Projektion einer Zelle entartet."));
        }
        gebiet.schnitt(t, |d, a| {
            // Relativ zum ersten Eckpunkt, auch bei großem Weltursprung.
            let p =
                std::array::from_fn(|j| d[0][j] + ((d[1][j] - d[0][j]) + (d[2][j] - d[0][j])) / 3.);
            let w = gewichte(t, p);
            for j in 0..3 {
                if w[j].abs() > 1e-14 {
                    *out.entry(k[j]).or_insert(0.) += a * w[j]
                }
            }
        })
    }
    let mut summe = 0.;
    let mut moment = [0.; 3];
    for (&i, &a) in &out {
        if !a.is_finite() || a < -1e-9 {
            return Err(format!(
                "{id} · unzulässiger Lastanteil im projizierten Netz."
            ));
        }
        summe += a;
        for (j, moment) in moment.iter_mut().enumerate() {
            *moment += a * (m.punkte[i][j] - st.lage.schwerpunkt[j]);
        }
    }
    if (summe - st.lage.flaeche).abs() > toleranz(st.lage.flaeche)
        || moment
            .iter()
            .any(|v| !v.is_finite() || v.abs() > toleranz(summe) * (1. + summe.sqrt()))
    {
        return Err(format!(
            "{} · {id} · Lastfläche oder erstes Moment zwischen Raumbuch und Netz widersprüchlich.",
            st.raum
        ));
    }
    Ok(out)
}
