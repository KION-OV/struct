use super::*;
use crate::{bauwerkslauf::schnitte::addiere, fem::Verlauf};

impl Bericht {
    pub(super) fn kraefte(&mut self, m: &Netz, l: &Lauf, stop: &AtomicBool) -> R<()> {
        if m.faelle.len() != l.faelle.len() || m.faelle.is_empty() {
            return Err("Lastfallbezug fehlt.".into());
        }
        let n = m.punkte.len();
        let anzahl = self
            .topology
            .joints
            .iter()
            .map(|q| q.members.len() + q.arms.len() + 4)
            .sum::<usize>();
        if anzahl.saturating_mul(m.faelle.len()) > 1_800_000 {
            return Err("Mehr als 1,8 Millionen Anschlussvektoren. Konnektivität verfügbar, gemeinsame Anschlussbilanzen nicht im Speicherkontingent.".into());
        }
        let mut ort = vec![None; n];
        for (i, q) in self.topology.joints.iter().enumerate() {
            for &a in &q.nodes {
                ort[a] = Some(i);
            }
        }
        let mut lastfall = vec![vec![]; m.faelle.len()];
        for &(i, j, x, k) in &m.lasten {
            if i >= n || j >= 6 || k >= lastfall.len() {
                return Err("Ungültige Knotenlast.".into());
            }
            if ort[i].is_some() {
                lastfall[k].push((i, j, x));
            }
        }
        // Kompakte Verweistabelle. Die Reihenfolge der ID wird einmal geprüft.
        let spalte = |i: usize, id: &str| -> R<Option<(usize, usize)>> {
            ort[i]
                .map(|j| {
                    self.topology.joints[j]
                        .members
                        .binary_search_by(|t| t.as_str().cmp(id))
                        .map(|r| (j, r))
                        .map_err(|_| format!("K{i} · {id} fehlt am Anschluss."))
                })
                .transpose()
        };
        let mut staebe = vec![];
        for (i, (a, b, _, _, id)) in m.staebe.iter().enumerate() {
            if ort[*a].is_none() && ort[*b].is_none() {
                continue;
            }
            let basis = crate::stabschnitt::achsen(minus(m.punkte[*b], m.punkte[*a]));
            for (p, offset) in [(*a, 0), (*b, 6)] {
                if let Some((j, r)) = spalte(p, id)? {
                    staebe.push((i, offset, p, j, r, basis));
                }
            }
        }
        let mut dreiecke = vec![];
        for (i, (q, _, id)) in m.schalen.iter().enumerate() {
            if q.iter().all(|&a| ort[a].is_none()) {
                continue;
            }
            let &[a, b, c] = q.as_slice() else {
                return Err("Kraftauswertung an Schalen verlangt räumliche Dreiecke.".into());
            };
            dreiecke.push((
                i,
                [a, b, c],
                [spalte(a, id)?, spalte(b, id)?, spalte(c, id)?],
            ));
        }
        for (k, f) in l.faelle.iter().enumerate() {
            if stop.load(Ordering::Relaxed) {
                return Err("Rechnung abgebrochen.".into());
            }
            if f.mitte.len() != m.schalen.len()
                || f.enden.len() != m.staebe.len()
                || f.armkraefte.len() != m.arme.len()
                || f.lager.len() != m.lager.len()
            {
                return Err("Unvollständige gleichzeitige Anschlusswerte.".into());
            }
            let mut z = self
                .topology
                .joints
                .iter()
                .map(|q| Bilanz {
                    case: m.faelle[k].clone(),
                    from_members: vec![[0.; 6]; q.members.len()],
                    from_arms: vec![[0.; 6]; q.arms.len()],
                    balanced: true,
                    ..Default::default()
                })
                .collect::<Vec<_>>();
            let mut rest = vec![[0.; 6]; n];
            let mut bezug = vec![[0.; 6]; n];
            let mut kraft = |ziel: &mut Kraft, j: usize, i: usize, v: Kraft, w: f64| {
                addiere(
                    ziel,
                    v,
                    minus(m.punkte[i], self.topology.joints[j].point_m),
                    w,
                );
                for r in 0..6 {
                    rest[i][r] += w * v[r];
                    bezug[i][r] += v[r].abs();
                }
            };
            for &(i, r, x) in &lastfall[k] {
                if let Some(j) = ort[i] {
                    let mut v = [0.; 6];
                    v[r] = x;
                    kraft(&mut z[j].applied, j, i, v, 1.);
                }
            }
            for (&i, &a) in m.lager.iter().zip(&f.lager) {
                if let Some(j) = ort[i] {
                    kraft(&mut z[j].support, j, i, a, 1.);
                }
            }
            for &(i, offset, p, j, r, basis) in &staebe {
                let v = std::array::from_fn(|t| {
                    (0..3)
                        .map(|d| basis[d][t % 3] * f.enden[i][offset + (t / 3) * 3 + d])
                        .sum()
                });
                kraft(&mut z[j].from_members[r], j, p, v, -1.);
            }
            for &(i, q, spalten) in &dreiecke {
                let nodal = Verlauf::neu(m, f, i)?.knoten(q.map(|j| m.punkte[j]));
                for ((p, x), a) in q.into_iter().zip(spalten).zip(nodal) {
                    if let Some((j, r)) = x {
                        kraft(&mut z[j].from_members[r], j, p, a, -1.);
                    }
                }
            }
            for (i, (a, b)) in m.arme.iter().zip(&f.armkraefte).enumerate() {
                for (p, v) in [(a.bezug, b.am_bezug), (a.ende, b.am_ende)] {
                    let j = ort[p].ok_or("Anschlussknoten des Arms fehlt.")?;
                    let r = self.topology.joints[j]
                        .arms
                        .binary_search(&i)
                        .map_err(|_| "Arm fehlt in der Zuordnung.")?;
                    kraft(&mut z[j].from_arms[r], j, p, v, 1.);
                }
            }
            for (q, mut b) in self.topology.joints.iter_mut().zip(z) {
                for &i in &q.nodes {
                    for j in 0..6 {
                        let e = rest[i][j].abs();
                        if !e.is_finite() || !bezug[i][j].is_finite() {
                            return Err("Nicht endliche Anschlussbilanz.".into());
                        }
                        self.max_nodal_residual[j] = self.max_nodal_residual[j].max(e);
                        b.max_nodal_residual[j] = b.max_nodal_residual[j].max(e);
                        // Absolute Solvergrenze plus Rundung großer Beiträge.
                        if e > 1e-5 + 1e-10 * bezug[i][j] {
                            b.balanced = false;
                        }
                    }
                }
                // Ein zweiter Weg über bereits transportierte Resultierende
                // deckt auch Vorzeichen- und Hebelarmfehler bei der Ausgabe auf.
                let mut grenze = [0.; 6];
                for &i in &q.nodes {
                    let d = minus(m.punkte[i], q.point_m).map(f64::abs);
                    let e = bezug[i].map(|x| 1e-5 + 1e-10 * x);
                    for j in 0..6 {
                        grenze[j] += e[j]
                    }
                    for j in 0..3 {
                        grenze[j + 3] +=
                            d[(j + 1) % 3] * e[(j + 2) % 3] + d[(j + 2) % 3] * e[(j + 1) % 3]
                    }
                }
                for v in b
                    .from_members
                    .iter()
                    .chain(&b.from_arms)
                    .chain([&b.applied, &b.support])
                {
                    for j in 0..6 {
                        b.residual[j] += v[j];
                    }
                }
                for j in 0..6 {
                    if !b.residual[j].is_finite() || b.residual[j].abs() > grenze[j] {
                        b.balanced = false
                    }
                }
                if !b.balanced {
                    self.unbalanced += 1;
                }
                q.cases.push(b);
            }
        }
        Ok(())
    }
}
