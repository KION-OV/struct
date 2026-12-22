//! Freischnitt am positiven x-Ufer. Die Lasten stammen aus dem globalen Lauf.
use crate::{
    fem::{norm, Lauf, Netz, Punkt},
    polygon::dot,
    system::{einheit, kreuz, minus, plus, Körper, Verhalten, R},
};
use eframe::egui::{pos2, vec2, DragValue, Sense, Stroke, Ui};
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
const NAMEN: [&str; 6] = ["N", "Vy", "Vz", "Mt", "My", "Mz"];
const EPS: f64 = 1e-8;

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Raster {
    pub teilung: usize,
    pub stationen: Vec<f64>,
}
impl Default for Raster {
    fn default() -> Self {
        Self {
            teilung: 12,
            stationen: vec![],
        }
    }
}
pub fn grenze(t: &Körper) -> Option<&'static str> {
    if t.bogen.is_some() {
        Some("Kurve mit wechselnden Achsen · nur Elementendkräfte")
    } else if t.verhalten == Some(Verhalten::ZweiteOrdnung) {
        Some("II. Ordnung · nur Elementendkräfte, kein Verlauf mit geometrischen Zusatzmomenten")
    } else {
        None
    }
}
pub fn pruefen(t: &Körper) -> R<()> {
    if let Some(r) = &t.raster {
        if t.flaeche || grenze(t).is_some() {
            return Err(format!(
                "{} · Stationsraster nur für gerade Stäbe ohne II. Ordnung",
                t.id
            ));
        }
        let [a, b] = t.punkte.ok_or("Stabachse fehlt")?;
        let l = norm(minus(b, a));
        if !(1..=500).contains(&r.teilung)
            || r.stationen.len() > 256
            || r.stationen
                .iter()
                .any(|x| !x.is_finite() || *x < 0. || *x > l + 1e-10)
        {
            return Err(format!("{} · 1 bis 500 Intervalle und höchstens 256 Stationen zwischen 0 und {l:.6} m ab A eingeben",t.id));
        }
    }
    Ok(())
}
#[derive(Serialize, Clone, Copy)]
#[serde(rename_all = "camelCase")]
pub struct Probe {
    pub x_m: f64,
    pub element_index: usize,
    pub side: &'static str,
    pub values: [f64; 6],
}
#[derive(Serialize)]
pub struct Fall {
    pub case: String,
    pub samples: Vec<Probe>,
    #[serde(skip)]
    q: Vec<Punkt>,
}
#[derive(Serialize)]
pub struct Reihe {
    schema: &'static str,
    convention: &'static str,
    pub cases: Vec<Fall>,
    #[serde(skip)]
    basis: [Punkt; 3],
}
fn schnitt(v: &[f64; 12], q: Punkt, x: f64) -> [f64; 6] {
    // dF/dx = -q, dM/dx = -ex × F. Einzellasten und Knotenmomente
    // sind bereits in den beiden unabhängigen Elementendzuständen enthalten.
    [
        -v[0] - q[0] * x,
        -v[1] - q[1] * x,
        -v[2] - q[2] * x,
        -v[3],
        -v[4] - x * (v[2] + 0.5 * q[2] * x),
        -v[5] + x * (v[1] + 0.5 * q[1] * x),
    ]
}
impl Fall {
    /// Dieselbe Station in einer zweiten Diskretisierung. Bei einem Sprung
    /// dürfen nur Werte derselben Seite verglichen werden. Liefert für eine
    /// ungerichtete Feldprobe genau auf einem Knoten None. Beide Grenzwerte
    /// werden dann von den Proben des anderen Netzes aus ausgewertet.
    pub(crate) fn gegenprobe(&self, x: f64, seite: &str) -> R<Option<Probe>> {
        let i = self.samples.partition_point(|p| p.x_m < x - EPS);
        let treffer = self.samples[i..].iter().take_while(|p| p.x_m <= x + EPS);
        if let Some(q) = treffer
            .clone()
            .find(|p| p.side == seite || p.side == "inside")
        {
            return Ok(Some(*q));
        }
        if seite == "inside" && treffer.count() > 0 {
            return Ok(None);
        }
        let a = i
            .checked_sub(1)
            .and_then(|i| self.samples.get(i))
            .ok_or("Vergleich vor dem Stabanfang.")?;
        let b = self
            .samples
            .get(i)
            .ok_or("Vergleich hinter dem Stabende.")?;
        if a.element_index != b.element_index || !(a.x_m < x && x < b.x_m) {
            return Err("Kein eindeutiges Stabintervall im Kontrollnetz.".into());
        }
        // auswerten lässt nur eine über den ganzen geraden Stab konstante
        // Linienlast zu. Der Bezug darf daher an einer inneren Probe liegen.
        let q = *self
            .q
            .first()
            .ok_or("Lastansatz für den Stabvergleich fehlt.")?;
        let mut start = [0.; 12];
        for (v, w) in start.iter_mut().zip(a.values) {
            *v = -w;
        }
        Ok(Some(Probe {
            x_m: x,
            element_index: a.element_index,
            side: "inside",
            values: schnitt(&start, q, x - a.x_m),
        }))
    }
}
pub fn auswerten(t: &Körper, m: &Netz, l: &Lauf, indices: &[usize]) -> R<Reihe> {
    if let Some(e) = grenze(t) {
        return Err(e.into());
    }
    pruefen(t)?;
    let [a, b] = t.punkte.ok_or("Stabachse fehlt")?;
    let a = plus(a, t.versatz.ok_or("Versatz fehlt")?);
    let b = plus(b, t.versatz.unwrap());
    let len = norm(minus(b, a));
    if len <= EPS || indices.is_empty() || l.faelle.len() != m.faelle.len() || m.faelle.is_empty() {
        return Err("Unvollständige Stabzuordnung".into());
    }
    let basis = achsen(minus(b, a));
    let raster = t.raster.clone().unwrap_or_default();
    let mut wunsch = raster.stationen;
    wunsch.extend((1..raster.teilung).map(|k| len * k as f64 / raster.teilung as f64));
    let mut cases: Vec<_> = m
        .faelle
        .iter()
        .map(|name| Fall {
            case: name.clone(),
            samples: vec![],
            q: vec![],
        })
        .collect();
    let mut start = 0.;
    let mut vorher = None;
    for &i in indices {
        let &(u, v, w, h, ref id) = m.staebe.get(i).ok_or("Stabelement fehlt")?;
        let d = minus(m.punkte[v], m.punkte[u]);
        let dx = norm(d);
        let ort = plus(a, basis[0].map(|x| x * start));
        if id != &t.id
            || w != t.b
            || h != t.h
            || vorher.is_some_and(|k| k != u)
            || norm(minus(m.punkte[u], ort)) > EPS
            || dx <= EPS
            || norm(minus(einheit(d), basis[0])) > EPS
            || m.segmentlast.contains_key(&i)
        {
            return Err(format!(
                "{} · Achse, Querschnitt oder Zuordnung bei Element {i} widersprüchlich",
                t.id
            ));
        }
        vorher = Some(v);
        let mut innen: Vec<_> = wunsch.iter().map(|x| x - start).collect();
        for (j, f) in l.faelle.iter().enumerate() {
            let end = f.enden.get(i).ok_or("Endkräfte fehlen")?;
            let q = match m.linien.get(id) {
                Some(q) => {
                    let wert = *q.get(j).ok_or("Linienlastfall fehlt")?;
                    basis.map(|n| dot(n, wert))
                }
                None => [0.; 3],
            };
            cases[j].q.push(q);
            for k in [1, 2] {
                if q[k] != 0. {
                    innen.push(-end[k] / q[k]);
                }
            }
            let rechts = schnitt(end, q, dx);
            if rechts.iter().enumerate().any(|(k, y)| {
                !y.is_finite()
                    || !end[k + 6].is_finite()
                    || (end[k + 6] - y).abs() > 1e-6 + 1e-9 * y.abs()
            }) {
                return Err(format!(
                    "{id} · {} · Element {i} · Schnitt und Endkräfte nicht im Gleichgewicht",
                    m.faelle[j]
                ));
            }
        }
        innen.retain(|&x| x > EPS && x < dx - EPS);
        innen.sort_by(f64::total_cmp);
        innen.dedup_by(|a, b| (*a - *b).abs() < EPS);
        if (cases[0].samples.len() + 2 + innen.len()) * cases.len() > 250000 {
            return Err(format!(
                "{id} · zu viele Stationswerte. Auflösung oder Fallzahl reduzieren"
            ));
        }
        for (c, f) in cases.iter_mut().zip(&l.faelle) {
            let e = &f.enden[i];
            let q = *c.q.last().unwrap();
            for x in std::iter::once(0.).chain(innen.iter().copied()).chain([dx]) {
                let side = if x == 0. {
                    "right"
                } else if x == dx {
                    "left"
                } else {
                    "inside"
                };
                let values = if x == dx {
                    std::array::from_fn(|k| e[k + 6])
                } else {
                    schnitt(e, q, x)
                };
                c.samples.push(Probe {
                    x_m: start + x,
                    element_index: i,
                    side,
                    values,
                });
            }
        }
        start += dx;
    }
    if (start - len).abs() > EPS {
        return Err(format!("{} · Stabende nicht erreicht", t.id));
    }
    Ok(Reihe {
        schema: "kionov.member-sections/1",
        convention: "positive-x-face",
        cases,
        basis,
    })
}
pub fn achsen(d: Punkt) -> [Punkt; 3] {
    let x = einheit(d);
    let oben = if x[2].abs() > 0.95 {
        [1., 0., 0.]
    } else {
        [0., 0., 1.]
    };
    let z = einheit(kreuz(x, kreuz(oben, x)));
    [x, kreuz(z, x), z]
}
impl Reihe {
    fn grenzen(&self, j: usize, m: &Netz, start: usize) -> [(usize, usize); 2] {
        self.vergleich(j, m, start, false)
    }
    fn vergleich(&self, j: usize, m: &Netz, start: usize, alle: bool) -> [(usize, usize); 2] {
        let mut min = (start, 0);
        let mut max = min;
        let wert = |(k, i): (usize, usize)| self.cases[k].samples[i].values[j];
        for (k, c) in self.cases.iter().enumerate() {
            if !alle && m.familie(k) != m.familie(start) {
                continue;
            }
            for (i, p) in c.samples.iter().enumerate() {
                if p.values[j] < wert(min) {
                    min = (k, i)
                }
                if p.values[j] > wert(max) {
                    max = (k, i)
                }
            }
        }
        [min, max]
    }
    pub fn ausgabe(&self, v: &mut Value, m: &Netz) {
        v["sectionForces"] = json!(self);
        v["localAxesXYZ"] = json!(self.basis);
        let mut familien = std::collections::BTreeSet::new();
        for start in 0..m.faelle.len() {
            let gruppe = m.familie(start);
            if !familien.insert(gruppe) {
                continue;
            }
            let mut h = json!({});
            for (j, name) in NAMEN.iter().enumerate() {
                let [min, max] = self.grenzen(j, m, start).map(
                    |(k, i)| json!({"case":self.cases[k].case,"sample":self.cases[k].samples[i]}),
                );
                h[*name] = json!({"min":min,"max":max});
            }
            v["sectionExtremesByFamily"][gruppe] = h;
        }
        // Rückwärtskompatibilität für unklassifizierte Altberichte. Die
        // fachliche Darstellung verwendet die einzeln getrennten Gruppen.
        if m.design.is_empty() && !m.faelle.is_empty() {
            for (j, name) in NAMEN.iter().enumerate() {
                let [min, max] = self.vergleich(j, m, 0, true).map(
                    |(k, i)| json!({"case":self.cases[k].case,"sample":self.cases[k].samples[i]}),
                );
                v["sectionExtremes"][*name] = json!({"min":min,"max":max});
            }
        }
    }
}

pub fn eingabe(ui: &mut Ui, t: &mut Körper) {
    if t.flaeche && t.raster.is_none() {
        return;
    }
    if let Some(e) = grenze(t) {
        ui.label(e);
    }
    let mut aktiv = t.raster.is_some();
    if ui
        .checkbox(&mut aktiv, "Eigene Schnittstationen und Auflösung")
        .changed()
    {
        t.raster = aktiv.then(Raster::default)
    }
    if let Some(r) = &mut t.raster {
        ui.horizontal_wrapped(|ui| {
            ui.label("Intervalle A → B");
            ui.add(DragValue::new(&mut r.teilung).range(1..=500));
            if r.stationen.len() < 256 && ui.button("Station ergänzen").clicked() {
                r.stationen
                    .push(t.punkte.map_or(0., |[a, b]| norm(minus(b, a)) / 2.));
            }
        });
        let mut weg = None;
        for (i, x) in r.stationen.iter_mut().enumerate() {
            ui.push_id(i, |ui| {
                ui.horizontal(|ui| {
                    ui.add(
                        DragValue::new(x)
                            .speed(0.01)
                            .max_decimals(7)
                            .suffix(" m ab A"),
                    );
                    if ui.button("Entfernen").clicked() {
                        weg = Some(i);
                    }
                })
            });
        }
        if let Some(i) = weg {
            r.stationen.remove(i);
        }
        if let Err(e) = pruefen(t) {
            ui.label(e);
        }
    }
}
fn seite(s: &str) -> &'static str {
    match s {
        "left" => "links",
        "right" => "rechts",
        _ => "innen",
    }
}
#[derive(Default)]
pub struct Anzeige {
    wert: Option<usize>,
    probe: usize,
}
impl Anzeige {
    pub fn zeigen(&mut self, ui: &mut Ui, t: &Körper, m: &Netz, l: &Lauf, fall: &mut usize) {
        let ids: Vec<_> = m
            .staebe
            .iter()
            .enumerate()
            .filter_map(|(i, b)| (b.4 == t.id).then_some(i))
            .collect();
        let r = match auswerten(t, m, l, &ids) {
            Ok(v) => v,
            Err(e) => {
                ui.label(e);
                return;
            }
        };
        let mut j = self.wert.unwrap_or(4);
        ui.strong("Schnitt am linken Stabteil · positives x-Ufer");
        ui.label(format!("Lokal x, y, z in XYZ {:.4?}", r.basis));
        ui.horizontal_wrapped(|ui| {
            for (k, name) in NAMEN.iter().enumerate() {
                ui.selectable_value(&mut j, k, *name);
            }
        });
        self.wert = Some(j);
        let unit = if j < 3 { "kN" } else { "kNm" };
        // Bei alten, unklassifizierten Projekten kann eine freie Kombination
        // direkt vom Basisfall aus geöffnet werden. Beide Vergleiche bleiben
        // sichtbar und getrennt. Nie Maxima aus GZT und GZG zusammenfassen.
        let mut wechsel = None;
        let frei = m.design.is_empty() && m.basisanzahl > 0 && m.basisanzahl < m.faelle.len();
        let start = if frei {
            vec![m.basisanzahl, 0]
        } else {
            vec![*fall]
        };
        for erste in start {
            let [min, max] = r.grenzen(j, m, erste);
            let gruppe = m.familie(erste);
            ui.small(match gruppe {
                "Freie Fälle" => "Basisfälle · keine Bemessungskombination",
                "Freie Kombinationen" => "Freie Kombinationen · nicht klassifiziert",
                x => crate::bauwerkslauf::titel(x),
            });
            for (name, (k, i)) in [("Minimum", min), ("Maximum", max)] {
                let c = &r.cases[k];
                let a = c.samples[i];
                if ui
                    .button(format!(
                        "{name} {:+.5} {unit} · {} · {:.5} m {} · E{}",
                        a.values[j],
                        c.case,
                        a.x_m,
                        seite(a.side),
                        a.element_index
                    ))
                    .clicked()
                {
                    wechsel = Some((k, i));
                }
            }
        }
        if let Some((k, i)) = wechsel {
            *fall = k;
            self.probe = i;
            ui.ctx().request_repaint();
        }
        let c = &r.cases[*fall];
        let len = c.samples.last().unwrap().x_m;
        let [min, max] = r.grenzen(j, m, *fall);
        let amp = [min, max]
            .map(|(k, i)| r.cases[k].samples[i].values[j].abs())
            .into_iter()
            .fold(1e-8, f64::max);
        ui.label(format!(
            "{} · {} [{unit}] · A → B · x in m",
            c.case, NAMEN[j]
        ));
        let (resp, p) =
            ui.allocate_painter(vec2(ui.available_width(), 174.), Sense::click_and_drag());
        let rect = resp.rect.shrink(8.);
        let ort = |x: f64, y: f64| {
            pos2(
                rect.left() + rect.width() * (x / len) as f32,
                rect.center().y - rect.height() * 0.5 * (y / amp) as f32,
            )
        };
        let grau = crate::design::SUB;
        let farbe = crate::design::TEAL;
        p.line_segment([ort(0., 0.), ort(len, 0.)], Stroke::new(1_f32, grau));
        let mut e = 0;
        for paar in c.samples.windows(2) {
            let [a, b] = [paar[0], paar[1]];
            let mut alt = ort(a.x_m, a.values[j]);
            if a.element_index != b.element_index {
                p.line_segment(
                    [alt, ort(b.x_m, b.values[j])],
                    Stroke::new(2_f32, crate::design::WARNUNG),
                );
                e += 1;
                continue;
            }
            let dx = b.x_m - a.x_m;
            // Quadratische Ergänzung zur Sehne aus der tatsächlichen Linienlast.
            let kr = match j {
                4 => -c.q[e][2],
                5 => c.q[e][1],
                _ => 0.,
            };
            let n = if kr == 0. {
                1
            } else {
                ((dx / len * 240.).ceil() as usize).max(1)
            };
            for k in 1..=n {
                let u = k as f64 / n as f64;
                let y =
                    a.values[j] * (1. - u) + b.values[j] * u + 0.5 * kr * dx * dx * u * (u - 1.);
                let neu = ort(a.x_m + u * dx, y);
                p.line_segment([alt, neu], Stroke::new(2_f32, farbe));
                alt = neu;
            }
        }
        if let Some(pos) = resp.interact_pointer_pos() {
            self.probe = c
                .samples
                .iter()
                .enumerate()
                .min_by(|(_, a), (_, b)| {
                    let d = |x: &Probe| ort(x.x_m, x.values[j]).distance_sq(pos);
                    d(a).total_cmp(&d(b))
                })
                .unwrap()
                .0;
        }
        self.probe = self.probe.min(c.samples.len() - 1);
        ui.horizontal_wrapped(|ui| {
            if ui.button("Zurück").clicked() {
                self.probe = self.probe.saturating_sub(1);
            }
            if ui.button("Weiter").clicked() {
                self.probe = (self.probe + 1).min(c.samples.len() - 1);
            }
            ui.label(format!(
                "Station {} von {} · markierte Linie = Sprung",
                self.probe + 1,
                c.samples.len()
            ));
        });
        let a = c.samples[self.probe];
        p.circle_filled(ort(a.x_m, a.values[j]), 4., farbe);
        ui.label(format!(
            "{} · x {:.6} m {} · E{} · {} {:+.5} {unit}",
            c.case,
            a.x_m,
            seite(a.side),
            a.element_index,
            NAMEN[j],
            a.values[j]
        ));
        ui.label(format!(
            "N Vy Vz [kN] {:+.5?} · Mt My Mz [kNm] {:+.5?}",
            &a.values[..3],
            &a.values[3..]
        ));
        let mut h = [*fall; 2];
        for (k, c) in r.cases.iter().enumerate() {
            if m.familie(k) != m.familie(*fall) {
                continue;
            }
            let y = c.samples[self.probe].values[j];
            if y < r.cases[h[0]].samples[self.probe].values[j] {
                h[0] = k
            }
            if y > r.cases[h[1]].samples[self.probe].values[j] {
                h[1] = k
            }
        }
        ui.horizontal_wrapped(|ui| {
            for (i, k) in h.into_iter().enumerate() {
                let c = &r.cases[k];
                if ui
                    .button(format!(
                        "{} hier {:+.5} {unit} · {}",
                        ["Min", "Max"][i],
                        c.samples[self.probe].values[j],
                        c.case
                    ))
                    .clicked()
                {
                    *fall = k;
                    ui.ctx().request_repaint();
                }
            }
        });
    }
}
