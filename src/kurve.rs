//! Quadratische Bézierachsen, ebene Randkurven und verschobene Mantellinien.
//! Die Hilfskennungen existieren ausschließlich beim Aufbau des Netzes.
use crate::{
    bilanz::Rolle,
    fem::{norm, Netz, Punkt},
    plan::Plan,
    polygon::dot,
    system::{kreuz, minus, plus, Körper, System, R},
};
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Bogen {
    pub kontrolle: Punkt,
    pub segmente: usize,
    #[serde(default)]
    pub mantel: bool,
}
impl Bogen {
    pub fn punkte(&self, t: &Körper) -> R<(Vec<Punkt>, f64)> {
        let [a, b] = t.grenzen().ok_or("Kurvenenden fehlen")?;
        let c = self.kontrolle;
        let n = self.segmente;
        if !(2..=128).contains(&n)
            || c.iter().any(|v| !v.is_finite() || v.abs() > 1e6)
            || norm(kreuz(minus(c, a), minus(b, a))) < 1e-9
        {
            return Err(
                "Kontrollpunkt außerhalb der Sehne und 2 bis 128 Abschnitte angeben".into(),
            );
        }
        let ort = |u: f64| {
            std::array::from_fn(|i| {
                a[i] * (1. - u).powi(2) + 2. * u * (1. - u) * c[i] + b[i] * u * u
            })
        };
        let kurve = (0..=n).map(|i| ort(i as f64 / n as f64)).collect();
        let fehler = norm(minus(plus(a, b), c.map(|x| 2. * x))) / (4. * (n * n) as f64);
        Ok((kurve, fehler))
    }
    pub(crate) fn zerlegen(&self, t: &Körper) -> R<Vec<Körper>> {
        let (q, _) = self.punkte(t)?;
        let mut k = t.clone();
        k.bogen = None;
        if t.flaeche && t.kontur.len() < 3 {
            return Err("Zuerst Polygonrand festlegen".into());
        }
        if t.flaeche && !self.mantel {
            k.kontur.splice(..2, q);
            return Ok(vec![k]);
        }

        if t.flaeche {
            let mut rand = t.kontur.clone();
            if rand.len() == 5 && rand.first() == rand.last() {
                rand.pop();
            }
            if rand.len() != 4 || !t.aussparungen.is_empty() {
                return Err(
                    "Mantel benötigt vier Ecken und rechteckige Öffnungen mit je zwei Eckpunkten."
                        .into(),
                );
            }
            let hub = minus(rand[3], rand[0]);
            if norm(minus(hub, minus(rand[2], rand[1]))) > 1e-8 {
                return Err("Mantel braucht parallele, gleich lange Seiten".into());
            }

            let x = minus(rand[1], rand[0]);
            let n = kreuz(x, hub);
            let nn = dot(n, n);
            if nn < 1e-14 || t.loecher.len() > 128 {
                return Err("Mantel entartet oder mehr als 128 Öffnungen".into());
            }
            let uv = |p| -> R<[f64; 2]> {
                let w = minus(p, rand[0]);
                let q = [dot(kreuz(w, hub), n) / nn, dot(kreuz(x, w), n) / nn];
                if dot(w, n).abs() > 1e-8 * nn.sqrt()
                    || q.iter().any(|v| !(-1e-9..=1.000000001).contains(v))
                {
                    return Err("Öffnung außerhalb des ebenen Ausgangsrands".into());
                }
                Ok(q.map(|v| v.clamp(0., 1.)))
            };
            let mut grenzen: Vec<f64> = (0..=self.segmente)
                .map(|i| i as f64 / self.segmente as f64)
                .collect();
            let mut fenster = vec![];
            for &[a, b] in &t.loecher {
                let [u, v] = uv(a)?;
                let [r, s] = uv(b)?;
                if (u - r).abs() < 1e-9 || (v - s).abs() < 1e-9 {
                    return Err("Öffnung ohne Fläche".into());
                }
                grenzen.extend([u, r]);
                fenster.push([u.min(r), u.max(r), v.min(s), v.max(s)]);
            }
            grenzen.sort_by(f64::total_cmp);
            grenzen.dedup_by(|a, b| (*a - *b).abs() < 1e-9);
            let punkt = |u: f64, v: f64| -> Punkt {
                let j = ((u * self.segmente as f64).floor() as usize).min(self.segmente - 1);
                let f = u * self.segmente as f64 - j as f64;
                std::array::from_fn(|i| q[j][i] * (1. - f) + q[j + 1][i] * f + v * hub[i])
            };
            k.loecher.clear();
            let mut teile = vec![];
            for ab in grenzen.windows(2) {
                let (a, b) = (ab[0], ab[1]);
                let m = (a + b) / 2.;
                let mut aus: Vec<_> = fenster
                    .iter()
                    .filter(|f| m > f[0] && m < f[1])
                    .map(|f| (f[2], f[3]))
                    .collect();
                aus.sort_by(|x, y| x.0.total_cmp(&y.0));
                let mut unten = 0.;
                for (oben, weiter) in aus.into_iter().chain([(1., 1.)]) {
                    if oben < unten - 1e-9 {
                        return Err("Mantelöffnungen überlappen sich".into());
                    }
                    if oben - unten > 1e-9 {
                        let mut teil = k.clone();
                        let i = teile.len();
                        if i >= 1000 {
                            return Err("Zu viele Mantelfelder".into());
                        }
                        if i > 0 {
                            teil.id = format!("{}::Bogen-{i}", t.id)
                        }
                        teil.kontur = vec![
                            punkt(a, unten),
                            punkt(b, unten),
                            punkt(b, oben),
                            punkt(a, oben),
                        ];
                        teile.push(teil);
                    }
                    unten = weiter;
                }
            }
            if teile.is_empty() {
                return Err("Mantel vollständig ausgespart".into());
            }
            return Ok(teile);
        }
        let mut teile = vec![];
        for (i, p) in q.windows(2).enumerate() {
            let mut teil = k.clone();
            if i > 0 {
                teil.id = format!("{}::Bogen-{i}", t.id)
            }
            teil.punkte = Some([p[0], p[1]]);
            teil.gelenke = t
                .gelenke
                .map(|[a, b]| [i == 0 && a, i + 1 == self.segmente && b]);
            teile.push(teil);
        }
        Ok(teile)
    }
}
fn umfasst(t: &Körper, p: Punkt) -> bool {
    let Some([a, b]) = t.grenzen() else {
        return false;
    };
    let v = minus(b, a);
    let d = minus(minus(p, t.versatz.unwrap_or_default()), a);
    let w = if t.flaeche {
        minus(t.kontur[3], a)
    } else {
        [0.; 3]
    };
    let n = kreuz(v, w);
    let (x, y) = if t.flaeche {
        (
            dot(kreuz(d, w), n) / dot(n, n),
            dot(kreuz(v, d), n) / dot(n, n),
        )
    } else {
        (dot(d, v) / dot(v, v), 0.)
    };
    let ok = |a: f64| (-1e-8..=1.00000001).contains(&a);
    ok(x) && ok(y) && norm(minus(d, plus(v.map(|q| q * x), w.map(|q| q * y)))) < 1e-8
}
pub fn netz(s: &System, p: &Plan, orte: &[[Punkt; 2]]) -> R<Netz> {
    let mut modell = s.clone();
    modell.teile.clear();
    modell.lasten.clear();
    let mut eingabe = Vec::new();
    let mut ursprung = BTreeMap::new();
    for t in &s.teile {
        let lasten = s
            .lasten
            .iter()
            .enumerate()
            .filter(|(_, l)| !l.thermisch && l.id == t.id);
        if let Some(b) = t.bogen.as_ref().filter(|_| t.rolle == Rolle::Tragend) {
            let teile = b.zerlegen(t).map_err(|e| format!("{} · {e}", t.id))?;
            for k in &teile {
                ursprung.insert(k.id.clone(), t.id.clone());
            }
            for (nr, l) in lasten {
                if let Some(p) = l.punkt.filter(|_| teile.len() > 1) {
                    let ziel = teile.iter().find(|k| umfasst(k, p)).ok_or_else(|| {
                        format!(
                            "{} · Punktlast muss auf der diskretisierten Kurve liegen",
                            t.id
                        )
                    })?;
                    let mut last = l.clone();
                    last.id = ziel.id.clone();
                    eingabe.push(nr);
                    modell.lasten.push(last);
                } else {
                    for k in &teile {
                        let mut last = l.clone();
                        last.id = k.id.clone();
                        eingabe.push(nr);
                        modell.lasten.push(last)
                    }
                }
            }
            modell.teile.extend(teile);
        } else {
            modell.teile.push(t.clone());
            for (nr, l) in lasten {
                eingabe.push(nr);
                modell.lasten.push(l.clone());
            }
        }
        if modell.teile.len() > 25000 || modell.lasten.len() > 4096 {
            return Err("Zu viele Kurvenabschnitte oder Lasten".into());
        }
    }
    if s.lasten
        .iter()
        .any(|l| !l.thermisch && !s.teile.iter().any(|t| t.id == l.id))
    {
        return Err("Lastziel fehlt".into());
    }
    for (nr, l) in s.lasten.iter().enumerate().filter(|(_, l)| l.thermisch) {
        eingabe.push(nr);
        modell.lasten.push(l.clone());
    }
    let mut m = modell.linear(p, orte)?;
    let mut gesamt = vec![[0.; 6]; s.lasten.len()];
    for (nr, w) in eingabe.into_iter().zip(&m.eingabezeilen) {
        for j in 0..6 {
            gesamt[nr][j] += w[j];
        }
    }
    m.eingabezeilen = gesamt;
    for (abschnitt, original) in &ursprung {
        if let Some(wert) = m.querschnitte.remove(abschnitt) {
            m.querschnitte.insert(original.clone(), wert);
        }
        if let Some(wert) = m.material.remove(abschnitt) {
            m.material.insert(original.clone(), wert);
        }
    }
    for (i, (_, _, _, _, id)) in m.staebe.iter_mut().enumerate() {
        if let Some(original) = ursprung.get(id) {
            if let Some(q) = m.linien.get(id) {
                m.segmentlast.insert(i, q.clone());
            }
            *id = original.clone();
        }
    }
    for (i, (_, _, id)) in m.schalen.iter_mut().enumerate() {
        if let Some(original) = ursprung.get(id) {
            m.segmentbasis.insert(i, m.rahmen[id]);
            *id = original.clone();
        }
    }
    m.rahmen.retain(|id, _| !ursprung.contains_key(id));
    Ok(m)
}
