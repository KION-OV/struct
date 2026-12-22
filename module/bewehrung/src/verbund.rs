//! Projektbezogener Verbundvergleich und räumliche Enden ab Tangentenpunkt.
use crate::{
    fach::{Feld, Layout, Quelle, Vorgabe},
    laengs::{zeile, Bilanz, Detail, Position},
};
use eframe::egui::Ui;
use serde::{Deserialize, Serialize};
use std::f64::consts::FRAC_PI_2;

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct Verbund {
    pub land: String,
    pub beleg: String,
    pub sigma: String,
    pub fbd: String,
    pub faktor: String,
    pub minimum: String,
    pub stoss: String,
    pub lmin: String,
    pub fenster: String,
    pub anteil: String,
    pub dorn: String,
}
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct Winkel {
    pub richtung: String,
    pub radius: String,
    pub schenkel: String,
}
#[derive(Clone, Debug, Serialize)]
pub struct Ende {
    pub seite: usize,
    pub richtung: String,
    pub radius: f64,
    pub schenkel: f64,
    pub punkte: Vec<[f64; 3]>,
}
impl Ende {
    pub fn bogen(&self) -> f64 {
        self.radius * FRAC_PI_2
    }
    pub fn text(&self) -> String {
        format!(
            "90° {} R{} +{} · Bogen {:.2} mm",
            self.richtung,
            self.radius,
            self.schenkel,
            self.bogen()
        )
    }
}
impl Position {
    pub fn gerade(&self) -> f64 {
        (self.bis - self.von) as f64 + self.winkel.iter().map(|e| e.schenkel).sum::<f64>()
    }
    pub fn bogen(&self) -> f64 {
        self.winkel.iter().map(Ende::bogen).sum()
    }
    pub fn laenge(&self) -> f64 {
        self.gerade() + self.bogen()
    }
}
fn zahl(s: &str) -> Option<f64> {
    s.trim()
        .replace(',', ".")
        .parse::<f64>()
        .ok()
        .filter(|x| x.is_finite() && *x > 0. && *x <= 100000.)
}
impl Winkel {
    fn bauen(&self, p: &Position, j: usize) -> Result<Ende, String> {
        let (dx, dy) = match self.richtung.as_str() {
            "links" => (-1., 0.),
            "rechts" => (1., 0.),
            "oben" => (0., -1.),
            "unten" => (0., 1.),
            _ => return Err("Biegerichtung fehlt".into()),
        };
        let r = zahl(&self.radius)
            .filter(|r| *r > p.d as f64 / 2. && *r <= 10000.)
            .ok_or("Achsradius muss größer als Ø/2 sein und höchstens 10000 mm betragen")?;
        let l = zahl(&self.schenkel).ok_or("gerader Endschenkel fehlt")?;
        let (s, k) = if j == 0 { (p.von, -1.) } else { (p.bis, 1.) };
        let punkt = |a: f64, b: f64| [s as f64 + k * a, p.x as f64 + b * dx, p.y as f64 + b * dy];
        let n = (FRAC_PI_2 * (r / 0.16).sqrt()).ceil() as usize;
        let mut punkte = Vec::new();
        for i in 0..=n {
            let t = FRAC_PI_2 * i as f64 / n as f64;
            punkte.push(punkt(r * t.sin(), r * (1. - t.cos())))
        }
        punkte.push(punkt(r, r + l));
        Ok(Ende {
            seite: j,
            richtung: self.richtung.clone(),
            radius: r,
            schenkel: l,
            punkte,
        })
    }
}
pub fn eingabe(ui: &mut Ui, v: &mut Verbund, stoss: bool) {
    ui.label("Projektansatz je Träger · σsd und fbd in N/mm². Faktoren einschließlich aller angesetzten Einflüsse vorgeben. Stahlspannung und Verbundfestigkeit können am Stab abweichen. Faktoren und Minima gelten gemeinsam.");
    ui.horizontal_wrapped(|ui| {
        ui.label("Regelgebiet");
        for land in ["DE", "AT"] {
            ui.selectable_value(&mut v.land, land.into(), land);
        }
    });
    zeile(ui, "Beleg / Ausgabe / Abschnitt", &mut v.beleg);
    zeile(ui, "Stahlspannung σsd", &mut v.sigma);
    zeile(ui, "Verbundfestigkeit fbd", &mut v.fbd);
    zeile(ui, "Faktor Verankerung", &mut v.faktor);
    zeile(ui, "Mindestanker [mm]", &mut v.minimum);
    zeile(ui, "Min. Dorn Ø bei Bogen [mm]", &mut v.dorn);
    if stoss {
        zeile(ui, "Stoßfaktor inkl. Anteil", &mut v.stoss);
        zeile(ui, "Mindeststoß [mm]", &mut v.lmin);
        zeile(ui, "Suchweite je Seite [mm]", &mut v.fenster);
        zeile(ui, "Max. Stoßanteil [%]", &mut v.anteil);
    }
}
pub fn ende(ui: &mut Ui, w: &mut Option<Winkel>) {
    let mut aktiv = w.is_some();
    if ui
        .checkbox(&mut aktiv, "90° ab Tangente · Achsmaße in mm")
        .changed()
    {
        *w = aktiv.then(Winkel::default)
    }
    if let Some(e) = w {
        ui.horizontal_wrapped(|ui| {
            for d in ["links", "rechts", "oben", "unten"] {
                ui.selectable_value(&mut e.richtung, d.into(), d);
            }
        });
        zeile(ui, "Achsradius", &mut e.radius);
        zeile(ui, "Gerader Endschenkel", &mut e.schenkel);
    }
}
impl Detail {
    pub fn rechnen(&self, q: &Quelle, a: &mut Bilanz) {
        let v = &self.verbund;
        let err = &mut a.fehler;
        if !matches!(v.land.as_str(), "AT" | "DE") || v.beleg.trim().is_empty() {
            err.insert("Verbund · Land und Beleg mit Ausgabestand ergänzen.".into());
        }
        let daten = zahl(&v.sigma)
            .zip(zahl(&v.fbd))
            .zip(zahl(&v.faktor).zip(zahl(&v.minimum)));
        if daten.is_none() {
            err.insert("Verbund · positive Stahlspannung, Verbundfestigkeit, Faktor und Mindestanker erforderlich.".into());
        }
        for p in &mut a.stab {
            let s = &self.staebe[&p.id];
            let daten = if let Some([sigma, fbd]) = &s.lokal {
                zahl(sigma)
                    .zip(zahl(fbd))
                    .zip(zahl(&v.faktor).zip(zahl(&v.minimum)))
            } else {
                daten
            };
            if daten.is_none() {
                err.insert(format!("{} · Verbunddaten vollständig angeben.", p.id));
            }
            let mut text = String::new();
            if let Some(((sigma, fbd), (alpha, min))) = daten {
                p.grund = p.d as f64 * sigma / (4. * fbd);
                text=format!("{} · Ø {} × {sigma} / (4 × {fbd}) = {:.2} mm · Faktor {alpha} · Minimum {min} mm",p.id,p.d,p.grund);
            }
            for (j, (werte, se)) in [(&s.links, "Anfang"), (&s.rechts, "Ende")]
                .into_iter()
                .enumerate()
            {
                let stoss = if j == 0 {
                    p.links.starts_with("Stoß")
                } else {
                    p.rechts.starts_with("Stoß")
                };
                let label = format!("{} · {se}", p.id);
                let mut plus = 0.;
                if let Some(w) = &s.winkel[j] {
                    if stoss {
                        err.insert(format!("{label} · Stoß und Endbogen am selben Ende."));
                        continue;
                    }
                    match w.bauen(p, j) {
                        Err(e) => {
                            err.insert(format!("{label} · {e}."));
                        }
                        Ok(e) => {
                            let dorn = 2. * e.radius - p.d as f64;
                            if zahl(&v.dorn).is_none_or(|m| dorn < m) {
                                err.insert(format!(
                                    "{label} · Dorn Ø {dorn} mm zu klein oder Mindestwert offen."
                                ));
                            }
                            plus = e.bogen() + e.schenkel;
                            let [l, r, o, u, an, en] = q.plan.cover_mm.map(f64::from);
                            let h = p.d as f64 / 2.;
                            for [x, y, z] in &e.punkte {
                                let [b, t] =
                                    q.schnitt((*x as i32).clamp(0, q.laenge())).map(f64::from);
                                let [ua, ub] = self.rand().unwrap_or_default().map(f64::from);
                                if *x < an + h - ua
                                    || *x > q.laenge() as f64 + ub - en - h
                                    || *y < l + h
                                    || *y > b - r - h
                                    || *z < o + h
                                    || *z > t - u - h
                                {
                                    err.insert(format!(
                                        "{label} · Deckung am Bogen oder Schenkel verletzt."
                                    ));
                                    break;
                                }
                            }
                            let x = e.punkte[0][0];
                            let y = e.punkte.last().unwrap()[0];
                            for (id, m, n) in &q.plan.exclusions_mm {
                                if x.min(y) - h < *n as f64 && x.max(y) + h > *m as f64 {
                                    err.insert(format!("{label} · Bogen im Sperrbereich {id}."));
                                }
                            }
                            let info = if j == 0 { &mut p.links } else { &mut p.rechts };
                            info.push_str(&format!(" · {}", e.text()));
                            p.winkel.push(e);
                        }
                    }
                }
                if stoss {
                    continue;
                }
                if let (Some((_, (alpha, min))), Some(ist), Some(soll)) =
                    (daten, zahl(&werte[0]), zahl(&werte[1]))
                {
                    let muss = (p.grund * alpha).max(min).max(soll);
                    let da = ist + plus;
                    text.push_str(&format!(" · {se} {da:.2} / ≥ {muss:.2} mm"));
                    if da < muss {
                        err.insert(format!("{label} · Verankerung {da:.2} < {muss:.2} mm."));
                    }
                } else {
                    err.insert(format!(
                        "{label} · Verankerung und Verbund vollständig angeben."
                    ));
                }
            }
            p.nachweis = text;
            p.zuschnitt_mm = p.laenge();
            p.gerade_mm = p.gerade();
            p.bogen_mm = p.bogen();
        }
        let mut anteile = vec![(String::new(), None, None); a.stoesse.len()];
        for (i, st) in a.stoesse.iter().enumerate() {
            let label = format!("Stoß {} → {}", st.links, st.rechts);
            let (Some(k), Some(min), Some(fenster), Some(max)) = (
                zahl(&v.stoss),
                zahl(&v.lmin),
                zahl(&v.fenster),
                zahl(&v.anteil).filter(|n| *n <= 100.),
            ) else {
                err.insert(
                    "Stoß · Faktor, Mindestlänge, Suchweite und Anteil bis 100 % angeben.".into(),
                );
                break;
            };
            let mitte = (st.von + st.bis) as f64 / 2.;
            let Some(f) = self.felder.iter().find(|f| {
                f.ids.contains(&st.links)
                    && f.ids.contains(&st.rechts)
                    && f.von.trim().parse::<i32>().is_ok_and(|x| x <= st.von)
                    && f.bis.trim().parse::<i32>().is_ok_and(|x| x >= st.bis)
            }) else {
                err.insert(format!("{label} · beide Stäbe demselben Nachweis über die gesamte Übergreifung zuordnen."));
                continue;
            };
            let mut sum = 0.;
            let mut gestossen = 0.;
            let mut grund: f64 = 0.;
            for p in &a.stab {
                if !f.ids.contains(&p.id) {
                    continue;
                }
                if p.id == st.links || p.id == st.rechts {
                    grund = grund.max(p.grund)
                }
                if p.ab as f64 <= mitte && mitte < (p.ende as f64) {
                    sum += p.flaeche;
                    if a.stoesse.iter().any(|t| {
                        (t.links == p.id || t.rechts == p.id)
                            && ((t.von + t.bis) as f64 / 2. - mitte).abs() <= fenster
                    }) {
                        gestossen += p.flaeche;
                    }
                }
            }
            let soll = (grund * k).max(min).max(st.soll as f64);
            if sum <= 0. {
                err.insert(format!("{label} · keine wirksame Bezugsfläche."));
                continue;
            }
            let rho = 100. * gestossen / sum;
            if rho > max + 1e-9 || ((st.bis - st.von) as f64) < soll {
                err.insert(format!(
                    "{label} · Anteil {rho:.2} % / max {max} % · Länge {} / ≥ {soll:.2} mm.",
                    st.bis - st.von
                ));
            }
            anteile[i].1 = Some(rho);
            anteile[i].2 = Some(soll);
            anteile[i].0 = format!("{} · Mitte {mitte} ± {fenster} mm · {gestossen:.3} / {sum:.3} cm² = {rho:.2} % (max {max} %) · Grundmaß {grund:.2} × {k}, min {min} · erforderlich {soll:.2} mm",f.bezug);
        }
        for (s, text) in a.stoesse.iter_mut().zip(anteile) {
            (s.nachweis, s.anteil_prozent, s.erforderlich_mm) = text
        }
    }
}

fn dist(a: [f64; 3], b: [f64; 3]) -> f64 {
    (a[0] - b[0]).hypot(a[1] - b[1]).hypot(a[2] - b[2])
}
fn segment(p: [f64; 3], a: [f64; 3], b: [f64; 3]) -> f64 {
    let t = ((0..3).map(|i| (p[i] - a[i]) * (b[i] - a[i])).sum::<f64>()
        / dist(a, b).powi(2).max(1e-12))
    .clamp(0., 1.);
    dist(p, std::array::from_fn(|i| a[i] + t * (b[i] - a[i])))
}
// Abstand zu einer festen Kurve ist 1-Lipschitz. Grenzfälle konservativ sperren.
fn trifft(a: [f64; 3], b: [f64; 3], min: f64, f: &impl Fn([f64; 3]) -> f64) -> bool {
    let m = std::array::from_fn(|i| (a[i] + b[i]) / 2.);
    let r = dist(a, b) / 2.;
    let d = f(m);
    if d > min + r {
        return false;
    }
    d < min || r < 0.015 || trifft(a, m, min, f) || trifft(m, b, min, f)
}
impl Feld {
    pub fn enden(&self) -> Vec<(String, i32, Ende)> {
        let Some(l) = &self.laengs else { return vec![] };
        l.bilanz(&self.quelle)
            .stab
            .into_iter()
            .flat_map(|p| p.winkel.into_iter().map(move |e| (p.id.clone(), p.d, e)))
            .collect()
    }
    pub fn bogenkonflikte(&self, v: &Vorgabe, z: &Layout) -> Vec<String> {
        let enden = self.enden();
        let mut fehler = Vec::new();
        for (i, (id, d, e)) in enden.iter().enumerate() {
            let a = e.punkte[0][0];
            let b = e.punkte.last().unwrap()[0];
            for (k, x, y, h) in &self.quelle.structure.longitudinal_mm {
                if k == id {
                    continue;
                }
                let (von, bis) = self.grenzen(k);
                if von >= bis {
                    continue;
                }
                let f = |p: [f64; 3]| {
                    dist(
                        p,
                        [p[0].clamp(von as f64, bis as f64), *x as f64, *y as f64],
                    )
                };
                if e.punkte
                    .windows(2)
                    .any(|s| trifft(s[0], s[1], (d + h) as f64 / 2. + 0.021, &f))
                {
                    fehler.push(format!("Bogen {id} ↔ {k} · Kollision"))
                }
            }
            for (k, h, t) in &enden[..i] {
                let f = |p| {
                    t.punkte
                        .windows(2)
                        .map(|s| segment(p, s[0], s[1]))
                        .fold(f64::INFINITY, f64::min)
                };
                if e.punkte
                    .windows(2)
                    .any(|s| trifft(s[0], s[1], (d + h) as f64 / 2. + 0.042, &f))
                {
                    fehler.push(format!("Bogen {id} ↔ {k} · Bogenkollision"))
                }
            }
            for (&x, &(j, r)) in z
                .stellen
                .range((a.min(b) as i32 - 102)..=(a.max(b) as i32 + 102))
            {
                let (_, _, form) = self.bereich(v, j);
                let Ok(k) = form.kurve(r) else { continue };
                let f = |p: [f64; 3]| (p[0] - x as f64).hypot(k.abstand([p[1], p[2]]));
                if e.punkte
                    .windows(2)
                    .any(|s| trifft(s[0], s[1], (d + form.diameter) as f64 / 2. + 0.021, &f))
                {
                    fehler.push(format!("Bügel · {x} mm · ↔ {id} · Kollision am Endbogen"))
                }
            }
        }
        fehler
    }
}
impl Ende {
    pub fn schnitt(&self, x: i32) -> Vec<[f64; 2]> {
        let mut out = vec![];
        for s in self.punkte.windows(2) {
            let [a, b] = [s[0], s[1]];
            let t = x as f64;
            if (a[0] - b[0]).abs() < 1e-8 {
                if (a[0] - t).abs() < 1e-7 {
                    out.push([a[1], a[2]]);
                    out.push([b[1], b[2]])
                }
            } else if t >= a[0].min(b[0]) && t <= a[0].max(b[0]) {
                let k = (t - a[0]) / (b[0] - a[0]);
                out.push([a[1] + k * (b[1] - a[1]), a[2] + k * (b[2] - a[2])])
            }
        }
        out
    }
}
