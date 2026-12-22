//! PLAN-Abgleich. Lokale Achskoordinaten [Station, rechts, unten] in mm.
//! Der Modellursprung im Schnitt wird explizit am Träger festgelegt.
use crate::{
    bogen::Teil,
    fach::{Feld, Layout, Vorgabe},
    plan::{Koerper, Plan, Pt},
};
use eframe::egui;
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, BTreeSet};
#[path = "koerper.rs"]
mod koerper;

type P = [f64; 3];
type R<T> = Result<T, String>;
fn add(a: P, b: P) -> P {
    std::array::from_fn(|i| a[i] + b[i])
}
fn sub(a: P, b: P) -> P {
    std::array::from_fn(|i| a[i] - b[i])
}
fn mul(a: P, s: f64) -> P {
    a.map(|x| x * s)
}
fn dot(a: P, b: P) -> f64 {
    a[0] * b[0] + a[1] * b[1] + a[2] * b[2]
}
fn norm(a: P) -> f64 {
    dot(a, a).sqrt()
}
fn cross([a, b, c]: P, [x, y, z]: P) -> P {
    [b * z - c * y, c * x - a * z, a * y - b * x]
}
fn mix(a: P, b: P, t: f64) -> P {
    add(a, mul(sub(b, a), t))
}
#[derive(Default, Serialize, Deserialize, PartialEq, Clone, Debug)]
#[serde(default, deny_unknown_fields)]
pub struct Einbau {
    pub x: String,
    pub y: String,
    pub freiraum: String,
    pub innen: BTreeSet<String>,
}
struct Basis {
    a: P,
    s: P,
    x: P,
    y: P,
    u: f64,
    v: f64,
}
impl Basis {
    fn neu(f: &Feld) -> R<Self> {
        let [a, b] = f.welt().map(|p| p.map(f64::from));
        let ab = sub(b, a);
        let s = mul(ab, 1. / norm(ab));
        let rechts = [s[1], -s[0], 0.];
        if norm(rechts) < 1e-10 {
            return Err("Senkrechte Achse ohne Schnittrichtung.".into());
        }
        let x = mul(rechts, 1. / norm(rechts));
        let y = cross(s, x);
        let (x, y) = if let Some(l) = &f.lauf {
            let [_, links, oben] = l.basis();
            (mul(links, -1.), mul(oben, -1.))
        } else {
            (x, y)
        };
        let u = zahl(&f.einbau.x).ok_or("X der PLAN-Achse im Schnitt fehlt.")?;
        let v = zahl(&f.einbau.y).ok_or("Y der PLAN-Achse im Schnitt fehlt.")?;
        Ok(Self { a, s, x, y, u, v })
    }
    fn lokal(&self, p: P) -> P {
        let d = sub(p, self.a);
        [
            dot(d, self.s),
            dot(d, self.x) + self.u,
            dot(d, self.y) + self.v,
        ]
    }
}
fn zahl(s: &str) -> Option<f64> {
    s.trim()
        .replace(',', ".")
        .parse::<f64>()
        .ok()
        .filter(|x| x.is_finite() && x.abs() <= 100000.)
}
#[derive(Clone, Debug, Serialize)]
pub struct Treffer {
    pub stab: String,
    pub objekt: String,
    pub art: String,
    pub von: f64,
    pub bis: f64,
    pub ort: P,
    pub ziel: P,
    pub licht_mm: f64,
    pub reserve_mm: f64,
    pub sperre: bool,
    #[serde(skip)]
    pub kontur: Vec<[P; 2]>,
}
impl Treffer {
    pub fn text(&self) -> String {
        format!(
            "{} · {} ↔ {} · {:.1}–{:.1} mm · licht {:.2} mm · Rechenreserve {:.3} mm{}",
            self.art,
            self.stab,
            self.objekt,
            self.von,
            self.bis,
            self.licht_mm,
            self.reserve_mm,
            if self.sperre { " · gesperrt" } else { "" }
        )
    }
}
#[derive(Clone, Default, Debug, Serialize)]
pub struct Bericht {
    pub bezug: String,
    pub zeilen: Vec<Treffer>,
    pub offen: Vec<String>,
}
impl Bericht {
    pub fn ergaenzen(&self, b: &mut crate::norm::Bericht) {
        for e in &self.offen {
            b.fehler(format!("PLAN · Ausgabe gesperrt · {e}"))
        }
        for t in self.zeilen.iter().filter(|t| t.sperre) {
            b.fehler(format!("PLAN · {}", t.text()))
        }
    }

    pub fn pruefen(&self) -> R<()> {
        if let Some(e) = self.offen.first() {
            return Err(e.clone());
        }
        if let Some(t) = self.zeilen.iter().find(|t| t.sperre) {
            return Err(t.text());
        }
        Ok(())
    }
    pub fn html(&self) -> String {
        use crate::ausgabe::html;
        if self.offen.is_empty() && self.zeilen.is_empty() {
            return String::new();
        }
        let mut s = format!(
            "<h3>PLAN · räumlicher Abgleich</h3><p>{}</p>",
            html(&self.bezug)
        );
        for e in &self.offen {
            s += &format!("<p class='rot'>{}</p>", html(e));
        }
        s+="<table><tr><th>Stab / Teil</th><th>Körper / Öffnung</th><th>Prüfung</th><th>Station [mm]</th><th>Licht [mm]</th><th>Reserve [mm]</th></tr>";
        for t in &self.zeilen {
            s+=&format!("<tr class='{}'><td>{}</td><td>{}</td><td>{}{}</td><td>{:.1}–{:.1}</td><td>{:.2}</td><td>{:.3}</td></tr>",if t.sperre{"rot"}else{""},html(&t.stab),html(&t.objekt),html(&t.art),if t.sperre{" · gesperrt"}else{""},t.von,t.bis,t.licht_mm,t.reserve_mm)
        }
        s+="</table><p>Stahloberfläche zum Volumen · bei Durchdringung 0 mm. Reserve für die geometrische Annäherung. Der Bereich umfasst die erste bis letzte betroffene Station je Stab und Körper.</p>";
        s
    }
}
struct Flaeche {
    a: P,
    n: P,
}
struct Zelle {
    punkte: Vec<P>,
    seiten: Vec<Flaeche>,
    kanten: Vec<[P; 2]>,
    min: P,
    max: P,
    fehler: f64,
}
impl Zelle {
    // Stützebenen der konvexen Hülle, einschließlich schräger Stirnseiten.
    fn neu(b: &Basis, welt: Vec<P>, fehler: f64) -> R<Self> {
        let p = welt.into_iter().map(|x| b.lokal(x)).collect::<Vec<_>>();
        if p.len() < 4 || p.iter().flatten().any(|x| !x.is_finite() || x.abs() > 1e9) {
            return Err("Ungültige Körperpunkte.".into());
        }
        let mut seiten: Vec<Flaeche> = vec![];
        for (i, &a) in p.iter().enumerate() {
            for (j, &b) in p[..i].iter().enumerate() {
                for &c in &p[..j] {
                    let n = cross(sub(b, a), sub(c, a));
                    let len = norm(n);
                    if len < 1e-8 {
                        continue;
                    }
                    let mut n = mul(n, 1. / len);
                    if p.iter().any(|&v| dot(sub(v, a), n) > 1e-6) {
                        n = mul(n, -1.);
                    }
                    if p.iter().all(|&v| dot(sub(v, a), n) <= 1e-6)
                        && !seiten.iter().any(|f| norm(sub(f.n, n)) < 1e-10)
                    {
                        seiten.push(Flaeche { a, n })
                    }
                }
            }
        }
        if seiten.len() < 4 {
            return Err("Körper ohne prüfbares Volumen.".into());
        }
        let mut kanten = vec![];
        for (i, &a) in p.iter().enumerate() {
            for &b in &p[..i] {
                if seiten
                    .iter()
                    .filter(|f| [a, b].iter().all(|&x| dot(f.n, sub(x, f.a)).abs() < 1e-5))
                    .count()
                    >= 2
                {
                    kanten.push([a, b]);
                }
            }
        }
        let min = std::array::from_fn(|i| p.iter().map(|x| x[i]).fold(f64::INFINITY, f64::min));
        let max = std::array::from_fn(|i| p.iter().map(|x| x[i]).fold(f64::NEG_INFINITY, f64::max));
        Ok(Self {
            punkte: p,
            seiten,
            kanten,
            min,
            max,
            fehler,
        })
    }
    fn naechster(&self, p: P) -> P {
        let mut innen = true;
        for f in &self.seiten {
            let d = dot(sub(p, f.a), f.n);
            if d <= 0. {
                continue;
            }
            innen = false;
            let q = sub(p, mul(f.n, d));
            if self.seiten.iter().all(|g| dot(sub(q, g.a), g.n) <= 1e-7) {
                return q;
            }
        }
        if innen {
            return p;
        }
        let mut ziel = self.punkte[0];
        let mut min = norm(sub(p, ziel));
        for &[a, b] in &self.kanten {
            let ab = sub(b, a);
            let q = mix(
                a,
                b,
                (dot(sub(p, a), ab) / dot(ab, ab).max(1e-16)).clamp(0., 1.),
            );
            let d = norm(sub(q, p));
            if d < min {
                min = d;
                ziel = q
            }
        }
        ziel
    }
    fn kontakt(&self, a: P, b: P, r: f64, grenze: f64) -> Option<(f64, P, P, f64, f64)> {
        let d = sub(b, a);
        let unten = std::array::from_fn(|i| {
            (self.min[i] - a[i].max(b[i]))
                .max(a[i].min(b[i]) - self.max[i])
                .max(0.)
        });
        if norm(unten) > grenze {
            return None;
        }
        // Ableitung des quadrierten Abstands zur konvexen Zelle entlang des Segments.
        let mut lo = 0.;
        let mut hi = 1.;
        if norm(sub(a, b)) < 1e-10 {
            hi = 0.
        } else if dot(sub(a, self.naechster(a)), d) >= 0. {
            hi = 0.
        } else if dot(sub(b, self.naechster(b)), d) <= 0. {
            lo = 1.
        }
        for _ in 0..40 {
            if lo == hi {
                break;
            }
            let t = (lo + hi) / 2.;
            let p = mix(a, b, t);
            let q = self.naechster(p);
            if dot(sub(p, q), d) < 0. {
                lo = t
            } else {
                hi = t
            }
        }
        let t = (lo + hi) / 2.;
        let p = mix(a, b, t);
        let q = self.naechster(p);
        let dist = norm(sub(p, q));
        if dist > grenze {
            return None;
        }
        let rand = |mut aussen: f64| {
            if dist > r {
                return p[0];
            }
            let x = mix(a, b, aussen);
            if norm(sub(x, self.naechster(x))) <= r {
                return x[0];
            }
            let mut innen = t;
            for _ in 0..28 {
                let u = (innen + aussen) / 2.;
                let x = mix(a, b, u);
                if norm(sub(x, self.naechster(x))) <= r {
                    innen = u
                } else {
                    aussen = u
                }
            }
            mix(a, b, innen)[0]
        };
        let x = rand(0.);
        let y = rand(1.);
        Some((dist, p, q, x.min(y), x.max(y)))
    }
}
struct Ziel {
    key: String,
    name: String,
    loch: bool,
    zellen: Vec<Zelle>,
}
struct Stab {
    id: String,
    r: f64,
    fehler: f64,
    weg: Vec<P>,
}
fn staebe(f: &Feld, v: &Vorgabe, z: &Layout, offen: &mut Vec<String>) -> R<Vec<Stab>> {
    let mut out = vec![];
    if let Some(detail) = &f.laengs {
        let a = detail.bilanz(&f.quelle);
        if let Some(e) = a.fehler.first() {
            offen.push(format!("PLAN-Abgleich · {e}"))
        }
        for p in a.stab {
            let r = p.d as f64 / 2.;
            out.push(Stab {
                id: p.id.clone(),
                r,
                fehler: 0.,
                weg: vec![
                    [p.von as f64, p.x as f64, p.y as f64],
                    [p.bis as f64, p.x as f64, p.y as f64],
                ],
            });
            for e in p.winkel {
                out.push(Stab {
                    id: format!(
                        "{} · Bogen {}",
                        p.id,
                        if e.seite == 0 { "Anfang" } else { "Ende" }
                    ),
                    r,
                    fehler: 0.021,
                    weg: e.punkte,
                })
            }
        }
    } else {
        offen.push("PLAN-Abgleich · tatsächliche Längsstabenden eingeben.".into())
    }
    for (&s, &(i, rect)) in &z.stellen {
        let (_, lager, form) = f.bereich(v, i);
        let kurve = match form.kurve(rect) {
            Ok(k) => k,
            Err(e) => {
                if offen.len() < 8 {
                    offen.push(format!("Bügel {s} mm · {e}"));
                }
                continue;
            }
        };
        let mut weg = vec![];
        for teil in kurve.teile {
            let n = match teil {
                Teil::Linie(..) => 1,
                Teil::Bogen { r, winkel, .. } => {
                    (winkel.abs() * (r / 0.16).sqrt()).ceil().max(1.) as usize
                }
            };
            let mut parameter: Vec<_> = ((if weg.is_empty() { 0 } else { 1 })..=n)
                .map(|j| j as f64 / n as f64)
                .collect();
            if let Teil::Bogen { start, winkel, .. } = teil {
                // Achsparallele Tangenten liefern die exakten Extrema für die Deckung.
                let q = std::f64::consts::FRAC_PI_2;
                let von = (start.min(start + winkel) / q).ceil() as i32;
                let bis = (start.max(start + winkel) / q).floor() as i32;
                if winkel.abs() > 1e-12 && winkel.abs() <= std::f64::consts::TAU + 1e-8 {
                    parameter.extend(
                        (von..=bis)
                            .map(|i| (i as f64 * q - start) / winkel)
                            .filter(|x| *x > 1e-10 && *x < 1. - 1e-10),
                    );
                    parameter.sort_by(f64::total_cmp);
                    parameter.dedup_by(|a, b| (*a - *b).abs() < 1e-10);
                }
            }
            for t in parameter {
                let [x, y] = teil.pos(t);
                weg.push([s as f64, x, y])
            }
        }
        out.push(Stab {
            id: f.id(s, lager),
            r: form.diameter as f64 / 2.,
            fehler: 0.021,
            weg,
        });
    }
    Ok(out)
}

fn vergleich(s: &Stab, z: &Ziel, innen: bool, min: f64) -> Option<Treffer> {
    let einbau = innen && !z.loch;
    let mut best = None;
    let mut abstand = if einbau { 0. } else { f64::INFINITY };
    let mut von = f64::INFINITY;
    let mut bis = f64::NEG_INFINITY;
    let mut knapp = false;
    for c in &z.zellen {
        let reserve = c.fehler + s.fehler + 0.00001;
        let radius = s.r + reserve + if einbau { 0. } else { min };
        for seg in s.weg.windows(2) {
            let Some((dist, p, q, a, b)) = c.kontakt(seg[0], seg[1], radius, abstand.max(radius))
            else {
                continue;
            };
            if dist <= radius {
                von = von.min(a);
                bis = bis.max(b);
                knapp = true
            }
            if best.is_none() || dist < abstand {
                abstand = dist;
                best = Some((p, q, reserve, c))
            }
        }
    }
    if einbau && !knapp {
        return None;
    }
    let (ort, ziel, reserve_mm, c) = best?;
    if !knapp {
        von = ort[0];
        bis = von
    }
    let licht_mm = (abstand - s.r).max(0.);
    let art = if einbau {
        "Einbau"
    } else if z.loch {
        "Öffnung"
    } else {
        "Fremdkörper"
    };
    Some(Treffer {
        stab: s.id.clone(),
        objekt: z.name.clone(),
        art: art.into(),
        von,
        bis,
        ort,
        ziel,
        licht_mm,
        reserve_mm,
        sperre: knapp && !einbau,
        kontur: c.kanten.clone(),
    })
}
impl Plan {
    pub fn raum(&self, f: &Feld, v: &Vorgabe, z: &Layout) -> Bericht {
        let mut r = Bericht::default();
        if self.koerper.is_empty() {
            return r;
        }
        if let Err(e) = self.berechnen(f, v, z, &mut r) {
            r.offen.push(e)
        }
        r
    }
    fn berechnen(&self, f: &Feld, v: &Vorgabe, z: &Layout, r: &mut Bericht) -> R<()> {
        let basis = Basis::neu(f)?;
        let min=zahl(&f.einbau.freiraum).filter(|x|*x>=0.).ok_or("PLAN · freien Projektabstand in mm vorgeben, einschließlich 0 für reine Berührungsprüfung.")?;
        if !f.einbau.innen.is_empty() && f.kontext.trim().is_empty() {
            r.offen
                .push("Einbauzuordnung und Achsbezug fachlich begründen.".into())
        }
        r.bezug = format!(
            "Achsbezug X {} / Y {} mm · Freiraum {} mm · Einbau {} · {}",
            basis.u,
            basis.v,
            min,
            if f.einbau.innen.is_empty() {
                "keiner".into()
            } else {
                f.einbau
                    .innen
                    .iter()
                    .cloned()
                    .collect::<Vec<_>>()
                    .join(", ")
            },
            f.kontext
        );
        let mut ziele = vec![];
        let mut keys = BTreeSet::new();
        for k in &self.koerper {
            match koerper::lesen(k, &basis, self) {
                Ok(teile) => {
                    for t in teile {
                        if !t.loch && !keys.insert(t.key.clone()) {
                            return Err(format!("Mehrdeutige Zuordnung für {}.", t.key));
                        }
                        ziele.push(t)
                    }
                }
                Err(e) => r.offen.push(format!("{} · {e}", k.bezug)),
            }
        }
        if !f.einbau.innen.is_subset(&keys) {
            r.offen
                .push("Einbaukörper oder Schicht im Quellstand nicht mehr vorhanden.".into())
        }
        let staebe = staebe(f, v, z, &mut r.offen)?;
        let grenze: Vec<_> = ziele
            .iter()
            .map(|t| {
                let mut a = [f64::INFINITY; 3];
                let mut b = [f64::NEG_INFINITY; 3];
                for c in &t.zellen {
                    for j in 0..3 {
                        a[j] = a[j].min(c.min[j] - c.fehler);
                        b[j] = b[j].max(c.max[j] + c.fehler);
                    }
                }
                (a, b)
            })
            .collect();
        let mut benutzt = BTreeSet::new();
        for s in &staebe {
            let mut nahe: BTreeMap<String, Treffer> = BTreeMap::new();
            let mut a = [f64::INFINITY; 3];
            let mut b = [f64::NEG_INFINITY; 3];
            for p in &s.weg {
                for i in 0..3 {
                    a[i] = a[i].min(p[i]);
                    b[i] = b[i].max(p[i]);
                }
            }
            let mut reihenfolge: Vec<_> = grenze
                .iter()
                .enumerate()
                .map(|(i, (l, h))| {
                    (
                        i,
                        norm(std::array::from_fn(|j| {
                            (l[j] - b[j]).max(a[j] - h[j]).max(0.)
                        })),
                    )
                })
                .collect();
            reihenfolge.sort_unstable_by(|a, b| a.1.total_cmp(&b.1));
            for (i, d) in reihenfolge {
                let t = &ziele[i];
                let innen = f.einbau.innen.contains(&t.key);
                let art = if t.loch { "Öffnung" } else { "Fremdkörper" };
                let bisher = if innen && !t.loch {
                    0.
                } else {
                    nahe.get(art).map_or(f64::INFINITY, |t| t.licht_mm)
                };
                if d > bisher.max(min) + s.r + s.fehler + 0.00001 {
                    continue;
                }
                if let Some(hit) = vergleich(s, t, innen, min) {
                    if hit.sperre || hit.art == "Einbau" {
                        if hit.art == "Einbau" {
                            benutzt.insert(t.key.clone());
                        }
                        r.zeilen.push(hit);
                    } else if nahe.get(&hit.art).is_none_or(|a| a.licht_mm > hit.licht_mm) {
                        nahe.insert(hit.art.clone(), hit);
                    }
                }
            }
            r.zeilen.extend(nahe.into_values());
        }
        for id in f.einbau.innen.difference(&benutzt) {
            r.offen.push(format!(
                "Kein Stab berührt die zugeordnete Einbauzone {id}. Achsbezug prüfen."
            ))
        }
        r.zeilen.sort_by(|a, b| {
            b.sperre
                .cmp(&a.sperre)
                .then_with(|| a.licht_mm.total_cmp(&b.licht_mm))
                .then_with(|| a.von.total_cmp(&b.von))
        });
        Ok(())
    }
    pub fn abgleich(&self, f: &Feld) -> R<Bericht> {
        if self.koerper.is_empty() {
            return Ok(Bericht::default());
        }
        let r = self.raum(f, &f.entwurf, &f.layout(&f.entwurf)?);
        r.pruefen()?;
        Ok(r)
    }
}
pub fn dialog(ui: &mut egui::Ui, p: &Plan, f: &mut Feld) {
    let e = &mut f.einbau;
    ui.label("Blick vom Achsanfang zum Ende. X nach rechts, Y nach unten, ab linker oberer Ecke in mm. Der Achspunkt bleibt bei Profilwechseln auf denselben lokalen Koordinaten.");
    crate::laengs::zeile(ui, "PLAN-Achse X", &mut e.x);
    crate::laengs::zeile(ui, "PLAN-Achse Y", &mut e.y);
    let [b, h] = f.quelle.plan.section_mm;
    if b > 0
        && h > 0
        && ui
            .button("Achse in die Rechteckmitte legen")
            .on_hover_text(
                "Halbe Breite und Höhe am Achsanfang einsetzen. Einbaulage fachlich prüfen.",
            )
            .clicked()
    {
        e.x = (b as f64 / 2.).to_string();
        e.y = (h as f64 / 2.).to_string();
    }
    if p.koerper.is_empty() {
        ui.small("Keine PLAN-Sonderkörper für den räumlichen Konflikttest. Die Achse bestimmt die Lage im gemeinsamen Bild.");
        return;
    }
    crate::laengs::zeile(ui, "Freiraum [mm] ≥ 0", &mut e.freiraum);
    ui.label("Nur vorgesehene Einbaukörper markieren. Andere Volumen und sämtliche wirksamen Öffnungen bleiben gesperrt. 0 mm prüft auf Berührung. Die Einbauzuordnung prüft keine vollständige Einbettung.");
    crate::laengs::zeile(ui, "Einbaubezug / Beleg", &mut f.kontext);
    for k in &p.koerper {
        ui.collapsing(&k.info, |ui| {
            for zeile in k.beschreibung() {
                ui.label(zeile);
            }
            let mut wahl = |id: String| {
                let mut aktiv = e.innen.contains(&id);
                if ui.checkbox(&mut aktiv, format!("Einbau · {id}")).changed() {
                    if aktiv {
                        e.innen.insert(id);
                    } else {
                        e.innen.remove(&id);
                    }
                }
            };
            if k.wand.is_some() {
                wahl(k.bezug.clone())
            } else if let Some(s) = k.daten["typ"]["schichten"].as_array() {
                for i in 0..s.len() {
                    wahl(format!("{} · Schicht {i}", k.bezug));
                }
            }
            ui.collapsing("Originaldaten aus PLAN", |ui| {
                ui.label(k.daten.to_string());
            });
        });
    }
    if !e.innen.is_empty() {
        ui.label(format!(
            "Einbau in {}",
            e.innen.iter().cloned().collect::<Vec<_>>().join(", ")
        ));
        if ui.button("Einbauzuordnung löschen").clicked() {
            e.innen.clear()
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{
        ausgabe, entwurf,
        plan::{Loch, Wand},
    };
    use serde_json::json;
    #[test]
    fn geneigter_traeger_und_oeffnungen() {
        let (mut p, mut stand) =
            entwurf::lokal(std::path::Path::new("beispiele/Laengsbewehrung.json"))
                .unwrap()
                .unwrap();
        let f = stand.fach.feld.as_mut().unwrap();
        let detail = f.laengs.as_mut().unwrap();
        detail.bestaetigung = detail.hash(&f.quelle);
        f.einbau = Einbau {
            x: "150".into(),
            y: "0".into(),
            freiraum: "0".into(),
            innen: BTreeSet::from(["D · Schicht 0".into(), "D · Schicht 1".into()]),
        };
        f.kontext = "Test · Einbauzone".into();
        let datei = std::env::temp_dir().join(format!("REBAR-Abstand-{}.json", std::process::id()));
        entwurf::speichern(&datei, &p, &stand).unwrap();
        let (_, mut neu) = entwurf::lokal(&datei).unwrap().unwrap();
        std::fs::remove_file(datei).unwrap();
        assert_eq!(neu, stand);
        p.hoehen = vec![Default::default()];
        p.hoehen[0].ffb_mm = Some(0);
        let ring = |x: f64, y: f64, w: f64, h: f64| json!([{"x":x,"y":y},{"x":x+w,"y":y},{"x":x+w,"y":y+h},{"x":x,"y":y+h}]);
        p.koerper.push(Koerper{bezug:"D".into(),wand:None,token:Some("D".into()),ebene:0,info:String::new(),
 daten:json!({"kontur":ring(-0.2,-0.5,1.3,1.),"unterkante":-0.2,"typ":{"schichten":[{"dicke":0.3},{"dicke":0.02}]},
 "gefaelle":[{"schicht":1,"richtung":{"x":1,"y":0},"tiefpunkt":{"x":-0.2,"y":0},"neigung":0.01}],
 "raender":[{"kante":0,"schicht":0,"art":{"art":"ruecksprung","abstand":0.02}}],
 "oeffnungen":[{"id":7,"name":"Durchbruch","kontur":ring(0.13,0.08,0.03,0.02),"schichten":[0]}]})});
        let f = neu.fach.feld.as_ref().unwrap();
        let check = |p: &Plan, f: &Feld| p.raum(f, &f.entwurf, &f.layout(&f.entwurf).unwrap());
        let r = check(&p, f);
        assert!(r.offen.is_empty(), "{:?}", r.offen);
        assert!(r.zeilen.iter().any(|t| t.stab == "L1 · Bogen Anfang"
            && t.sperre
            && t.objekt.contains("Durchbruch")
            && t.licht_mm == 0.));
        assert!(ausgabe::dokument(&p, &neu, false, false).is_err());
        p.koerper[0].daten["oeffnungen"][0]["schichten"] = json!([1]);
        let r = check(&p, f);
        r.pruefen().unwrap();
        let csv = ausgabe::dokument(&p, &neu, false, true).unwrap();
        assert!(csv.contains("PLAN-Abstand") && csv.lines().all(|l| l.split(';').count() == 61));
        assert!(ausgabe::dokument(&p, &neu, false, false)
            .unwrap()
            .contains("Durchbruch"));
        let mut geaendert = f.clone();
        geaendert.einbau.innen.clear();
        assert!(check(&p, &geaendert)
            .zeilen
            .iter()
            .any(|t| t.art == "Fremdkörper" && t.sperre));
        p.koerper.push(Koerper{bezug:"W".into(),token:Some("W".into()),info:String::new(),ebene:0,
 wand:Some(Wand{a:Pt{x:2.,y:-1.},b:Pt{x:2.,y:1.},dicke:0.1,hoehe:3.,loecher:vec![Loch{token:"F".into(),id:8,a:Pt{x:2.,y:0.},b:Pt{x:2.,y:0.2},sill:Some(1.2),hoehe:0.5}]}),
 daten:json!({"bow":0.01,"lean":0.01,"end_depth":0.15,"end_height":2.9,"openings":{"8":{"start":0.02,"end":0.01}}})});
        let f = neu.fach.feld.as_mut().unwrap();
        f.einbau.innen.insert("W".into());
        let r = check(&p, f);
        assert!(r.zeilen.iter().any(|t| t.objekt == "Wand W · Öffnung F"
            && t.stab == "L1"
            && t.sperre
            && t.bis > t.von));
        p.koerper[1].daten["head"] = json!({"roof":"R"});
        assert!(check(&p, f).offen.iter().any(|s| s.contains("Wandkopf")));
    }
    #[test]
    fn messung_zwischen_stationen() {
        let b = Basis {
            a: [0.; 3],
            s: [1., 0., 0.],
            x: [0., 1., 0.],
            y: [0., 0., 1.],
            u: 0.,
            v: 0.,
        };
        let mut p = vec![];
        for x in [198., 202.] {
            for y in [12., 24.] {
                for z in [0., 100.] {
                    p.push([x, y, z]);
                }
            }
        }
        let ziel = Ziel {
            key: "K".into(),
            name: "K".into(),
            loch: false,
            zellen: vec![Zelle::neu(&b, p, 0.).unwrap()],
        };
        let s = Stab {
            id: "L".into(),
            r: 5.,
            fehler: 0.,
            weg: vec![[0., 0., 50.], [400., 0., 50.]],
        };
        let t = vergleich(&s, &ziel, false, 6.).unwrap();
        assert!(!t.sperre);
        assert!((t.licht_mm - 7.).abs() < 1e-6);
        let t = vergleich(&s, &ziel, false, 8.).unwrap();
        assert!(t.sperre);
        assert!((t.von - 193.).abs() < 0.001 && (t.bis - 207.).abs() < 0.001);
    }
}

#[derive(Default, Serialize)]
pub struct Deckung {
    pub werte: Vec<String>,
    pub offen: Vec<String>,
    pub fehler: Vec<String>,
}
fn loch(text: &str, grenze: P) -> R<Vec<(Ziel, f64)>> {
    let basis = Basis {
        a: [0.; 3],
        s: [1., 0., 0.],
        x: [0., 1., 0.],
        y: [0., 0., 1.],
        u: 0.,
        v: 0.,
    };
    let mut ids = BTreeSet::new();
    let mut out = vec![];
    for row in text.lines().filter(|s| !s.trim().is_empty()) {
        let mut t = row.split_whitespace();
        let id = t.next().unwrap();
        let v = t
            .map(|s| zahl(s).ok_or("Ungültiges Maß der Aussparung."))
            .collect::<Result<Vec<_>, _>>()?;
        if v.len() != 7
            || !ids.insert(id)
            || v[6] <= 0.
            || (0..3).any(|i| v[2 * i] < 0. || v[2 * i] >= v[2 * i + 1] || v[2 * i + 1] > grenze[i])
        {
            return Err(format!("Aussparung {id} · eindeutige ID, sechs aufsteigende Bereichsgrenzen im Träger und positive Deckung erforderlich."));
        }
        let mut ecken = vec![];
        for &x in &v[..2] {
            for &y in &v[2..4] {
                for &z in &v[4..6] {
                    ecken.push([x, y, z]);
                }
            }
        }
        out.push((
            Ziel {
                key: id.into(),
                name: format!("Aussparung {id}"),
                loch: true,
                zellen: vec![Zelle::neu(&basis, ecken, 0.)?],
            },
            v[6],
        ));
    }
    Ok(out)
}
impl Feld {
    pub fn oeffnungen(&self) -> Vec<(String, [f64; 7])> {
        self.aussparungen
            .lines()
            .filter_map(|line| {
                let mut w = line.split_whitespace();
                Some((
                    w.next()?.into(),
                    w.map(zahl).collect::<Option<Vec<_>>>()?.try_into().ok()?,
                ))
            })
            .collect()
    }
    pub(crate) fn deckungsseiten(
        &self,
        v: &Vorgabe,
        z: &Layout,
    ) -> R<crate::betondeckung::Geometrie> {
        let t = &self.quelle.plan;
        if !t.sections_mm.is_empty() {
            return Err(
                "Deckungsnachweis setzt einen konstanten Rechteckquerschnitt voraus.".into(),
            );
        }
        let [a, e] = self.welt().map(|p| p.map(f64::from));
        let len = norm(sub(e, a));
        let [w, h] = t.section_mm.map(f64::from);
        let [ua, ub] = self.ueberstand().map(f64::from);
        let mut offen = Vec::new();
        let stahl = staebe(self, v, z, &mut offen)?;
        if let Some(s) = offen.first() {
            return Err(format!("Deckung · {s}"));
        }
        if z.stellen.is_empty() || self.laengs.is_none() {
            return Err(
                "Längsstäbe und Bügel für den Deckungsnachweis vollständig anlegen.".into(),
            );
        }
        // Die Reihenfolge ist reproduzierbar. Pro Stabart und Durchmesser
        // gilt an jeder Seite der kleinste Abstand im gesamten Bauteil.
        let mut gruppen = BTreeMap::<(bool, u32), ([f64; 6], [f64; 4])>::new();
        for s in &stahl {
            let laengs =
                s.fehler == 0. || s.weg.windows(2).any(|p| (p[0][0] - p[1][0]).abs() > 1e-8);
            let d = (2. * s.r).round() as u32;
            if (2. * s.r - d as f64).abs() > 1e-7 {
                return Err("Ungültiger Stabdurchmesser in der Deckungsprüfung.".into());
            }
            let (min, achsen) = gruppen
                .entry((laengs, d))
                .or_insert(([f64::INFINITY; 6], [f64::INFINITY; 4]));
            let axial = if s.fehler == 0. { 0. } else { s.r };
            for &[x, y, k] in &s.weg {
                for (i, abstand) in [
                    y - s.r,
                    w - y - s.r,
                    k - s.r,
                    h - k - s.r,
                    x + ua - axial,
                    len + ub - x - axial,
                ]
                .into_iter()
                .enumerate()
                {
                    min[i] = min[i].min(abstand);
                    if i < 4 && s.fehler == 0. {
                        achsen[i] = achsen[i].min(abstand + s.r);
                    }
                }
            }
        }
        if !gruppen.keys().any(|k| k.0) {
            return Err("Für die Deckung fehlt die tatsächliche Längsbewehrung.".into());
        }
        let mut geo = crate::betondeckung::Geometrie::default();
        for (i, name) in ["Links", "Rechts", "Oben", "Unten", "Anfang A", "Ende B"]
            .iter()
            .enumerate()
        {
            let row = gruppen
                .iter()
                .map(|(&(_, d), (abstand, achsen))| {
                    (
                        d as f64,
                        abstand[i],
                        achsen.get(i).copied().filter(|x| x.is_finite()),
                    )
                })
                .collect::<Vec<_>>();
            geo.zufuegen(name, &row)?;
        }
        Ok(geo)
    }

    pub fn deckung(&self, v: &Vorgabe, z: &Layout) -> Deckung {
        let mut b = Deckung::default();
        let t = &self.quelle.plan;
        if !t.sections_mm.is_empty() {
            let msg = "Vollständige Einbettungsprüfung nur bei konstantem Rechteckquerschnitt."
                .to_string();
            if !self.aussparungen.trim().is_empty() || self.lauf.is_some() {
                b.fehler.push(msg)
            } else {
                b.offen.push(msg)
            }
            return b;
        }
        let [a, e] = self.welt().map(|p| p.map(f64::from));
        let len = norm(sub(e, a));
        let [w, h] = t.section_mm.map(f64::from);
        let loecher = match loch(&self.aussparungen, [len, w, h]) {
            Ok(l) => l,
            Err(e) => {
                b.fehler.push(e);
                return b;
            }
        };
        for (id, [a, e, x, y, o, u, min]) in self.oeffnungen() {
            b.werte.push(format!(
                "Aussparung {id} · {a}–{e} mm · X {x}–{y} · Y {o}–{u} · Soll {min} mm"
            ))
        }
        let mut fehlt = vec![];
        let staebe = match staebe(self, v, z, &mut fehlt) {
            Ok(s) => s,
            Err(e) => {
                b.fehler.push(e);
                return b;
            }
        };
        if self.lauf.is_some() || !loecher.is_empty() {
            if t.cover_mm.contains(&0) {
                b.fehler.push(
                    "Einbettung · positive Projektdeckung an allen sechs Flächen angeben.".into(),
                )
            }
            if self.laengs.is_none() {
                b.fehler
                    .push("Einbettung · tatsächliche Längsstabenden fehlen.".into())
            }
            if let Some(e) = self.schlussfehler(v, z) {
                b.fehler.push(e)
            }
        } else if self.laengs.is_none() {
            b.offen
                .push("Einbettung nur für geometrisch definierte Bügel geprüft.".into())
        }
        if self.lauf.is_some() || !loecher.is_empty() {
            b.fehler.extend(fehlt)
        } else {
            b.offen.extend(fehlt)
        }
        let [ua, ub] = self.ueberstand().map(f64::from);
        if ua + ub > 0. {
            b.werte.push(format!(
                "Lokaler Betonüberstand vor A {} mm und nach B {} mm · nicht aus PLAN",
                ua, ub
            ));
        }
        let mut kritisch = [const { (f64::INFINITY, String::new(), 0.) }; 6];
        let mut nah: BTreeMap<String, Treffer> = BTreeMap::new();
        for s in &staebe {
            // Gerade Längsstäbe haben ebene Stirnflächen. Für gekrümmte Enden wird die Rohrhülle benutzt.
            let axial = if s.fehler == 0. { 0. } else { s.r };
            for &[x, y, z] in &s.weg {
                for (i, d) in [
                    y - s.r,
                    w - y - s.r,
                    z - s.r,
                    h - z - s.r,
                    x + ua - axial,
                    len + ub - x - axial,
                ]
                .into_iter()
                .enumerate()
                {
                    if d < kritisch[i].0 {
                        kritisch[i] = (d, s.id.clone(), x)
                    }
                }
            }
            for (ziel, min) in &loecher {
                if let Some(hit) = vergleich(s, ziel, false, *min) {
                    if hit.sperre {
                        b.fehler.push(format!("{} · Soll {min} mm", hit.text()))
                    }
                    if nah.get(&ziel.key).is_none_or(|a| a.licht_mm > hit.licht_mm) {
                        nah.insert(ziel.key.clone(), hit);
                    }
                }
            }
        }
        for (i, (ist, id, x)) in kritisch.into_iter().enumerate() {
            if !ist.is_finite() {
                continue;
            }
            let name = ["links", "rechts", "oben", "unten", "Anfang", "Ende"][i];
            let soll = t.cover_mm[i];
            let text = format!(
                "Deckung {name} · {id} bei {} mm · Ist {} / Soll {soll} mm",
                crate::schnittkraft::dez(x),
                crate::schnittkraft::dez(ist)
            );
            if ist + 1e-6 < soll as f64 {
                b.fehler.push(text)
            } else {
                b.werte.push(text)
            }
        }
        for (ziel, min) in &loecher {
            if let Some(hit) = nah.get(&ziel.key) {
                b.werte.push(format!("{} · Soll {min} mm", hit.text()))
            }
        }
        b
    }
}

pub(crate) fn bild(f: &Feld, b: &mut crate::bild::Bild) -> R<()> {
    use crate::{bild::Lage, Bereich};
    let id = &f.quelle.plan.member_id;
    let basis = Basis::neu(f)?;
    let global = |[s, x, y]: P| {
        mul(
            add(
                add(add(basis.a, mul(basis.s, s)), mul(basis.x, x - basis.u)),
                mul(basis.y, y - basis.v),
            ),
            0.001,
        )
    };
    let z = f.layout(&f.eingabe)?;
    let mut offen = Vec::new();
    let staebe = staebe(f, &f.eingabe, &z, &mut offen)?;
    for s in staebe {
        let gleich = s.weg.windows(2).all(|x| (x[0][0] - x[1][0]).abs() < 1e-8);
        b.stab(
            id,
            Bereich::Traeger,
            s.id,
            if gleich { Lage::Buegel } else { Lage::Laengs },
            2. * s.r,
            s.weg.into_iter().map(global).collect(),
        );
    }
    for e in offen.iter().chain(&z.konflikte).take(4) {
        b.problem(id, e)
    }
    Ok(())
}
