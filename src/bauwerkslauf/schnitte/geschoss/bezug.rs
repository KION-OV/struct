//! Ausgleich einer kleinen räumlichen Starrkörperbewegung. Die jeweils
//! getroffenen Knoten erhalten ein Drittel jeder Anschlussfläche.
//! Das sind Flächengewichte, keine Annahme eines starren Deckenzwangs.
use super::*;

pub(super) struct Basis {
    pub geo: Geometrie,
    // Abstand zum Schwerpunkt und normiertes Flächengewicht je Knoten.
    daten: Vec<(usize, Punkt, f64)>,
    xx: f64,
    xy: f64,
    yy: f64,
    det: f64,
}
#[derive(Clone, Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct Geometrie {
    pub member_id: String,
    pub centre_m: Punkt,
    pub area_m2: f64,
    pub node_count: usize,
    pub face_count: usize,
}
#[derive(Clone, Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct Anteil {
    pub mean_mm: Punkt,
    pub rotation_mrad: Punkt,
    pub rms_residual_mm: f64,
    pub largest_residual_mm: f64,
    pub largest_residual_at_m: Punkt,
}
#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct Drehung {
    pub fit: Anteil,
    pub movement_mm: Punkt,
    pub remaining_mm: Punkt,
}

impl Basis {
    pub fn neu(m: &Netz, id: &str) -> R<Self> {
        let mut weights = BTreeMap::<usize, f64>::new();
        let mut kanten = BTreeMap::<(usize, usize), usize>::new();
        let mut graph = Vec::<Vec<usize>>::new();
        let mut anker = None;
        let fehler = |grund: &str| format!("Bezugsplatte {id} · {grund}");
        for (t, _, name) in &m.schalen {
            if name != id {
                continue;
            }
            let [a, b, c]: [usize; 3] = t
                .as_slice()
                .try_into()
                .map_err(|_| fehler("Nur Dreiecke unterstützt."))?;
            let [p, q, r] = [a, b, c].map(|i| m.punkte[i]);
            let o = *anker.get_or_insert(p);
            if [p, q, r].into_iter().any(|a| (a[2] - o[2]).abs() > EPS) {
                return Err(fehler(
                    "Eine zusammenhängende waagrechte Mittelfläche wählen.",
                ));
            }
            let area = norm(kreuz(minus(q, p), minus(r, p))) * 0.5;
            if !area.is_finite() || area <= 0. {
                return Err(fehler("Dreieck ohne gültige Fläche."));
            }
            for i in t {
                *weights.entry(*i).or_default() += area / 3.
            }
            let k = graph.len();
            graph.push(Vec::new());
            for (i, j) in [(a, b), (b, c), (c, a)] {
                if let Some(v) = kanten.get_mut(&(i.min(j), i.max(j))) {
                    if *v == usize::MAX {
                        return Err(fehler("Mehr als zwei Dreiecke an einer Kante."));
                    }
                    graph[k].push(*v);
                    graph[*v].push(k);
                    *v = usize::MAX
                } else {
                    kanten.insert((i.min(j), i.max(j)), k);
                }
            }
        }
        let o = anker.ok_or_else(|| fehler("Tragende Platte im Netz nicht gefunden."))?;
        let mut besucht = vec![false; graph.len()];
        let mut offen = vec![0];
        while let Some(i) = offen.pop() {
            if std::mem::replace(&mut besucht[i], true) {
                continue;
            }
            offen.extend(graph[i].iter().copied());
        }
        if besucht.contains(&false) {
            return Err(fehler(
                "Getrennte Teilflächen ergeben keine eindeutige Bezugsebene.",
            ));
        }
        let area_m2 = weights.values().sum::<f64>();
        // Schwerpunkt erst im verschobenen Bezug mit kleinen Zahlen bilden.
        let delta = weights.iter().fold([0.; 3], |p, (i, q)| {
            plus(p, mal(minus(m.punkte[*i], o), *q / area_m2))
        });
        let centre_m = plus(o, delta);
        let mut daten = Vec::new();
        let (mut xx, mut xy, mut yy) = (0., 0., 0.);
        for (i, a) in weights {
            let d = minus(minus(m.punkte[i], o), delta);
            let f = a / area_m2;
            xx += f * d[0] * d[0];
            xy += f * d[0] * d[1];
            yy += f * d[1] * d[1];
            daten.push((i, d, f));
        }
        let det = xx * yy - xy * xy;
        if !det.is_finite() || det <= 1e-10 * (xx + yy).powi(2) {
            return Err(fehler(
                "Flächenausdehnung für eine stabile Drehungsbestimmung zu klein oder zu schmal.",
            ));
        }
        let geo = Geometrie {
            member_id: id.into(),
            centre_m,
            area_m2,
            node_count: daten.len(),
            face_count: graph.len(),
        };
        Ok(Self {
            geo,
            daten,
            xx,
            xy,
            yy,
            det,
        })
    }
    pub fn fit(&self, f: &Fall) -> R<Anteil> {
        let u0 = f.u[self.daten[0].0];
        let dm = self
            .daten
            .iter()
            .fold([0.; 3], |s, &(i, _, a)| plus(s, mal(minus(f.u[i], u0), a)));
        let mean_mm = plus(u0, dm);
        let mut mom = [0.; 3];
        for &(i, d, a) in &self.daten {
            mom = plus(mom, mal(kreuz(d, minus(minus(f.u[i], u0), dm)), a));
        }
        // Σ w (|r|² I − r rᵀ) ω = Σ w (r × u).
        // Für z=0 zerfällt der Ansatz in ein 2×2-System und die Drehung um Z.
        let rotation_mrad = [
            (self.xx * mom[0] + self.xy * mom[1]) / self.det,
            (self.xy * mom[0] + self.yy * mom[1]) / self.det,
            mom[2] / (self.xx + self.yy),
        ];
        let mut rest = 0.;
        let mut max = -1.;
        let mut pos = self.geo.centre_m;
        for &(i, d, a) in &self.daten {
            let q = minus(minus(minus(f.u[i], u0), dm), kreuz(rotation_mrad, d));
            let x = norm(q);
            rest += a * x * x;
            if x > max {
                max = x;
                pos = plus(self.geo.centre_m, d)
            }
        }
        if !rest.is_finite() || !norm(rotation_mrad).is_finite() || !norm(mean_mm).is_finite() {
            return Err(format!(
                "{} · Ungültiges Verschiebungsfeld auf der Bezugsplatte.",
                self.geo.member_id
            ));
        }
        Ok(Anteil {
            mean_mm,
            rotation_mrad,
            rms_residual_mm: rest.sqrt(),
            largest_residual_mm: max,
            largest_residual_at_m: pos,
        })
    }
}
impl Anteil {
    pub fn anwenden(&self, d: Punkt, weg: Punkt) -> Drehung {
        let movement_mm = kreuz(self.rotation_mrad, d);
        Drehung {
            fit: self.clone(),
            movement_mm,
            remaining_mm: minus(weg, movement_mm),
        }
    }
}
