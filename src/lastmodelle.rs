//! Charakteristische Lasten der ersten EN-1991-Generation, Eingabe und Prüfrechnung.
use crate::{
    bilanz::Rolle,
    fem::{norm, Netz, Punkt},
    plan::Plan,
    polygon::{dot, ringe, Rand},
    system::{hash, kreuz, minus, Körper, Last, System, R},
};
use eframe::egui::*;
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;
pub(crate) mod wetter;
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Modell {
    pub land: String,
    pub ausgabe: String,
    pub fundstelle: String,
    pub ursprung: String,
    pub breite: f64,
    pub ansatz: Ansatz,
    pub zonen: Vec<Zone>,
    pub stand: String,
}
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, Default)]
#[serde(deny_unknown_fields)]
pub enum Ansatz {
    #[default]
    Offen,
    Schichten {
        lagen: Vec<Schicht>,
        tragend: bool,
    },
    Nutzung {
        kategorie: String,
        stellung: String,
        q: f64,
        ort: Option<Punkt>,
    },
    Schnee(Schnee),
    Wind(Wind),
}
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, Default)]
#[serde(deny_unknown_fields)]
pub struct Schicht {
    pub name: String,
    pub dicke: f64,
    pub wichte: f64,
}
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, Default)]
#[serde(deny_unknown_fields)]
pub struct Schnee {
    pub ort: String,
    pub hoehe: Option<f64>,
    pub zone: String,
    pub sk: f64,
    pub ce: f64,
    pub ct: f64,
    pub dach: String,
    pub neigung: f64,
    pub kleinste_seite: f64,
    pub halt: bool,
    pub mu: Option<f64>,
    pub stellung: String,
}
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, Default)]
#[serde(deny_unknown_fields)]
pub struct Wind {
    pub ort: String,
    pub richtung: String,
    pub gelaende: String,
    pub ze: f64,
    pub zi: f64,
    pub qp: [f64; 2],
    pub profil: Option<Profil>,
    pub cpe: Option<f64>,
    pub cpi: Option<f64>,
    pub aussen: Punkt,
}
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, Default)]
#[serde(deny_unknown_fields)]
pub struct Profil {
    pub vb0: f64,
    pub cdir: f64,
    pub cseason: f64,
    pub rho: f64,
    pub co: f64,
    pub ki: f64,
    pub kr: f64,
    pub z0: f64,
    pub zmin: f64,
}
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, Default)]
#[serde(deny_unknown_fields)]
pub struct Verwehung {
    pub h: f64,
    pub gamma: f64,
    pub sprung: bool,
    pub b1: f64,
    pub b2: f64,
    pub gleiten: Option<f64>,
    pub alpin: bool,
    pub vordach: bool,
    pub von_hinten: bool,
}
impl Verwehung {
    pub(crate) fn kennwerte(&self, sk: f64) -> R<(f64, f64)> {
        if !positiv(self.h) || !positiv(self.gamma) || self.h < 0.5 {
            return Err("Verwehung · h ab 0,5 m und Schneewichte angeben".into());
        }
        let grenze = self.gamma * self.h / sk;
        let mu = if self.sprung {
            if self.h <= 0.5
                || !positiv(self.b1)
                || !positiv(self.b2)
                || self.vordach && self.b2 > 3.
            {
                return Err("Höhensprung über 0,5 m, b1, b2 und Vordachbedingungen prüfen".into());
            }
            let gleiten = self
                .gleiten
                .filter(|v| v.is_finite() && *v >= 0.)
                .ok_or("μs aus Gleitanteil ergänzen")?;
            let mut max: f64 = if self.vordach { 2. } else { 2.4 };
            if self.alpin && sk >= 3. {
                max = max.min((6.45 / sk.powf(0.9)).max(1.2));
            }
            (((self.b1 + self.b2) / (2. * self.h)).min(grenze) + gleiten).clamp(0.8, max)
        } else {
            grenze.clamp(0.8, 2.)
        };
        Ok((mu, (2. * self.h).clamp(5., 15.)))
    }
}
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, Default)]
#[serde(deny_unknown_fields)]
pub struct Zone {
    pub drift: Option<Verwehung>,
    pub name: String,
    pub von: [f64; 2],
    pub bis: [f64; 2],
    pub werte: [Option<f64>; 2],
    pub entlang_y: bool,
}
fn positiv(x: f64) -> bool {
    x.is_finite() && x > 0.
}
fn text(x: &str) -> bool {
    !x.trim().is_empty()
}
impl Schnee {
    pub(crate) fn boden(&self, land: &str) -> R<f64> {
        let h = self.hoehe.ok_or("Geländehöhe fehlt")?;
        if !text(&self.ort) || !h.is_finite() {
            return Err("Standort und Geländehöhe prüfen".into());
        }
        if self.zone.is_empty() {
            if positiv(self.sk) {
                return Ok(self.sk);
            }
            return Err("Örtliches sk mit Fundstelle erforderlich".into());
        }
        if land != "DE" || !(0.0..=1500.).contains(&h) {
            return Err("Zonenformeln nur DE bis 1500 m · örtlichen Wert eintragen".into());
        }
        // DIN EN 1991-1-3/NA:2019-04, NA.1–3 und Bild NA.2.
        let (a, b, sockel) = match self.zone.as_str() {
            "1" | "1a" => (0.19, 0.91, 0.65),
            "2" | "2a" => (0.25, 1.91, 0.85),
            "3" => (0.31, 2.91, 1.10),
            _ => return Err("Unbekannte Schneezone".into()),
        };
        Ok((a + b * ((h + 140.) / 760.).powi(2)).max(sockel)
            * if self.zone.ends_with('a') { 1.25 } else { 1. })
    }
    pub(crate) fn form(&self, land: &str, alpha: f64) -> R<f64> {
        if !text(&self.stellung)
            || !["Flach", "Pult", "Sattel", "Sonderform"].contains(&self.dach.as_str())
            || !(0.0..90.).contains(&alpha)
            || self.dach == "Flach" && alpha > 0.01
        {
            return Err("Dachart, Neigung und Laststellung prüfen".into());
        }
        if let Some(mu) = self.mu {
            if mu.is_finite() && mu >= 0. {
                return Ok(mu);
            }
            return Err("μ darf nicht negativ sein".into());
        }
        if land != "DE" || self.dach == "Sonderform" || !positiv(self.kleinste_seite) {
            return Err("Dachbreite oder projektspezifisches μ fehlt".into());
        }
        // NA.1, NA.5, EN 1991-1-3 5.3.2/3. Ein Dachfeld je Empfänger.
        let mut mu = if alpha <= 30. {
            (0.8 + (self.kleinste_seite - 50.).max(0.) / 1000.).min(1.)
        } else {
            0.8 * ((60. - alpha) / 30.).max(0.)
        };
        if self.halt {
            mu = mu.max(0.8);
        }
        Ok(mu)
    }
}
impl Profil {
    pub(crate) fn druck(&self, z: f64) -> R<f64> {
        if ![
            self.vb0,
            self.cdir,
            self.cseason,
            self.rho,
            self.co,
            self.ki,
            self.kr,
            self.z0,
            self.zmin,
            z,
        ]
        .into_iter()
        .all(positiv)
            || self.zmin <= self.z0
            || z.max(self.zmin) > 200.
        {
            return Err(
                "Windprofil · positive Werte, z0 < zmin und Höhen bis 200 m erforderlich".into(),
            );
        }
        let ln = (z.max(self.zmin) / self.z0).ln();
        let vm = self.vb0 * self.cdir * self.cseason * self.kr * ln * self.co;
        Ok((1. + 7. * self.ki / (self.co * ln)) * self.rho * vm * vm / 2000.)
    }
}
struct Geometrie {
    normale: Punkt,
    achsen: [Punkt; 3],
    min: [f64; 2],
    max: [f64; 2],
    laenge: f64,
    rand: Option<Rand>,
}
impl Geometrie {
    fn neu(t: &Körper) -> R<Self> {
        if t.rolle != Rolle::Tragend || t.bogen.is_some() {
            return Err("Geraden tragenden Stab oder ebene tragende Fläche wählen".into());
        }
        if t.flaeche {
            let r = Rand::neu(&ringe(t)?, &[], &[])?;
            let achsen = r.achsen;
            let grenze = |i: usize, sign: f64| {
                sign * r
                    .punkte
                    .iter()
                    .map(|&p| sign * dot(achsen[i], p))
                    .fold(f64::NEG_INFINITY, f64::max)
            };
            Ok(Self {
                normale: achsen[2],
                achsen,
                min: [grenze(0, -1.), grenze(1, -1.)],
                max: [grenze(0, 1.), grenze(1, 1.)],
                laenge: r.netto,
                rand: Some(r),
            })
        } else {
            let [a, b] = t.punkte.ok_or("Stabachse fehlt")?;
            let d = minus(b, a);
            let laenge = norm(d);
            if !positiv(laenge) {
                return Err("Stablänge fehlt".into());
            }
            let mut achsen = [[0.; 3]; 3];
            achsen[0] = d.map(|v| v / laenge);
            Ok(Self {
                normale: [0.; 3],
                achsen,
                min: [0.; 2],
                max: [0.; 2],
                laenge,
                rand: None,
            })
        }
    }
    fn xy(&self, p: Punkt) -> [f64; 2] {
        std::array::from_fn(|i| dot(p, self.achsen[i]) - self.min[i])
    }
    fn dimension(&self) -> [f64; 2] {
        std::array::from_fn(|i| self.max[i] - self.min[i])
    }
}
#[derive(Serialize, Debug)]
pub struct Ergebnis {
    pub rechenweg: String,
    pub bezug: f64,
    pub richtung: Punkt,
    pub grundwert: f64,
    pub zonen: Vec<[f64; 2]>,
    pub grenzen: Vec<Zone>,
    pub netto: Vec<f64>,
    pub summe_kn: Punkt,
}
impl Ergebnis {
    fn v(&self) -> Punkt {
        self.richtung.map(|x| x * self.grundwert)
    }
}
impl Modell {
    fn berechnen(&self, t: &Körper) -> R<Ergebnis> {
        let g = Geometrie::neu(t)?;
        let de = self.land == "DE";
        let teil = match self.ansatz {
            Ansatz::Schnee(_) => "1991-1-3",
            Ansatz::Wind(_) => "1991-1-4",
            _ => "1991-1-1",
        };
        if (!de && self.land != "AT")
            || !self.ausgabe.contains(teil)
            || !self.ausgabe.contains(if de { "DIN" } else { "ÖNORM" })
            || self.ausgabe.contains(if de { "ÖNORM" } else { "DIN" })
            || !self.ausgabe.contains(if de { "/NA:" } else { "ÖNORM B " })
            || !self.ausgabe.split(':').skip(1).any(|s| {
                s.trim()
                    .get(..4)
                    .and_then(|v| v.parse::<u16>().ok())
                    .is_some_and(|y| (1990..=2026).contains(&y))
            })
            || !text(&self.fundstelle)
            || !text(&self.ursprung)
        {
            return Err(format!("Land, Ausgabe {teil} mit nationalem Anhang, Abschnitt und eindeutige Lastquelle angeben"));
        }
        let punkt = matches!(self.ansatz, Ansatz::Nutzung { ort: Some(_), .. });
        if !self.zonen.is_empty()
            && (!t.flaeche || punkt || matches!(self.ansatz, Ansatz::Schichten { .. }))
        {
            return Err(
                "Teilzonen nur bei verteilter Nutzung, Schnee oder Wind auf Schalen".into(),
            );
        }
        let breite = if t.flaeche || punkt {
            1.
        } else if positiv(self.breite) {
            self.breite
        } else {
            return Err("Einzugsbreite am Stab fehlt".into());
        };
        let mut richtung = [0., 0., -breite];
        let (basis, steigung, offset, weg) = match &self.ansatz {
            Ansatz::Offen => return Err("Einwirkung wählen".into()),
            Ansatz::Schichten { lagen, .. } => {
                if lagen.is_empty()
                    || lagen
                        .iter()
                        .any(|a| !text(&a.name) || !positiv(a.dicke) || !positiv(a.wichte))
                {
                    return Err("Jede Schicht braucht Name, Dicke und Wichte".into());
                }
                let q = lagen.iter().map(|s| s.dicke * s.wichte).sum::<f64>();
                (
                    q,
                    1.,
                    0.,
                    format!("Σ d × γ = {q:.5} kN/m² auf tatsächlicher Fläche"),
                )
            }
            Ansatz::Nutzung {
                kategorie,
                stellung,
                q,
                ort,
            } => {
                if !text(kategorie)
                    || !text(stellung)
                    || !positiv(*q)
                    || ort.is_some_and(|p| p.iter().any(|x| !x.is_finite()))
                {
                    return Err("Nutzungskategorie, Laststellung, Last und Angriff prüfen".into());
                }
                if !punkt {
                    richtung[2] *= if t.flaeche {
                        g.normale[2].abs()
                    } else {
                        (1. - g.achsen[0][2].powi(2)).max(0.).sqrt()
                    };
                }
                (
                    *q,
                    1.,
                    0.,
                    format!(
                        "{kategorie} · {stellung} · {q} {}",
                        if punkt { "kN" } else { "kN/m² Grundriss" }
                    ),
                )
            }
            Ansatz::Schnee(s) => {
                if !positiv(s.ct) || !positiv(s.ce) {
                    return Err("Ce und Ct fehlen".into());
                }
                if de
                    && (!s.zone.is_empty() || s.mu.is_none())
                    && (!self.ausgabe.contains("1991-1-3/NA:2019-04") || s.ce != 1.)
                {
                    return Err(
                        "DE-Automatik erfordert DIN EN 1991-1-3/NA:2019-04 und Ce = 1".into(),
                    );
                }
                let sk = s.boden(&self.land)?;
                let alpha = if t.flaeche {
                    g.normale[2].abs().min(1.).acos().to_degrees()
                } else {
                    s.neigung
                };
                let mu = s.form(&self.land, alpha)?;
                if de && s.halt && mu < 0.8 {
                    return Err("Abrutschen behindert · μ und örtliche Mindestwerte prüfen".into());
                }
                richtung[2] *= if t.flaeche {
                    g.normale[2].abs()
                } else {
                    (1. - g.achsen[0][2].powi(2)).max(0.).sqrt()
                };
                let k = sk * s.ce * s.ct;
                (mu,k,0.,format!("α {alpha:.3}° · sk {sk:.5} × Ce {} × Ct {} × μ {mu:.5} = {:.5} kN/m² Grundriss",s.ce,s.ct,k*mu))
            }
            Ansatz::Wind(w) => {
                if !text(&w.ort)
                    || !text(&w.richtung)
                    || !text(&w.gelaende)
                    || !positiv(w.ze)
                    || !positiv(w.zi)
                {
                    return Err("Windstandort, Richtung, Gelände und Bezugshöhen fehlen".into());
                }
                let [e, i] = if let Some(p) = &w.profil {
                    [p.druck(w.ze)?, p.druck(w.zi)?]
                } else {
                    w.qp
                };
                let pe = w.cpe.ok_or("cpe fehlt")?;
                let pi = w.cpi.ok_or("cpi fehlt")?;
                if !positiv(e)
                    || !positiv(i)
                    || (norm(w.aussen) - 1.).abs() > 1e-6
                    || if t.flaeche {
                        dot(w.aussen, g.normale).abs() < 0.999999
                    } else {
                        dot(w.aussen, g.achsen[0]).abs() > 1e-6
                    }
                {
                    return Err("Winddruck und äußere Einheitsnormale senkrecht zur Fläche bzw. Stabachse prüfen".into());
                }
                richtung = w.aussen.map(|x| -breite * x);
                (
                    pe,
                    e,
                    -i * pi,
                    format!(
                        "Druck nach innen · {e:.5} × {pe} − {i:.5} × {pi} = {:.5} kN/m²",
                        e * pe - i * pi
                    ),
                )
            }
        };
        let grundwert = basis * steigung + offset;
        if !positiv(norm(richtung)) || norm(richtung) < 1e-9 || !grundwert.is_finite() {
            return Err("Projektion oder Lastwert ungültig".into());
        }
        let mut zonen = vec![];
        let mut netto = vec![];
        let mut grenzen = self.zonen.clone();
        let mut summe = grundwert * if punkt { 1. } else { g.laenge };
        if self.zonen.len() > 128 {
            return Err("Höchstens 128 Teilzonen je Last".into());
        }
        for z in &mut grenzen {
            if let Some(d) = &z.drift {
                let Ansatz::Schnee(s) = &self.ansatz else {
                    return Err("Verwehung nur bei Schnee".into());
                };
                if !de
                    || !self.ausgabe.contains("1991-1-3/NA:2019-04")
                    || s.dach != "Flach"
                    || s.ce != 1.
                    || (basis - 0.8).abs() > 1e-8
                    || g.normale[2].abs() < 0.9999999
                {
                    return Err("Verwehungsautomatik nur DE 2019-04 für horizontale Flachdächer mit Grundwert μ = 0,8 und Ce = 1".into());
                }
                if (0..2).any(|i| z.von[i] < 0. || z.bis[i] > g.dimension()[i] + 1e-7) {
                    return Err("Verwehung außerhalb des Empfängers".into());
                }
                let (mu, ls) = d.kennwerte(s.boden(&self.land)?)?;
                let i = z.entlang_y as usize;
                let l = (z.bis[i] - z.von[i]).min(ls);
                if !positiv(l) || d.sprung && (z.bis[i] - z.von[i] - d.b2).abs() > 1e-6 {
                    return Err("Verwehung · verfügbare Ausdehnung ab Hindernis angeben, bei Höhensprung die Breite b2".into());
                }
                let ende = mu + (basis - mu) * l / ls;
                if d.von_hinten {
                    z.von[i] = z.bis[i] - l;
                    z.werte = [Some(ende), Some(mu)];
                } else {
                    z.bis[i] = z.von[i] + l;
                    z.werte = [Some(mu), Some(ende)];
                }
            }
        }
        for (j, z) in grenzen.iter().enumerate() {
            if !text(&z.name)
                || (0..2).any(|i| {
                    !(z.von[i] >= 0. && z.bis[i] > z.von[i] && z.bis[i] <= g.dimension()[i] + 1e-7)
                })
                || grenzen[..j]
                    .iter()
                    .any(|a| (0..2).all(|i| a.bis[i] > z.von[i] && a.von[i] < z.bis[i]))
            {
                return Err(format!(
                    "Zone {} · Name, Grenzen oder Überlappung prüfen",
                    j + 1
                ));
            }
            let [Some(a), Some(b)] = z.werte else {
                return Err(format!("{} · beide Randwerte eintragen", z.name));
            };
            if !matches!(self.ansatz, Ansatz::Wind(_)) && a.min(b) < 0. {
                return Err("Negative Nutz- oder Schneelast".into());
            }
            let q = [a, b].map(|v| v * steigung + offset);
            let r = g.rand.as_ref().unwrap();
            let mut area = 0.;
            for tri in &r.dreiecke {
                let (f, anteile) =
                    integriere(&g, tri.map(|k| r.punkte[k]), z, q.map(|v| v - grundwert));
                area += f;
                summe += anteile.iter().sum::<f64>();
            }
            if !positiv(area) {
                return Err(format!("{} · keine belastete Nettofläche", z.name));
            }
            netto.push(area);
            zonen.push(q);
        }
        if !summe.is_finite() || grundwert == 0. && zonen.iter().flatten().all(|v| *v == 0.) {
            return Err("Keine wirksame Last oder Zahlenbereich überschritten".into());
        }
        Ok(Ergebnis {
            rechenweg: weg,
            bezug: g.laenge,
            richtung,
            grundwert,
            zonen,
            grenzen,
            netto,
            summe_kn: richtung.map(|x| x * summe),
        })
    }
}

// Schnittpolygon in baryzentrischen Koordinaten. Das Produkt aus Formfunktion
// und linearer Last wird auf jedem Teildreieck exakt bis Grad zwei integriert.
fn integriere(g: &Geometrie, p: [Punkt; 3], z: &Zone, q: [f64; 2]) -> (f64, Punkt) {
    let xy = p.map(|a| g.xy(a));
    let coord = |b: Punkt, i: usize| (0..3).map(|k| b[k] * xy[k][i]).sum::<f64>();
    let mut poly = vec![[1., 0., 0.], [0., 1., 0.], [0., 0., 1.]];
    for i in 0..2 {
        for (sign, x) in [(1., z.von[i]), (-1., z.bis[i])] {
            let mut cut = vec![];
            for j in 0..poly.len() {
                let a = poly[j];
                let b = poly[(j + 1) % poly.len()];
                let d = sign * (coord(a, i) - x);
                let e = sign * (coord(b, i) - x);
                if d >= 0. {
                    cut.push(a)
                }
                if (d >= 0.) != (e >= 0.) {
                    cut.push(std::array::from_fn(|k| a[k] + (b[k] - a[k]) * d / (d - e)))
                }
            }
            poly = cut;
        }
    }
    let i = z.entlang_y as usize;
    let skala = norm(kreuz(minus(p[1], p[0]), minus(p[2], p[0]))) / 2.;
    let mut area = 0.;
    let mut f = [0.; 3];
    for j in 2..poly.len() {
        let tri = [poly[0], poly[j - 1], poly[j]];
        let u = minus(tri[1], tri[0]);
        let v = minus(tri[2], tri[0]);
        let a = skala * (u[1] * v[2] - u[2] * v[1]).abs();
        let w =
            tri.map(|b| q[0] + (q[1] - q[0]) * (coord(b, i) - z.von[i]) / (z.bis[i] - z.von[i]));
        area += a;
        for k in 0..3 {
            for j in 0..3 {
                f[k] += a / 12. * tri[j][k] * (w.iter().sum::<f64>() + w[j]);
            }
        }
    }
    (area, f)
}
/// Auswertung derselben freigezeichneten Zonen auf einem Teil des
/// Empfängers. Der Bezug der Zone bleibt die ungeschnittene Originalschale.
pub(crate) struct Zonenfeld(Geometrie, Ergebnis);
impl Zonenfeld {
    pub(crate) fn neu(l: &Last, t: &Körper) -> R<Option<Self>> {
        let Some(a) = l.modell.as_ref().filter(|v| !v.zonen.is_empty()) else {
            return Ok(None);
        };
        Ok(Some(Self(Geometrie::neu(t)?, a.berechnen(t)?)))
    }
    pub(crate) fn auf(&self, tri: [Punkt; 3], flaeche: f64) -> Punkt {
        let mut f = [flaeche * self.1.grundwert / 3.; 3];
        for (z, w) in self.1.grenzen.iter().zip(&self.1.zonen) {
            let (_, d) = integriere(&self.0, tri, z, w.map(|v| v - self.1.grundwert));
            for i in 0..3 {
                f[i] += d[i];
            }
        }
        f
    }
}
pub fn verteilt(
    l: &Last,
    t: &Körper,
    m: &Netz,
    w: &BTreeMap<usize, f64>,
) -> R<Option<BTreeMap<usize, f64>>> {
    let Some(a) = &l.modell else { return Ok(None) };
    if a.zonen.is_empty() {
        return Ok(None);
    }
    let g = Geometrie::neu(t)?;
    let r = a.berechnen(t)?;
    let mut lasten: BTreeMap<_, _> = w.iter().map(|(&i, &f)| (i, f * r.grundwert)).collect();
    for (ids, _, id) in &m.schalen {
        if id != &t.id {
            continue;
        }
        let tri: [usize; 3] = ids
            .as_slice()
            .try_into()
            .map_err(|_| "Zonen erfordern Dreiecke")?;
        for (z, q) in r.grenzen.iter().zip(&r.zonen) {
            let (_, anteile) =
                integriere(&g, tri.map(|k| m.punkte[k]), z, q.map(|v| v - r.grundwert));
            for (k, v) in tri.into_iter().zip(anteile) {
                *lasten.get_mut(&k).ok_or("Zonenknoten fehlt")? += v;
            }
        }
    }
    let sum = lasten.values().sum::<f64>();
    if !sum.is_finite()
        || lasten.values().all(|v| v.abs() < 1e-12)
        || norm(minus(r.summe_kn, r.richtung.map(|x| x * sum))) > 1e-6 * (1. + norm(r.summe_kn))
    {
        return Err(format!(
            "{} · keine wirksame Zonenlast oder Kräftebilanz verletzt",
            l.fall
        ));
    }
    Ok(Some(lasten))
}

pub(crate) fn erwartung(l: &Last, t: &Körper, p: &Plan) -> R<(String, Ergebnis)> {
    let mut a = l.modell.as_deref().ok_or("Lastmodell fehlt")?.clone();
    a.stand.clear();
    if l.fall.trim().is_empty() || l.fall != l.fall.trim() || l.id != t.id {
        return Err("Lastfall und Empfänger prüfen".into());
    }
    let e = a.berechnen(t)?;
    let stand = hash(&("EN1991-1", &p.bezug, t, &l.fall, &l.quelle, &a));
    Ok((stand, e))
}
fn uebernehmen(l: &mut Last, t: &Körper, p: &Plan) -> R<()> {
    let (stand, e) = erwartung(l, t, p)?;
    let a = l.modell.as_mut().unwrap();
    a.stand = stand;
    l.v = if a.zonen.is_empty() {
        e.v()
    } else {
        e.richtung
    };
    l.punkt = if let Ansatz::Nutzung { ort, .. } = a.ansatz {
        ort
    } else {
        None
    };
    l.manuelles_gewicht = matches!(a.ansatz, Ansatz::Schichten { tragend: true, .. });
    l.lokal = false;
    l.moment = None;
    l.eigengewicht = false;
    Ok(())
}
pub fn pruefen(s: &System, p: &Plan) -> R<()> {
    if s.lasten.len() > 4096 {
        return Err("Höchstens 4096 Lastzeilen".into());
    }
    let mut land = None;
    for (i, l) in s.lasten.iter().enumerate() {
        let Some(a) = l.modell.as_deref() else {
            continue;
        };
        if land.replace(&a.land).is_some_and(|x| x != &a.land) {
            return Err("DE und AT nicht in einem System mischen".into());
        }
        let t = s
            .teile
            .iter()
            .find(|t| t.id == l.id)
            .ok_or_else(|| format!("{} · Lastempfänger fehlt", l.fall))?;
        let mut soll = l.clone();
        uebernehmen(&mut soll, t, p).map_err(|e| format!("{} · {} · {e}", l.fall, l.id))?;
        if &soll != l {
            return Err(format!(
                "{} · {} · Lastmodell nach Änderung oder Revision erneut prüfen und übernehmen",
                l.fall, l.id
            ));
        }
        if let Some(n) = &s.norm {
            let art = n.aktionen.get(&l.fall).map(|v| v.art);
            if a.land != n.country
                || n.generation != 1
                || art
                    != Some(if matches!(a.ansatz, Ansatz::Schichten { .. }) {
                        crate::norm::Art::G
                    } else {
                        crate::norm::Art::Q
                    })
            {
                return Err(format!(
                    "{} · Land oder G/Q-Zuordnung widerspricht Lastmodell",
                    l.fall
                ));
            }
        }
        for (j, b) in s.lasten.iter().enumerate() {
            if i == j {
                continue;
            }
            let gleich = b.id == l.id;
            let andere = b.modell.as_deref();
            let permanent = matches!(a.ansatz, Ansatz::Schichten { .. });
            let gleiche_quelle = (!l.quelle.is_empty() && l.quelle == b.quelle)
                || andere
                    .is_some_and(|v| a.ursprung.trim().eq_ignore_ascii_case(v.ursprung.trim()));
            if gleich
                && (gleiche_quelle && (permanent || l.fall == b.fall)
                    || l.manuelles_gewicht && (b.manuelles_gewicht || b.eigengewicht)
                    || b.fall == l.fall
                        && b.punkt == l.punkt
                        && b.lokal == l.lokal
                        && b.v == l.v
                        && andere.is_none()
                        && b.linie.is_none()
                        && !b.eigengewicht
                    || b.fall == l.fall
                        && andere.is_some_and(|v| {
                            matches!(
                                (&a.ansatz, &v.ansatz),
                                (Ansatz::Wind(_), Ansatz::Wind(_))
                                    | (Ansatz::Schnee(_), Ansatz::Schnee(_))
                            )
                        }))
            {
                return Err(format!("{} · möglicher Doppelansatz auf {} in Lastzeilen {} und {} · Quelle, Eigengewicht und Stellung prüfen",l.fall,l.id,i+1,j+1));
            }
            if let Some(v) = andere {
                let wetter = matches!(
                    (&a.ansatz, &v.ansatz),
                    (Ansatz::Wind(_), Ansatz::Wind(_)) | (Ansatz::Schnee(_), Ansatz::Schnee(_))
                );
                let alternativ =
                    l.fall != b.fall && (wetter || gleich && gleiche_quelle && !permanent);
                if alternativ {
                    let frei = s.kombinationen.iter().any(|k| {
                        [&l.fall, &b.fall]
                            .iter()
                            .all(|n| k.faktoren.get(*n).is_some_and(|f| *f != 0.))
                    });
                    let gekoppelt = if let Some(n) = &s.norm {
                        let x = n
                            .aktionen
                            .get(&l.fall)
                            .ok_or("Lastfälle in der Kombinationsrechnung abgleichen")?;
                        let y = n
                            .aktionen
                            .get(&b.fall)
                            .ok_or("Lastfälle in der Kombinationsrechnung abgleichen")?;
                        !x.ausschluss.contains(&b.fall)
                            && !y.ausschluss.contains(&l.fall)
                            && !(x.muster == crate::norm::Muster::Alternativ
                                && !x.gruppe.trim().is_empty()
                                && x.gruppe.trim() == y.gruppe.trim())
                    } else {
                        false
                    };
                    if frei || gekoppelt {
                        return Err(format!("{} und {} · alternative Laststellungen als Alternativen gruppieren oder wechselseitig ausschließen",l.fall,b.fall));
                    }
                }
                if l.fall == b.fall
                    && std::mem::discriminant(&a.ansatz) != std::mem::discriminant(&v.ansatz)
                {
                    return Err(format!(
                        "{} · getrennte Fälle für unterschiedliche Einwirkungsarten anlegen",
                        l.fall
                    ));
                }
                if l.fall == b.fall
                    && matches!(
                        (&a.ansatz, &v.ansatz),
                        (
                            Ansatz::Nutzung { ort: Some(_), .. },
                            Ansatz::Nutzung { ort: None, .. }
                        )
                    )
                {
                    return Err(
                        "Nutz-Einzellast und verteilte Nutzlast in eigenen Stellungen ansetzen"
                            .into(),
                    );
                }
            }
            if l.fall == b.fall {
                if let (Ansatz::Wind(w), Some(Ansatz::Wind(v))) =
                    (&a.ansatz, andere.map(|m| &m.ansatz))
                {
                    if w.richtung != v.richtung
                        || w.cpi != v.cpi
                        || w.zi != v.zi
                        || w.ort != v.ort
                        || w.profil != v.profil
                        || w.profil.is_none() && w.qp[1] != v.qp[1]
                    {
                        return Err(format!(
                            "{} · Windrichtung und Innendruck je Laststellung einheitlich halten",
                            l.fall
                        ));
                    }
                }
            }
        }
    }
    Ok(())
}
pub fn bericht(s: &System, p: &Plan) -> R<serde_json::Value> {
    pruefen(s, p)?;
    let mut out = vec![];
    for l in &s.lasten {
        if let Some(m) = &l.modell {
            let t = s
                .teile
                .iter()
                .find(|t| t.id == l.id)
                .ok_or("Empfänger fehlt")?;
            let e = m.berechnen(t)?;
            out.push(serde_json::json!({"member":l.id,"case":l.fall,"source":l.quelle,"input":m,"result":e,"revision":p.bezug.revision,"snapshot":p.bezug.digest,"designApproved":false}));
        }
    }
    Ok(serde_json::Value::Array(out))
}

fn feld(ui: &mut Ui, name: &str, v: &mut String) {
    ui.label(name);
    ui.add(TextEdit::singleline(v).desired_width(ui.available_width()));
}
fn zahl(ui: &mut Ui, name: &str, v: &mut f64) {
    ui.label(name);
    ui.add(DragValue::new(v).speed(0.01).max_decimals(6));
}
fn optional(ui: &mut Ui, name: &str, v: &mut Option<f64>) {
    if let Some(x) = v {
        zahl(ui, name, x);
    } else if ui.button(format!("{name} eingeben")).clicked() {
        *v = Some(0.);
    }
}
fn vektor(ui: &mut Ui, v: &mut Punkt) {
    ui.horizontal_wrapped(|ui| {
        for (n, x) in ["X", "Y", "Z"].into_iter().zip(v) {
            zahl(ui, n, x)
        }
    });
}
fn schnee(ui: &mut Ui, s: &mut Schnee, de: bool, flaeche: bool) {
    feld(ui, "Standort und örtliche Sonderregelungen", &mut s.ort);
    ui.horizontal_wrapped(|ui| {
        optional(ui, "Höhe über Meer [m]", &mut s.hoehe);
        if de {
            for zone in ["", "1", "1a", "2", "2a", "3"] {
                ui.selectable_value(
                    &mut s.zone,
                    zone.into(),
                    if zone.is_empty() { "Ortswert" } else { zone },
                );
            }
        }
        if s.zone.is_empty() {
            zahl(ui, "sk [kN/m²]", &mut s.sk)
        }
    });
    if de {
        ui.label("DIBt-Zuordnung und örtliche Erhöhungen prüfen, besonders in Zone 3. Norddeutsches Tiefland separat auf außergewöhnlichen Schnee prüfen.");
    }
    ui.horizontal_wrapped(|ui| {
        zahl(ui, "Ce", &mut s.ce);
        zahl(ui, "Ct", &mut s.ct);
        if de && ui.button("DE-Regelfall Ce = Ct = 1").clicked() {
            s.ce = 1.;
            s.ct = 1.;
        }
    });
    ui.horizontal_wrapped(|ui| {
        for k in ["Flach", "Pult", "Sattel", "Sonderform"] {
            ui.selectable_value(&mut s.dach, k.into(), k);
        }
        if !flaeche {
            zahl(ui, "Dachneigung [°]", &mut s.neigung);
        }
    });
    feld(
        ui,
        "Dachfeld und Laststellung · asymmetrische Fälle getrennt anlegen",
        &mut s.stellung,
    );
    ui.horizontal_wrapped(|ui| {
        if de && s.dach != "Sonderform" {
            let mut manual = s.mu.is_some();
            if ui.checkbox(&mut manual, "μ direkt vorgeben").changed() {
                s.mu = manual.then_some(0.);
            }
        } else if s.mu.is_none() {
            ui.label("Projektspezifischer Formbeiwert erforderlich");
        }
        if de && s.mu.is_none() && s.dach != "Sonderform" {
            zahl(ui, "Kleinste Dachabmessung B [m]", &mut s.kleinste_seite);
            ui.checkbox(&mut s.halt, "Abrutschen behindert");
        } else {
            optional(ui, "μ", &mut s.mu);
        }
    });
}
fn wind(ui: &mut Ui, w: &mut Wind, g: Option<&Geometrie>) {
    windmaske(ui, w, g, false);
}
fn windmaske(ui: &mut Ui, w: &mut Wind, g: Option<&Geometrie>, huelle: bool) {
    feld(ui, "Standort und Windzone", &mut w.ort);
    feld(ui, "Anströmrichtung und Laststellung", &mut w.richtung);
    feld(ui, "Geländekategorie und Rauigkeit", &mut w.gelaende);
    ui.horizontal_wrapped(|ui| {
        zahl(ui, "ze außen [m]", &mut w.ze);
        zahl(ui, "zi innen [m]", &mut w.zi);
        let mut aktiv = w.profil.is_some();
        if ui
            .checkbox(&mut aktiv, "Logarithmisches Profil aus Projektwerten")
            .changed()
        {
            w.profil = aktiv.then(Profil::default);
        }
    });
    ui.horizontal_wrapped(|ui| {
        if let Some(p) = &mut w.profil {
            zahl(ui, "vb,0 [m/s]", &mut p.vb0);
            zahl(ui, "cdir", &mut p.cdir);
            zahl(ui, "cseason", &mut p.cseason);
            zahl(ui, "ρ [kg/m³]", &mut p.rho);
            zahl(ui, "co", &mut p.co);
            zahl(ui, "kI", &mut p.ki);
            zahl(ui, "kr", &mut p.kr);
            zahl(ui, "z0 [m]", &mut p.z0);
            zahl(ui, "zmin [m]", &mut p.zmin);
        } else {
            zahl(ui, "qp(ze) [kN/m²]", &mut w.qp[0]);
            zahl(ui, "qp(zi) [kN/m²]", &mut w.qp[1]);
        }
    });
    ui.horizontal_wrapped(|ui| {
        optional(ui, if huelle { "cpe Dach" } else { "cpe" }, &mut w.cpe);
        optional(ui, "cpi", &mut w.cpi);
        if huelle {
            return;
        }
        ui.label("Außennormale XYZ");
        if let Some(g) = g.filter(|g| g.rand.is_some()) {
            for (name, k) in [("+n", 1.), ("−n", -1.)] {
                if ui.button(name).clicked() {
                    w.aussen = g.normale.map(|x| x * k)
                }
            }
        }
    });
    if !huelle {
        vektor(ui, &mut w.aussen);
    }
}
fn zonen(ui: &mut Ui, a: &mut Modell, g: &Geometrie) {
    ui.label(format!(
        "Lokal x/y ab den Minimalwerten · Ausdehnung {:.4?} m · x {:.4?}, y {:.4?} in XYZ",
        g.dimension(),
        g.achsen[0],
        g.achsen[1]
    ));
    let titel = match a.ansatz {
        Ansatz::Schnee(_) => "Verwehung · gesamtes μ",
        Ansatz::Wind(_) => "Windzone · cpe",
        _ => "Teilfläche · qk [kN/m²]",
    };
    ui.label(format!(
        "{titel} · ersetzt den Grundwert. Beide Randwerte gleich für konstante Last."
    ));
    let drift = a.land == "DE" && matches!(a.ansatz, Ansatz::Schnee(_));
    let mut weg = None;
    for (i, z) in a.zonen.iter_mut().enumerate() {
        ui.push_id(i,|ui|{
 feld(ui,"Zone und Fundstelle",&mut z.name);
 ui.horizontal_wrapped(|ui|{
 for (j,k) in ["x","y"].iter().enumerate(){zahl(ui,&format!("{k} von"),&mut z.von[j]);zahl(ui,"bis",&mut z.bis[j]);}
 });
 ui.horizontal_wrapped(|ui|{
 ui.selectable_value(&mut z.entlang_y,false,"Verlauf x");ui.selectable_value(&mut z.entlang_y,true,"Verlauf y");
 if drift||z.drift.is_some(){
 let mut aktiv=z.drift.is_some();
 if ui.checkbox(&mut aktiv,"Verwehung aus Höhe · DE Regelfall").changed(){z.drift=aktiv.then(Verwehung::default);}
 }
 if let Some(d)=&mut z.drift{
 ui.checkbox(&mut d.von_hinten,"Hindernis am Ende");
 zahl(ui,"h [m]",&mut d.h);
 zahl(ui,"γ Schnee [kN/m³]",&mut d.gamma);
 ui.checkbox(&mut d.sprung,"Höhensprung statt Aufbau");
 if d.sprung{
 zahl(ui,"b1 [m]",&mut d.b1);zahl(ui,"b2 [m]",&mut d.b2);optional(ui,"Gleitanteil μs",&mut d.gleiten);
 ui.checkbox(&mut d.alpin,"Alpine Region");ui.checkbox(&mut d.vordach,"Offenes räumbares Vordach bis 3 m");
 }
 ui.label("Gesamte verfügbare Strecke ab Hindernis eingeben. Nur gewöhnliche Situation.");
 }else{optional(ui,"Start",&mut z.werte[0]);optional(ui,"Ende",&mut z.werte[1]);}
 if ui.button("Zone entfernen").clicked(){weg=Some(i)}
 });
 });
    }
    if let Some(i) = weg {
        a.zonen.remove(i);
    }
    if ui.button("Teilzone hinzufügen").clicked() {
        a.zonen.push(Zone {
            bis: g.dimension(),
            ..Default::default()
        })
    }
}
pub fn neuer_fall(ui: &mut Ui, s: &mut System) {
    ui.label("Laststellungen über eigene Fälle anlegen und unter EN 1990 gruppieren. Wind- und Schneestellungen derselben Art jeweils alternativ ansetzen.");
    if ui.button("Last aus EN 1991 ermitteln").clicked() {
        s.lasten.push(Last {
            modell: Some(Box::new(Modell {
                land: s
                    .norm
                    .as_ref()
                    .map(|n| n.country.clone())
                    .unwrap_or_default(),
                ..Default::default()
            })),
            ..Default::default()
        });
    }
}
pub fn zeile(ui: &mut Ui, l: &mut Last, teile: &[Körper], p: &Plan) {
    ui.separator();
    ui.horizontal_wrapped(|ui| {
        ui.strong("EN 1991 · Generation 1");
        ui.label("Fall");
        ui.add(TextEdit::singleline(&mut l.fall).desired_width(85.));
        ComboBox::from_id_salt("ziel")
            .selected_text(if l.id.is_empty() { "Empfänger" } else { &l.id })
            .show_ui(ui, |ui| {
                for t in teile.iter().filter(|t| t.rolle == Rolle::Tragend) {
                    ui.selectable_value(&mut l.id, t.id.clone(), &t.id);
                }
            });
    });
    let t = teile.iter().find(|t| t.id == l.id);
    let g = t.and_then(|t| Geometrie::neu(t).ok());
    let flaeche = t.is_some_and(|t| t.flaeche);
    let a = l.modell.as_mut().unwrap();
    ui.horizontal_wrapped(|ui| {
        for land in ["DE", "AT"] {
            if ui.selectable_label(a.land == land, land).clicked() && a.land != land {
                a.land = land.into();
                a.ausgabe.clear();
                a.fundstelle.clear();
                if let Ansatz::Schnee(s) = &mut a.ansatz {
                    s.zone.clear();
                    s.mu = None;
                }
            }
        }
    });
    ui.horizontal_wrapped(|ui| {
        for (titel, v) in [
            (
                "Schichten",
                Ansatz::Schichten {
                    lagen: vec![Schicht::default()],
                    tragend: false,
                },
            ),
            (
                "Nutzung",
                Ansatz::Nutzung {
                    kategorie: String::new(),
                    stellung: String::new(),
                    q: 0.,
                    ort: None,
                },
            ),
            ("Schnee", Ansatz::Schnee(Schnee::default())),
            ("Wind", Ansatz::Wind(Wind::default())),
        ] {
            let aktiv = std::mem::discriminant(&a.ansatz) == std::mem::discriminant(&v);
            if ui.selectable_label(aktiv, titel).clicked() && !aktiv {
                a.ansatz = v;
                a.zonen.clear();
                a.ausgabe.clear();
                a.fundstelle.clear();
            }
        }
    });
    feld(
        ui,
        "Ausgabe mit nationalem Anhang · DIN oder ÖNORM und Ausgabedatum nach Doppelpunkt",
        &mut a.ausgabe,
    );
    feld(
        ui,
        "Abschnitt, Tabelle, Standortnachweis und abweichende Ansätze",
        &mut a.fundstelle,
    );
    feld(
        ui,
        "Eindeutige Lastquelle, etwa Aufbau A oder Wind Nord",
        &mut a.ursprung,
    );
    feld(
        ui,
        "Objektkennung der Quelle, falls vorhanden",
        &mut l.quelle,
    );
    let de = a.land == "DE";
    ui.label(match (&a.ansatz, de) {
        (Ansatz::Schnee(_), true) => "Ausgabe z. B. DIN EN 1991-1-3/NA:2019-04",
        (Ansatz::Schnee(_), false) => "Ausgabe z. B. ÖNORM B 1991-1-3:2022-05-15",
        (Ansatz::Wind(_), true) => "Ausgabe z. B. DIN EN 1991-1-4/NA:2024-08",
        (Ansatz::Wind(_), false) => "Ausgabe z. B. ÖNORM B 1991-1-4:2023-04-01",
        (_, true) => "Ausgabe z. B. DIN EN 1991-1-1/NA:2010-12 + A1:2015-05",
        (_, false) => "Ausgabe z. B. ÖNORM B 1991-1-1:2020-12-01",
    });
    match &mut a.ansatz {
        Ansatz::Offen => {}
        Ansatz::Schichten { lagen, tragend } => {
            ui.checkbox(tragend, "Enthält das Eigengewicht des Empfängers");
            let mut weg = None;
            for (i, v) in lagen.iter_mut().enumerate() {
                ui.horizontal_wrapped(|ui| {
                    ui.add(
                        TextEdit::singleline(&mut v.name)
                            .hint_text("Schicht")
                            .desired_width(110.),
                    );
                    zahl(ui, "d [m]", &mut v.dicke);
                    zahl(ui, "γ [kN/m³]", &mut v.wichte);
                    ui.label(format!("{:.4} kN/m²", v.dicke * v.wichte));
                    if ui.button("−").clicked() {
                        weg = Some(i)
                    }
                });
            }
            if let Some(i) = weg {
                lagen.remove(i);
            }
            if ui.button("Schicht ergänzen").clicked() {
                lagen.push(Default::default());
            }
        }
        Ansatz::Nutzung {
            kategorie,
            stellung,
            q,
            ort,
        } => {
            ui.horizontal_wrapped(|ui| {
                for name in ["A", "B", "C", "D", "E", "F", "G", "H", "I", "K"] {
                    if ui
                        .selectable_label(kategorie.starts_with(name), name)
                        .clicked()
                    {
                        *kategorie = name.into();
                        *q = 0.;
                    }
                }
            });
            feld(
                ui,
                "Kategorie mit Untergruppe nach EN 1991-1-1",
                &mut *kategorie,
            );
            feld(
                ui,
                "Laststellung · eigene Fälle für alternative Stellungen",
                &mut *stellung,
            );
            ui.horizontal_wrapped(|ui| {
                let mut einzeln = ort.is_some();
                if ui
                    .checkbox(&mut einzeln, "Einzellast im eigenen Fall")
                    .changed()
                {
                    *ort = einzeln.then_some([0.; 3]);
                    *q = 0.;
                }
                zahl(ui, if einzeln { "Qk [kN]" } else { "qk [kN/m²]" }, q);
            });
            if let Some(o) = ort {
                ui.label("Angriff global [m]");
                vektor(ui, o);
            }
        }
        Ansatz::Schnee(s) => schnee(ui, s, de, flaeche),
        Ansatz::Wind(w) => wind(ui, w, g.as_ref()),
    }
    let punkt = matches!(a.ansatz, Ansatz::Nutzung { ort: Some(_), .. });
    if !punkt && !flaeche {
        ui.horizontal_wrapped(|ui| {
            zahl(
                ui,
                "Einzugsbreite [m] · Schnee und Nutzung im Grundriss",
                &mut a.breite,
            );
        });
    }
    if let Some(g) = g.as_ref().filter(|_| {
        !a.zonen.is_empty()
            || flaeche && !punkt && !matches!(a.ansatz, Ansatz::Schichten { .. } | Ansatz::Offen)
    }) {
        zonen(ui, a, g);
    }
    let Some(t) = t else {
        ui.label("Tragenden Empfänger auswählen");
        return;
    };
    match erwartung(l, t, p) {
        Err(e) => {
            ui.colored_label(crate::design::WARNUNG, e);
        }
        Ok((key, e)) => {
            ui.label(&e.rechenweg);
            ui.label(format!(
                "Resultierende XYZ {:.5?} kN · Grundlast {:.5?} {}",
                e.summe_kn,
                e.v(),
                if punkt {
                    "kN"
                } else if flaeche {
                    "kN/m²"
                } else {
                    "kN/m"
                }
            ));
            for (i, f) in e.netto.iter().enumerate() {
                let z = &e.grenzen[i];
                ui.label(format!(
                    "Zone {} · {:.4} m² netto · {:.3?} bis {:.3?} m · Randlasten {:.4?} kN/m²",
                    i + 1,
                    f,
                    z.von,
                    z.bis,
                    e.zonen[i]
                ));
            }
            if key == l.modell.as_ref().unwrap().stand {
                ui.label(format!("Übernommen · {}", p.bezug.revision));
            } else {
                ui.colored_label(
                    crate::design::WARNUNG,
                    "Vorschau · Berechnung bis zur Übernahme gesperrt",
                );
            }
            if ui.button("Last für diesen Stand übernehmen").clicked() {
                if let Err(e) = uebernehmen(l, t, p) {
                    ui.label(e);
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::system::Lager;
    #[test]
    fn zonen_und_erneuerung() {
        let p = Plan::neu();
        let mut stand = crate::entwurf::Stand::neu(&p);
        let s = &mut stand.system;
        s.name = "Test".into();
        s.revision = "1".into();
        s.teilung = 2;
        let t = Körper {
            id: "D".into(),
            rolle: Rolle::Tragend,
            flaeche: true,
            kontur: vec![[0., 0., 0.], [6., 0., 0.], [6., 4., 0.], [0., 4., 0.]],
            aussparungen: vec![vec![[1., 1., 0.], [2., 1., 0.], [2., 2., 0.], [1., 2., 0.]]],
            versatz: Some([0.; 3]),
            gelenke: Some([false; 2]),
            b: 0.25,
            material: "Test".into(),
            e_gpa: 30.,
            nu: Some(0.2),
            ..Default::default()
        };
        s.lager = t
            .kontur
            .iter()
            .map(|&ort| Lager {
                ort,
                fix: [true; 6],
                ..Default::default()
            })
            .collect();
        let mut last = Last {
            id: t.id.clone(),
            fall: "S".into(),
            modell: Some(Box::new(Modell {
                land: "DE".into(),
                ausgabe: "DIN EN 1991-1-3/NA:2019-04".into(),
                fundstelle: "Test NA.1–3 und NA.5, synthetische Verwehung".into(),
                ursprung: "Dach".into(),
                ansatz: Ansatz::Schnee(Schnee {
                    ort: "Test".into(),
                    hoehe: Some(100.),
                    zone: "2".into(),
                    ce: 1.,
                    ct: 1.,
                    dach: "Flach".into(),
                    kleinste_seite: 4.,
                    stellung: "S1".into(),
                    ..Default::default()
                }),
                zonen: vec![Zone {
                    drift: None,
                    name: "Rampe".into(),
                    von: [0., 0.],
                    bis: [3., 4.],
                    werte: [Some(2.), Some(0.8)],
                    entlang_y: false,
                }],
                ..Default::default()
            })),
            ..Default::default()
        };
        uebernehmen(&mut last, &t, &p).unwrap();
        s.teile.push(t);
        s.lasten.push(last);
        let m = s.netz(&p).unwrap();
        // 23 m² Grundlast. Dreiecksanteil (1.2 - 0.4x) auf 3×4 abzüglich 1 m² bei x=1.5.
        let kraft = 0.85 * (23. * 0.8 + 7.2 - 0.6);
        let moment = 0.85 * (0.8 * (72. - 1.5) + 7.2 - (1.2 * 1.5 - 0.4 * 7. / 3.));
        let mx = m
            .lasten
            .iter()
            .map(|&(i, _, v, _)| -v * m.punkte[i][0])
            .sum::<f64>();
        assert!((mx - moment).abs() < 1e-7);
        let lauf = crate::fem::rechnen(&m, false).unwrap();
        assert!((lauf.faelle[0].reaktion[2] - kraft).abs() < 1e-6);
        let mut last = s.lasten[0].clone();
        s.lasten.push(last.clone());
        assert!(s.netz(&p).is_err());
        s.lasten.pop();
        s.pruefer = "Softwaretest".into();
        s.bestaetigt = s.stand(&p);
        let path = std::env::temp_dir().join(format!("{}-last.json", p.bezug.projekt_id));
        crate::entwurf::speichern(&path, &p, &stand).unwrap();
        let alt = crate::entwurf::lesen(&path, &p).unwrap();
        assert_eq!(alt.system.lasten, stand.system.lasten);
        let r = crate::arbeit::erneut(&p, &alt).unwrap();
        let info = &r["loadDerivations"][0];
        assert_eq!(info["input"]["ursprung"], "Dach");
        assert!((info["result"]["summe_kn"][2].as_f64().unwrap() + kraft).abs() < 1e-8);
        let mut neu = Plan::lokaler_stand(p.bezug.clone());
        neu.bezug.revision = "2".into();
        assert!(alt.system.netz(&neu).is_err());
        let mut s = alt.system;
        let ctx = Context::default();
        crate::design::style(&ctx);
        for (w, h) in [(720., 620.), (1280., 720.), (1440., 900.)] {
            let _ = ctx.run(
                RawInput {
                    screen_rect: Some(Rect::from_min_size(Pos2::ZERO, vec2(w, h))),
                    ..Default::default()
                },
                |ctx| {
                    CentralPanel::default().show(ctx, |ui| {
                        ScrollArea::vertical().show(ui, |ui| zeile(ui, &mut last, &s.teile, &neu));
                    });
                },
            );
        }
        uebernehmen(&mut last, &s.teile[0], &neu).unwrap();
        s.lasten[0] = last;
        assert!(s.netz(&neu).is_ok());
    }
    #[test]
    fn stab_und_wind() {
        let mut t = Körper {
            rolle: Rolle::Tragend,
            punkte: Some([[0.; 3], [6., 0., 0.]]),
            ..Default::default()
        };
        let mut a = Modell {
            land: "AT".into(),
            ausgabe: "ÖNORM B 1991-1-1:2020-12-01".into(),
            fundstelle: "Prüfannahme".into(),
            ursprung: "Test".into(),
            breite: 3.,
            ansatz: Ansatz::Schichten {
                lagen: vec![
                    Schicht {
                        name: "A".into(),
                        dicke: 0.1,
                        wichte: 20.,
                    },
                    Schicht {
                        name: "B".into(),
                        dicke: 0.05,
                        wichte: 10.,
                    },
                ],
                tragend: false,
            },
            ..Default::default()
        };
        assert_eq!(a.berechnen(&t).unwrap().summe_kn[2], -45.);
        a.ansatz = Ansatz::Nutzung {
            kategorie: "A".into(),
            stellung: "Feld 1".into(),
            q: 2.,
            ort: None,
        };
        assert_eq!(a.berechnen(&t).unwrap().summe_kn[2], -36.);
        a.ausgabe = "ÖNORM B 1991-1-4:2023-04-01".into();
        a.ansatz = Ansatz::Wind(Wind {
            ort: "Test".into(),
            richtung: "Nord".into(),
            gelaende: "Test".into(),
            ze: 10.,
            zi: 5.,
            qp: [1., 0.5],
            cpe: Some(-0.9),
            cpi: Some(0.2),
            aussen: [0., 1., 0.],
            ..Default::default()
        });
        assert_eq!(a.berechnen(&t).unwrap().summe_kn[1], 18.);
        t.punkte = Some([[0.; 3], [0., 6., 0.]]);
        assert!(a.berechnen(&t).is_err());
        let d = Verwehung {
            h: 2.,
            gamma: 2.,
            ..Default::default()
        };
        assert_eq!(d.kennwerte(1.).unwrap(), (2., 5.));
        let profil = Profil {
            vb0: 25.,
            cdir: 1.,
            cseason: 1.,
            rho: 1.25,
            co: 1.,
            ki: 1.,
            kr: 0.19,
            z0: 0.05,
            zmin: 4.,
        };
        assert!((profil.druck(5.).unwrap() - 0.755).abs() < 0.002);
    }
}
