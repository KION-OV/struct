//! Statischer Freischnitt des Gesamtsystems. Fuer den negativen Teil
//! summieren sich die äußeren Lasten, die Reaktionen und die Schnittwirkung
//! einschließlich Momententransport zu null. Schaleneinwirkungen liegen
//! an den tatsächlichen FE-Knoten. Stablasten werden am Schnitt geteilt.
use super::lastgrenze::{Geometrisch, Korrektur};
use super::*;

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct Schnitt {
    pub plane: Ebene,
    pub axes: [Punkt; 3],
    pub negative_nodes: usize,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub boundary: Option<raum::Umfang>,
    pub members: BTreeMap<String, Elemente>,
    pub corrections: Vec<Korrektur>,
    pub load_boundary_open: Option<String>,
    pub cases: Vec<Bilanz>,
}
#[derive(Serialize, Default)]
pub(crate) struct Elemente {
    bars: Vec<usize>,
    faces: Vec<usize>,
    arms: Vec<usize>,
}
#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct Bilanz {
    pub case: String,
    pub family: &'static str,
    pub external: Kraft,
    pub supports: Kraft,
    pub internal: Kraft,
    pub local: Kraft,
    pub residual: Kraft,
    pub contributions: BTreeMap<String, Kraft>,
    pub geometric: Option<Geometrisch>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub boundary_field: Option<raum::Feldbilanz>,
}

impl Ebene {
    pub(crate) fn seiten(&self, m: &Netz) -> R<Vec<bool>> {
        let raum = self.raum()?;
        let innen: Vec<_> = m.punkte.iter().map(|&x| raum.innen(x)).collect();
        if innen.iter().all(|v| *v == innen[0]) {
            return Err(format!(
                "{} · Der Kontrollschnitt braucht Knoten auf beiden Seiten. Lage, Abmessungen oder Netz prüfen.",
                self.name
            ));
        }
        if !m.staebe.iter().any(|(a, b, ..)| innen[*a] != innen[*b])
            && !m
                .schalen
                .iter()
                .any(|(q, ..)| q.iter().any(|&i| innen[i] != innen[q[0]]))
            && !m.arme.iter().any(|a| innen[a.bezug] != innen[a.ende])
        {
            return Err(format!(
                "{} · Schnittebene verläuft zwischen unverbundenen Teilen.",
                self.name
            ));
        }
        Ok(innen)
    }
    pub(super) fn rechnen(
        &self,
        s: &System,
        m: &Netz,
        l: &Lauf,
        schub: Option<&schub::Kontrolle>,
        stop: &AtomicBool,
    ) -> R<Schnitt> {
        let innen = self.seiten(m)?;
        let gebiet = self.raum()?;
        let axes = gebiet.achsen;
        let rel = |i: usize| minus(m.punkte[i], self.punkt);
        let mut members = BTreeMap::<String, Elemente>::new();
        let mut teile = vec![];
        let mut staebe = vec![];
        let mut arme = vec![];
        for (i, (q, _, id)) in m.schalen.iter().enumerate() {
            let gemischt = q.iter().any(|&k| innen[k] != innen[q[0]]);
            if gemischt
                || (self.kasten.is_some()
                    && q.len() == 3
                    && gebiet.teilt(std::array::from_fn(|j| m.punkte[q[j]])))
            {
                members.entry(id.clone()).or_default().faces.push(i);
                teile.push(i)
            }
        }
        for (i, a) in m.arme.iter().enumerate() {
            if innen[a.bezug] != innen[a.ende] {
                members.entry(a.id.clone()).or_default().arms.push(i);
                arme.push(i)
            }
        }
        for (i, &(a, b, .., ref id)) in m.staebe.iter().enumerate() {
            let durch = !innen[a] && !innen[b];
            if durch && self.kasten.is_none() {
                continue;
            }
            let (j, k, offset) = if innen[a] { (a, b, 0) } else { (b, a, 6) };
            let p = rel(j);
            let d = minus(m.punkte[k], m.punkte[j]);
            let teilt = durch || innen[a] != innen[b];
            let intervall = gebiet.strecke(m.punkte[j], m.punkte[k]);
            if durch && intervall.is_none() {
                continue;
            }
            // Bei einem eingeschlossenen Endpunkt genau auf dem Rand
            // ist die innere Länge null. Die Endkraft ist trotzdem wirksam.
            let [von, bis] = intervall.unwrap_or([0., 0.]);
            if teilt {
                members.entry(id.clone()).or_default().bars.push(i);
            }
            staebe.push((
                i,
                offset,
                p,
                teilt,
                plus(p, mal(d, 0.5 * (von + bis))),
                (bis - von) * norm(d),
                durch,
            ));
        }
        let mut lasten = vec![[0.; 6]; m.faelle.len()];
        for &(i, j, v, k) in &m.lasten {
            if innen[i] {
                let mut a = [0.; 6];
                a[j] = v;
                addiere(&mut lasten[k], a, rel(i), 1.);
            }
        }
        let mut cases = Vec::new();
        let (corrections, load_boundary_open) = self.lastanteile(s, m, &innen, &teile, stop)?;
        let boundary = self
            .kasten
            .as_ref()
            .map(|_| raum::Umfang::neu(gebiet, m, &teile, stop))
            .transpose()?;
        for (k, f) in l.faelle.iter().enumerate() {
            abbrechen(stop)?;
            let mut external = lasten[k];
            let mut supports = [0.; 6];
            let mut contributions = BTreeMap::<String, Kraft>::new();
            for (&i, &a) in m.lager.iter().zip(&f.lager) {
                if innen[i] {
                    addiere(&mut supports, a, rel(i), 1.)
                }
            }
            for &i in &teile {
                let (q, _, id) = &m.schalen[i];
                let v = Verlauf::neu(m, f, i)?;
                let nodal = v.knoten(std::array::from_fn(|j| m.punkte[q[j]]));
                let dst = contributions.entry(id.clone()).or_default();
                for (&j, a) in q.iter().zip(nodal) {
                    if innen[j] {
                        addiere(dst, a, rel(j), -1.)
                    }
                }
            }
            for &i in &arme {
                let a = &m.arme[i];
                let f = &f.armkraefte[i];
                let (j, w) = if innen[a.bezug] {
                    (a.bezug, f.am_bezug)
                } else {
                    (a.ende, f.am_ende)
                };
                addiere(
                    contributions.entry(a.id.clone()).or_default(),
                    w,
                    rel(j),
                    1.,
                );
            }
            for &(i, offset, p, teilt, schwerpunkt, laenge, durch) in &staebe {
                let (a, b, _, _, id) = &m.staebe[i];
                let q = m
                    .segmentlast
                    .get(&i)
                    .or_else(|| m.linien.get(id))
                    .and_then(|v| v.get(k))
                    .copied()
                    .unwrap_or_default();
                let last = transport(mal(q, laenge), [0.; 3], schwerpunkt);
                summe(&mut external, last);
                if teilt {
                    let basis = crate::stabschnitt::achsen(minus(m.punkte[*b], m.punkte[*a]));
                    let kraft = |o: usize| {
                        std::array::from_fn(|j| {
                            (0..3)
                                .map(|r| basis[r][j] * f.enden[i][offset + o + r])
                                .sum::<f64>()
                        })
                    };
                    // Zwei Durchtritte ohne inneren Endknoten. Beide
                    // Schnittwirkungen ergeben zusammen genau −Last.
                    let end = if durch {
                        [0.; 6]
                    } else {
                        transport(kraft(0), kraft(3), p)
                    };
                    let dst = contributions.entry(id.clone()).or_default();
                    for j in 0..6 {
                        dst[j] -= end[j] + last[j]
                    }
                }
            }
            let mut internal = [0.; 6];
            for v in contributions.values() {
                summe(&mut internal, *v)
            }
            let local = lokal(internal, axes);
            let residual = std::array::from_fn(|j| external[j] + supports[j] + internal[j]);
            if (0..6).any(|j| {
                !residual[j].is_finite()
                    || residual[j].abs()
                        > 1e-5 + 1e-9 * (external[j].abs() + supports[j].abs() + internal[j].abs())
            }) {
                return Err(format!("{} · {} · Knotenschnitt nicht im Gleichgewicht. Rest XYZ [kN, kNm] {residual:.6?}.",self.name,m.faelle[k]));
            }
            let mut bilanz = Bilanz {
                case: m.faelle[k].clone(),
                family: familie(m, s, k),
                external,
                supports,
                internal,
                local,
                residual,
                contributions,
                geometric: None,
                boundary_field: None,
            };
            if load_boundary_open.is_none() {
                let lager = crate::polster::abgrenzen(m, f, gebiet, &innen);
                bilanz.geometric = Some(Geometrisch::neu(
                    s,
                    m,
                    k,
                    &corrections,
                    &bilanz,
                    axes,
                    lager,
                )?);
            }
            if let Some(b) = &boundary {
                let mut feld = b.feld(m, f, &bilanz, schub.map(|v| &v.cases[k]), gebiet, stop)?;
                feld.vergleichen(s.schnitte.as_ref().and_then(|v| v.grenzen.as_ref()))?;
                bilanz.boundary_field = Some(feld);
            }
            cases.push(bilanz);
        }
        Ok(Schnitt {
            plane: self.clone(),
            axes,
            negative_nodes: innen.iter().filter(|x| **x).count(),
            boundary,
            members,
            corrections,
            load_boundary_open,
            cases,
        })
    }
}
