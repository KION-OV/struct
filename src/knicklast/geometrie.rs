//! Zweite Variation der Verformungsenergie im vorhandenen linearen Zustand.
//! Die Stabkräfte und Membrankräfte sind bei Zug positiv. Für K x = α G x
//! ist G die negative geometrische Steifigkeit, einschließlich der Zuganteile.
use super::*;
use crate::fem::{knickbasis, Knickbasis};
use std::collections::BTreeMap;

pub(super) type Zeile = Vec<(usize, f64)>;
pub(super) struct Anteil {
    pub gewicht: f64,
    pub b: Zeile,
}
pub(super) struct Modell {
    pub k: Knickbasis,
    pub grund: usize,
    pub g: Vec<Anteil>,
    anteile: [usize; 2],
    staebe: Vec<[Ebene; 2]>,
    pub daten: Zustand,
}
#[derive(Serialize)]
pub(super) struct Zustand {
    /// Je Element in Netzreihenfolge, Zug positiv.
    pub stab_n_kn: Vec<[f64; 2]>,
    /// Im Dreieck ein Wert, am Rechteck vier Gaußpunkte (ξ außen, η innen).
    pub membran_kn_m: Vec<Vec<[f64; 3]>>,
    pub arm_ende_kn: Vec<Punkt>,
    pub freie_biegewinkel: usize,
    pub innere_biegeformen: usize,
}
struct Ebene {
    gefaelle: [Zeile; 2],
    innen: std::ops::Range<usize>,
}
#[derive(Serialize)]
pub(super) struct Bogen {
    /// Ableitungen dv/dx bzw. dw/dx in den lokalen Stabachsen.
    pub neigung: [f64; 2],
    pub innen: Vec<f64>,
}
impl Bogen {
    fn skalieren(&mut self, f: f64) {
        for x in self.neigung.iter_mut().chain(&mut self.innen) {
            *x *= f;
        }
    }
}
pub(super) fn wert(z: &Zeile, v: &[f64]) -> f64 {
    z.iter().map(|&(i, a)| a * v[i]).sum()
}
fn summe<'a>(teile: impl IntoIterator<Item = (f64, &'a Zeile)>) -> Zeile {
    let mut b = BTreeMap::<usize, f64>::new();
    for (f, z) in teile {
        if f == 0. {
            continue;
        }
        for &(j, c) in z {
            *b.entry(j).or_default() += f * c;
        }
    }
    b.into_iter().filter(|(_, c)| *c != 0.).collect()
}
fn projektion(k: &Knickbasis, d: usize, n: Punkt) -> Zeile {
    summe((0..3).map(|i| (n[i], &k.abbildung[d + i])))
}
fn skalar(a: Punkt, b: Punkt) -> f64 {
    a[0] * b[0] + a[1] * b[1] + a[2] * b[2]
}

// Zweimal integrierte verschobene Legendre-Polynome. P_n(2t−1) ist für
// n ≥ 2 orthogonal zu den linearen Krümmungen der kubischen Hermite-Felder.
// Endwerte und Endneigungen der inneren Formen verschwinden.
fn legendre(t: f64) -> [f64; 11] {
    let x = 2. * t - 1.;
    let mut p = [1.; 11];
    p[1] = x;
    for n in 2..p.len() {
        p[n] = ((2 * n - 1) as f64 * x * p[n - 1] - (n - 1) as f64 * p[n - 2]) / n as f64;
    }
    p
}
fn integral(p: &[f64; 11], n: usize) -> f64 {
    (p[n + 1] - p[n - 1]) / (2. * (2 * n + 1) as f64)
}
fn innenform(p: &[f64; 11], n: usize) -> f64 {
    (integral(p, n + 1) - integral(p, n - 1)) / (2. * (2 * n + 1) as f64)
}
fn quadratur(ordnung: usize) -> R<Vec<(f64, f64)>> {
    let mut punkte = vec![];
    for i in 1..=ordnung {
        let mut x = (std::f64::consts::PI * (i as f64 - 0.25) / (ordnung as f64 + 0.5)).cos();
        for _ in 0..16 {
            let t = (1. + x) / 2.;
            let p = legendre(t);
            let d = ordnung as f64 * (p[ordnung - 1] - x * p[ordnung]) / (1. - x * x);
            let dx = p[ordnung] / d;
            if dx.abs() < 3e-15 {
                punkte.push((t, 1. / ((1. - x * x) * d * d)));
                break;
            }
            x -= dx;
        }
    }
    if punkte.len() != ordnung || (punkte.iter().map(|p| p.1).sum::<f64>() - 1.).abs() > 1e-12 {
        return Err("Gaußgewichte für die Stabintegration sind ungültig.".into());
    }
    Ok(punkte)
}

impl Modell {
    fn beitrag(&mut self, gewicht: f64, b: Zeile) -> R<()> {
        if !gewicht.is_finite() || b.iter().any(|(_, c)| !c.is_finite()) {
            return Err("Nicht endlicher Beitrag zur geometrischen Steifigkeit.".into());
        }
        if gewicht != 0. && !b.is_empty() {
            self.g.push(Anteil { gewicht, b });
        }
        Ok(())
    }
    /// Unabhängige Koordinaten um die statisch kondensierten Neigungen.
    /// Durch die Transformation θ = θ_stat + χ bleibt die elastische
    /// Steifigkeit des FEM-Laufs erhalten, zusätzlich kommt der Block Kχχ.
    fn ebene(&mut self, stab: &Stab, quer: Punkt, drehung: Punkt, ei: f64) -> R<Ebene> {
        let l = stab.laenge;
        let [a, b] = stab.knoten.map(|i| projektion(&self.k, 6 * i, quer));
        let mut r = stab.knoten.map(|i| projektion(&self.k, 6 * i + 3, drehung));
        let sekante = summe([(-1. / l, &a), (1. / l, &b)]);
        let start = self.k.links.len();
        for e in 0..2 {
            if !stab.frei[e] {
                continue;
            }
            let j = self.k.links.len();
            r[e] = if stab.frei[1 - e] {
                sekante.clone()
            } else {
                summe([(1.5, &sekante), (-0.5, &r[1 - e])])
            };
            r[e].push((j, 1.));
            self.k.links.push(start);
            self.k.elastisch.push(if j == start {
                vec![4. * ei / l]
            } else {
                vec![2. * ei / l, 4. * ei / l]
            });
            self.daten.freie_biegewinkel += 1;
        }
        let start = self.k.links.len();
        let innen = start..start + stab.p;
        for (i, j) in innen.clone().enumerate() {
            self.k.links.push(j);
            self.k.elastisch.push(vec![ei / l / (2 * i + 5) as f64]);
            self.daten.innere_biegeformen += 1;
        }
        let [na, nb] = stab.zug;
        for &(t, w) in stab.gauss {
            let gewicht = -((1. - t) * na + t * nb) * l * w;
            if gewicht == 0. {
                continue;
            }
            let mut z = summe([
                (6. * t * (1. - t), &sekante),
                (1. - 4. * t + 3. * t * t, &r[0]),
                (-2. * t + 3. * t * t, &r[1]),
            ]);
            let p = legendre(t);
            for (i, j) in innen.clone().enumerate() {
                let v = integral(&p, i + 2);
                if v != 0. {
                    z.push((j, v));
                }
            }
            self.beitrag(gewicht, z)?;
        }
        Ok(Ebene { gefaelle: r, innen })
    }
    fn staebe(&mut self, m: &Netz, f: &Fall, p: usize, stop: &AtomicBool) -> R<()> {
        let gauss = quadratur(p + 3)?;
        for (i, &(a, b, w, h, ref id)) in m.staebe.iter().enumerate() {
            weiter(stop)?;
            let d = minus(m.punkte[b], m.punkte[a]);
            let laenge = norm(d);
            let [_, y, z] = crate::stabschnitt::achsen(d);
            let e = m.material[id][0];
            let [_, iy, iz, _] = Netz::rechteck(w, h);
            let (iy, iz) = m.querschnitte.get(id).map_or((iy, iz), |q| (q[1], q[2]));
            let zug = [-f.enden[i][0], f.enden[i][6]];
            let stab = Stab {
                knoten: [a, b],
                laenge,
                frei: m.frei.get(&i).copied().unwrap_or_default(),
                zug,
                gauss: &gauss,
                p,
            };
            let v = self.ebene(&stab, y, z, e * iz)?;
            let u = self.ebene(&stab, z, y.map(|x| -x), e * iy)?;
            self.staebe.push([v, u]);
            self.daten.stab_n_kn.push(zug);
        }
        Ok(())
    }
}
struct Stab<'a> {
    knoten: [usize; 2],
    laenge: f64,
    frei: [bool; 2],
    zug: [f64; 2],
    gauss: &'a [(f64, f64)],
    p: usize,
}

struct Membran<'a> {
    knoten: &'a [usize],
    achsen: [Punkt; 3],
    dicke: f64,
    material: [f64; 2],
    orthotrop: Option<&'a [[f64; 8]; 8]>,
}
impl Membran<'_> {
    fn kraefte(&self, grad: &[[f64; 2]], f: &Fall) -> Punkt {
        let [x, y, _] = self.achsen;
        let mut ex = 0.;
        let mut ey = 0.;
        let mut gamma = 0.;
        for (&i, &[dx, dy]) in self.knoten.iter().zip(grad) {
            let u = skalar(f.u[i], x) * 0.001;
            let v = skalar(f.u[i], y) * 0.001;
            ex += dx * u;
            ey += dy * v;
            gamma += dy * u + dx * v;
        }
        if let Some(c) = self.orthotrop {
            return std::array::from_fn(|i| c[i][0] * ex + c[i][1] * ey + c[i][2] * gamma);
        }
        let [e, nu] = self.material;
        let c = self.dicke * e / (1. - nu * nu);
        [
            c * (ex + nu * ey),
            c * (ey + nu * ex),
            c * (1. - nu) * gamma / 2.,
        ]
    }
    fn pruefen(&self, i: usize, g: &[[f64; 2]], f: &Fall) -> R<()> {
        let n = self.kraefte(g, f);
        if n.iter()
            .zip(f.mitte[i])
            .any(|(x, y)| !x.is_finite() || !y.is_finite() || (x - y).abs() > 1e-6 * (1. + y.abs()))
        {
            return Err(format!(
                "Schale {} · Membrankräfte und Bezugsfall stimmen nicht überein.",
                i + 1
            ));
        }
        Ok(())
    }
}
fn rechteck(a: f64, b: f64, xi: f64, eta: f64) -> [[f64; 2]; 4] {
    [[-1., -1.], [1., -1.], [1., 1.], [-1., 1.]].map(|[sx, sy]| {
        [
            sx * (1. + eta * sy) / (2. * a),
            sy * (1. + xi * sx) / (2. * b),
        ]
    })
}
impl Modell {
    fn flaeche(&mut self, pl: &Membran<'_>, grad: &[[f64; 2]], flaeche: f64, n: Punkt) -> R<()> {
        let w = pl
            .knoten
            .iter()
            .map(|&i| projektion(&self.k, 6 * i, pl.achsen[2]))
            .collect::<Vec<_>>();
        let [dx, dy] = [0, 1].map(|j| summe(grad.iter().zip(&w).map(|(g, z)| (g[j], z))));
        let [nx, ny, nxy] = n;
        // Beide Hauptmembrankräfte einschließlich des Einflusses von Nxy.
        let mittel = (nx + ny) * 0.5;
        let radius = ((nx - ny) * 0.5).hypot(nxy);
        let (s, c) = (0.5 * (2. * nxy).atan2(nx - ny)).sin_cos();
        self.beitrag(-(mittel + radius) * flaeche, summe([(c, &dx), (s, &dy)]))?;
        self.beitrag(-(mittel - radius) * flaeche, summe([(-s, &dx), (c, &dy)]))
    }
    fn schalen(&mut self, m: &Netz, f: &Fall, stop: &AtomicBool) -> R<()> {
        for (i, (q, d, id)) in m.schalen.iter().enumerate() {
            weiter(stop)?;
            let material = m.material[id];
            if let &[a, b, c] = q.as_slice() {
                let achsen = *m.basis(i, id).ok_or("Schalenachsen fehlen.")?;
                let pl = Membran {
                    knoten: q,
                    achsen,
                    dicke: *d,
                    material,
                    orthotrop: m.orthotrop.get(id),
                };
                let xy = [a, b, c].map(|j| {
                    let v = minus(m.punkte[j], m.punkte[a]);
                    [skalar(v, achsen[0]), skalar(v, achsen[1])]
                });
                let det = xy[1][0] * xy[2][1] - xy[1][1] * xy[2][0];
                if !det.is_finite() || det <= 1e-10 {
                    return Err(format!("{id} · Dreieck oder lokale Achsen prüfen."));
                }
                let g = [0, 1, 2].map(|j| {
                    let x = xy[(j + 1) % 3];
                    let y = xy[(j + 2) % 3];
                    [(x[1] - y[1]) / det, (y[0] - x[0]) / det]
                });
                pl.pruefen(i, &g, f)?;
                let n = [f.mitte[i][0], f.mitte[i][1], f.mitte[i][2]];
                self.flaeche(&pl, &g, 0.5 * det, n)?;
                self.daten.membran_kn_m.push(vec![n]);
            } else {
                let [p, u, v] = [q[0], q[1], q[3]].map(|j| m.punkte[j]);
                let a = norm(minus(u, p));
                let b = norm(minus(v, p));
                let [x, y, z] = [[1., 0., 0.], [0., 1., 0.], [0., 0., 1.]];
                let achsen = if p[2] == v[2] {
                    [x, y, z]
                } else if p[0] == u[0] {
                    [y, z, x]
                } else {
                    [x, z, [0., -1., 0.]]
                };
                for (j, w, l) in [(0, u, a), (1, v, b)] {
                    let r = minus(minus(w, p), achsen[j].map(|c| l * c));
                    if norm(r) > 1e-8 * l {
                        return Err(format!(
                            "{id} · Rechteckfolge weicht von den Achsen der FEM-Schale ab."
                        ));
                    }
                }
                let pl = Membran {
                    knoten: q,
                    achsen,
                    dicke: *d,
                    material,
                    orthotrop: m.orthotrop.get(id),
                };
                pl.pruefen(i, &rechteck(a, b, 0., 0.), f)?;
                let mut kraefte = Vec::new();
                let g = 1. / 3_f64.sqrt();
                for xi in [-g, g] {
                    for eta in [-g, g] {
                        let grad = rechteck(a, b, xi, eta);
                        let n = pl.kraefte(&grad, f);
                        self.flaeche(&pl, &grad, a * b * 0.25, n)?;
                        kraefte.push(n);
                    }
                }
                self.daten.membran_kn_m.push(kraefte);
            }
        }
        Ok(())
    }
    fn arme(&mut self, m: &Netz, f: &Fall) -> R<()> {
        for (arm, kraft) in m.arme.iter().zip(&f.armkraefte) {
            let r = arm.vektor;
            let v = [kraft.am_ende[0], kraft.am_ende[1], kraft.am_ende[2]];
            self.daten.arm_ende_kn.push(v);
            let d = [0, 1, 2].map(|j| self.k.abbildung[6 * arm.bezug + 3 + j].clone());
            // Zweite Variation der Exzentrizität einer starren Bindung.
            // −F_E · [ω × (ω × r)] = (F_E · r) |ω|² − (F_E · ω) (r · ω).
            for i in 0..3 {
                self.beitrag(skalar(v, r) - v[i] * r[i], d[i].clone())?;
                for j in 0..i {
                    let c = -(v[i] * r[j] + v[j] * r[i]) * 0.25;
                    if d[i].is_empty() || d[j].is_empty() || c == 0. {
                        continue;
                    }
                    self.beitrag(c, summe([(1., &d[i]), (1., &d[j])]))?;
                    self.beitrag(-c, summe([(1., &d[i]), (-1., &d[j])]))?;
                }
            }
        }
        Ok(())
    }
    pub(super) fn neu(
        m: &Netz,
        index: usize,
        f: &Fall,
        anzahl: usize,
        p: usize,
        stop: &AtomicBool,
    ) -> R<Self> {
        let k = knickbasis(m, index, f, stop)?;
        let grund = k.links.len();
        if anzahl != grund {
            return Err(
                "Gleichungszahl des FEM-Laufs und der Knickmatrix weichen voneinander ab.".into(),
            );
        }
        let mut a = Self {
            k,
            grund,
            g: vec![],
            anteile: [0; 2],
            staebe: vec![],
            daten: Zustand {
                stab_n_kn: vec![],
                membran_kn_m: vec![],
                arm_ende_kn: vec![],
                freie_biegewinkel: 0,
                innere_biegeformen: 0,
            },
        };
        a.staebe(m, f, p, stop)?;
        a.anteile[0] = a.g.len();
        a.schalen(m, f, stop)?;
        a.anteile[1] = a.g.len();
        a.arme(m, f)?;
        Ok(a)
    }
}

pub(super) const STATIONEN: usize = 32;

/// Globale Verschiebung der Stabachse relativ zur unverformten Achse.
/// Normiert, keine realen Weggrößen. t liegt zwischen 0 und 1.
pub(super) fn stabweg(m: &Netz, form: &Form, i: usize, t: f64) -> Punkt {
    let (a, b, ..) = m.staebe[i];
    let d = minus(m.punkte[b], m.punkte[a]);
    let l = norm(d);
    let [_, y, z] = crate::stabschnitt::achsen(d);
    let u = form.u[a];
    let delta = minus(form.u[b], u);
    let mut weg: Punkt = std::array::from_fn(|j| u[j] + t * delta[j]);
    let p = legendre(t);
    for (q, ebene) in [y, z].into_iter().zip(&form.biegung[i]) {
        let sek = skalar(delta, q) / l;
        let [a, b] = ebene.neigung;
        let hermite = t * (1. - t) * ((1. - t) * (a - sek) - t * (b - sek));
        let innen = ebene
            .innen
            .iter()
            .enumerate()
            .map(|(j, c)| c * innenform(&p, j + 2))
            .sum::<f64>();
        for j in 0..3 {
            weg[j] += q[j] * l * (hermite + innen);
        }
    }
    weg
}

impl Modell {
    pub(super) fn normieren(&self, m: &Netz, x: &[f64], faktor: f64, rest: f64) -> R<Form> {
        let punkte = |d: usize| {
            (0..m.punkte.len())
                .map(|i| [0, 1, 2].map(|j| wert(&self.k.abbildung[6 * i + d + j], x)))
                .collect::<Vec<_>>()
        };
        let [a, b] = self.anteile;
        let arbeit = [&self.g[..a], &self.g[a..b], &self.g[b..]].map(|beitrag| {
            beitrag
                .iter()
                .map(|p| p.gewicht * wert(&p.b, x).powi(2))
                .sum::<f64>()
                * faktor
        });
        let biegung = self
            .staebe
            .iter()
            .map(|q| {
                q.each_ref().map(|feld| Bogen {
                    neigung: feld.gefaelle.each_ref().map(|z| wert(z, x)),
                    innen: x[feld.innen.clone()].to_vec(),
                })
            })
            .collect();
        let mut form = Form {
            faktor,
            rest,
            u: punkte(0),
            drehung: punkte(3),
            biegung,
            arbeit,
            spitze: Spitze::Knoten(0),
        };
        let mut max = 0.;
        let mut vorzeichen = 1.;
        let mut spitze = Spitze::Knoten(0);
        let mut pruefe = |v: Punkt, ort: Spitze| {
            let t = norm(v);
            if t > max {
                max = t;
                vorzeichen = v
                    .into_iter()
                    .max_by(|a, b| a.abs().total_cmp(&b.abs()))
                    .unwrap()
                    .signum();
                spitze = ort;
            }
        };
        // Spitze separat halten, während die kubischen Felder ausgewertet werden.
        for (i, &u) in form.u.iter().enumerate() {
            pruefe(u, Spitze::Knoten(i));
        }
        for i in 0..m.staebe.len() {
            for j in 1..STATIONEN {
                let t = j as f64 / STATIONEN as f64;
                let v = stabweg(m, &form, i, t);
                pruefe(v, Spitze::Stab { element: i, t });
            }
        }
        if !max.is_finite()
            || max <= 0.
            || !rest.is_finite()
            || !faktor.is_finite()
            || arbeit.iter().any(|a| !a.is_finite())
            || (arbeit.iter().sum::<f64>() - 1.).abs() > 1e-5
        {
            return Err(
                "Eigenform ist singulär oder die modale Arbeitsbilanz ist unplausibel.".into(),
            );
        }
        let skala = vorzeichen / max;
        form.spitze = spitze;
        for v in form.u.iter_mut().chain(&mut form.drehung) {
            for x in v {
                *x *= skala;
            }
        }
        for b in form.biegung.iter_mut().flatten() {
            b.skalieren(skala);
        }
        Ok(form)
    }
}
