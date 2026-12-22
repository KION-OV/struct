//! Stabdiagramme im Gesamtmodell. Nur von der Schnittermittlung belegte
//! Stationen. Eine Bildkurve endet an jedem Elementende, auch bei Sprüngen.
use super::*;
use crate::stabschnitt::Probe;
use std::collections::{BTreeMap, HashMap};
pub(super) fn stationen(d: &Daten, m: &Netz, z: &mut Szene) -> HashMap<usize, Vec<Probe>> {
    let mut res = HashMap::new();
    let Some(l) = d.lauf else { return res };
    let mut gruppen = BTreeMap::<&str, Vec<usize>>::new();
    for (i, (_, _, _, _, id)) in m.staebe.iter().enumerate() {
        gruppen.entry(id).or_default().push(i)
    }
    let mut zahl = 0;
    for t in &d.system.teile {
        let Some(ids) = gruppen.remove(t.id.as_str()) else {
            continue;
        };
        if zahl > 250000 {
            z.offen
                .push("Über 250.000 Stationen · weitere Stäbe nur mit Endordinaten".into());
            break;
        }
        let reihe = match crate::stabschnitt::auswerten(t, m, l, &ids) {
            Ok(r) => r,
            Err(e) => {
                z.offen.push(format!("{} · nur Endordinaten · {e}", t.id));
                continue;
            }
        };
        let Some(f) = reihe
            .cases
            .into_iter()
            .nth(d.fall)
            .filter(|v| Some(&v.case) == m.faelle.get(d.fall))
        else {
            z.offen.push(format!(
                "{} · Zuordnung der Stationswerte zum Lastfall fehlt",
                t.id
            ));
            continue;
        };
        zahl += f.samples.len();
        for v in f.samples {
            res.entry(v.element_index).or_insert_with(Vec::new).push(v);
        }
    }
    res
}
pub(super) struct Diagramm<'a> {
    pub name: &'a str,
    pub fall: &'a str,
    pub j: usize,
    pub basis: [Punkt; 3],
    pub spanne: [Punkt; 2],
    pub peak: f64,
    pub faktor: f64,
}
impl Diagramm<'_> {
    pub fn zeichnen(&self, z: &mut Szene, v: &[Probe]) {
        if v.len() < 2 {
            return;
        }
        let start = v[0].x_m;
        let l = v.last().unwrap().x_m - start;
        if l <= 0. {
            return;
        }
        let [a, b] = self.spanne;
        let j = self.j;
        let richtung = self.basis[if matches!(j, 1 | 5) { 1 } else { 2 }];
        let wert = |x| szene::farbe(x, self.peak);
        let null = |x| plus(a, mal(minus(b, a), (x - start) / l));
        let ort = |x, f| plus(null(x), mal(richtung, f * self.faktor));
        let mut zuletzt = None;
        for q in v {
            let w = q.values[j];
            let p = ort(q.x_m, w);
            let ufer = match q.side {
                "left" => "von links",
                "right" => "von rechts",
                _ => "im Element",
            };
            let [n, vy, vz, mt, my, mz] = q.values;
            let info=format!("{} · {} · E{} · x = {:.5} m {ufer}\n{} · {:.5}\nN {n:.4} · Vy {vy:.4} · Vz {vz:.4} kN\nMt {mt:.4} · My {my:.4} · Mz {mz:.4} kNm",self.name,self.fall,q.element_index,q.x_m,Modus::Stab(j).text(),w);
            let id = z.teil(self.name, info, None);
            z.probe(id, messung::Stelle::Schnitt(q.element_index, q.x_m));
            z.zahlen.push((p, w, id));
            z.linie(
                null(q.x_m),
                p,
                wert(w),
                id,
                if q.side == "inside" { 0.95 } else { 1.7 },
            );
            if let Some((prev, p0, prev_id)) = zuletzt {
                let prev: &Probe = prev;
                let dx = q.x_m - prev.x_m;
                // Für konstante Streckenlasten ist V linear. Die Integration
                // von dMy/dx=Vz und dMz/dx=−Vy ergibt die Momentenparabel.
                let schritte = if j >= 4 {
                    ((dx / l * 48.).ceil() as usize).clamp(2, 48)
                } else {
                    2
                };
                let mut a = p0;
                for i in 1..=schritte {
                    let t = i as f64 / schritte as f64;
                    let x = prev.x_m + t * dx;
                    let (v0, v1) = match j {
                        4 => (prev.values[2], q.values[2]),
                        5 => (-prev.values[1], -q.values[1]),
                        _ => (0., 0.),
                    };
                    let y = if j >= 4 {
                        prev.values[j] + dx * t * (v0 + (v1 - v0) * t * 0.5)
                    } else {
                        prev.values[j] + t * (w - prev.values[j])
                    };
                    let b = if i == schritte { p } else { ort(x, y) };
                    z.linie(
                        a,
                        b,
                        wert(y),
                        if i * 2 <= schritte { prev_id } else { id },
                        2.4,
                    );
                    a = b;
                }
            }
            z.linie(
                p,
                p,
                wert(w),
                id,
                if q.side == "inside" { 3.3 } else { 4.6 },
            );
            zuletzt = Some((q, p, id));
        }
    }
}
