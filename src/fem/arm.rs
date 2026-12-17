//! Exakte lineare Starrkörperbindung ohne Ersatzsteifigkeit.
//! Vom Bezug B zum Armende E gilt u_E = u_B + phi_B × r, phi_E = phi_B.
//! Der duale Krafttransport liefert M_B = M_E + r × F_E.
use super::{abzug, kreuz, norm, Netz, Punkt};
use std::collections::VecDeque;
#[derive(Clone, Debug, serde::Serialize)]
pub struct Arm {
    pub id: String,
    pub ziel: String,
    pub bezug: usize,
    pub ende: usize,
    pub vektor: Punkt,
}
#[derive(Clone, Debug, serde::Serialize)]
pub struct Armkraft {
    /// Wirkung des Arms auf die beiden angeschlossenen Knoten, global.
    pub am_ende: [f64; 6],
    pub am_bezug: [f64; 6],
}
pub(super) struct Bindung {
    pub abbildung: Vec<Vec<(usize, f64)>>,
    pub abhaengig: Vec<bool>,
    folge: Vec<usize>,
}
impl Bindung {
    pub fn neu(m: &Netz) -> Result<Self, String> {
        let n = m.punkte.len();
        let mut kinder = vec![vec![]; n];
        let mut abhaengig = vec![false; n];
        for (i, a) in m.arme.iter().enumerate() {
            if a.ende >= n
                || a.bezug >= n
                || norm(a.vektor) < 1e-8
                || norm(abzug(abzug(m.punkte[a.ende], m.punkte[a.bezug]), a.vektor)) > 1e-9
            {
                return Err(format!("Arm {} · widersprüchliche Geometrie", i + 1));
            }
            if abhaengig[a.ende] {
                return Err(format!(
                    "Arm {} · {} hat mehrere starre Bindungen",
                    i + 1,
                    m.bezug(a.ende)
                ));
            }
            if m.lager.contains(&a.ende) {
                return Err(format!(
                    "Arm {} · Lager am abhängigen Knoten {}. Bezug und Armende prüfen.",
                    i + 1,
                    m.bezug(a.ende)
                ));
            }
            abhaengig[a.ende] = true;
            kinder[a.bezug].push(i);
        }
        let mut folge = vec![];
        let mut wurzel: Vec<_> = (0..n).collect();
        let mut queue: VecDeque<_> = (0..n).filter(|&i| !abhaengig[i]).collect();
        while let Some(k) = queue.pop_front() {
            for &i in &kinder[k] {
                let e = m.arme[i].ende;
                wurzel[e] = wurzel[k];
                queue.push_back(e);
                folge.push(i);
            }
        }
        if folge.len() != m.arme.len() {
            let i = (0..n).find(|&j| abhaengig[j] && wurzel[j] == j).unwrap();
            return Err(format!("Zyklische starre Bindung bei {}", m.bezug(i)));
        }
        let mut abbildung = Vec::with_capacity(n * 6);
        for (i, &j) in wurzel.iter().enumerate() {
            let r = abzug(m.punkte[i], m.punkte[j]);
            for d in 0..6 {
                let mut zeile = vec![(j * 6 + d, 1.)];
                if d < 3 && i != j {
                    for k in 0..3 {
                        let mut e = [0.; 3];
                        e[k] = 1.;
                        let x = kreuz(e, r)[d];
                        if x != 0. {
                            zeile.push((j * 6 + 3 + k, x));
                        }
                    }
                }
                abbildung.push(zeile);
            }
        }
        Ok(Self {
            abbildung,
            abhaengig,
            folge,
        })
    }
    pub fn ausdehnen(&self, m: &Netz, u: &mut [f64]) {
        for &i in &self.folge {
            let e = m.arme[i].ende;
            for d in 6 * e..6 * e + 6 {
                u[d] = self.abbildung[d].iter().map(|&(j, x)| x * u[j]).sum();
            }
        }
    }
    pub fn kraefte(&self, m: &Netz, r: &mut [f64]) -> Vec<Armkraft> {
        let mut werte = vec![
            Armkraft {
                am_ende: [0.; 6],
                am_bezug: [0.; 6]
            };
            m.arme.len()
        ];
        for &i in self.folge.iter().rev() {
            let a = &m.arme[i];
            let f = std::array::from_fn(|j| r[6 * a.ende + j]);
            let moment = kreuz(a.vektor, [f[0], f[1], f[2]]);
            let g = std::array::from_fn(|j| if j < 3 { -f[j] } else { -f[j] - moment[j - 3] });
            for j in 0..6 {
                r[6 * a.bezug + j] -= g[j];
                r[6 * a.ende + j] = 0.;
            }
            werte[i] = Armkraft {
                am_ende: f,
                am_bezug: g,
            };
        }
        werte
    }
}
