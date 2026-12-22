//! Bilanz eines räumlichen Randintegrals, unabhängig von dessen
//! Auswertung in feld.rs. Für jede Schale und alle sechs Komponenten
//! wird die Differenz zwischen Schnittspur und Knotenarbeit zerlegt.
//! Mit G=(T,C+r×T), χ_h aus den eingeschlossenen Knoten und χ aus der
//! tatsächlichen Geometrie gilt elementweise
//!  I + Σ χ_i K_i = ∫_Ω div G + Σ χ_i (K_i − ∫_∂T N_i G·n)
//!                  + ∫_∂T (χ_h−χ) G·n .
//! Die zweite Rechnung für den rekonstruierten Fluss zerlegt die ersten
//! beiden Terme nochmals in Last-, Projektions- und Hebelarmanteil.
use super::*;
use schub::tragfluss::Feld6;

#[derive(Default, Serialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct Weg {
    pub difference: Kraft,
    pub local_work: Kraft,
    pub divergence: Kraft,
    pub edges: Kraft,
    pub residual: Kraft,
    pub unlisted_edges: Kraft,
}
#[derive(Default, Serialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct Rand {
    pub nodes: [usize; 2],
    pub a_m: Punkt,
    pub b_m: Punkt,
    pub faces: usize,
    pub direct: Kraft,
    pub with_shear: Kraft,
    pub equilibrated: Kraft,
}
#[derive(Default, Serialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct Abgleich {
    pub nodal: Kraft,
    pub load_boundary: Kraft,
    pub other: Kraft,
    pub direct: Weg,
    pub with_shear: Weg,
    pub equilibrated: Weg,
    pub distributed: Kraft,
    pub projected: Kraft,
    pub transfer: Kraft,
    pub load_residual: Kraft,
    pub edge_count: usize,
    pub dominant: Vec<Rand>,
    #[serde(skip)]
    rand: BTreeMap<[usize; 2], Rand>,
    #[serde(skip)]
    mass: f64,
}
fn delta(a: Kraft, b: Kraft) -> Kraft {
    std::array::from_fn(|j| a[j] - b[j])
}
fn sk(a: Kraft, f: f64) -> Kraft {
    a.map(|x| x * f)
}
type Spur = [Kraft; 3];
fn wert(a: Spur, n: Punkt) -> Kraft {
    std::array::from_fn(|r| (0..3).map(|k| a[k][r] * n[k]).sum())
}
struct Zelle<'a> {
    p: [Punkt; 3],
    mitte: Punkt,
    z: &'a Verlauf,
    q: &'a schub::Feld,
    t: &'a Feld6,
}

impl Zelle<'_> {
    fn werte(&self, n: Punkt, richtung: Punkt) -> Spur {
        let d = plus(
            mal(minus(self.p[1], self.p[0]), n[1]),
            mal(minus(self.p[2], self.p[0]), n[2]),
        );
        let r = plus(minus(self.p[0], self.mitte), d);
        let mut v = self.z.bei(plus(self.p[0], d));
        let b = self.z.achsen;
        let w = linie::wirkung(b, richtung, v);
        [v[6], v[7]] = self.q.bei(n);
        [
            w,
            linie::wirkung(b, richtung, v),
            self.t.schnitt(n, self.p, b, richtung),
        ]
        .map(|[f, m]| transport(f, m, r))
    }
    fn ursprung(&self, werte: [Kraft; 3], g: &anteile::Gewichte) -> Kraft {
        let mut v = [0.; 6];
        let r = minus(self.p[1], self.p[0]);
        let s = minus(self.p[2], self.p[0]);
        let versatz = plus(
            mal(r, g.bary[1] - g.anteil / 3.),
            mal(s, g.bary[2] - g.anteil / 3.),
        );
        for (i, u) in werte.into_iter().enumerate() {
            let [f, m] = zerlege(u).map(|local| {
                std::array::from_fn(|k| (0..3).map(|h| local[h] * self.z.achsen[h][k]).sum())
            });
            let a = transport(f, m, minus(self.p[i], self.mitte));
            summe(&mut v, sk(a, g.innen[i] - g.anteil));
            // Lage der Resultierenden der konstanten Zellkraft im
            // zugeschnittenen Gebiet relativ zum vollen Schwerpunkt.
            summe(&mut v, transport([0.; 3], kreuz(f, versatz), [0.; 3]));
        }
        v
    }

    fn buchen(&self, g: &anteile::Gewichte, raum: Raum, q: [usize; 3], a: &mut Abgleich) -> R<()> {
        let p = self.p;
        let rel = p.map(|x| minus(x, self.mitte));
        let knoten = self.z.knoten(p);
        let normal = kreuz(minus(p[1], p[0]), minus(p[2], p[0]));
        let laenge = norm(normal);
        if laenge <= 1e-14 {
            return Err(format!(
                "E{} · Keine Fläche zur Bestimmung der Divergenz.",
                g.i
            ));
        }
        let grad: [Punkt; 3] = std::array::from_fn(|j| {
            mal(
                kreuz(normal, minus(p[(j + 2) % 3], p[(j + 1) % 3])),
                0.5 / laenge,
            )
        });
        // grad enthält den Faktor A_T. Damit bleibt die Auswertung
        // auch bei kleinen Dreiecken in den Einheiten des Schnitts.
        let mut e = [[0.; 3]; 3];
        for i in 0..3 {
            e[i][i] = 1.;
        }
        let h: [Punkt; 3] = std::array::from_fn(|i| mitte(e[i], e[(i + 1) % 3]));
        let offen = Raum {
            rand: false,
            ..raum
        };
        let mut rand = [[0.; 6]; 3];
        let mut div = [[0.; 6]; 3];
        let mut arbeit = [[0.; 6]; 3];
        summe(&mut a.distributed, self.ursprung(self.t.verteilt, g));
        summe(&mut a.projected, self.ursprung(self.t.projektion, g));
        for j in 0..3 {
            let k = (j + 1) % 3;
            let kraft = sk(
                transport(zerlege(knoten[j])[0], zerlege(knoten[j])[1], rel[j]),
                g.innen[j],
            );
            summe(&mut a.nodal, sk(kraft, -1.));
            a.mass += kraft.iter().map(|x| x.abs()).sum::<f64>();
            for v in &mut arbeit {
                summe(v, kraft);
            }
            // Für das quadratische G ist div G linear. Richtungsableitung
            // an jeder Ecke über die beiden angrenzenden Kanten.
            if g.bary[j] != 0. {
                for (u, m) in [(k, j), ((j + 2) % 3, (j + 2) % 3)] {
                    let [v, w, b] = [e[j], h[m], e[u]].map(|n| self.werte(n, grad[u]));
                    for r in 0..3 {
                        for ix in 0..6 {
                            div[r][ix] += g.bary[j] * (4. * w[r][ix] - 3. * v[r][ix] - b[r][ix]);
                        }
                    }
                }
            }
            // Die Außenrichtung der Kante enthält deren Länge.
            let richtung = mal(grad[3 - j - k], -2.);
            let [anfang, mitte, ende] = [e[j], h[j], e[k]].map(|n| self.werte(n, richtung));
            let [lo, hi] = offen.strecke(p[j], p[k]).unwrap_or_default();
            let lin = |t: f64| [1. - t, t, 0.];
            let pol = |t: f64| {
                [
                    (1. - t) * (1. - 2. * t),
                    4. * t * (1. - t),
                    t * (2. * t - 1.),
                ]
            };
            let mut ids = [q[j], q[k]];
            ids.sort_unstable();
            let v = a.rand.entry(ids).or_insert_with(|| {
                let [a_m, b_m] = if ids[0] == q[j] {
                    [p[j], p[k]]
                } else {
                    [p[k], p[j]]
                };
                Rand {
                    nodes: ids,
                    a_m,
                    b_m,
                    ..Default::default()
                }
            });
            v.faces += 1;
            for r in 0..3 {
                let feld = [anfang[r], mitte[r], ende[r]];
                let [chi0, chi1] = [g.innen[j], g.innen[k]];
                let ganz = wert(feld, [chi0 / 6., (chi0 + chi1) / 3., chi1 / 6.]);
                let teil = wert(
                    [lo, (lo + hi) * 0.5, hi].map(|t| wert(feld, pol(t))),
                    [1., 4., 1.],
                );
                let beitrag = delta(ganz, sk(teil, (hi - lo) / 6.));
                summe(&mut arbeit[r], sk(ganz, -1.));
                summe(&mut rand[r], beitrag);
                summe(
                    match r {
                        0 => &mut v.direct,
                        1 => &mut v.with_shear,
                        _ => &mut v.equilibrated,
                    },
                    beitrag,
                );
                a.mass += ganz.iter().map(|x| x.abs()).sum::<f64>();
                if r == 2 {
                    // Translationen an beiden Enden integrieren die
                    // Kraft genau. Der Angriffspunkt ist innerhalb der
                    // Kante veränderlich. Das Produkt ist kubisch.
                    for (l, t) in [0., 0.5, 1.].into_iter().enumerate() {
                        let [x, y, _] = lin(t);
                        let d = mal(
                            minus(p[k], p[j]),
                            (chi1 - chi0) * x * y * [1., 4., 1.][l] / 6.,
                        );
                        summe(
                            &mut a.transfer,
                            transport([0.; 3], kreuz(d, zerlege(feld[l])[0]), [0.; 3]),
                        );
                    }
                }
            }
        }
        for (r, w) in [&mut a.direct, &mut a.with_shear, &mut a.equilibrated]
            .into_iter()
            .enumerate()
        {
            summe(&mut w.local_work, arbeit[r]);
            summe(&mut w.divergence, div[r]);
            summe(&mut w.edges, rand[r]);
        }
        Ok(())
    }
}

impl Abgleich {
    fn schliessen(&mut self, vor: Kraft, x: &feld::Beitrag, id: &str, fall: &str) -> R<()> {
        self.load_boundary = delta(vor, x.balance);
        self.other = delta(self.nodal, vor);
        let eps = 2e-6 + 3e-9 * self.mass;
        for (z, v) in [
            (&mut self.direct, x.raw),
            (
                &mut self.with_shear,
                x.recovered.ok_or("Querkraftausgleich fehlt.")?,
            ),
            (
                &mut self.equilibrated,
                x.equilibrated.ok_or("Flusskontrolle fehlt.")?,
            ),
        ] {
            z.difference = delta(v, x.balance);
            z.residual = z.difference;
            for k in [
                self.other,
                self.load_boundary,
                z.local_work,
                z.divergence,
                z.edges,
            ] {
                z.residual = delta(z.residual, k);
            }
            if !eps.is_finite() || z.residual.iter().any(|e| !e.is_finite() || e.abs() > eps) {
                return Err(format!("{id} · {fall} · Kanten und Flächen im Kontrollraum ergeben eine andere Resultierende als der Schnitt. Rest XYZ [kN, kNm] {:+.8?}.",z.residual));
            }
            z.unlisted_edges = z.edges;
        }
        let mut a = self.equilibrated.local_work;
        summe(&mut a, self.equilibrated.divergence);
        for k in [self.distributed, self.projected, self.transfer] {
            a = delta(a, k);
        }
        self.load_residual = a;
        if a.iter().any(|e| !e.is_finite() || e.abs() > eps) {
            return Err(format!("{id} · {fall} · Lastanteile und Momententransport schliessen nicht. Rest XYZ [kN, kNm] {a:.6?}."));
        }
        let mut rand = std::mem::take(&mut self.rand)
            .into_values()
            .collect::<Vec<_>>();
        let mut ids = BTreeSet::new();
        // Stärkste Einzelkante jeder Komponente und jedes Verfahrens.
        for r in 0..6 {
            for art in 0..3 {
                let wert = |e: &Rand| [e.direct[r], e.with_shear[r], e.equilibrated[r]][art].abs();
                if let Some(v) = rand
                    .iter()
                    .max_by(|a, b| wert(a).total_cmp(&wert(b)))
                    .filter(|e| wert(e) > 1e-8)
                {
                    ids.insert(v.nodes);
                }
            }
        }
        self.edge_count = rand
            .iter()
            .filter(|v| {
                v.direct
                    .iter()
                    .chain(&v.with_shear)
                    .chain(&v.equilibrated)
                    .any(|x| x.abs() > 1e-8)
            })
            .count();
        rand.retain(|v| ids.contains(&v.nodes));
        for v in &rand {
            for (w, k) in [
                (&mut self.direct, v.direct),
                (&mut self.with_shear, v.with_shear),
                (&mut self.equilibrated, v.equilibrated),
            ] {
                w.unlisted_edges = delta(w.unlisted_edges, k);
            }
        }
        self.dominant = rand;
        Ok(())
    }
}
impl Umfang {
    #[allow(clippy::too_many_arguments)]
    pub(super) fn flussanteile(
        &self,
        raum: Raum,
        m: &Netz,
        f: &Fall,
        b: &bauwerk::Bilanz,
        schub: &schub::Zeile,
        v: &mut Feldbilanz,
        stop: &AtomicBool,
    ) -> R<()> {
        let mut alle = BTreeMap::<&str, Abgleich>::new();
        for g in &self.gewichte {
            abbrechen(stop)?;
            let i = g.i;
            let (q, _, id) = &m.schalen[i];
            if v.members.get(id).is_none_or(|a| a.equilibrated.is_none()) {
                continue;
            }
            let kk: [usize; 3] = q.as_slice().try_into().map_err(|_| "Dreieck erwartet.")?;
            let a = alle.entry(id).or_default();
            Zelle {
                p: kk.map(|j| m.punkte[j]),
                mitte: raum.mitte,
                z: &Verlauf::neu(m, f, i)?,
                q: schub.feld[i].as_ref().ok_or("Schubfluss am Rand fehlt.")?,
                t: schub
                    .schnitt
                    .get(&i)
                    .ok_or_else(|| format!("{id} · E{i} am Schnittrand nicht erfasst."))?,
            }
            .buchen(g, raum, kk, a)?;
        }
        for (id, mut a) in alle {
            let z = v
                .members
                .get_mut(id)
                .ok_or("Bauteil im Anschlussraum fehlt.")?;
            a.schliessen(b.contributions[id], z, id, &b.case)?;
            z.flux_balance = Some(a);
        }
        Ok(())
    }
}
