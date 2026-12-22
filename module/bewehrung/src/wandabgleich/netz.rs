//! Gegenrechnung der STRUCT-Ausschnitte und Schnittintegrale nach dem Vertrag rc-wall/1.
use super::*;
const Z: Punkt = [0., 0., 1.];
const EPS: f64 = 1e-8;

#[derive(Serialize)]
pub(super) struct Feld {
    pub index: usize,
    pub dreieck: [P; 3],
    pub punkt: P,
    pub rand: bool,
    pub loch: bool,
    pub anteil: f64,
}
impl Feld {
    pub fn bei(&self, l: &Last, hz: P) -> [f64; 8] {
        wandseite(l.bei(gleichungen::feld::wand::uv(self.dreieck, hz)))
    }
    pub fn pruefen(
        &self,
        l: &Last,
        m: &modell::Modell<'_>,
        art: &str,
        bereich: [f64; 4],
    ) -> R<gleichungen::feld::wand::Feld<Value>> {
        let ring = clip(self.dreieck.to_vec(), bereich);
        gleichungen::feld::wand::pruefen(
            &ring,
            |hz| self.bei(l, hz),
            art == ART[0],
            |p| match m.pruefen(p, art) {
                Ok((v, u)) => {
                    let vr = [0usize, 1].map(|j| v["directions"][j]["VRdc"].as_f64().unwrap_or(0.));
                    let ok = v["criteriaMet"] == true;
                    (v, u, ok, vr)
                }
                Err(x) => (json!({"criteriaMet":false,"blocked":x}), 0., false, [0.; 2]),
            },
        )
    }
}
#[derive(Serialize)]
pub(super) struct Geometrie {
    pub quelle: [Punkt; 3],
    pub achsen: [Punkt; 3],
    pub null: Punkt,
    pub ringe: Vec<Vec<P>>,
    pub grenzen: [f64; 4],
    pub bereich: [f64; 4],
    pub felder: Vec<Feld>,
    pub flaeche: f64,
}
fn flaeche(v: &[P]) -> f64 {
    v.iter()
        .zip(v.iter().cycle().skip(1))
        .map(|(a, b)| a[0] * b[1] - a[1] * b[0])
        .sum::<f64>()
        .abs()
        * 0.5
}
fn clip(mut pts: Vec<P>, grenzen: [f64; 4]) -> Vec<P> {
    for (i, c) in grenzen.into_iter().enumerate() {
        let j = i / 2;
        let d = |p: P| (p[j] - c) * if i % 2 == 0 { 1. } else { -1. };
        let mut neu = vec![];
        for (&a, &b) in pts.iter().zip(pts.iter().cycle().skip(1)) {
            if d(a) >= 0. {
                neu.push(a)
            }
            if (d(a) < 0.) != (d(b) < 0.) {
                let f = d(a) / (d(a) - d(b));
                neu.push(std::array::from_fn(|k| a[k] + f * (b[k] - a[k])))
            }
        }
        pts = neu;
    }
    pts
}
pub(super) fn grenze(v: &[P]) -> [f64; 4] {
    let mut r = [
        f64::INFINITY,
        f64::NEG_INFINITY,
        f64::INFINITY,
        f64::NEG_INFINITY,
    ];
    for p in v {
        for j in 0..2 {
            r[j * 2] = r[j * 2].min(p[j]);
            r[j * 2 + 1] = r[j * 2 + 1].max(p[j]);
        }
    }
    r
}
impl Geometrie {
    pub fn neu(w: &Wand, bezug: &Bezug<'_>, quelle: [Punkt; 3]) -> R<Self> {
        let [u, v, n] = quelle;
        pruefe(
            n[2].abs() <= EPS
                && quelle.iter().all(|q| (dot(*q, *q) - 1.).abs() <= EPS)
                && (dot(u, v)).abs() <= EPS
                && (dot(kreuz(u, v), n) - 1.).abs() <= EPS,
            "Keine lotrechte, rechtsgängige Wandbasis.",
        )?;
        let mut h = kreuz(Z, n);
        let l = dot(h, h).sqrt();
        h = h.map(|x| x / l);
        let achsen = [h, Z, n];
        pruefe(
            (0..3).all(|i| (0..3).all(|j| nah(achsen[i][j], bezug.achsen[i][j]))),
            "Wandachsen und Schalennormale passen nicht zusammen.",
        )?;
        let [a, _, c, _] = grenze(&bezug.ringe_mm[0]);
        let null = std::array::from_fn(|j| bezug.nullpunkt_m[j] + (a * h[j] + c * Z[j]) / 1000.);
        let lokal = |p: P| [(p[0] - a) / 1000., (p[1] - c) / 1000.];
        let ringe: Vec<Vec<P>> = bezug
            .ringe_mm
            .iter()
            .map(|r| r.iter().copied().map(lokal).collect())
            .collect();
        let grenzen = grenze(&ringe[0]);
        let bereich = w.fenster.unwrap_or(grenzen);
        let [a, b, c, d] = bereich;
        if !bereich.iter().all(|x| x.is_finite())
            || a < -EPS
            || b > grenzen[1] + EPS
            || c < -EPS
            || d > grenzen[3] + EPS
            || b - a <= EPS
            || d - c <= EPS
            || w.schnitte.iter().any(|z| !(c..=d).contains(z))
        {
            return Err("Ausschnitt und Schnitte in lokalen Wandkoordinaten prüfen".into());
        }
        let mut felder = vec![];
        let mut netto = 0.;
        let mut sum = 0.;

        for &(index, punkte) in &bezug.netz {
            let dreieck = punkte.map(lokal);
            let ganz = flaeche(&dreieck);
            netto += ganz;
            let rest = clip(dreieck.to_vec(), bereich);
            let teil = flaeche(&rest);
            if teil < 1e-12 {
                continue;
            }
            sum += teil;
            let [x, y, z, q] = grenze(&dreieck);
            let nah = |r: &Vec<P>| {
                r.iter().zip(r.iter().cycle().skip(1)).any(|(i, j)| {
                    i[0].min(j[0]) <= y + w.rand
                        && i[0].max(j[0]) >= x - w.rand
                        && i[1].min(j[1]) <= q + w.rand
                        && i[1].max(j[1]) >= z - w.rand
                })
            };
            felder.push(Feld {
                index,
                dreieck,
                punkt: std::array::from_fn(|j| dreieck.iter().map(|p| p[j]).sum::<f64>() / 3.),
                rand: nah(&ringe[0]),
                loch: ringe[1..].iter().any(nah),
                anteil: teil / ganz,
            });
        }
        let soll = flaeche(&ringe[0]) - ringe[1..].iter().map(|r| flaeche(r)).sum::<f64>();
        if (netto - soll).abs() > 1e-6 * soll.max(1.) || felder.is_empty() {
            return Err(
                "Leerer Ausschnitt oder Netzfläche weicht von Außenrand minus Öffnungen ab".into(),
            );
        }
        Ok(Self {
            quelle,
            achsen,
            null,
            ringe,
            grenzen,
            bereich,
            felder,
            flaeche: sum,
        })
    }
    pub fn drehen(&self, p: [f64; 8]) -> [f64; 8] {
        let [u, v, _] = self.quelle;
        let [h, z, _] = self.achsen;
        let [a, b, c, d] = [dot(h, u), dot(h, v), dot(z, u), dot(z, v)];
        let sym = |x: f64, y: f64, xy: f64| {
            [
                a * a * x + b * b * y + 2. * a * b * xy,
                c * c * x + d * d * y + 2. * c * d * xy,
                a * c * x + b * d * y + (a * d + b * c) * xy,
            ]
        };
        let [x, y, s] = sym(p[0], p[1], p[2]);
        let [r, t, m] = sym(p[3], p[4], p[5]);
        [x, y, s, r, t, m, a * p[6] + b * p[7], c * p[6] + d * p[7]]
    }
    pub fn schnitte(
        &self,
        w: &Wand,
        werte: &[[f64; 8]],
        lasten: Option<&[&Last]>,
    ) -> R<Vec<Value>> {
        let [links, rechts, unten, oben] = self.bereich;
        let mut zz = vec![unten, (unten + oben) * 0.5, oben];
        zz.extend(&w.schnitte);
        zz.sort_by(f64::total_cmp);
        zz.dedup_by(|a, b| (*a - *b).abs() < EPS);
        let mut out = vec![];
        for z in zz {
            for plus in [false, true] {
                if z <= unten + EPS && !plus || z >= oben - EPS && plus {
                    continue;
                }
                let mut stuecke = vec![];
                for (i, (f, p)) in self.felder.iter().zip(werte).enumerate() {
                    let mut xx = vec![];
                    for j in 0..3 {
                        let a = f.dreieck[j];
                        let b = f.dreieck[(j + 1) % 3];
                        let seite = |y: f64| if (y - z).abs() < EPS { !plus } else { y > z };
                        if seite(a[1]) != seite(b[1]) {
                            xx.push(
                                (a[0] + (b[0] - a[0]) * ((z - a[1]) / (b[1] - a[1])).clamp(0., 1.))
                                    .clamp(links, rechts),
                            )
                        }
                    }
                    if let [a, b] = xx[..] {
                        if (a - b).abs() > EPS {
                            let p = match lasten {
                                Some(l) => {
                                    gleichungen::feld::wand::mittel(a, b, z, |hz| f.bei(l[i], hz))
                                }
                                None => *p,
                            };
                            stuecke.push((a.min(b), a.max(b), f.index, p))
                        }
                    }
                }
                stuecke.sort_by(|a, b| a.0.total_cmp(&b.0));
                let mut abschnitte = vec![];
                let mut i = 0;
                while i < stuecke.len() {
                    let von = stuecke[i].0;
                    let mut bis = von;
                    let mut r = [0.; 6];
                    let mut ids = vec![];
                    while i < stuecke.len() && stuecke[i].0 <= bis + EPS {
                        let (a, b, index, p) = stuecke[i];
                        if a < bis - EPS {
                            return Err("Überdeckung im Wandschnitt".into());
                        }
                        let dx = b - a;
                        for (j, f) in [p[1], p[2], p[4], p[5], p[7], p[1] * (a + b) * 0.5]
                            .into_iter()
                            .enumerate()
                        {
                            r[j] += dx * f
                        }
                        ids.push(index);
                        bis = b;
                        i += 1;
                    }
                    r[5] -= (von + bis) * 0.5 * r[0];
                    abschnitte.push(
                        json!({"from":von,"to":bis,"elements":ids,"Nv_Vh_Mv_Mhv_Qv_Mplane":r}),
                    );
                }
                out.push(json!({"height":z,"globalZ":z+self.null[2],"side":if plus{"above"}else{"below"},"segments":abschnitte}));
            }
        }
        Ok(out)
    }
}
