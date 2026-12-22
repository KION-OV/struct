//! Querkraft des Kontrollraums. Die Differenz von Randintegral und
//! Knotenschnitt wird aus demselben Dreiecksfeld unabhängig nachgerechnet.
//! Die Beiträge liefern eine Identität und keinen Konvergenznachweis.
use super::*;

#[derive(Clone, Copy)]
pub(super) struct Gewichte {
    pub(super) i: usize,
    pub(super) innen: [f64; 3],
    pub(super) anteil: f64,
    /// Integrale der baryzentrischen Gewichte auf dem zugeschnittenen
    /// Teil des Dreiecks, geteilt durch die gesamte Elementfläche.
    pub(super) bary: Punkt,
    /// [Randkante j, Randkante j+1] je ein Gewichtsvektor in der
    /// Schalenebene. Die Außenrichtung enthält bereits die Kantenlänge.
    kanten: [[[f64; 2]; 2]; 3],
}

#[derive(Default, Serialize)]
#[serde(rename_all = "camelCase")]
pub(in crate::bauwerkslauf::schnitte) struct Sprung {
    pub nodes: [usize; 2],
    pub a_m: Punkt,
    pub b_m: Punkt,
    pub faces: usize,
    pub raw_kn: f64,
    pub recovered_kn: Option<f64>,
}

#[derive(Default, Serialize)]
#[serde(rename_all = "camelCase")]
pub(in crate::bauwerkslauf::schnitte) struct Zerlegung {
    pub nodal_kn: f64,
    pub load_correction_kn: f64,
    pub other_kn: f64,
    pub raw_difference_kn: f64,
    pub raw_edge_kn: f64,
    pub raw_residual_kn: f64,
    pub difference_kn: Option<f64>,
    pub edge_kn: Option<f64>,
    pub distributed_kn: Option<f64>,
    pub projected_kn: Option<f64>,
    pub residual_kn: Option<f64>,
    pub edge_count: usize,
    pub largest_edges: Vec<Sprung>,
    pub remaining_raw_kn: f64,
    pub remaining_kn: Option<f64>,
}

impl Gewichte {
    pub(super) fn neu(raum: Raum, m: &Netz, i: usize) -> R<Self> {
        let (q, _, id) = &m.schalen[i];
        let &[a, b, c] = q.as_slice() else {
            return Err(format!("{id} · Dreieck für Querkraftanteile erforderlich."));
        };
        let p = [a, b, c].map(|j| m.punkte[j]);
        let basis = m.basis(i, id).ok_or("Flächenachsen fehlen.")?;
        let innen = p.map(|x| if raum.innen(x) { 1. } else { 0. });
        // Baryzentrische Determinante gleich Flächenverhältnis zum FE.
        let mut poly = vec![[1., 0., 0.], [0., 1., 0.], [0., 0., 1.]];
        for h in raum.grenzen() {
            poly = lastgrenze::clip(&poly, p.map(|x| h.abstand(x)));
            if poly.is_empty() {
                break;
            }
        }
        let anteil = (2..poly.len())
            .map(|k| dot(poly[0], kreuz(poly[k - 1], poly[k])).abs())
            .sum::<f64>();
        let bary = (2..poly.len()).fold([0.; 3], |q, k| {
            let [a, b, c] = [poly[0], poly[k - 1], poly[k]];
            plus(q, mal(plus(a, plus(b, c)), dot(a, kreuz(b, c)).abs() / 3.))
        });
        if !(0.0..=1.00000001).contains(&anteil) {
            return Err(format!(
                "{id} · E{i} · Flächenanteil des Anschlussraums unzulässig."
            ));
        }
        // Eine Kante auf dem Kastenrand gehört zur Kontrollspur und
        // darf nicht gleichzeitig als innenliegende FE-Kante zählen.
        let offen = Raum {
            rand: false,
            ..raum
        };
        let kanten = std::array::from_fn(|j| {
            let k = (j + 1) % 3;
            let a = kreuz(minus(p[k], p[j]), basis[2]);
            let n = mal(a, -dot(minus(p[3 - j - k], p[j]), a).signum());
            let [lo, hi] = offen.strecke(p[j], p[k]).unwrap_or_default();
            let l = hi - lo;
            let t = 0.5 * (lo + hi);
            // Integral χ_h Q·n über die ganze Kante minus Integral Q·n
            // über den geometrisch innen liegenden Teil. 1/6 [2 1;1 2]
            // integriert das Produkt zweier linearer Funktionen exakt.
            [
                (2. * innen[j] + innen[k]) / 6. - l * (1. - t),
                (innen[j] + 2. * innen[k]) / 6. - l * t,
            ]
            .map(|w| [dot(n, basis[0]) * w, dot(n, basis[1]) * w])
        });
        Ok(Self {
            i,
            innen,
            anteil,
            bary,
            kanten,
        })
    }
}

#[derive(Default)]
struct Summe {
    rand: BTreeMap<[usize; 2], Sprung>,
    knoten: f64,
    verteilt: f64,
    projiziert: f64,
    mass: f64,
}

fn spur(w: [[f64; 2]; 2], a: [f64; 2], b: [f64; 2]) -> f64 {
    w[0][0] * a[0] + w[0][1] * a[1] + w[1][0] * b[0] + w[1][1] * b[1]
}

impl Umfang {
    pub(super) fn zerlegen(
        &self,
        m: &Netz,
        f: &Fall,
        b: &bauwerk::Bilanz,
        schub: Option<&schub::Zeile>,
        v: &mut Feldbilanz,
        stop: &AtomicBool,
    ) -> R<()> {
        let mut alle = BTreeMap::<&str, Summe>::new();
        for g in &self.gewichte {
            abbrechen(stop)?;
            let i = g.i;
            let (q, _, id) = &m.schalen[i];
            let Some(a) = v.members.get(id) else { continue };
            let h = Verlauf::neu(m, f, i)?;
            if norm(minus(a.normal, h.achsen[2])) > 1e-8 {
                return Err(format!(
                    "{id} · Wechselnde Schalenorientierung an der Raumgrenze."
                ));
            }
            let feld = if a.recovered.is_some() {
                Some(
                    schub
                        .and_then(|z| z.feld.get(i))
                        .and_then(Option::as_ref)
                        .ok_or_else(|| {
                            format!("{id} · E{i} · Lücke in der rekonstruierten Querkraft.")
                        })?,
                )
            } else {
                None
            };
            let s = alle.entry(id).or_default();
            let roh: [[f64; 2]; 3] = std::array::from_fn(|j| {
                let r = h.bei(m.punkte[q[j]]);
                [r[6], r[7]]
            });
            let kraft = f
                .schalen
                .get(i)
                .filter(|r| r.len() == 3)
                .ok_or("Elementquerkräfte fehlen.")?;
            for j in 0..3 {
                s.knoten -= g.innen[j] * kraft[j];
                s.mass += kraft[j].abs();
                if let Some(t) = feld {
                    s.verteilt += (g.innen[j] - g.anteil) * t.flaechenlast[j];
                    s.projiziert += (g.innen[j] - g.anteil) * t.projektion[j];
                    s.mass += t.flaechenlast[j].abs() + t.projektion[j].abs();
                }
                let k = (j + 1) % 3;
                let w = g.kanten[j];
                if w == [[0.; 2]; 2] {
                    continue;
                }
                let mut nodes = [q[j], q[k]];
                nodes.sort_unstable();
                let e = s.rand.entry(nodes).or_insert_with(|| Sprung {
                    nodes,
                    a_m: m.punkte[nodes[0]],
                    b_m: m.punkte[nodes[1]],
                    ..Default::default()
                });
                e.faces += 1;
                e.raw_kn += spur(w, roh[j], roh[k]);
                if let Some(t) = feld {
                    *e.recovered_kn.get_or_insert(0.) += spur(w, t.ecken[j], t.ecken[k]);
                }
            }
        }
        for (id, s) in alle {
            let a = v
                .members
                .get_mut(id)
                .ok_or("Schale im Kontrollraum fehlt.")?;
            let k = b
                .contributions
                .get(id)
                .ok_or("Knotenbilanz der Schale fehlt.")?;
            let vor = dot([k[0], k[1], k[2]], a.normal);
            let mit = a.recovered_shear_kn.is_some();
            let mut z = Zerlegung {
                nodal_kn: s.knoten,
                load_correction_kn: vor - a.balance_shear_kn,
                other_kn: s.knoten - vor,
                raw_difference_kn: a.raw_shear_kn - a.balance_shear_kn,
                difference_kn: a.recovered_shear_kn.map(|q| q - a.balance_shear_kn),
                edge_kn: mit.then_some(0.),
                distributed_kn: mit.then_some(s.verteilt),
                projected_kn: mit.then_some(s.projiziert),
                ..Default::default()
            };
            let mut kanten: Vec<_> = s.rand.into_values().collect();
            for e in &kanten {
                z.raw_edge_kn += e.raw_kn;
                if let Some(w) = &mut z.edge_kn {
                    *w += e.recovered_kn.unwrap_or_default();
                }
            }
            // div Q = 0, div Q* = −Σ(p_i+r_i)/A_T bei affinen
            // Querkräften. Gauß liefert den Kontrollschnitt aus Flächen-
            // und Kantenintegralen. Der Fall mit Q* wird eigenständig
            // geschlossen, ohne das Randintegral als Vorgabe zu verwenden.
            let korr = z.other_kn + z.load_correction_kn;
            z.raw_residual_kn = z.raw_difference_kn - z.raw_edge_kn - korr;
            z.residual_kn = z
                .difference_kn
                .zip(z.edge_kn)
                .map(|(d, e)| d - e - s.verteilt - s.projiziert - korr);
            let eps = 1e-6 + 1e-9 * s.mass;
            if !eps.is_finite()
                || [z.raw_residual_kn, z.residual_kn.unwrap_or_default()]
                    .iter()
                    .any(|r| !r.is_finite() || r.abs() > eps)
            {
                return Err(format!("{id} · {} · Querkraftzerlegung im Anschlussraum schließt nicht. Rest direkt {:+.5e} kN, mit Q* {:?} kN. Netzkanten und Flächenausrichtung prüfen.",b.case,z.raw_residual_kn,z.residual_kn));
            }
            if z.other_kn.abs() > eps {
                v.open.push(format!("{id} · Die Bauteilbilanz enthält zusätzlich zur Schale weitere Knoteneinwirkungen. Anteil an der Differenz {:+.5} kN.",z.other_kn));
            }
            // Alle Kanten gehen in die Summe ein. Die Anzeige nennt
            // jeweils die stärksten vier aus beiden Auswertungen und
            // den vorzeichenrichtigen Rest der übrigen Beiträge.
            kanten.retain(|e| e.raw_kn.abs().max(e.recovered_kn.unwrap_or_default().abs()) > 1e-9);
            z.edge_count = kanten.len();
            for art in [true, false] {
                let wert = |e: &Sprung| {
                    if art {
                        e.recovered_kn.unwrap_or_default().abs()
                    } else {
                        e.raw_kn.abs()
                    }
                };
                kanten.sort_by(|x, y| {
                    wert(y)
                        .total_cmp(&wert(x))
                        .then_with(|| x.nodes.cmp(&y.nodes))
                });
                let mut j = 0;
                while j < kanten.len().min(4) && wert(&kanten[j]) > 1e-9 {
                    j += 1
                }
                z.largest_edges.extend(kanten.drain(..j));
            }
            z.remaining_raw_kn =
                z.raw_edge_kn - z.largest_edges.iter().map(|e| e.raw_kn).sum::<f64>();
            z.remaining_kn = z.edge_kn.map(|e| {
                e - z
                    .largest_edges
                    .iter()
                    .filter_map(|x| x.recovered_kn)
                    .sum::<f64>()
            });
            a.shear_balance = Some(z);
        }
        Ok(())
    }
}
