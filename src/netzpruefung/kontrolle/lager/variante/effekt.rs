//! Auf einer Netzstufe haben beide Modelle identische Orte und Achsen.
//! Der Extremort gehört zur Differenz, nicht zwingend zu einer der beiden Hüllen.
use super::*;
use fem::biegelinie::Linie as Bogen;

#[derive(Default, Serialize)]
#[serde(rename_all = "camelCase")]
pub(super) struct Effekt {
    pub(super) incomplete_bars: usize,
    pub(super) differences: BTreeMap<&'static str, Fund>,
    pub(super) lowest_z: [Option<Tief>; 2],
    pub(super) residual: [f64; 2],
    /// Unveränderte Einwirkung im globalen Bezugspunkt.
    load: Kraft,
    reaction: [Kraft; 2],
    /// Dieselben Lagerindizes wie in den Anteilen der alternativen Lagerbilanz.
    pub(super) variant_vertical_min: Option<Tief>,
}
#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub(super) struct Tief {
    pub(super) xyz_m: Punkt,
    pub(super) value: f64,
    pub(super) source: &'static str,
    pub(super) index: usize,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub(super) struct Fund {
    pub(super) source: &'static str,
    pub(super) index: usize,
    pub(super) member_id: String,
    pub(super) xyz_m: Punkt,
    pub(super) primary: f64,
    pub(super) variant: f64,
    pub(super) change: f64,
    pub(super) unit: &'static str,
    pub(super) side: &'static str,
    pub(super) axes: Option<[Punkt; 3]>,
    /// u, Endschnitt am positiven x-Ufer bzw. Schalenvektor, jeweils A dann B.
    pub(super) simultaneous: [Vec<f64>; 2],
}
fn tief(alt: &mut Option<Tief>, value: f64, xyz_m: Punkt, source: &'static str, index: usize) {
    if alt.as_ref().is_none_or(|a| value < a.value) {
        *alt = Some(Tief {
            xyz_m,
            source,
            index,
            value,
        });
    }
}
#[derive(Clone, Copy)]
struct Ort<'a> {
    source: &'static str,
    index: usize,
    id: &'a str,
    xyz: Punkt,
    side: &'static str,
    axes: Option<[Punkt; 3]>,
}
impl Effekt {
    fn wert(
        &mut self,
        ort: Ort<'_>,
        name: &'static str,
        unit: &'static str,
        a: &[f64],
        b: &[f64],
        j: usize,
    ) {
        let change = b[j] - a[j];
        if self
            .differences
            .get(name)
            .is_some_and(|x| x.change.abs() >= change.abs())
        {
            return;
        }
        self.differences.insert(
            name,
            Fund {
                source: ort.source,
                index: ort.index,
                member_id: ort.id.into(),
                xyz_m: ort.xyz,
                side: ort.side,
                axes: ort.axes,
                primary: a[j],
                variant: b[j],
                change,
                unit,
                simultaneous: [a.to_vec(), b.to_vec()],
            },
        );
    }
}
pub(super) fn neu(m: &Netz, a: &fem::Fall, b: &fem::Fall, k: usize) -> R<Effekt> {
    if a.last != b.last
        || a.u.len() != m.punkte.len()
        || b.u.len() != m.punkte.len()
        || a.enden.len() != m.staebe.len()
        || b.enden.len() != m.staebe.len()
        || a.mitte.len() != m.schalen.len()
        || b.mitte.len() != m.schalen.len()
        || b.lager.len() != m.lager.len()
    {
        return Err("Last oder Ergebnisumfang der Lagerungsvariante nicht vergleichbar.".into());
    }
    let mut e = Effekt {
        residual: [a.fehler, b.fehler],
        load: a.last,
        reaction: [a.reaktion, b.reaktion],
        ..Effekt::default()
    };
    for (i, &node) in m.lager.iter().enumerate() {
        if m.fix.get(&node).is_some_and(|f| f[2]) || m.federn.get(&node).is_some_and(|f| f[2] > 0.)
        {
            tief(
                &mut e.variant_vertical_min,
                b.lager[i][2],
                m.punkte[node],
                "Lagerknoten",
                node,
            );
        }
    }
    let richtungen = ["ux", "uy", "uz"];
    for (i, &xyz) in m.punkte.iter().enumerate() {
        let ort = Ort {
            source: "Knoten",
            index: i,
            id: "",
            xyz,
            side: "",
            axes: None,
        };
        for (j, &name) in richtungen.iter().enumerate() {
            e.wert(ort, name, "mm", &a.u[i], &b.u[i], j)
        }
        for (t, f) in [a, b].iter().enumerate() {
            tief(&mut e.lowest_z[t], f.u[i][2], xyz, ort.source, i);
        }
    }
    for (i, (v, w, _, _, id)) in m.staebe.iter().enumerate() {
        let d = minus(m.punkte[*w], m.punkte[*v]);
        let xyz = |t: f64| plus(m.punkte[*v], d.map(|r| r * t));
        if let (Some(x), Some(y)) = (Bogen::neu(m, a, k, i), Bogen::neu(m, b, k, i)) {
            let delta = y.differenz(x);
            for (j, &name) in richtungen.iter().enumerate() {
                for t in delta.innen(j + 1) {
                    let ort = Ort {
                        source: "Stabfeld",
                        index: i,
                        id,
                        xyz: xyz(t),
                        side: "inside",
                        axes: None,
                    };
                    e.wert(ort, name, "mm", &x.u(t), &y.u(t), j);
                }
            }
            for (n, f) in [x, y].into_iter().enumerate() {
                for t in f.innen(3) {
                    tief(&mut e.lowest_z[n], f.u(t)[2], xyz(t), "Stabfeld", i)
                }
            }
        } else {
            e.incomplete_bars += 1;
        }
        // Bei identischem q(x) fallen die Lastterme aus der Differenz.
        // Die resultierende Momentendifferenz ist linear bis zum nächsten Knoten.
        for r in 0..2 {
            let kraft = |f: &fem::Fall| -> Kraft {
                std::array::from_fn(|j| {
                    if r == 0 {
                        -f.enden[i][j]
                    } else {
                        f.enden[i][j + 6]
                    }
                })
            };
            let (g, h) = (kraft(a), kraft(b));
            let ort = Ort {
                source: "Stabende",
                index: i,
                id,
                xyz: xyz(r as f64),
                side: if r == 0 { "right" } else { "left" },
                axes: Some(crate::stabschnitt::achsen(d)),
            };
            for (j, &name) in ["N", "Vy", "Vz", "Mt", "My", "Mz"].iter().enumerate() {
                e.wert(ort, name, if j < 3 { "kN" } else { "kNm" }, &g, &h, j);
            }
        }
    }
    for (i, (nodes, _, id)) in m.schalen.iter().enumerate() {
        let g = fem::Verlauf::neu(m, a, i)?;
        let h = fem::Verlauf::neu(m, b, i)?;
        // Q ist affin. Für M mit inneren Rotationen gilt der
        // Kantenmittensatz auch für B − A auf identischen Dreiecken.
        for r in 0..if m.innenrotation { 6 } else { 3 } {
            let xyz = if r < 3 {
                m.punkte[nodes[r]]
            } else {
                std::array::from_fn(|j| {
                    0.5 * (m.punkte[nodes[r - 3]][j] + m.punkte[nodes[(r + 1) % 3]][j])
                })
            };
            let (v, w) = (g.bei(xyz), h.bei(xyz));
            let ort = Ort {
                source: if r < 3 { "Dreiecksecke" } else { "Kantenmitte" },
                index: i,
                id,
                xyz,
                side: "inside",
                axes: Some(g.achsen),
            };
            for (j, &name) in ["Nx", "Ny", "Nxy", "Mxx", "Myy", "Mxy", "Qx", "Qy"]
                .iter()
                .enumerate()
            {
                e.wert(
                    ort,
                    name,
                    if (3..6).contains(&j) { "kNm/m" } else { "kN/m" },
                    &v,
                    &w,
                    j,
                );
            }
        }
    }
    if e.differences
        .values()
        .any(|h| !h.change.is_finite() || h.simultaneous.iter().flatten().any(|x| !x.is_finite()))
    {
        return Err("Lagervergleich · Extremstelle ist nicht endlich.".into());
    }
    Ok(e)
}
