//! Zweiter Weg zum Schnitt einer ganzen Schale. Das Integral über das
//! Spannungsfeld und der aus den Elementknoten gebildete Kraftvektor bleiben
//! unabhängig. Keine Verteilung der Differenz über einen Ersatzstreifen.
use super::{
    lastgrenze::{Faktoren, Korrektur},
    *,
};

#[derive(Serialize, Default)]
#[serde(rename_all = "camelCase")]
pub(crate) struct Bezug {
    pub full_width: bool,
    pub follows_edges: bool,
    pub faces: Vec<usize>,
    pub cut_nodes: Vec<usize>,
    pub corrections: Vec<Korrektur>,
    pub open: Option<String>,
    #[serde(skip)]
    innen: Vec<bool>,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct Ufer {
    pub nodal: Kraft,
    pub load_correction: Option<Kraft>,
    pub global: Kraft,
    pub local: Kraft,
    pub stress_minus_local: Kraft,
}

impl Bezug {
    pub(super) fn neu(
        v: &Linie,
        achsen: [Punkt; 3],
        s: &System,
        m: &Netz,
        stop: &AtomicBool,
    ) -> R<Self> {
        let mut b = Self {
            full_width: true,
            follows_edges: true,
            ..Default::default()
        };
        let e = Ebene {
            name: v.name.clone(),
            punkt: mitte(v.a, v.b),
            normale: achsen[0],
            kasten: None,
            einschliessen: v.positive_seite,
        };
        let l = norm(minus(v.b, v.a));
        let h = |p| dot(minus(p, e.punkt), e.normale);
        b.innen = m
            .punkte
            .iter()
            .map(|&p| {
                let d = h(p);
                if e.einschliessen {
                    d <= EPS
                } else {
                    d < -EPS
                }
            })
            .collect();
        let mut knoten = BTreeSet::new();
        for (i, (q, _, id)) in m.schalen.iter().enumerate().filter(|(_, r)| r.2 == v.id) {
            if q.len() != 3 {
                return Err(format!("{id} · Knotenbilanz erfordert Dreiecke."));
            }
            if q.iter().all(|&j| b.innen[j] == b.innen[q[0]]) {
                continue;
            }
            // Auch Dreiecke mit nur einem Knoten auf der Linie tragen zur
            // Kraft auf der Kante bei. Ein außerhalb A–B abgeschnittener
            // Rest des Bauteils würde in die Knotenbilanz eingehen.
            let mut pruefe = |p| {
                let x = -dot(achsen[1], minus(p, v.a));
                if x < -EPS || x > l + EPS {
                    b.full_width = false;
                }
            };
            for j in 0..3 {
                let a = m.punkte[q[j]];
                let c = m.punkte[q[(j + 1) % 3]];
                let (u, w) = (h(a), h(c));
                if u.abs() <= EPS {
                    pruefe(a);
                    knoten.insert(q[j]);
                }
                if u.abs() > EPS && w.abs() > EPS && u * w < 0. {
                    b.follows_edges = false;
                    pruefe(plus(a, mal(minus(c, a), u / (u - w))));
                }
            }
            b.faces.push(i);
        }
        if !b.full_width || b.faces.is_empty() {
            return Ok(Self{open:Some("Teilstrecke. Knotenbilanz nur über den vollständigen Schnitt des Bauteils einschließlich aller getrennten Materialabschnitte.".into()),..Default::default()});
        }
        b.cut_nodes = knoten.into_iter().collect();
        let (korrektur, offen) = e.lastanteile(s, m, &b.innen, &b.faces, stop)?;
        b.corrections = korrektur;
        b.open = offen;
        Ok(b)
    }
    pub(super) fn auswerten(
        &self,
        m: &Netz,
        f: &Fall,
        faktoren: Faktoren,
        achsen: [Punkt; 3],
        ursprung: Punkt,
        spannungen: Kraft,
    ) -> R<Option<Ufer>> {
        if !self.full_width {
            return Ok(None);
        }
        let mut nodal = [0.; 6];
        for &i in &self.faces {
            let q = &m.schalen[i].0;
            let xyz = std::array::from_fn(|j| m.punkte[q[j]]);
            let w = Verlauf::neu(m, f, i)?.knoten(xyz);
            for j in 0..3 {
                if self.innen[q[j]] {
                    addiere(&mut nodal, w[j], minus(xyz[j], ursprung), -1.)
                }
            }
        }
        let mut delta = [0.; 6];
        for k in &self.corrections {
            let a = faktoren.wert(&k.case);
            for (dst, x) in delta.iter_mut().zip(k.delta) {
                *dst += a * x;
            }
        }
        let global = std::array::from_fn(|j| nodal[j] - delta[j]);
        let local = lokal(global, achsen);
        let stress_minus_local = std::array::from_fn(|j| spannungen[j] - local[j]);
        if global
            .iter()
            .chain(&stress_minus_local)
            .any(|x| !x.is_finite())
        {
            return Err("Ungültige Knotenbilanz der Schalenlinie.".into());
        }
        Ok(Some(Ufer {
            nodal,
            load_correction: self.open.is_none().then_some(delta),
            global,
            local,
            stress_minus_local,
        }))
    }
}

/// Die Hilfslinien laufen nur durch dieselbe geometrische Schnittsuche wie
/// die realen Achsen. Sie erzeugen weder Stäbe noch Lasten oder Freiheitsgrade
/// außerhalb der angrenzenden Elemente. Ihre Namen bleiben intern.
pub(crate) fn netzlinien(s: &System) -> R<Vec<(String, Punkt, Punkt)>> {
    let Some(p) = &s.schnitte else {
        return Ok(vec![]);
    };
    if p.linien.len() > 128 {
        return Err("Höchstens 128 Schnittlinien zulässig.".into());
    }
    let mut neu = vec![];
    for (i, v) in p.linien.iter().enumerate().filter(|(_, r)| r.netzkante) {
        let t = s
            .teile
            .iter()
            .find(|t| t.id == v.id && t.flaeche && t.rolle == crate::bilanz::Rolle::Tragend)
            .ok_or_else(|| {
                format!(
                    "{} · Für die Netzkante eine tragende Schale auswählen.",
                    v.name
                )
            })?;
        let key = format!("::KIONOV-STRUCT-MESSKANTE::{i}");
        if t.bogen.is_some()
            || v.a
                .iter()
                .chain(&v.b)
                .any(|x| !x.is_finite() || x.abs() > 1e6)
            || !(1e-6..=1e6).contains(&norm(minus(v.b, v.a)))
            || s.teile.iter().any(|t| t.id == key)
        {
            return Err(format!(
                "{} · Gerade Messkante und gültige Punkte in einer Ebene vorgeben.",
                v.name
            ));
        }
        neu.push((key, v.a, v.b));
    }
    Ok(neu)
}
