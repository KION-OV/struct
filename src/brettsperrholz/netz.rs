//! Zuordnung zur ebenen PLAN-Fläche und Rekonstruktion aus den ungeglätteten
//! Freiheitsgraden. Kombination, Lastfälle, Schwerpunkte und Ecken abgleichen.
use super::*;
use crate::fem::Fall as Zustand;
pub(super) type XY = [f64; 2];
#[derive(Serialize)]
pub(super) struct Dreieck {
    pub index: usize,
    pub knoten: [usize; 3],
    pub flaeche_m2: f64,
}
#[derive(Serialize)]
pub(super) struct Feld {
    pub achsen_fem: [Punkt; 3],
    pub achsen_holz: [Punkt; 3],
    pub ursprung_m: Punkt,
    pub rand_m: Vec<Vec<XY>>,
    pub knoten_m: BTreeMap<usize, XY>,
    pub flaeche_m2: f64,
    pub dreiecke: Vec<Dreieck>,
    #[serde(skip)]
    pub kanten: BTreeSet<[usize; 2]>,
    #[serde(skip)]
    pub gehalten: BTreeSet<usize>,
}
fn kante(a: usize, b: usize) -> [usize; 2] {
    [a.min(b), a.max(b)]
}

impl Feld {
    pub fn neu(t: &Körper, a: &Aufbau, q: &Schnitt, m: &Netz) -> R<Self> {
        let r = ringe(t)?;
        let rand = Rand::neu(&r, &[], &[])?;
        let b = rand.achsen;
        if m.orthotrop.get(&t.id) != Some(&q.matrix)
            || m.rahmen.get(&t.id) != Some(&b)
            || m.material.get(&t.id) != Some(&[12e6, 0.])
            || t.e_gpa != 12.
            || t.nu != Some(0.)
        {
            return Err("Es fehlt die identische, gedrehte Schichtmatrix im Gesamtmodell. Isotrope oder veraltete FEM neu berechnen.".into());
        }
        let ax = a.achsen(b);
        let tief: [f64; 2] = std::array::from_fn(|j| {
            r[0].iter()
                .map(|&p| dot(minus(p, r[0][0]), ax[j]))
                .fold(f64::INFINITY, f64::min)
        });
        let ursprung =
            std::array::from_fn(|i| r[0][0][i] + tief[0] * ax[0][i] + tief[1] * ax[1][i]);
        let xy = |p| {
            [
                dot(minus(p, ursprung), ax[0]),
                dot(minus(p, ursprung), ax[1]),
            ]
        };
        let mut f = Self {
            achsen_fem: b,
            achsen_holz: ax,
            ursprung_m: ursprung,
            rand_m: r
                .iter()
                .map(|ring| ring.iter().copied().map(xy).collect())
                .collect(),
            knoten_m: BTreeMap::new(),
            dreiecke: vec![],
            flaeche_m2: 0.,
            kanten: BTreeSet::new(),
            gehalten: BTreeSet::new(),
        };
        let mut seen = BTreeSet::new();
        let mut kanten = BTreeMap::new();
        for (index, (ids, d, id)) in m.schalen.iter().enumerate() {
            if id != &t.id {
                continue;
            }
            let &[i, j, k] = ids.as_slice() else {
                return Err("Nur Dreieckselemente zulässig.".into());
            };
            let mut schluessel = [i, j, k];
            schluessel.sort_unstable();
            if !seen.insert(schluessel) || !nah(*d, t.b) || m.segmentbasis.contains_key(&index) {
                return Err("Doppelte Elemente, Dickenwechsel oder gekrümmte Schale.".into());
            }
            for &h in ids {
                let p = *m.punkte.get(h).ok_or("Ungültige Knotenzuordnung.")?;
                let pt = xy(p);
                if dot(minus(p, ursprung), ax[2]).abs() > EPS
                    || pt
                        .iter()
                        .enumerate()
                        .any(|(j, &u)| !ok(u, -EPS, q.mass_m[j] + EPS))
                {
                    return Err(
                        "FEM-Knoten liegt außerhalb der Plattenebene oder Abmessungen.".into(),
                    );
                }
                f.knoten_m.insert(h, pt);
                // Fixierung aller für die Plattennormale notwendigen Translationen.
                if m.fix
                    .get(&h)
                    .is_some_and(|fix| (0..3).all(|j| ax[2][j].abs() < EPS || fix[j]))
                {
                    f.gehalten.insert(h);
                }
            }
            let p = m.punkte[i];
            let da = 0.5 * dot(kreuz(minus(m.punkte[j], p), minus(m.punkte[k], p)), ax[2]);
            if !da.is_finite() || da <= 1e-10 {
                return Err("Orientierung oder Größe eines Dreiecks ungültig.".into());
            }
            for h in [kante(i, j), kante(j, k), kante(k, i)] {
                *kanten.entry(h).or_insert(0usize) += 1;
            }
            f.flaeche_m2 += da;
            f.dreiecke.push(Dreieck {
                index,
                knoten: [i, j, k],
                flaeche_m2: da,
            });
        }
        if f.dreiecke.is_empty()
            || !nah(rand.netto, f.flaeche_m2)
            || kanten.values().any(|&v| v > 2)
        {
            return Err(
                "Netzfläche, Berandungen oder Öffnungen stimmen nicht mit der Tragplatte überein."
                    .into(),
            );
        }
        let mut laenge = 0.;
        let soll = r
            .iter()
            .map(|ring| {
                ring.iter()
                    .zip(ring.iter().cycle().skip(1))
                    .map(|(&x, &y)| norm(minus(x, y)))
                    .sum::<f64>()
            })
            .sum::<f64>();
        for (pair, n) in kanten {
            f.kanten.insert(pair);
            if n == 1 {
                let [p, z] = pair.map(|i| m.punkte[i]);
                let dl = norm(minus(z, p));
                laenge += dl;
                let mitte = std::array::from_fn(|j| (p[j] + z[j]) * 0.5);
                if !r.iter().any(|ring| {
                    ring.iter()
                        .zip(ring.iter().cycle().skip(1))
                        .any(|(&u, &v)| {
                            let uv = minus(v, u);
                            let x = dot(minus(mitte, u), uv) / dot(uv, uv);
                            ok(x, -EPS, 1. + EPS)
                                && norm(kreuz(minus(mitte, u), uv)) <= EPS * norm(uv)
                        })
                }) {
                    return Err("Eine freie Netzkante gehört zu keiner PLAN-Kontur.".into());
                }
            }
        }
        if !nah(laenge, soll) {
            return Err("Randlänge der FEM weicht von Außenkontur und Öffnungen ab.".into());
        }
        Ok(f)
    }
    pub fn kante(&self, a: usize, b: usize) -> bool {
        self.kanten.contains(&kante(a, b))
    }
    pub fn ecken(&self, z: &Dreieck, m: &Netz, f: &Zustand, q: &Schnitt) -> R<[[f64; 8]; 3]> {
        let u = std::array::from_fn(|r| {
            let i = z.knoten[r / 6];
            let j = r % 6;
            if j < 3 {
                f.u[i][j] * 0.001
            } else {
                f.drehung[i][j - 3]
            }
        });
        let e = crate::fem::eckwerte(z.knoten.map(|i| m.punkte[i]), self.achsen_fem, &q.matrix, u);
        let mitte = f.mitte[z.index];
        for (r, wort) in ["Nx", "Ny", "Nxy", "Mx", "My", "Mxy", "Qx", "Qy"]
            .iter()
            .enumerate()
        {
            let v = e.iter().map(|p| p[r]).sum::<f64>() / 3.;
            if !nah(v, mitte[r]) || !v.is_finite() {
                return Err(format!(
                    "Dreieck {} · {wort} aus der Schichtmatrix und dem FEM-Lauf weichen ab.",
                    z.index + 1
                ));
            }
        }
        Ok(e)
    }
    fn wert<'a>(&self, m: &Netz, l: &'a Lauf, name: &str) -> R<&'a Zustand> {
        let j = m
            .faelle
            .iter()
            .position(|k| k == name)
            .ok_or_else(|| format!("{name} · Lastfall fehlt."))?;
        let f = l.faelle.get(j).ok_or("Unvollständige FEM-Ergebnisse.")?;
        if f.mitte.len() != m.schalen.len()
            || f.drehung.len() != m.punkte.len()
            || f.u.len() != m.punkte.len()
            || !f.schritte.is_empty()
            || !ok(f.fehler, 0., 1e-5)
        {
            return Err(format!(
                "{name} · FEM-Ergebnis unvollständig, nichtlinear oder ohne Gleichgewicht."
            ));
        }
        Ok(f)
    }
    pub fn fall<'a>(&self, m: &Netz, l: &'a Lauf, v: &Fall) -> R<&'a Zustand> {
        let f = self.wert(m, l, &v.case)?;
        let grund = v
            .factors
            .iter()
            .filter(|(_, r)| **r != 0.)
            .map(|(name, &a)| {
                if !a.is_finite() {
                    return Err("Faktor ist keine endliche Zahl.".into());
                }
                Ok((a, self.wert(m, l, name)?))
            })
            .collect::<R<Vec<_>>>()?;
        if grund.is_empty() {
            return Err(format!("{} · Leere Kombination.", v.case));
        }
        for &i in self.knoten_m.keys() {
            for j in 0..3 {
                let u = grund.iter().map(|(a, g)| a * g.u[i][j]).sum::<f64>();
                let r = grund.iter().map(|(a, g)| a * g.drehung[i][j]).sum::<f64>();
                if !nah(u, f.u[i][j])
                    || !nah(r * 1000., f.drehung[i][j] * 1000.)
                    || !u.is_finite()
                    || !r.is_finite()
                {
                    return Err(format!(
                        "{} · Freiheitsgrade am Knoten {i} passen nicht zu den Grundlasten.",
                        v.case
                    ));
                }
            }
        }
        for z in &self.dreiecke {
            for j in 0..8 {
                let sum = grund
                    .iter()
                    .map(|(a, g)| a * g.mitte[z.index][j])
                    .sum::<f64>();
                if !nah(sum, f.mitte[z.index][j]) || !sum.is_finite() {
                    return Err(format!(
                        "{} · Element {} widerspricht der Kombination der Grundlasten.",
                        v.case,
                        z.index + 1
                    ));
                }
            }
        }
        Ok(f)
    }
}
