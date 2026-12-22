//! Gleichgewicht einer vollständigen Knotenreihe. Für beide Feldseiten
//! bleibt die Schnittrichtung gleich. Verteilte Lasten werden erst NACH
//! der Prüfung jedes einzelnen Knotens geometrisch abgegrenzt.
use super::{
    lastgrenze::{Faktoren, Korrektur},
    *,
};

/// Globaler Bezug jeweils am angegebenen Knoten. Die inneren Wirkungen
/// der gewählten Schale sind positive - negative. Die anderen Beiträge
/// sind die Kräfte der Nachbarelemente auf den Anschluss.
#[derive(Serialize, Default)]
#[serde(rename_all = "camelCase")]
pub(crate) struct Knoten {
    pub index: usize,
    pub xyz_m: Punkt,
    pub x_m: f64,
    pub positive: Kraft,
    pub negative: Kraft,
    pub external: Kraft,
    pub supports: Kraft,
    pub adjacent: BTreeMap<String, Kraft>,
    pub arms: BTreeMap<String, Kraft>,
    pub residual: Kraft,
}
/// Alle Summen in Schnittachsen am vereinbarten Bezugspunkt.
#[derive(Serialize, Default)]
#[serde(rename_all = "camelCase")]
pub(crate) struct Anschluss {
    pub nodes: Vec<Knoten>,
    pub positive: Kraft,
    pub negative: Kraft,
    pub external: Kraft,
    pub supports: Kraft,
    pub adjacent: BTreeMap<String, Kraft>,
    pub arms: BTreeMap<String, Kraft>,
    pub residual: Kraft,
    pub max_node_residual: Kraft,
    pub geometric: Option<Abgrenzung>,
}
#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct Abgrenzung {
    pub positive: Kraft,
    pub negative: Kraft,
    pub positive_correction: Kraft,
    pub negative_correction: Kraft,
    /// Lasten an der Reihe abzüglich der auf beide Seiten fallenden Anteile
    /// der verteilten Lasten dieser Schale. Keine Änderung der FEM.
    pub remaining_load: Kraft,
    pub negative_minus_positive: Kraft,
    pub residual: Kraft,
}
pub(super) struct Reihe {
    knoten: Vec<usize>,
    schalen: Vec<(usize, i8)>,
    staebe: Vec<(usize, usize, usize, [Punkt; 3])>,
    arme: Vec<(usize, usize, bool)>,
    lager: Vec<(usize, usize)>,
    lasten: Vec<Vec<(usize, usize, f64)>>,
    korrekturen: Option<[Vec<Korrektur>; 2]>,
    a: Punkt,
    ursprung: Punkt,
    achsen: [Punkt; 3],
    plus: bool,
}
impl Reihe {
    pub(super) fn neu(
        v: &Linie,
        achsen: [Punkt; 3],
        s: &System,
        m: &Netz,
        b: &ufer::Bezug,
        stop: &AtomicBool,
    ) -> R<Option<Self>> {
        if !b.full_width || !b.follows_edges || b.cut_nodes.is_empty() {
            return Ok(None);
        }
        let ursprung = mitte(v.a, v.b);
        let laenge = norm(minus(v.b, v.a));
        let h = |i: usize| dot(achsen[0], minus(m.punkte[i], ursprung));
        let x = |i: usize| -dot(achsen[1], minus(m.punkte[i], v.a));
        let mut reihe = BTreeSet::new();
        for (q, _, id) in &m.schalen {
            if id != &v.id {
                continue;
            }
            for &i in q {
                if h(i).abs() <= EPS {
                    // Ein zusätzlich nur punktweise berührtes Wandstück
                    // außerhalb des Beobachtungsbereichs wäre mehrdeutig.
                    if x(i) < -EPS || x(i) > laenge + EPS {
                        return Ok(None);
                    }
                    reihe.insert(i);
                }
            }
        }
        let mut schalen = vec![];
        let mut seiten = [vec![], vec![]];
        for (j, (q, _, id)) in m.schalen.iter().enumerate() {
            if !q.iter().any(|i| reihe.contains(i)) {
                continue;
            }
            if q.len() != 3 {
                return Ok(None);
            }
            let mut seite = 0;
            if id == &v.id {
                let oben = q.iter().any(|&i| h(i) > EPS);
                let unten = q.iter().any(|&i| h(i) < -EPS);
                if oben == unten {
                    return Ok(None);
                }
                seite = if oben { 1 } else { -1 };
                seiten[usize::from(!oben)].push(j);
            }
            schalen.push((j, seite));
        }
        let mut staebe = vec![];
        for (i, &(a, b, ..)) in m.staebe.iter().enumerate() {
            for (j, offset) in [(a, 0), (b, 6)] {
                if reihe.contains(&j) {
                    if m.verhalten.get(&i) == Some(&crate::system::Verhalten::ZweiteOrdnung) {
                        return Ok(None);
                    }
                    staebe.push((
                        i,
                        j,
                        offset,
                        crate::stabschnitt::achsen(minus(m.punkte[b], m.punkte[a])),
                    ));
                }
            }
        }
        let mut arme = vec![];
        for (i, w) in m.arme.iter().enumerate() {
            for (j, ende) in [(w.bezug, false), (w.ende, true)] {
                if reihe.contains(&j) {
                    arme.push((i, j, ende))
                }
            }
        }
        let lager = m
            .lager
            .iter()
            .copied()
            .enumerate()
            .filter(|(_, j)| reihe.contains(j))
            .collect();
        let mut lasten = vec![vec![]; m.faelle.len()];
        for &(i, d, wert, k) in &m.lasten {
            if reihe.contains(&i) {
                lasten[k].push((i, d, wert))
            }
        }
        let mut korrekturen = Some([vec![], vec![]]);
        if b.open.is_some() {
            korrekturen = None
        } else {
            for j in 0..2 {
                let e = Ebene {
                    name: v.name.clone(),
                    punkt: ursprung,
                    normale: achsen[0],
                    kasten: None,
                    einschliessen: j == 0,
                };
                let innen = (0..m.punkte.len())
                    .map(|i| if j == 0 { h(i) <= EPS } else { h(i) < -EPS })
                    .collect::<Vec<_>>();
                let (c, grund) = e.lastanteile(s, m, &innen, &seiten[j], stop)?;
                if grund.is_some() {
                    korrekturen = None;
                    break;
                }
                if let Some(q) = &mut korrekturen {
                    q[j] = c;
                }
            }
        }
        Ok(Some(Self {
            knoten: reihe.into_iter().collect(),
            schalen,
            staebe,
            arme,
            lager,
            lasten,
            korrekturen,
            a: v.a,
            ursprung,
            achsen,
            plus: v.positive_seite,
        }))
    }
    pub(super) fn rechnen(
        &self,
        s: &System,
        m: &Netz,
        f: &Fall,
        k: usize,
        ufer: &ufer::Ufer,
    ) -> R<Anschluss> {
        let mut zeilen: BTreeMap<_, _> = self
            .knoten
            .iter()
            .map(|&index| {
                let xyz_m = m.punkte[index];
                (
                    index,
                    Knoten {
                        index,
                        xyz_m,
                        x_m: -dot(self.achsen[1], minus(xyz_m, self.a)),
                        ..Default::default()
                    },
                )
            })
            .collect();
        for &(i, d, v) in &self.lasten[k] {
            zeilen.get_mut(&i).unwrap().external[d] += v;
        }
        for &(l, i) in &self.lager {
            zeilen.get_mut(&i).unwrap().supports = f.lager[l];
        }
        for &(j, seite) in &self.schalen {
            let (q, _, id) = &m.schalen[j];
            let teile = Verlauf::neu(m, f, j)?.knoten(std::array::from_fn(|r| m.punkte[q[r]]));
            for (&i, w) in q.iter().zip(teile) {
                if let Some(z) = zeilen.get_mut(&i) {
                    match seite {
                        1 => summe(&mut z.positive, w.map(|v| -v)),
                        -1 => summe(&mut z.negative, w),
                        _ => summe(z.adjacent.entry(id.clone()).or_default(), w.map(|v| -v)),
                    }
                }
            }
        }
        for &(j, i, offset, achsen) in &self.staebe {
            let id = &m.staebe[j].4;
            // Die Endkräfte enthalten die abgezogenen konsistenten Stablasten.
            let kraft: Kraft = std::array::from_fn(|a| {
                -(0..3)
                    .map(|d| achsen[d][a % 3] * f.enden[j][offset + a / 3 * 3 + d])
                    .sum::<f64>()
            });
            summe(
                zeilen
                    .get_mut(&i)
                    .unwrap()
                    .adjacent
                    .entry(id.clone())
                    .or_default(),
                kraft,
            );
        }
        for &(j, i, ende) in &self.arme {
            let id = &m.arme[j].id;
            let kraft = if ende {
                f.armkraefte[j].am_ende
            } else {
                f.armkraefte[j].am_bezug
            };
            summe(
                zeilen
                    .get_mut(&i)
                    .unwrap()
                    .arms
                    .entry(id.clone())
                    .or_default(),
                kraft,
            );
        }
        let mut a = Anschluss::default();
        for mut z in zeilen.into_values() {
            let mut scale: Kraft = [0.; 6];
            let mut add = |p: Kraft| {
                for j in 0..6 {
                    z.residual[j] += p[j];
                    scale[j] += p[j].abs()
                }
            };
            for p in [z.positive, z.negative.map(|x| -x), z.external, z.supports] {
                add(p)
            }
            for &p in z.adjacent.values().chain(z.arms.values()) {
                add(p)
            }
            for i in 0..6 {
                let r = z.residual[i].abs();
                if !r.is_finite() || r > 1e-5 + 1e-9 * scale[i] {
                    return Err(format!(
                        "{} · Schnittknoten {} nicht im Gleichgewicht. Rest XYZ [kN, kNm] {:.7?}.",
                        m.faelle[k], z.index, z.residual
                    ));
                }
                a.max_node_residual[i] = a.max_node_residual[i].max(r);
            }
            let an = |dst: &mut Kraft, w: Kraft| {
                let [r, v] = zerlege(w);
                let v = transport(r, v, minus(z.xyz_m, self.ursprung));
                summe(dst, lokal(v, self.achsen));
            };
            an(&mut a.residual, z.residual);
            an(&mut a.positive, z.positive);
            an(&mut a.negative, z.negative);
            an(&mut a.external, z.external);
            an(&mut a.supports, z.supports);
            for (id, &w) in &z.adjacent {
                an(a.adjacent.entry(id.clone()).or_default(), w)
            }
            for (id, &w) in &z.arms {
                an(a.arms.entry(id.clone()).or_default(), w)
            }
            a.nodes.push(z);
        }
        a.nodes
            .sort_by(|u, v| u.x_m.total_cmp(&v.x_m).then(u.index.cmp(&v.index)));
        let passend = |p: Kraft, q: Kraft| {
            p.iter()
                .zip(q)
                .all(|(&x, y)| (x - y).abs() <= 1e-6 + 1e-9 * (x.abs() + y.abs()))
        };
        let auswahl = |p, q| if self.plus { p } else { q };
        if !passend(
            auswahl(a.positive, a.negative),
            lokal(ufer.nodal, self.achsen),
        ) {
            return Err(format!(
                "{} · Knotenreihe und Schalenfreischnitt stimmen nicht überein.",
                m.faelle[k]
            ));
        }
        if let Some(werte) = &self.korrekturen {
            let faktoren = Faktoren::neu(s, m, k);
            let [dp, dn]: [Kraft; 2] = std::array::from_fn(|i| {
                let mut d = [0.; 6];
                for c in &werte[i] {
                    summe(&mut d, c.delta.map(|x| x * faktoren.wert(&c.case)))
                }
                lokal(d, self.achsen)
            });
            let positive = std::array::from_fn(|j| a.positive[j] - dp[j]);
            let negative = std::array::from_fn(|j| a.negative[j] - dn[j]);
            let remaining_load: Kraft = std::array::from_fn(|j| a.external[j] + dp[j] - dn[j]);
            let negative_minus_positive: Kraft = std::array::from_fn(|j| negative[j] - positive[j]);
            let mut rest = std::array::from_fn(|j| {
                remaining_load[j] + a.supports[j] - negative_minus_positive[j]
            });
            for &v in a.adjacent.values().chain(a.arms.values()) {
                summe(&mut rest, v)
            }
            if !passend(rest, a.residual) || !passend(auswahl(positive, negative), ufer.local) {
                return Err(format!(
                    "{} · Abgegrenzte Lasten der beiden Feldseiten inkonsistent.",
                    m.faelle[k]
                ));
            }
            a.geometric = Some(Abgrenzung {
                positive,
                negative,
                positive_correction: dp,
                negative_correction: dn,
                remaining_load,
                negative_minus_positive,
                residual: rest,
            });
        }
        Ok(a)
    }
}
