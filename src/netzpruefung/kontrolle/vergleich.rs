use super::*;
use fem::biegelinie::{wert, Linie};

pub(super) struct Rechnung<'a> {
    pub m: &'a Netz,
    pub l: &'a Lauf,
    pub b: &'a Netz,
    pub g: &'a Lauf,
    pub feld: &'a flaechen::Flächen,
    pub stop: &'a AtomicBool,
    pub offen: BTreeMap<String, String>,
    pub ziel: ziel::Pruefung,
}

fn knoten(m: &Netz, id: &str) -> BTreeSet<usize> {
    if id.is_empty() {
        return (0..m.punkte.len()).collect();
    }
    m.schalen
        .iter()
        .filter(|t| t.2 == id)
        .flat_map(|t| t.0.iter().copied())
        .chain(
            m.staebe
                .iter()
                .filter(|t| t.4 == id)
                .flat_map(|t| [t.0, t.1]),
        )
        .collect()
}
const WEG: [&str; 4] = ["|u|", "ux", "uy", "uz"];
fn weg(i: usize, m: &Netz, f: &fem::Fall, id: &str) -> Probe {
    Probe {
        value: 0.,
        index: i,
        xyz_m: m.punkte[i],
        id: id.into(),
        element: "Knoten",
        vector: f.u[i].into(),
        x_m: None,
        side: "",
        axes: None,
        weights: vec![],
        samples: vec![],
    }
}
fn wege(
    m: &Netz,
    f: &fem::Fall,
    k: usize,
    knoten: &BTreeSet<usize>,
    id: &str,
    neu: bool,
    fall: &mut Fall,
) {
    for &i in knoten {
        for (j, &name) in WEG.iter().enumerate() {
            fall.zeile(name, "mm")
                .spitze(neu, wert(f.u[i], j), || weg(i, m, f, id));
        }
    }
    for (i, (a, b, _, _, name)) in m.staebe.iter().enumerate() {
        if !id.is_empty() && name != id {
            continue;
        }
        let Some(l) = Linie::neu(m, f, k, i) else {
            continue;
        };
        for (j, &n) in WEG.iter().enumerate() {
            for t in l.innen(j) {
                let u = l.u(t);
                fall.zeile(n, "mm").spitze(neu, wert(u, j), || Probe {
                    value: 0.,
                    index: i,
                    xyz_m: std::array::from_fn(|r| {
                        m.punkte[*a][r] + t * (m.punkte[*b][r] - m.punkte[*a][r])
                    }),
                    id: name.clone(),
                    element: "Stabfeld",
                    vector: u.into(),
                    x_m: None,
                    side: "inside",
                    axes: None,
                    weights: vec![],
                    samples: vec![],
                });
            }
        }
    }
}
impl Rechnung<'_> {
    pub fn auswerten(&mut self, s: &System, id: &str) -> R<Auszug> {
        let (m, l, b, g) = (self.m, self.l, self.b, self.g);
        let alt = knoten(m, id);
        let neu = knoten(b, id);
        // Knoten liegen in beiden Projektionen auf demselben 10⁻⁹-m-Raster.
        // Keine Nächster-Nachbar-Zuordnung, keine Interpolation über Öffnungen.
        let key = |p: Punkt| p.map(|x| (x * 1e9).round() as i64);
        let ort = neu
            .iter()
            .map(|&i| (key(b.punkte[i]), i))
            .collect::<BTreeMap<_, _>>();
        let gemeinsam = alt
            .iter()
            .filter_map(|&i| Some((i, *ort.get(&key(m.punkte[i]))?)))
            .collect::<Vec<_>>();
        if gemeinsam.is_empty() {
            return Err(format!(
                "Kontrollnetz · {id} · Kein räumlich identischer Bezugsknoten."
            ));
        }
        if m.faelle.len() != l.faelle.len()
            || m.faelle != b.faelle
            || m.faelle.len() != g.faelle.len()
        {
            return Err("Kontrollnetz · Fehlende oder vertauschte Fälle.".into());
        }
        let mut cases = Vec::new();
        for (k, name) in m.faelle.iter().enumerate() {
            abbrechen(self.stop)?;
            let (f, h) = (&l.faelle[k], &g.faelle[k]);
            if f.u.len() != m.punkte.len()
                || h.u.len() != b.punkte.len()
                || f.last.iter().zip(h.last).any(|(&x, y)| {
                    !x.is_finite()
                        || !y.is_finite()
                        || (x - y).abs() > 1e-5 + 1e-9 * x.abs().max(y.abs())
                })
            {
                return Err(format!("Kontrollnetz · {name} · Knotenergebnis unvollständig oder äußere Kräfte und Momente abweichend. Lastverteilung prüfen."));
            }
            let mut fall = Fall {
                case: name.clone(),
                family: bauwerkslauf::familie(m, s, k),
                reference_load: f.last,
                refined_load: h.last,
                reference_error: f.fehler,
                refined_error: h.fehler,
                refined_shell_values: BTreeMap::new(),
                shear_diagnosis: None,
                shear_fields: BTreeMap::new(),
                displacement_fields: BTreeMap::new(),
                face_comparison: None,
                rows: BTreeMap::new(),
            };
            wege(m, f, k, &alt, id, false, &mut fall);
            wege(b, h, k, &neu, id, true, &mut fall);
            for &(i, j) in &gemeinsam {
                for (d, &n) in WEG.iter().enumerate() {
                    fall.zeile(n, "mm")
                        .paar(wert(f.u[i], d), wert(h.u[j], d), || {
                            (weg(i, m, f, id), weg(j, b, h, id))
                        });
                }
            }
            self.feld
                .messen(m, b, f, h, id, &mut fall, &mut self.ziel)?;
            fall.shear_diagnosis = befund::Hilfe::neu(&fall, m, f, b, h)?;
            for z in fall.rows.values() {
                if let Some(p) = z.refined.as_ref().filter(|v| v.element == "Schale") {
                    fall.refined_shell_values.insert(p.index, h.mitte[p.index]);
                }
                for p in z
                    .largest_change
                    .iter()
                    .map(|p| &p.refined)
                    .chain(&z.at_reference_peak)
                {
                    for &(i, _) in &p.weights {
                        fall.refined_shell_values.insert(i, h.mitte[i]);
                    }
                }
            }
            cases.push(fall);
        }
        staebe::messen(s, self, id, &mut cases)?;
        for f in &cases {
            for (name, z) in &f.rows {
                let ok = |p: &Probe| p.value.is_finite() && p.vector.iter().all(|v| v.is_finite());
                if !z.reference.as_ref().is_some_and(ok)
                    || !z.refined.as_ref().is_some_and(ok)
                    || !z
                        .largest_change
                        .as_ref()
                        .is_some_and(|p| p.delta.is_finite() && ok(&p.reference) && ok(&p.refined))
                {
                    return Err(format!("Kontrollnetz · {} · {name} unvollständig.", f.case));
                }
            }
        }
        Ok(Auszug {
            id: id.into(),
            common_nodes: gemeinsam.len(),
            patches: m
                .schalen
                .iter()
                .filter(|t| id.is_empty() || t.2 == id)
                .count(),
            cases,
        })
    }
}
