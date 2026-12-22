//! Schnitt durch das tatsächliche Dreiecksnetz der gebetteten Platte.
//! Die Enden werden nicht zum nächstgelegenen Knoten verschoben.
use super::{Linie, Netz, R};
use serde::Serialize;

#[derive(Clone, Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub(super) struct Station {
    pub(super) distance_m: f64,
    pub(super) xy_m: [f64; 2],
    pub(super) nodes: [usize; 3],
    pub(super) weights: [f64; 3],
}

#[derive(Clone, Copy)]
struct Segment {
    von: f64,
    bis: f64,
    nodes: [usize; 3],
    a: [f64; 3],
    b: [f64; 3],
}
impl Segment {
    fn station(self, t: f64, l: &Linie, laenge: f64) -> R<Station> {
        let mut weights: [f64; 3] = std::array::from_fn(|i| self.a[i] * (1. - t) + self.b[i] * t);
        if weights.iter().any(|w| !(-1e-7..=1.0000001).contains(w)) {
            return Err(
                "Schnittpunkt außerhalb des Elements. Lage und Netzqualität prüfen.".into(),
            );
        }
        for w in &mut weights {
            *w = w.clamp(0., 1.);
        }
        let sum: f64 = weights.iter().sum();
        Ok(Station {
            distance_m: t * laenge,
            xy_m: std::array::from_fn(|i| l.a[i] + (l.b[i] - l.a[i]) * t),
            nodes: self.nodes,
            weights: weights.map(|w| w / sum),
        })
    }
}
fn abschnitt(dreieck: [[f64; 2]; 3], nodes: [usize; 3], l: &Linie) -> R<Option<Segment>> {
    let ort = |p| {
        let [x, y] = gleichungen::feld::wand::uv(dreieck, p);
        [1. - x - y, x, y]
    };
    let a = ort(l.a);
    let b = ort(l.b);
    let (mut von, mut bis) = (0f64, 1f64);
    for (x, y) in a.into_iter().zip(b) {
        if !x.is_finite() || !y.is_finite() {
            return Err("Entartetes Dreieck auf der Bodenplatte.".into());
        }
        // Auf einer gemeinsamen Kante sind die beiden Darstellungen identisch.
        if x.abs().max(y.abs()) < 1e-10 {
            continue;
        }
        if x < 0. && y < 0. {
            return Ok(None);
        }
        if x < 0. {
            von = von.max(x / (x - y))
        }
        if y < 0. {
            bis = bis.min(x / (x - y))
        }
    }
    Ok((von + 1e-11 < bis).then_some(Segment {
        von,
        bis,
        nodes,
        a,
        b,
    }))
}
pub(super) fn schneiden(l: &Linie, m: &Netz) -> R<Vec<Station>> {
    let laenge = (l.b[0] - l.a[0]).hypot(l.b[1] - l.a[1]);
    if !(0.001..=1e5).contains(&laenge) {
        return Err("Zwei verschiedene Messpunkte in Metern angeben.".into());
    }
    let mut seg = vec![];
    for (q, _, id) in &m.schalen {
        if id != &l.platte {
            continue;
        }
        let nodes: [usize; 3] = q
            .as_slice()
            .try_into()
            .map_err(|_| "Setzungslinie erfordert dreieckige Schalen.")?;
        let dreieck = nodes.map(|i| [m.punkte[i][0], m.punkte[i][1]]);
        if let Some(s) = abschnitt(dreieck, nodes, l)? {
            seg.push(s);
        }
    }
    seg.sort_by(|x, y| {
        x.von
            .total_cmp(&y.von)
            .then_with(|| x.bis.total_cmp(&y.bis))
    });
    let tol = 1e-10_f64.min(1e-8 / laenge);
    let mut out: Vec<Station> = vec![];
    let mut ende = 0.;
    let mut letztes: Option<Segment> = None;
    for s in seg {
        if s.von > ende + tol {
            return Err(format!(
                "Linie außerhalb der Platte oder über einer Öffnung bei {:.4} bis {:.4} m.",
                ende * laenge,
                s.von * laenge
            ));
        }
        if s.von < ende - tol {
            if let Some(p) =
                letztes.filter(|p| (p.von - s.von).abs() <= tol && (p.bis - s.bis).abs() <= tol)
            {
                let t = 0.5 * (s.von + s.bis);
                let a = p.station(t, l, laenge)?;
                let b = s.station(t, l, laenge)?;
                // Deckung nur bei denselben physischen Kantenknoten zulassen.
                if (0..3).filter(|&j| a.weights[j] > 1e-8).count() == 2
                    && (0..3).all(|j| {
                        a.weights[j] <= 1e-8
                            || (0..3).any(|k| {
                                a.nodes[j] == b.nodes[k]
                                    && (a.weights[j] - b.weights[k]).abs() <= 1e-8
                            })
                    })
                {
                    continue;
                }
            }
            return Err(
                "Überlagerte Flächen oder mehrdeutige Kanten auf der Setzungslinie.".into(),
            );
        }
        if out.is_empty() {
            out.push(s.station(0., l, laenge)?);
        } else {
            let a = out.last().unwrap();
            let b = s.station(ende, l, laenge)?;
            if (0..3).any(|j| {
                a.weights[j] > 1e-7
                    && !(0..3).any(|k| {
                        a.nodes[j] == b.nodes[k] && (a.weights[j] - b.weights[k]).abs() < 1e-7
                    })
            }) {
                return Err(
                    "Getrennte Freiheitsgrade am Schnitt. Linie an der Fuge teilen.".into(),
                );
            }
        }
        ende = if 1. - s.bis <= tol { 1. } else { s.bis };
        out.push(s.station(ende, l, laenge)?);
        letztes = Some(s);
    }
    if ende < 1. || out.len() < 2 {
        return Err(format!(
            "Keine durchgehende Platte ab {:.4} m. Enden und Aussparungen prüfen.",
            ende * laenge
        ));
    }
    Ok(out)
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub(super) struct Profil {
    pub(super) settlement_mm: Vec<f64>,
    #[serde(rename = "pressureKPa")]
    pub(super) pressure_k_pa: Vec<f64>,
    pub(super) chord_mm: Vec<f64>,
    pub(super) delta_mm: f64,
    pub(super) tilt_mrad: f64,
    pub(super) sag_mm: f64,
    pub(super) sag_at: usize,
    pub(super) relative_slopes_mrad: Vec<f64>,
    pub(super) critical_segment: usize,
    pub(super) critical_slope_mrad: f64,
}
impl Profil {
    pub(super) fn bilden(q: &[Station], werte: impl Fn(usize) -> (f64, f64)) -> R<Self> {
        let (s, p): (Vec<f64>, Vec<f64>) = q
            .iter()
            .map(|t| {
                let (mut s, mut p) = (0., 0.);
                for (i, w) in t.nodes.into_iter().zip(t.weights) {
                    let (x, y) = werte(i);
                    s += w * x;
                    p += w * y;
                }
                (s, p)
            })
            .unzip();
        let delta_mm = s[s.len() - 1] - s[0];
        let tilt_mrad = delta_mm / q.last().unwrap().distance_m;
        let chord_mm: Vec<_> = q.iter().map(|t| s[0] + tilt_mrad * t.distance_m).collect();
        let (sag_at, sag_mm) = s
            .iter()
            .zip(&chord_mm)
            .map(|(x, y)| x - y)
            .enumerate()
            .max_by(|a, b| a.1.abs().total_cmp(&b.1.abs()))
            .unwrap();
        let slopes: Vec<_> = q
            .windows(2)
            .zip(s.windows(2))
            .map(|(t, u)| (u[1] - u[0]) / (t[1].distance_m - t[0].distance_m) - tilt_mrad)
            .collect();
        if slopes
            .iter()
            .chain(&s)
            .chain(&p)
            .chain(&chord_mm)
            .any(|x| !x.is_finite())
        {
            return Err("Setzungsprofil numerisch ungültig.".into());
        }
        let (critical_segment, critical_slope_mrad) = slopes
            .iter()
            .copied()
            .enumerate()
            .max_by(|a, b| a.1.abs().total_cmp(&b.1.abs()))
            .unwrap();
        Ok(Self {
            settlement_mm: s,
            pressure_k_pa: p,
            chord_mm,
            delta_mm,
            tilt_mrad,
            sag_mm,
            sag_at,
            relative_slopes_mrad: slopes,
            critical_segment,
            critical_slope_mrad,
        })
    }
}
