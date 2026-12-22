use super::*;
use crate::bauwerkslauf::schnitte::{addiere, raum::Raum, Kraft};
use std::sync::atomic::{AtomicBool, Ordering};

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct Daten {
    pub pad: Auflager,
    pub corners_m: [Punkt; 4],
    pub area_m2: f64,
    pub max_face_ratio: f64,
    pub influence_nodes: usize,
    cells: Vec<Teil>,
    pub cases: Vec<Werte>,
    design_approved: bool,
}
#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct Teil {
    face_index: usize,
    nodes: [usize; 3],
    clipped_m: Vec<Punkt>,
    weights: Vec<Punkt>,
    full_stiffness_kn_m: Matrix3,
}
#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct Werte {
    pub case: String,
    pub family: &'static str,
    pub at_centre: Kraft,
    pub centroid_m: Option<Punkt>,
    pub compression_m2: f64,
    pub tension_m2: f64,
    pub separation_m2: f64,
    pub compression_kn: f64,
    pub tension_kn: f64,
    pub min_pressure_kpa: f64,
    pub max_pressure_kpa: f64,
    pub min_at_m: Punkt,
    pub max_at_m: Punkt,
    pub peak_lift_mm: f64,
    pub node_residual: Kraft,
    pub max_node_residual_kn: f64,
}
fn eintragen(z: &Zelle, p: &[Ecke], f: &Fall, ks: f64, zuordnen: impl FnMut(usize, f64)) {
    let w = z.knoten.map(|i| -ks * 0.001 * f.u[i][2]);
    let (_, m) = integral(p);
    let mut add = zuordnen;
    for (i, n) in z.knoten.into_iter().zip(m) {
        add(i, dot(w, n));
    }
}
fn kraft(v: f64) -> Kraft {
    [0., 0., v, 0., 0., 0.]
}

/// Konsistente Z-Reaktionen im ursprünglichen Element, nicht noch
/// einmal auf alle Dreiecke des Knotensterns verteilen.
pub(crate) fn elementanteile(m: &Netz, f: &Fall) -> BTreeMap<usize, Punkt> {
    let mut aus = BTreeMap::new();
    for feld in &m.polster {
        for z in &feld.zellen {
            let r = z.wirksam(z.knoten.map(|i| f.u[i][2]), feld.einseitig);
            let v = aus.entry(z.face).or_insert([0.; 3]);
            let mut j = 0;
            eintragen(z, &r, f, feld.ks, |_, w| {
                v[j] += w;
                j += 1;
            });
        }
    }
    aus
}

pub(crate) struct Druckbild {
    pub index: usize,
    pub wert: Werte,
    pub zellen: Vec<([Punkt; 3], Punkt, bool)>,
}

/// Darstellung mit demselben Nullschnitt und denselben Hebelarmen wie die
/// Iteration. Keine Extrapolation aus den diskreten FE-Knotenreaktionen.
pub(crate) fn bild(s: &System, m: &Netz, f: &Fall, k: usize) -> R<Vec<Druckbild>> {
    if m.polster.is_empty() {
        return Ok(vec![]);
    }
    if s.auflagerflaechen.len() != m.polster.len()
        || k >= m.faelle.len()
        || f.u.len() != m.punkte.len()
        || f.lager.len() != m.lager.len()
    {
        return Err("Druckbild und gewähltes Netz stimmen nicht überein.".into());
    }
    let indices = m
        .lager
        .iter()
        .enumerate()
        .map(|(index, &n)| (n, index))
        .collect();
    m.polster
        .iter()
        .map(|g| {
            let p = &s.auflagerflaechen[g.index];
            let wert = g.wert(p, m, f, k, crate::bauwerkslauf::familie(m, s, k), &indices)?;
            let mut zellen = vec![];
            for z in &g.zellen {
                let w = z.knoten.map(|i| -g.ks * 0.001 * f.u[i][2]);
                for druck in [true, false] {
                    if !druck && !z.ecken.iter().any(|e| dot(e.n, w) < 0.) {
                        continue;
                    }
                    let r = schneide(&z.ecken, |e| dot(e.n, w) * if druck { 1. } else { -1. });
                    let abgehoben = !druck && g.einseitig;
                    for d in faecher(&r).filter(|d| flaeche(*d) > 0.) {
                        zellen.push((
                            d.map(|e| e.p),
                            d.map(|e| if abgehoben { 0. } else { dot(w, e.n) }),
                            abgehoben,
                        ));
                    }
                }
            }
            Ok(Druckbild {
                index: g.index,
                wert,
                zellen,
            })
        })
        .collect()
}

impl Feld {
    pub(super) fn wert(
        &self,
        p: &Auflager,
        m: &Netz,
        f: &Fall,
        k: usize,
        family: &'static str,
        indices: &BTreeMap<usize, usize>,
    ) -> R<Werte> {
        let mut aus = Werte {
            case: m.faelle[k].clone(),
            family,
            at_centre: [0.; 6],
            centroid_m: None,
            compression_m2: 0.,
            tension_m2: 0.,
            separation_m2: 0.,
            compression_kn: 0.,
            tension_kn: 0.,
            min_pressure_kpa: f64::INFINITY,
            max_pressure_kpa: f64::NEG_INFINITY,
            min_at_m: p.mitte,
            max_at_m: p.mitte,
            peak_lift_mm: 0.,
            node_residual: [0.; 6],
            max_node_residual_kn: 0.,
        };
        let mut innen = BTreeMap::<usize, f64>::new();
        for z in &self.zellen {
            let u = z.knoten.map(|i| f.u[i][2]);
            let p0 = |e: Ecke| -0.001 * self.ks * dot(e.n, u);
            for &e in &z.ecken {
                let x = if self.einseitig { p0(e).max(0.) } else { p0(e) };
                if x < aus.min_pressure_kpa {
                    aus.min_pressure_kpa = x;
                    aus.min_at_m = e.p;
                }
                if x > aus.max_pressure_kpa {
                    aus.max_pressure_kpa = x;
                    aus.max_at_m = e.p;
                }
                if self.einseitig {
                    aus.peak_lift_mm = aus.peak_lift_mm.max(dot(e.n, u));
                }
            }
            // Ungespannte Teilflächen weder dem Druck noch dem Zug zuschlagen.
            for druck in [true, false] {
                let feld = schneide(&z.ecken, |e| if druck { p0(e) } else { -p0(e) });
                for q in faecher(&feld) {
                    let a = flaeche(q);
                    let fz = a * q.map(p0).into_iter().sum::<f64>() / 3.;
                    if druck && fz > 0. {
                        aus.compression_m2 += a;
                        aus.compression_kn += fz;
                    } else if !druck && fz < 0. {
                        if self.einseitig {
                            aus.separation_m2 += a;
                        } else {
                            aus.tension_m2 += a;
                            aus.tension_kn -= fz;
                        }
                    }
                }
            }
            let kontakt = z.wirksam(u, self.einseitig);
            eintragen(z, &kontakt, f, self.ks, |i, r| {
                *innen.entry(i).or_default() += r
            });
        }
        let mut reaktion = [0.; 6];
        for (&i, &wert) in &innen {
            let r = f.lager[*indices
                .get(&i)
                .ok_or("Reaktionsknoten der Auflagerfläche fehlt.")?][2];
            addiere(&mut reaktion, kraft(r), minus(m.punkte[i], p.mitte), 1.);
            addiere(
                &mut aus.at_centre,
                kraft(wert),
                minus(m.punkte[i], p.mitte),
                1.,
            );
            aus.max_node_residual_kn = aus.max_node_residual_kn.max((r - wert).abs());
        }
        aus.node_residual = std::array::from_fn(|j| reaktion[j] - aus.at_centre[j]);
        let skal = aus.compression_kn + aus.tension_kn;
        if !skal.is_finite()
            || !aus.max_pressure_kpa.is_finite()
            || !aus.min_pressure_kpa.is_finite()
            || aus.node_residual.iter().any(|a| !a.is_finite())
            || aus.max_node_residual_kn > 1e-5
            || (aus.at_centre[2] - aus.compression_kn + aus.tension_kn).abs() > 1e-7 * (1. + skal)
            || aus.compression_m2 + aus.tension_m2 + aus.separation_m2 > self.flaeche * (1. + 1e-8)
        {
            return Err(format!(
                "{} · {} · Keine konsistente Druck- und Reaktionsbilanz.",
                p.name, aus.case
            ));
        }
        if aus.at_centre[2].abs() > 1e-8 * (1. + skal) {
            let v = aus.at_centre;
            aus.centroid_m = Some(plus(p.mitte, [-v[4] / v[2], v[3] / v[2], 0.]));
        }
        Ok(aus)
    }
}
pub(crate) fn bericht(s: &System, m: &Netz, l: &Lauf, stop: &AtomicBool) -> R<Vec<Daten>> {
    if s.auflagerflaechen.len() != m.polster.len() {
        return Err("Auflagerflächen und FEM-Netz unterscheiden sich.".into());
    }
    if m.polster.is_empty() {
        return Ok(vec![]);
    }
    if l.faelle.len() != m.faelle.len()
        || l.faelle
            .iter()
            .any(|f| f.u.len() != m.punkte.len() || f.lager.len() != m.lager.len())
    {
        return Err("Auflagerflächen · Unvollständige Fälle, Wege oder Reaktionen.".into());
    }
    let indices = m
        .lager
        .iter()
        .enumerate()
        .map(|(index, &n)| (n, index))
        .collect();
    let mut a = vec![];
    for feld in &m.polster {
        let p = &s.auflagerflaechen[feld.index];
        let mut cases = Vec::new();
        for (k, f) in l.faelle.iter().enumerate() {
            if stop.load(Ordering::Relaxed) {
                return Err("Auflagerprüfung abgebrochen.".into());
            }
            cases.push(feld.wert(p, m, f, k, crate::bauwerkslauf::familie(m, s, k), &indices)?);
        }
        let max_face_ratio = feld
            .zellen
            .iter()
            .map(|z| integral(&z.ecken).0 / feld.flaeche)
            .fold(0., f64::max);
        let cells = feld
            .zellen
            .iter()
            .map(|z| Teil {
                face_index: z.face,
                nodes: z.knoten,
                clipped_m: z.ecken.iter().map(|e| e.p).collect(),
                weights: z.ecken.iter().map(|e| e.n).collect(),
                full_stiffness_kn_m: steifigkeit(integral(&z.ecken).1, feld.ks),
            })
            .collect();
        a.push(Daten {
            pad: p.clone(),
            corners_m: p.ecken().ok_or("Geometrie der Auflagerfläche fehlt.")?,
            area_m2: feld.flaeche,
            max_face_ratio,
            influence_nodes: feld.knoten.len(),
            cells,
            cases,
            design_approved: false,
        });
    }
    Ok(a)
}

/// Verlagerung der vertikalen Auflagerkraft von der diskreten Knotenseite
/// auf die wirkliche Teilfläche. Mit dem Hebelarm der Schnittebene.
pub(crate) fn abgrenzen(m: &Netz, f: &Fall, raum: Raum, innen: &[bool]) -> BTreeMap<usize, Kraft> {
    let mut aus = BTreeMap::<usize, Kraft>::new();
    for feld in &m.polster {
        for z in &feld.zellen {
            if z.knoten.iter().all(|&i| innen[i])
                || (z.knoten.iter().all(|&i| !innen[i])
                    && (raum.halb.is_none() || !raum.teilt(z.knoten.map(|i| m.punkte[i]))))
            {
                continue;
            }
            let r = z.wirksam(z.knoten.map(|i| f.u[i][2]), feld.einseitig);
            let mut teil = r.clone();
            for h in raum.grenzen() {
                if teil.is_empty() {
                    break;
                }
                if !raum.rand && teil.iter().all(|e| h.abstand(e.p) == 0.) {
                    teil.clear();
                    break;
                }
                teil = schneide(&teil, |e| -h.abstand(e.p));
            }
            let dst = aus.entry(feld.index).or_default();
            eintragen(z, &r, f, feld.ks, |i, w| {
                if innen[i] {
                    addiere(dst, kraft(w), minus(m.punkte[i], raum.mitte), -1.)
                }
            });
            eintragen(z, &teil, f, feld.ks, |i, w| {
                addiere(dst, kraft(w), minus(m.punkte[i], raum.mitte), 1.)
            });
        }
    }
    aus
}
