//! Vom unveränderten Quellstand zum gemeinsam vernetzten, prüfbaren Fachmodell.
use crate::{
    bilanz::{Achsen, Lastwert, Rolle},
    fem::{norm, Netz, Punkt},
    plan::Plan,
};
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use std::collections::{BTreeMap, BTreeSet};
pub type R<T> = Result<T, String>;
// Die frühere 6.000/12.000-Grenze stammte aus der Profilzerlegung.
// Für große lineare Modelle begrenzt zusätzlich die tatsächlich ermittelte
// Besetzung des dünnen Faktors den Speicher, auch bei ungünstiger Kopplung.
pub(crate) const MAX_KNOTEN: usize = if cfg!(target_pointer_width = "64") {
    40_000
} else {
    10_000
};
pub(crate) const MAX_ELEMENTE: usize = if cfg!(target_pointer_width = "64") {
    80_000
} else {
    20_000
};
pub(crate) const MAX_ANTWORTEN: usize = if cfg!(target_pointer_width = "64") {
    3_200_000
} else {
    1_000_000
};

fn netzumfang(m: &Netz, iteration: bool) -> R<()> {
    let (n, e) = (m.punkte.len(), m.schalen.len() + m.staebe.len());
    let (kn, el) = if iteration {
        (6000, 12000)
    } else {
        (MAX_KNOTEN, MAX_ELEMENTE)
    };
    if n > kn || e > el {
        return Err(format!("Netz zu groß · {n} Knoten und {e} Elemente, zulässig sind {kn} und {el}. Verdichtung eingrenzen oder Teilung reduzieren."));
    }
    let grenze = if iteration { 1_000_000 } else { MAX_ANTWORTEN };
    if (n + e).saturating_mul(m.faelle.len()) > grenze {
        return Err(format!("{} Netzobjekte × {} Fälle überschreiten {grenze} Ergebnisse. Fallzahl oder Netz prüfen.", n+e,m.faelle.len()));
    }
    Ok(())
}
pub fn hash<T: Serialize>(v: &T) -> String {
    format!(
        "sha256:{:x}",
        Sha256::digest(serde_json::to_vec(v).unwrap())
    )
}

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct System {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub(crate) eigenprobe: Option<Box<crate::erdbeben::vergleich::Eingabe>>,
    pub name: String,
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub modellkennung: String,
    pub revision: String,
    pub teile: Vec<Körper>,
    #[serde(skip_serializing_if = "BTreeMap::is_empty")]
    pub profile: BTreeMap<String, crate::ideal::Profil>,
    #[serde(skip_serializing_if = "BTreeMap::is_empty")]
    pub schichtplatten: BTreeMap<String, crate::brettsperrholz::Aufbau>,
    pub lager: Vec<Lager>,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub linienlager: Vec<crate::linienlager::Linie>,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub(crate) auflagerflaechen: Vec<crate::polster::Auflager>,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub arme: Vec<crate::anschluss::Anschluss>,
    pub lasten: Vec<Last>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub raumlasten: Option<Box<crate::lastmanager::Buch>>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub(crate) wetter: Option<Box<crate::lastmodelle::wetter::Buch>>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub stuetzwand: Option<crate::stuetzwand::Eingabe>,
    pub kombinationen: Vec<Kombination>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub norm: Option<crate::norm::Ansatz>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub ersatzbeben: Option<Box<crate::erdbeben::ersatz::Ansatz>>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub iteration: Option<Iteration>,
    pub teilung: usize,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub zielweite: Option<f64>,
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub(crate) innenrotation: bool,
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub(crate) schubkontrolle: bool,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub(crate) verdichtung: Vec<crate::netzpruefung::lokal::Bereich>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub kontrollnetz: Option<crate::netzpruefung::kontrolle::Vorgabe>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub(crate) netzfolge: Option<crate::netzpruefung::kontrolle::folge::Auftrag>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub schnitte: Option<crate::bauwerkslauf::schnitte::Plan>,
    pub annahmen: String,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub aenderungen: Vec<String>,
    pub hoehen: BTreeMap<String, f64>,
    pub pruefer: String,
    pub bestaetigt: String,
}
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct Körper {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub bettung: Option<crate::bettung::Bettung>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub raster: Option<crate::stabschnitt::Raster>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub planpunkt: Option<crate::planpunkt::Zuordnung>,
    pub id: String,
    pub geschoss: String,
    pub rolle: Rolle,
    pub ersatz: String,
    pub flaeche: bool,
    pub punkte: Option<[Punkt; 2]>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub bogen: Option<crate::kurve::Bogen>,
    pub loecher: Vec<[Punkt; 2]>,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub kontur: Vec<Punkt>,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub aussparungen: Vec<Vec<Punkt>>,
    pub versatz: Option<Punkt>,
    pub b: f64,
    pub h: f64,
    pub material: String,
    pub e_gpa: f64,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub g_gpa: Option<f64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub stahlprofil: Option<crate::stahlbau::Profil>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub beton_gurt: Option<crate::betontraeger::Gurt>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub kaltprofil: Option<crate::kaltprofil::Profil>,
    pub nu: Option<f64>,
    pub wichte: Option<f64>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub verhalten: Option<Verhalten>,
    pub gelenke: Option<[bool; 2]>,
    pub gesperrt: bool,
    pub offen: String,
    pub grund: String,
}
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct Lager {
    pub ort: Punkt,
    pub fix: [bool; 6],
    pub feder: [f64; 6],
    #[serde(skip_serializing_if = "Option::is_none")]
    pub kontakt: Option<[i8; 3]>,
}
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub enum Verhalten {
    NurZug,
    NurDruck,
    ZweiteOrdnung,
}
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Iteration {
    pub schritte: usize,
    pub limit: usize,
    pub toleranz: f64,
}
impl Default for Iteration {
    fn default() -> Self {
        Self {
            schritte: 5,
            limit: 30,
            toleranz: 1e-7,
        }
    }
}
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct Last {
    #[serde(skip_serializing_if = "Option::is_none")]
    pub raum: Option<Box<crate::lastmanager::Stempel>>,
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub thermisch: bool,
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub brandbeleg: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub modell: Option<Box<crate::lastmodelle::Modell>>,
    pub fall: String,
    pub id: String,
    pub v: Punkt,
    pub punkt: Option<Punkt>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub moment: Option<Punkt>,
    pub lokal: bool,
    pub eigengewicht: bool,
    pub manuelles_gewicht: bool,
    pub quelle: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub linie: Option<crate::streckenlast::Linie>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub gewichtshoehe: Option<[f64; 2]>,
}
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct Kombination {
    pub name: String,
    pub faktoren: BTreeMap<String, f64>,
}
pub(crate) fn minus(a: Punkt, b: Punkt) -> Punkt {
    std::array::from_fn(|i| a[i] - b[i])
}
pub(crate) fn plus(a: Punkt, b: Punkt) -> Punkt {
    std::array::from_fn(|i| a[i] + b[i])
}
pub(crate) fn kreuz([a, b, c]: Punkt, [x, y, z]: Punkt) -> Punkt {
    [b * z - c * y, c * x - a * z, a * y - b * x]
}
pub(crate) fn einheit(a: Punkt) -> Punkt {
    let l = norm(a);
    a.map(|x| x / l)
}
impl Körper {
    pub fn stabwerte(&self) -> R<[f64; 5]> {
        if self.flaeche {
            return Err("Für Schalen sind keine Stabprofile zulässig.".into());
        }
        if self.beton_gurt.is_some()
            && (self.stahlprofil.is_some() || self.bogen.is_some() || self.verhalten.is_some())
        {
            return Err("Betongurt nur bei geradem Normalstab ohne Stahlprofil".into());
        }
        let [a, iy, iz, j] = match (&self.stahlprofil, &self.kaltprofil, &self.beton_gurt) {
            (Some(p), None, None) => p.fem(self.b, self.h)?,
            (None, Some(p), None) => p.fem(self.b, self.h)?,
            (None, None, Some(p)) => p.fem(self.b, self.h)?,
            (None, None, None) => Netz::rechteck(self.b, self.h),
            _ => {
                return Err(format!(
                    "{} · Konkurrierende Stabprofile. Genau ein Profil zuordnen.",
                    self.id
                ))
            }
        };
        let g = match self.g_gpa {
            Some(g) => g * 1e6,
            None => self.e_gpa * 1e6 / (2. * (1. + self.nu.ok_or("Querdehnzahl fehlt.")?)),
        };
        if ![a, iy, iz, j, g].iter().all(|v| v.is_finite() && *v > 0.)
            || a > self.b * self.h * (1. + 1e-8)
            || iy > a * self.h.powi(2) / 4.
            || iz > a * self.b.powi(2) / 4.
            || j > (iy + iz) * (1. + 1e-6)
        {
            return Err("Fläche, Trägheitsmomente, Torsionskonstante und Schubmodul mit dem Profil abgleichen.".into());
        }
        Ok([a, iy, iz, j, g])
    }

    pub fn grenzen(&self) -> Option<[Punkt; 2]> {
        if self.kontur.is_empty() {
            return self.punkte;
        }
        let a = *self.kontur.first()?;
        Some([a, *self.kontur.get(1)?])
    }
    pub(crate) fn eckpunkte(&self) -> Vec<Punkt> {
        if let Some(b) = &self.bogen {
            if let Ok(teile) = b.zerlegen(self) {
                return teile.iter().flat_map(Körper::eckpunkte).collect();
            }
        }
        if self.flaeche {
            crate::polygon::ringe(self)
                .ok()
                .and_then(|v| v.into_iter().next())
                .unwrap_or_default()
        } else {
            self.punkte
                .into_iter()
                .flatten()
                .map(|q| plus(q, self.versatz.unwrap_or_default()))
                .collect()
        }
    }
}
impl System {
    pub fn quelle(p: &Plan) -> Self {
        let mut s = Self {
            name: p.name.clone(),
            revision: p.bezug.revision.clone(),
            hoehen: p
                .ebenen
                .iter()
                .cloned()
                .zip(p.geschosse.iter().map(|g| g.ffb))
                .collect(),
            teilung: 2,
            ..Default::default()
        };
        for t in &p.teile {
            let q = &t.fach;
            let mut k = Körper {
                id: t.token.clone(),
                geschoss: p.ebenen[t.geschoss].clone(),
                rolle: q.rolle,
                flaeche: matches!(t.art.as_str(), "Decke" | "Wand" | "Gründung" | "Kern")
                    || !q.kontur.is_empty()
                    || t.art == "Dach" && q.linie.is_none(),
                punkte: q.linie,
                bogen: q.bogen.clone(),
                versatz: q.exzentrizitaet_m,
                b: t.dicke,
                h: t.hoehe,
                material: q.material.clone().unwrap_or_default(),
                e_gpa: q.e_gpa.unwrap_or_default(),
                nu: q.nu,
                wichte: q.wichte,
                offen: q.annahmen.join(" · "),
                grund: format!("PLAN · {}", t.art),
                ..Default::default()
            };
            if !q.kontur.is_empty() {
                k.kontur = q.kontur.clone();
                k.punkte = None;
            } else if let Some([a, b]) = q.bereich.filter(|_| q.linie.is_none()) {
                let (z0, z1) = if matches!(t.art.as_str(), "Wand" | "Stütze") {
                    (a, b)
                } else {
                    ((a + b) / 2., (a + b) / 2.)
                };
                k.punkte = Some([[t.a.x, t.a.y, z0], [t.b.x, t.b.y, z1]]);
                if t.art == "Stütze" {
                    k.h = 0.;
                }
            }
            k.aussparungen = q.aussparungen.clone();
            if q.anschluss.as_deref() == Some("starr") {
                k.gelenke = Some([false; 2]);
            }
            for l in &q.lasten {
                let f = match l.betrag {
                    Lastwert::PunktKn(_) => {
                        k.offen.push_str(" Punktlastort ergänzen.");
                        continue;
                    }
                    Lastwert::LinieKnM(v) if !k.flaeche => v,
                    Lastwert::FlaecheKnM2(v) if k.flaeche => v,
                    _ => {
                        k.offen.push_str(" Lastverteilung prüfen.");
                        continue;
                    }
                };
                s.lasten.push(Last {
                    id: t.token.clone(),
                    fall: l.fall.clone(),
                    v: l.richtung.map(|x| x * f),
                    lokal: l.achsen == Achsen::Lokal,
                    manuelles_gewicht: l.eigengewicht,
                    ..Default::default()
                });
            }
            s.teile.push(k)
        }
        s
    }
    pub fn regeln(&mut self, p: &Plan) {
        for k in &mut self.teile {
            if k.gesperrt {
                continue;
            }
            if let Some(i) = p.index(&k.id) {
                let t = &p.teile[i];
                if k.rolle == Rolle::Offen {
                    match t.art.as_str() {
                        "Linie" | "Maß" | "Kreis" => {
                            k.rolle = Rolle::Nichttragend;
                            k.grund = "Zeichenhilfe ohne eigenen Lastabtrag".into()
                        }
                        "Stütze" | "Träger" | "Dachstab" | "Wand" | "Decke" | "Gründung"
                        | "Kern" | "Dach" => {
                            k.rolle = Rolle::Tragend;
                            k.grund = format!(
                                "{} · mögliche Tragfunktion. Alternative als nichttragend prüfen.",
                                t.art
                            )
                        }
                        _ => {}
                    }
                }
                if let Some(g) = p.geschosse.get(t.geschoss) {
                    if t.token == g.platte || t.art == "Dach" {
                        if let Some([a, b]) = t.fach.bereich {
                            k.grund=format!("PLAN · {} · Rohplatte von {a:.4} bis {b:.4} m. Mittelfläche bei {:.4} m. {} Öffnungen. Tragwirkung und Auflager prüfen.",t.art,(a+b)/2.,t.fach.aussparungen.len());
                        }
                    } else if t.art == "Bodenaufbau" {
                        k.grund = format!(
                            "PLAN · Aufbau {:.4} m als Lastquelle prüfen. Gehört zur Platte {}.",
                            g.aufbau, g.platte
                        );
                    } else if t.art == "Treppe" {
                        k.grund=format!("PLAN · Öffnung in {} berücksichtigt. Treppenlauf und Lastabtrag separat zuordnen.",t.bezug.as_deref().unwrap_or_default());
                    }
                }
                if k.punkte.is_none()
                    && k.kontur.is_empty()
                    && !k.flaeche
                    && matches!(t.art.as_str(), "Stütze" | "Träger" | "Dachstab")
                {
                    if let Some(&z) = self.hoehen.get(&k.geschoss) {
                        if t.art == "Stütze" && t.hoehe > 0. {
                            k.punkte = Some([[t.a.x, t.a.y, z], [t.a.x, t.a.y, z + t.hoehe]]);
                            k.h = 0.;
                            k.grund.push_str(" Senkrechte Achse ab Geschossunterkante vorgeschlagen. Zweites Querschnittsmaß angeben.");
                        } else if t.laenge() > 1e-6 && t.art == "Träger" {
                            k.punkte = Some([[t.a.x, t.a.y, z], [t.b.x, t.b.y, z]]);
                            k.grund.push_str(" Waagrechte Achse auf Geschosskote vorgeschlagen. Höhenversatz prüfen.");
                        }
                    }
                }
                if t.art == "Wand"
                    && t.fach.bim.is_none()
                    && t.fach.linie.is_none()
                    && t.fach.kontur.is_empty()
                    && t.fach.bereich.is_none()
                {
                    if let Some(&z) = self.hoehen.get(&k.geschoss).filter(|_| t.hoehe > 0.) {
                        let (unten, oben) = if let Some(g) = p
                            .geschosse
                            .get(t.geschoss)
                            .filter(|g| (g.ffb - z).abs() < 1e-8)
                        {
                            (
                                g.mitte,
                                if (t.hoehe - g.licht).abs() < 1e-7 {
                                    g.oben
                                } else {
                                    z + t.hoehe
                                },
                            )
                        } else {
                            (z, z + t.hoehe)
                        };
                        k.kontur =
                            crate::polygon::rechteck([[t.a.x, t.a.y, unten], [t.b.x, t.b.y, oben]]);
                        k.punkte = None;
                        k.loecher.clear();
                        if !k.offen.contains("Geänderte Quelle") {
                            k.offen = t.fach.annahmen.join(" · ");
                        }
                        for o in p
                            .teile
                            .iter()
                            .filter(|o| o.bezug.as_ref() == Some(&t.token))
                        {
                            if let Some(h) = o.fach.bruestung_m.filter(|_| o.hoehe > 0.) {
                                k.loecher
                                    .push([[o.a.x, o.a.y, z + h], [o.b.x, o.b.y, z + h + o.hoehe]]);
                            } else {
                                k.offen.push_str(&format!(
                                    " {} · Brüstung und Höhe ergänzen",
                                    o.token
                                ));
                            }
                        }
                        k.grund=format!("PLAN-Wandachse ab FFB {z:.4} m · Höhe {:.4} m. Vorschlag für die Schale von {unten:.4} bis {oben:.4} m. Anschluss an Plattenmitten, Öffnungen und Eigengewicht der Verlängerung prüfen.",t.hoehe);
                    } else if k.punkte.is_none() {
                        k.offen = "Höhenlage der Wand und Öffnungen prüfen".into();
                    }
                }
                if matches!(t.art.as_str(), "Fenster" | "Tür")
                    && t.bezug.is_some()
                    && k.rolle == Rolle::Offen
                {
                    k.rolle = Rolle::Nichttragend;
                    k.grund = format!(
                        "Öffnung in {}. Rand und Lasten prüfen.",
                        t.bezug.as_deref().unwrap_or_default()
                    );
                }
            }
            if k.rolle == Rolle::Tragend {
                if k.gelenke.is_none() {
                    k.gelenke = Some([false; 2]);
                    k.grund
                        .push_str(" Gemeinsame Knoten für durchgehende Wirkung. Gelenke prüfen.");
                }
                if k.versatz.is_none() {
                    k.versatz = Some([0.; 3]);
                    k.grund
                        .push_str(" Zentriert vorgeschlagen. Achslage prüfen.");
                }
            }
        }
        if self.lager.is_empty() && self.linienlager.is_empty() && self.auflagerflaechen.is_empty()
        {
            let tief = self
                .teile
                .iter()
                .filter(|t| t.rolle == Rolle::Tragend)
                .flat_map(Körper::eckpunkte)
                .map(|a| a[2])
                .fold(f64::INFINITY, f64::min);
            for t in self
                .teile
                .iter()
                .filter(|t| t.rolle == Rolle::Tragend && !t.gesperrt)
            {
                let ecken = t.eckpunkte();
                if let Some(a) = ecken.first() {
                    if ecken.iter().any(|b| a[2] != b[2]) {
                        for ort in ecken {
                            if ort[2] == tief && !self.lager.iter().any(|l| l.ort == ort) {
                                self.lager.push(Lager {
                                    ort,
                                    fix: [true; 6],
                                    ..Default::default()
                                });
                            }
                        }
                    }
                }
            }
            if !self.lager.is_empty() {
                self.annahmen.push_str(
                    " Vorschlag am tiefsten Fußpunkt eingespannt. Boden und Lagerfreiheit prüfen.",
                );
            }
        }
        self.bestaetigt.clear();
    }
    pub fn stand(&self, p: &Plan) -> String {
        let mut s = self.clone();
        s.bestaetigt.clear();
        hash(&("struct-linear-3", &p.bezug, s))
    }
    /// Für Quelldateien ohne eingebettete Modellkennung. Eine lokale Eingabe
    /// darf die Kennung eines bestehenden Auftrags oder einer Datei nie ersetzen.
    pub fn modell<'a>(
        &'a self,
        p: &'a Plan,
        auftrag: Option<&'a serde_json::Value>,
    ) -> R<Option<&'a str>> {
        let fest = auftrag
            .and_then(|a| a["modelId"].as_str())
            .or(p.modell.as_deref());
        let id = self.modellkennung.as_str();
        if id.is_empty() {
            return Ok(fest);
        }
        if p.pfad.is_none()
            || p.bezug.beispiel
            || id != id.trim()
            || id.len() > 255
            || id.chars().any(char::is_control)
            || fest.is_some_and(|s| s != id)
            || p.modell.as_deref().is_some_and(|s| s != id)
        {
            return Err("Die lokale Modellkennung muss zur geöffneten PLAN-Datei und zum verknüpften Auftrag passen.".into());
        }
        Ok(Some(id))
    }
    pub fn faelle(&self) -> Vec<String> {
        self.lasten
            .iter()
            .map(|l| l.fall.clone())
            .chain(self.stuetzwand.iter().flat_map(|v| v.faelle()))
            .collect::<BTreeSet<_>>()
            .into_iter()
            .collect()
    }
    pub fn netz(&self, p: &Plan) -> R<Netz> {
        self.modell(p, None)?;
        if let Some(q) = &self.netzfolge {
            q.pruefen(self)?;
        }
        if let Some(b) = &self.ersatzbeben {
            b.aktuell(self, p)?;
        }
        for t in self.teile.iter().filter(|t| t.kaltprofil.is_some()) {
            if t.flaeche
                || t.bogen.is_some()
                || t.stahlprofil.is_some()
                || t.beton_gurt.is_some()
                || t.planpunkt.is_some()
            {
                return Err(format!("{} · Kaltprofil nur für gerade Stäbe ohne weiteres Profil oder PLAN-Stahlbetonzuordnung.", t.id));
            }
        }
        let raumlasten = crate::lastmanager::pruefstand(self, p)?;
        crate::lastmodelle::pruefen(self, p)?;
        let wetter = self
            .wetter
            .as_ref()
            .map(|b| b.pruefen(self, p))
            .transpose()?;
        if let Some(v) = &self.stuetzwand {
            v.pruefen(self)?;
        }
        for t in &self.teile {
            if let Some(q) = &t.planpunkt {
                q.pruefen(t, p)?
            }
        }
        for l in &self.lasten {
            if l.gewichtshoehe.is_some()
                && (!l.eigengewicht
                    || l.thermisch
                    || l.modell.is_some()
                    || !self.teile.iter().any(|t| t.id == l.id && t.flaeche))
            {
                return Err(
                    "Eine Höhenbegrenzung ist nur beim Eigengewicht einer Schale zulässig.".into(),
                );
            }
            if let Some(q) = &l.linie {
                let t = self
                    .teile
                    .iter()
                    .find(|t| t.id == l.id)
                    .ok_or("Schale der Streckenlast fehlt.")?;
                q.pruefen(l, t)?;
            }
            if !l.thermisch {
                if !l.brandbeleg.is_empty() {
                    return Err(format!(
                        "{} · Brandbegründung an mechanischer Last entfernen",
                        l.fall
                    ));
                }
                continue;
            }
            if !self
                .norm
                .as_ref()
                .and_then(|n| n.aktionen.get(&l.fall))
                .is_some_and(|a| a.art == crate::norm::Art::Ad)
                || l.brandbeleg.trim().len() < 8
                || self.lasten.iter().filter(|x| x.fall == l.fall).count() != 1
                || !l.id.is_empty()
                || !l.quelle.is_empty()
                || l.v != [0.; 3]
                || l.moment.is_some()
                || l.punkt.is_some()
                || l.lokal
                || l.eigengewicht
                || l.manuelles_gewicht
                || l.modell.is_some()
                || self
                    .kombinationen
                    .iter()
                    .any(|k| k.faktoren.contains_key(&l.fall))
            {
                return Err(format!("{} · Reiner Temperaturbrand benötigt eine eigene außergewöhnliche Einwirkung Ad ohne mechanischen Lastanteil sowie eine Begründung zur Behandlung thermischer Zwängungen.",l.fall));
            }
        }
        if let Some(a) = &self.norm {
            let design = a.bilden(self)?;
            if let Some(q) = &wetter {
                q.fallbildung(&design)?;
            }
            if let Some(b) = raumlasten {
                b.fallbildung(&design)?;
            }
            for l in self.lasten.iter().filter(|l| l.thermisch) {
                if !design.iter().any(|k| {
                    k.kind == "ULS_ACC"
                        && k.factors.get(&l.fall) == Some(&1.)
                        && k.factors.iter().any(|(x, f)| {
                            x != &l.fall && *f != 0. && a.aktionen[x].art != crate::norm::Art::Ad
                        })
                }) {
                    return Err(format!(
                        "{} · Brand ohne zugehörige mechanische G/Q-Kombination.",
                        l.fall
                    ));
                }
            }
            let mut s = self.clone();
            s.norm = None;
            s.kombinationen.extend(design.iter().map(|f| f.kombi()));
            let mut m = s.aus_einwirkungen(p)?;
            if let Some(q) = &wetter {
                q.vergleichen(&m)?;
            }
            m.regelstand = hash(&(a, &design, &self.kombinationen));
            m.design = design;
            if let Some(b) = &self.ersatzbeben {
                b.aufbringen(self, &mut m)?;
            }
            return self.netz_abschliessen(m);
        }
        self.netz_abschliessen(self.aus_einwirkungen(p)?)
    }
    // Schnittgeometrie erst nach der Zuordnung der Schalenformulierung,
    // Zusammenführung der Bogenabschnitte und allen zusätzlichen Fällen.
    fn netz_abschliessen(&self, m: Netz) -> R<Netz> {
        netzumfang(&m, self.iteration.is_some())?;
        if let Some(v) = &self.schnitte {
            v.pruefen(self, &m)?;
        }
        Ok(m)
    }
    fn aus_einwirkungen(&self, p: &Plan) -> R<Netz> {
        crate::ideal::pruefen(self, p)?;
        for t in self.teile.iter().filter(|t| t.rolle == Rolle::Tragend) {
            crate::stabschnitt::pruefen(t)?;
        }
        let orte = self.anker()?;
        let mut m = if self
            .teile
            .iter()
            .any(|t| t.bogen.is_some() && t.rolle == Rolle::Tragend)
        {
            crate::kurve::netz(self, p, &orte)?
        } else {
            self.linear(p, &orte)?
        };
        crate::ideal::dacharme(self, p, &mut m)?;
        self.koppeln(&mut m, &orte)?;
        m.innenrotation = self.innenrotation;
        if m.innenrotation
            && (m.schalen.is_empty()
                || !m.orthotrop.is_empty()
                || !m.segmentbasis.is_empty()
                || m.schalen.iter().any(|t| t.0.len() != 3))
        {
            return Err("Schalen mit inneren Rotationen brauchen ebene, isotrope und je Element homogene Dreiecksflächen. Beim Standardansatz bleiben oder die Elementwahl prüfen.".into());
        }
        netzumfang(&m, self.iteration.is_some())?;
        for t in self.teile.iter().filter(|t| t.verhalten.is_some()) {
            if t.flaeche || t.bogen.is_some() || t.rolle != Rolle::Tragend {
                return Err(format!(
                    "{} · Sonderverhalten nur für gerade Tragstäbe",
                    t.id
                ));
            }
            let art = t.verhalten.unwrap();
            let axial = art != Verhalten::ZweiteOrdnung;
            if axial
                && (t.gelenke != Some([true; 2])
                    || self
                        .lasten
                        .iter()
                        .any(|l| l.id == t.id && l.punkt.is_none()))
            {
                return Err(format!("{} · reiner Axialstab braucht beide Biegegelenke und nur Knotenlasten an den Enden",t.id));
            }
            if !axial && (t.gelenke != Some([false; 2]) || self.teilung < 2) {
                return Err(format!("{} · II. Ordnung erfordert mindestens Teilung 2 und Stabenden ohne lokale Freigabe",t.id));
            }
            let mut count = 0;
            for (i, _) in m.staebe.iter().enumerate().filter(|(_, b)| b.4 == t.id) {
                count += 1;
                m.verhalten.insert(i, art);
            }
            if count == 0 || axial && count != 1 {
                return Err(format!(
                    "{} · Axialstab an jedem Zwischenanschluss in einzelne Stäbe aufteilen",
                    t.id
                ));
            }
        }
        for l in &self.lager {
            let i = m.knoten(l.ort);
            if let Some(k) = l.kontakt {
                for (j, d) in k.into_iter().enumerate() {
                    if d == 0 {
                        continue;
                    }
                    if !matches!(d, -1 | 1) || (!l.fix[j] && l.feder[j] <= 0.) {
                        return Err(format!(
                            "K{i} · Kontakt braucht Fixierung oder positive Feder in Richtung {}",
                            j + 1
                        ));
                    }
                    m.kontakt.insert((i, j), d);
                }
            }
        }
        if !m.verhalten.is_empty() || !m.kontakt.is_empty() || m.polster.iter().any(|q| q.einseitig)
        {
            let it = self
                .iteration
                .ok_or("Unter Netz und Lauf Lastschritte und Konvergenzkontrolle aktivieren")?;
            if !(1..=100).contains(&it.schritte)
                || !(2..=200).contains(&it.limit)
                || !(1e-10..=1e-5).contains(&it.toleranz)
            {
                return Err(
                    "Lastschritte 1–100, Iterationen 2–200, relative Toleranz 1e-10 bis 1e-5"
                        .into(),
                );
            }
            if (m.verhalten.len() + m.kontakt.len() + m.polster.len())
                * it.schritte
                * m.faelle.len()
                > 300000
            {
                return Err(
                    "Lastschrittprotokoll zu groß · weniger Schritte oder Fälle wählen".into(),
                );
            }
            m.iteration = Some(it);
        } else if self.iteration.is_some() {
            return Err("Kein einseitiger Kontakt oder Sonderstab definiert. Lastschritte deaktivieren oder Verhalten wählen.".into());
        }
        crate::brettsperrholz::einsetzen(self, &mut m)?;
        Ok(m)
    }
    /// Ein gemeinsamer Ansatz für das Tragwerk und die gesondert untersuchte
    /// Lagerungsvariante. Die zugelassenen Knoten bestimmt das übergebene Netz.
    pub(crate) fn lager_einsetzen(
        &self,
        m: &mut Netz,
        anteile: &BTreeMap<String, BTreeMap<usize, f64>>,
        zulässig: impl Fn(usize, Punkt) -> bool,
    ) -> R<()> {
        for l in &self.lager {
            let i = m.knoten(l.ort);
            if !zulässig(i, l.ort)
                || !m.lager.insert(i)
                || l.feder
                    .iter()
                    .enumerate()
                    .any(|(j, &c)| !c.is_finite() || c < 0. || c > 0. && l.fix[j])
                || !(l.fix.iter().any(|x| *x) || l.feder.iter().any(|x| *x > 0.))
            {
                return Err(format!(
                    "Lager {:?} · Anschluss, Belegung oder Steifigkeit prüfen",
                    l.ort
                ));
            }
            m.fix.insert(i, l.fix);
            m.federn.insert(i, l.feder);
        }
        let einzellager = m.lager.clone();
        crate::linienlager::einsetzen(self, m)?;
        for t in &self.teile {
            if let Some(b) = &t.bettung {
                b.anschliessen(
                    t,
                    m,
                    anteile
                        .get(&t.id)
                        .ok_or("Flächenbettung ohne tragende Platte.")?,
                )?;
            }
        }
        crate::polster::einsetzen(self, m)?;
        m.verteilt = m.lager.difference(&einzellager).copied().collect();
        if m.lager.is_empty() {
            return Err("Keine Lager definiert".into());
        }
        Ok(())
    }
    pub(crate) fn linear(&self, p: &Plan, orte: &[[Punkt; 2]]) -> R<Netz> {
        if self.teile.len() > 25000 || self.lasten.len() > 4096 || self.lager.len() > 6000 {
            return Err("Modell überschreitet die Kapazität des lokalen Solvers.".into());
        }
        if self.name.trim().is_empty() || self.revision.trim().is_empty() {
            return Err("Projekt und Revision ergänzen.".into());
        }
        if !(1..=24).contains(&self.teilung) {
            return Err("Teilung von 1 bis 24 wählen.".into());
        }
        let mut ids = BTreeSet::new();
        for t in &self.teile {
            if t.id.trim().is_empty() || !ids.insert(t.id.as_str()) {
                return Err(format!("Fehlende oder doppelte Kennung · {}", t.id));
            }
            if t.rolle == Rolle::Offen || !t.offen.trim().is_empty() {
                return Err(format!("{} · Zuordnung oder Annahme offen", t.id));
            }
            if t.rolle == Rolle::Ersetzt
                && !self
                    .teile
                    .iter()
                    .any(|x| x.id == t.ersatz && x.rolle == Rolle::Tragend)
            {
                return Err(format!("{} · tragender Ersatz fehlt", t.id));
            }
        }
        for t in &p.teile {
            if !ids.contains(t.token.as_str()) {
                return Err(format!("{} fehlt in der Bilanz", t.token));
            }
        }
        let mut m = Netz::default();
        m.faelle = self.faelle();
        if self.ersatzbeben.is_some() {
            m.faelle
                .extend(crate::erdbeben::ersatz::FAELLE.map(str::to_string));
        }
        if m.faelle.is_empty() || m.faelle.iter().any(|x| x.trim().is_empty()) {
            return Err("Lastfall mit Kennung ergänzen".into());
        }
        let basis = m.faelle.clone();
        m.basisanzahl = basis.len();
        for k in &self.kombinationen {
            if k.name.trim().is_empty()
                || m.faelle.contains(&k.name)
                || k.faktoren.keys().any(|x| !basis.contains(x))
                || k.faktoren.values().any(|x| !x.is_finite())
                || !k.faktoren.values().any(|v| *v != 0.)
            {
                return Err(format!(
                    "Kombination {} · Name oder Faktoren prüfen",
                    k.name
                ));
            }
            m.faelle.push(k.name.clone());
        }
        if m.faelle.len() > 512 {
            return Err("Höchstens 512 Lastfälle einschließlich Kombinationen".into());
        }
        let mut anker: Vec<_> = orte.iter().flatten().copied().collect();
        let mut ringe = BTreeMap::new();
        crate::linienlager::anker(self, &mut anker)?;
        for l in &self.lager {
            anker.push(l.ort)
        }
        for l in &self.lasten {
            if let Some(o) = l.punkt {
                anker.push(o)
            }
        }
        let mut aktiv = vec![];
        for t in self.teile.iter().filter(|t| t.rolle == Rolle::Tragend) {
            let [mut a, mut b] = t
                .grenzen()
                .ok_or_else(|| format!("{} · räumliche Geometrie fehlt", t.id))?;
            let e = t
                .versatz
                .ok_or_else(|| format!("{} · Versatz fehlt", t.id))?;
            if [a, b, e]
                .iter()
                .flatten()
                .any(|v| !v.is_finite() || v.abs() > 1e6)
            {
                return Err(format!("{} · XYZ außerhalb des Rechenbereichs", t.id));
            }
            a = plus(a, e);
            b = plus(b, e);
            if t.gelenke.is_none() || t.flaeche && t.gelenke != Some([false; 2]) {
                return Err(format!("{} · Kopplung der Freiheitsgrade prüfen", t.id));
            }
            if t.material.trim().is_empty()
                || !t.e_gpa.is_finite()
                || t.e_gpa <= 0.
                || !t.nu.is_some_and(|v| (-0.99..0.5).contains(&v))
            {
                return Err(format!("{} · Material, E oder ν fehlen", t.id));
            }
            if !t.b.is_finite()
                || t.b <= 0.
                || (!t.flaeche && (!t.h.is_finite() || t.h <= 0.))
                || norm(minus(a, b)) < 1e-6
            {
                return Err(format!("{} · Querschnitt oder Abmessungen prüfen", t.id));
            }
            if t.kaltprofil.is_some()
                || t.stahlprofil.is_some()
                || t.g_gpa.is_some()
                || t.beton_gurt.is_some()
            {
                let q = t.stabwerte().map_err(|e| format!("{} · {e}", t.id))?;
                m.querschnitte.insert(t.id.clone(), q);
            }
            m.material
                .insert(t.id.clone(), [t.e_gpa * 1e6, t.nu.unwrap()]);
            if !t.flaeche && (!t.kontur.is_empty() || !t.aussparungen.is_empty()) {
                return Err(format!("{} · Flächenränder an Stabachse", t.id));
            }
            if t.flaeche {
                let r = crate::polygon::ringe(t).map_err(|e| format!("{} · {e}", t.id))?;
                anker.extend(r.iter().flatten().copied());
                ringe.insert(&t.id, r);
            } else {
                anker.extend([a, b]);
            }
            aktiv.push((t, a, b));
        }
        if aktiv.is_empty() {
            return Err("Keine tragenden Körper".into());
        }
        let mut anteile: BTreeMap<String, BTreeMap<usize, f64>> = BTreeMap::new();
        let mut achsen = BTreeMap::new();
        let mut belegt = BTreeSet::new();
        let mut flaechen = vec![];
        let mut anschluesse = vec![];
        {
            for (id, r) in &ringe {
                for rand in r {
                    for (&a, &b) in rand.iter().zip(rand.iter().cycle().skip(1)) {
                        anschluesse.push((*id, a, b));
                    }
                }
            }
            for &(t, a, b) in &aktiv {
                if !t.flaeche {
                    anschluesse.push((&t.id, a, b))
                }
            }
        }
        let messkanten = crate::bauwerkslauf::schnitte::netzlinien(self)?;
        let mut gemeinsam = anschluesse.clone();
        for (kennung, a, b) in &messkanten {
            anker.extend([*a, *b]);
            gemeinsam.push((kennung, *a, *b));
        }
        let mut linien = crate::schnitt::sammeln(&ringe, &gemeinsam, &mut anker)?;
        crate::ideal::dachlinien(self, p, &mut anker, &mut linien)?;
        let mut vorab = crate::polygon::gemeinsam(&ringe, &mut anker, &linien, self.zielweite)?;
        crate::netzpruefung::lokal::verdichten(
            &self.verdichtung,
            self.schnitte.as_ref(),
            &mut vorab,
            &mut anker,
            self.teilung,
        )?;
        for (t, a, b) in aktiv {
            let weights = anteile.entry(t.id.clone()).or_default();
            let d = minus(b, a);
            if t.flaeche {
                let rand = vorab
                    .remove(&t.id)
                    .ok_or("Schale fehlt im gemeinsamen Grundnetz.")?;
                for (id, alt) in &flaechen {
                    if crate::polygon::ueberlappung(alt, &rand) {
                        return Err(format!("{} und {id} · Schalen überlappen sich", t.id));
                    }
                }
                for &(id, start, ende) in &anschluesse {
                    if id != &t.id && rand.ungeteilt(start, ende) {
                        return Err(format!("{} und {id} · Anschluss schneidet eine Zelle. Am Schnitt teilen und gemeinsame Kanten anlegen.",t.id));
                    }
                }
                achsen.insert(&t.id, rand.achsen);
                rand.einbauen(&mut m, t, self.teilung, weights, &mut belegt)
                    .map_err(|e| format!("{} · {e}", t.id))?;
                flaechen.push((&t.id, rand));
            } else {
                if !t.loecher.is_empty() {
                    return Err(format!(
                        "{} · Stab mit Öffnung gesondert idealisieren",
                        t.id
                    ));
                }
                achsen.insert(&t.id, crate::stabschnitt::achsen(d));
                let mut schnitt = vec![0., 1.];
                {
                    schnitt.extend(
                        anker
                            .iter()
                            .filter_map(|&p| crate::polygon::parameter(a, b, p)),
                    );
                    schnitt.sort_by(f64::total_cmp);
                    schnitt.dedup_by(|x, y| (*x - *y).abs() < 1e-8);
                    let grob = schnitt.clone();
                    for paar in grob.windows(2) {
                        for j in 1..if matches!(
                            t.verhalten,
                            Some(Verhalten::NurZug | Verhalten::NurDruck)
                        ) {
                            1
                        } else {
                            self.teilung
                        } {
                            schnitt.push(
                                paar[0] + (paar[1] - paar[0]) * j as f64 / self.teilung as f64,
                            );
                        }
                    }
                }
                schnitt.sort_by(f64::total_cmp);
                schnitt.dedup_by(|x, y| (*x - *y).abs() < 1e-8);
                for ab in schnitt.windows(2) {
                    let [i, j] = [ab[0], ab[1]].map(|r| m.knoten(plus(a, d.map(|x| x * r))));
                    let l = norm(minus(m.punkte[i], m.punkte[j]));
                    for k in [i, j] {
                        *weights.entry(k).or_default() += l / 2.;
                    }
                    let [ga, gb] = t.gelenke.unwrap();
                    m.frei
                        .insert(m.staebe.len(), [ga && ab[0] == 0., gb && ab[1] == 1.]);
                    if !belegt.insert([i.min(j), i.max(j), usize::MAX, usize::MAX]) {
                        return Err(format!("{} · doppelter Stab", t.id));
                    }
                    m.staebe.push((i, j, t.b, t.h, t.id.clone()));
                }
            }
            if weights.is_empty() {
                return Err(format!("{} · keine Elemente übrig", t.id));
            }
            netzumfang(&m, self.iteration.is_some())?;
        }
        self.lager_einsetzen(&mut m, &anteile, |i, p| {
            anteile.values().any(|w| w.contains_key(&i))
                || orte.iter().any(|[a, _]| norm(minus(*a, p)) < 1e-9)
        })?;
        let mut eigen = BTreeSet::new();
        m.eingabezeilen = vec![[0.; 6]; self.lasten.len()];
        for (zeile, l) in self.lasten.iter().enumerate() {
            // Für Ad ohne direkte Ersatzkraft bleibt der Lastvektor null.
            // Der Ereignisfaktor gehört trotzdem zur außergewöhnlichen Kombination.
            if l.thermisch {
                continue;
            }
            let t = self
                .teile
                .iter()
                .find(|t| t.id == l.id)
                .ok_or_else(|| format!("Last {} · {} fehlt", l.fall, l.id))?;
            let w = anteile
                .get(&l.id)
                .ok_or_else(|| format!("Last auf {} · tragenden Empfänger auswählen", l.id))?;
            let mut v = l.v;
            if !l.quelle.is_empty() && !ids.contains(l.quelle.as_str()) {
                return Err(format!("{} · unbekannte Lastquelle {}", l.fall, l.quelle));
            }
            if l.manuelles_gewicht && (!eigen.insert(&l.id) || l.eigengewicht) {
                return Err(format!("{} · doppeltes Eigengewicht", t.id));
            }
            if l.eigengewicht {
                if !eigen.insert(&l.id) || l.punkt.is_some() || l.lokal || v != [0.; 3] {
                    return Err(format!(
                        "{} · doppeltes oder widersprüchliches Eigengewicht",
                        t.id
                    ));
                }
                let gamma = t
                    .wichte
                    .filter(|x| *x > 0.)
                    .ok_or_else(|| format!("{} · Wichte fehlt", t.id))?;
                v[2] = if let Some(q) = m.querschnitte.get(&t.id) {
                    -gamma * q[0]
                } else {
                    -gamma * t.b * if t.flaeche { 1. } else { t.h }
                };
            }
            let mut moment = l.moment.unwrap_or_default();
            if l.moment.is_some() && (l.punkt.is_none() || l.manuelles_gewicht || l.eigengewicht) {
                return Err(format!("{} · Einzelmoment braucht einen Angriffspunkt und eine eigene Lastzeile ohne Eigengewicht",t.id));
            }
            if v.iter().chain(&moment).any(|x| !x.is_finite())
                || norm(v) == 0. && norm(moment) == 0.
            {
                return Err(format!("{} · Lastbetrag fehlt", t.id));
            }
            if l.lokal {
                let basis = achsen[&l.id];
                v = std::array::from_fn(|i| (0..3).map(|j| v[j] * basis[j][i]).sum());
                moment = std::array::from_fn(|i| (0..3).map(|j| moment[j] * basis[j][i]).sum());
            }
            let punkt = l.punkt.map(|q| m.knoten(q));
            if punkt.is_some_and(|i| !w.contains_key(&i)) {
                return Err(format!("{} · Punktlast ohne Anschluss", t.id));
            }
            let fall = basis.iter().position(|k| k == &l.fall).unwrap();
            if punkt.is_none() && !t.flaeche {
                let [a, b]: [Punkt; 2] = t.eckpunkte().try_into().map_err(|_| {
                    format!("{} · keine eindeutige Stabachse zur Lastbilanz.", t.id)
                })?;
                let laenge = crate::fem::norm(minus(b, a));
                let [x, y, z] = v.map(|d| d * laenge);
                crate::bauwerkslauf::schnitte::addiere(
                    &mut m.eingabezeilen[zeile],
                    [x, y, z, 0., 0., 0.],
                    plus(a, b).map(|d| 0.5 * d),
                    1.,
                );
                let q = m
                    .linien
                    .entry(t.id.clone())
                    .or_insert_with(|| vec![[0.; 3]; m.faelle.len()]);
                q[fall] = plus(q[fall], v);
                for (k, c) in self.kombinationen.iter().enumerate() {
                    if let Some(r) = c.faktoren.get(&l.fall) {
                        let j = k + basis.len();
                        q[j] = plus(q[j], v.map(|x| x * r));
                    }
                }
                continue;
            }
            let zonen = if let Some(q) = l.raum.as_ref().filter(|r| !r.kontur.is_empty()) {
                Some(q.netz(&l.id, &m)?)
            } else if let Some(b) = l.gewichtshoehe {
                Some(crate::streckenlast::band(&m, t, l, b)?)
            } else if let Some(q) = &l.linie {
                q.pruefen(l, t)?;
                Some(q.anteile(&m, &t.id)?)
            } else {
                crate::lastmodelle::verteilt(l, t, &m, w)?
            };
            for (&i, &a) in zonen.as_ref().unwrap_or(w) {
                if punkt.is_some_and(|k| k != i) {
                    continue;
                }
                let [x, y, z] = v;
                let [mx, my, mz] = moment;
                crate::bauwerkslauf::schnitte::addiere(
                    &mut m.eingabezeilen[zeile],
                    [x, y, z, mx, my, mz],
                    m.punkte[i],
                    if punkt.is_some() { 1. } else { a },
                );
                for (j, &z) in v
                    .iter()
                    .chain(&moment)
                    .enumerate()
                    .filter(|(_, v)| **v != 0.)
                {
                    let f = z * if punkt.is_some() { 1. } else { a };
                    // Auch gegenläufige Beiträge einzeln halten. Aus einer
                    // saldierten Kraft ließe sich z.B. die Eignung für die
                    // Erdbebenmasse nicht mehr sicher ableiten.
                    let grenze = if self.iteration.is_some() {
                        1_000_000
                    } else {
                        MAX_ANTWORTEN
                    };
                    if m.lasten.len() >= grenze {
                        return Err(format!("Mehr als {grenze} Knotenlastanteile einschließlich Kombinationen. Laststellungen und Netzumfang prüfen."));
                    }
                    m.lasten.push((i, j, f, fall));
                    for (k, c) in self.kombinationen.iter().enumerate() {
                        if let Some(r) = c.faktoren.get(&l.fall) {
                            if m.lasten.len() >= grenze {
                                return Err(format!("Mehr als {grenze} Knotenlastanteile einschließlich Kombinationen. Laststellungen und Netzumfang prüfen."));
                            }
                            m.lasten.push((i, j, f * r, k + basis.len()))
                        }
                    }
                }
            }
        }
        if let Some(v) = &self.stuetzwand {
            let anfang = m.lasten.len();
            v.aufbringen(self, &mut m, &basis)?;
            for &(i, j, x, k) in &m.lasten[anfang..] {
                if k >= m.basisanzahl {
                    continue;
                }
                let mut a = [0.; 6];
                a[j] = x;
                crate::bauwerkslauf::schnitte::addiere(
                    m.sonderlasten.entry(k).or_default(),
                    a,
                    m.punkte[i],
                    1.,
                );
            }
        }
        netzumfang(&m, self.iteration.is_some())?;
        Ok(m)
    }
}

impl System {
    pub fn grundriss(&self, p: &Plan, ebene: usize) -> Plan {
        use crate::plan::{Bauteil, Pt};
        let mut ansicht = Plan::lokaler_stand(p.bezug.clone());
        ansicht.ebenen.clear();
        for quelle in &self.teile {
            let abschnitte = quelle.bogen.as_ref().and_then(|b| b.zerlegen(quelle).ok());
            for t in abschnitte
                .as_deref()
                .unwrap_or(std::slice::from_ref(quelle))
            {
                let Some([a, b]) = t.grenzen() else { continue };
                let name = if t.geschoss.is_empty() {
                    "Ohne Ebene"
                } else {
                    t.geschoss.as_str()
                };
                let geschoss = ansicht
                    .ebenen
                    .iter()
                    .position(|v| v == name)
                    .unwrap_or_else(|| {
                        ansicht.ebenen.push(name.into());
                        ansicht.ebenen.len() - 1
                    });
                let v = t.versatz.unwrap_or_default();
                let xy = |x: Punkt| Pt {
                    x: x[0] + v[0],
                    y: x[1] + v[1],
                };
                ansicht.teile.push(Bauteil {
                    token: quelle.id.clone(),
                    fach: if t.flaeche {
                        let mut fach = crate::bilanz::Quelle::default();
                        if let Ok(mut r) = crate::polygon::ringe(t) {
                            fach.kontur = r.remove(0);
                            fach.aussparungen = r;
                        }
                        fach
                    } else {
                        Default::default()
                    },
                    art: if t.flaeche {
                        if a[2] == b[2] && t.kontur.iter().all(|p| p[2] == a[2]) {
                            "Decke"
                        } else {
                            "Wand"
                        }
                    } else {
                        "Träger"
                    }
                    .into(),
                    geschoss,
                    a: xy(a),
                    b: xy(b),
                    dicke: t.b,
                    hoehe: t.h,
                    bezug: None,
                });
            }
        }
        if ansicht.ebenen.is_empty() {
            ansicht.ebenen.push("Ohne Ebene".into());
        }
        ansicht.aktiv = ebene.min(ansicht.ebenen.len() - 1);
        ansicht
    }
    pub fn fortschreiben(&self, alt: &Plan, neu: &Plan) -> Self {
        let mut s = System::quelle(neu);
        s.eigenprobe = self.eigenprobe.clone();
        if s.eigenprobe.is_some() {
            s.aenderungen.push(
                "Schwingungsvergleich · Massen, Messpunkte und Bezugsformen erneut zuordnen."
                    .into(),
            );
        }
        s.teilung = self.teilung;
        s.zielweite = self.zielweite;
        s.innenrotation = self.innenrotation;
        s.schubkontrolle = self.schubkontrolle;
        s.kontrollnetz = self.kontrollnetz.clone();
        s.netzfolge = self.netzfolge.clone();
        s.wetter = self.wetter.clone();
        if s.wetter.is_some() {
            s.aenderungen.push("Gebäudelasten · Dach und Fassade, Öffnungen und Wetterstellungen an der neuen Revision prüfen und erneut übernehmen.".into());
        }
        if let Some(v) = s.kontrollnetz.as_mut().and_then(|v| v.lagerbild.as_mut()) {
            v.zuordnung.clear();
            for f in &mut v.flaechen {
                f.beleg.clear();
            }
            s.aenderungen.push("Zweite Lagerannahme · Punkte, Tragflächen, Beleg und Zuständigkeit nach dem Wechsel der PLAN-Revision prüfen.".into());
        }
        s.verdichtung = self.verdichtung.clone();
        s.schnitte = self.schnitte.clone();
        if let Some(plan) = s.schnitte.as_mut().filter(|v| !v.wege.is_empty()) {
            for v in &mut plan.wege {
                v.grundlage.clear();
            }
            s.aenderungen.push("Wegmessungen · Messorte, Bezugsfläche, Grenzwerte und Quellen für die neue PLAN-Revision belegen.".into());
        }
        if !s.verdichtung.is_empty() || s.schnitte.is_some() {
            s.aenderungen.push("Schnittlagen, Wandöffnungen und Verdichtungsbereiche an der neuen Geometrie überprüfen.".into());
        }
        s.ersatzbeben = self.ersatzbeben.clone();
        if let Some(b) = &mut s.ersatzbeben {
            b.revision();
            s.aenderungen.push("Erdbeben · Massen, Geschosse, Modalbezug und Bemessungsspektrum an der neuen Revision prüfen.".into());
        }
        s.arme = self.arme.clone();
        s.norm = self.norm.clone();
        s.stuetzwand = self.stuetzwand.clone();
        s.raumlasten = self.raumlasten.clone();
        if let Some(r) = &mut s.raumlasten {
            r.stand.clear();
            s.aenderungen.push("Lastmanager · Raumgrenzen, Empfänger und bestehende Lasten mit der neuen Revision abgleichen.".into());
        }
        s.profile = self.profile.clone();
        s.linienlager = self.linienlager.clone();
        s.auflagerflaechen = self.auflagerflaechen.clone();
        if !s.auflagerflaechen.is_empty() {
            for auflager in &mut s.auflagerflaechen {
                auflager.beleg.clear();
            }
            s.aenderungen.push("Auflagerflächen · Lage, Abmessungen, Bettungsmodul und Kontakt für die neue PLAN-Revision belegen.".into());
        }
        if !self.linienlager.is_empty() {
            s.aenderungen
                .push("Linienlager mit den neuen Schalenrändern abgleichen.".into());
        }
        s.schichtplatten = self.schichtplatten.clone();
        for id in self.schichtplatten.keys() {
            s.aenderungen.push(format!("{id} · Aufbau und Faserrichtung der Schichtplatte anhand der neuen PLAN-Revision prüfen."));
        }
        s.iteration = self.iteration;
        let vorher = Self::quelle(alt);
        // Die Reihenfolge und der Geschossname können sich ändern. Eine lokale
        // Höhenkorrektur gehört ausschließlich zum selben Geschoss-Token.
        for (i, name) in neu.ebenen.iter().enumerate() {
            let altname = match neu.geschosse.get(i) {
                Some(g) => alt
                    .geschosse
                    .iter()
                    .position(|a| a.kennung == g.kennung)
                    .map(|j| &alt.ebenen[j]),
                None => Some(name),
            };
            if let Some(key) = altname {
                if self.hoehen.get(key) != vorher.hoehen.get(key) {
                    if let Some(&v) = self.hoehen.get(key) {
                        s.hoehen.insert(name.clone(), v);
                    } else {
                        s.hoehen.remove(name);
                    }
                    s.aenderungen.push(format!(
                        "{name} · Lokalen Höhenbezug beibehalten. Plattenanschlüsse prüfen."
                    ));
                }
            }
        }
        let mut vorschlag = s.clone();
        vorschlag.regeln(neu);
        let mut altvorschlag = vorher.clone();
        altvorschlag.hoehen = self.hoehen.clone();
        altvorschlag.regeln(alt);
        s.lager = if self.linienlager.is_empty()
            && self.auflagerflaechen.is_empty()
            && !self.lager.is_empty()
            && self.lager == altvorschlag.lager
        {
            vorschlag.lager.clone()
        } else {
            self.lager.clone()
        };
        let neu_last = std::mem::take(&mut s.lasten);
        let mut lokal = self.lasten.clone();
        let bisher = vorher.lasten;
        // Nur unveränderte PLAN-Lastgruppen vollständig ersetzen.
        for t in &neu.teile {
            let id = &t.token;
            let gruppe = |v: &Vec<Last>| {
                v.iter()
                    .filter(|l| &l.id == id)
                    .cloned()
                    .collect::<Vec<_>>()
            };
            let altlast = gruppe(&bisher);
            let planlast = gruppe(&neu_last);
            let eigene = gruppe(&lokal);
            if altlast != planlast {
                s.aenderungen
                    .push(format!("{id} · Lasten aus PLAN {altlast:?} → {planlast:?}"));
                if eigene == altlast {
                    lokal.retain(|l| &l.id != id);
                    lokal.extend(planlast);
                } else {
                    s.aenderungen.push(format!(
                        "{id} · Eigene Lasten beibehalten, mit neuer Quelle abgleichen."
                    ));
                }
            }
        }
        s.lasten = lokal;
        s.aenderungen.insert(
            0,
            format!(
                "{} → {} · {}",
                alt.bezug.revision,
                neu.bezug.revision,
                crate::bilanz::vergleich(alt, neu)
            ),
        );
        for t in &neu.teile {
            if alt.index(&t.token).is_none() {
                s.aenderungen.push(format!("{} · neu", t.token));
            }
        }
        s.kombinationen = self.kombinationen.clone();
        s.annahmen = self.annahmen.clone();
        for k in &self.teile {
            match (alt.index(&k.id), neu.index(&k.id)) {
                (Some(i), Some(j))
                    if alt.teile[i] == neu.teile[j]
                        && altvorschlag.teile[i].kontur == vorschlag.teile[j].kontur
                        && altvorschlag.teile[i].punkte == vorschlag.teile[j].punkte
                        && altvorschlag.teile[i].loecher == vorschlag.teile[j].loecher =>
                {
                    s.teile[j] = k.clone();
                    if k.geschoss == alt.ebenen[alt.teile[i].geschoss] {
                        s.teile[j].geschoss = neu.ebenen[neu.teile[j].geschoss].clone();
                    }
                }
                (Some(i), Some(j)) => {
                    let altteil = &alt.teile[alt.index(&k.id).unwrap()];
                    let neuteil = &neu.teile[j];
                    let a = serde_json::to_value(altteil).unwrap();
                    let b = serde_json::to_value(neuteil).unwrap();
                    for feld in [
                        "a", "b", "dicke", "hoehe", "bezug", "geschoss", "art", "fach",
                    ] {
                        if a[feld] != b[feld] {
                            s.aenderungen
                                .push(format!("{} · {feld} {} → {}", k.id, a[feld], b[feld]));
                        }
                    }
                    if altvorschlag.teile[i].kontur != vorschlag.teile[j].kontur
                        || altvorschlag.teile[i].loecher != vorschlag.teile[j].loecher
                    {
                        s.aenderungen.push(format!("{} · Mittelfläche oder Öffnungen geändert. Anschluss an die neuen Platten prüfen.",k.id));
                    }
                    if k.gesperrt {
                        s.teile[j] = k.clone();
                        if k.id == s.teile[j].id
                            && (altteil.fach.bim.is_some() || neuteil.fach.bim.is_some())
                        {
                            s.teile[j]
                                .offen
                                .push_str(" BIM-Quelle geändert · lokale Korrektur neu prüfen.");
                        }
                        s.aenderungen.push(format!(
                            "{} · Manuelle Sperre erhalten. Neue Quelle separat prüfen.",
                            k.id
                        ));
                    } else {
                        s.teile[j] = vorschlag.teile[j].clone();
                        // Ergänzte Baustoffe bzw. Kennwerte aus lokalen Sammeländerungen erhalten.
                        let t = &mut s.teile[j];
                        let alt = &altvorschlag.teile[i];
                        t.verhalten = k.verhalten;
                        t.raster = k.raster.clone();
                        if k.verhalten.is_some() {
                            t.gelenke = k.gelenke;
                        }
                        t.beton_gurt = k.beton_gurt.clone();
                        t.kaltprofil = k.kaltprofil.clone();
                        if k.material != alt.material {
                            t.material = k.material.clone();
                        }
                        if k.e_gpa != alt.e_gpa {
                            t.e_gpa = k.e_gpa;
                        }
                        if k.nu != alt.nu {
                            t.nu = k.nu;
                        }
                        if k.wichte != alt.wichte {
                            t.wichte = k.wichte;
                        }
                    }
                    s.teile[j].offen.push_str(
                        " Geänderte Quelle · Geometrie, Lasten und Anschluss abgleichen.",
                    );
                }
                (None, None) => s.teile.push(k.clone()),
                (None, Some(j)) => s.teile[j].offen.push_str(" Kennung vorher lokal vergeben."),
                (Some(_), None) => s
                    .aenderungen
                    .push(format!("{} · entfernt. Lager und Lastpfade prüfen.", k.id)),
            }
        }
        for id in self.profile.keys() {
            if crate::ideal::quelle(alt, id) != crate::ideal::quelle(neu, id) {
                s.aenderungen.push(format!("{id} · Profil, Dachbindung, Geschoss oder Öffnung geändert. Ersatzflächen neu ableiten oder manuell abgleichen."));
            }
        }
        for (i, arm) in self.arme.iter().enumerate() {
            let altpunkt = arm.punkte(&self.teile);
            let neuer = arm.punkte(&s.teile);
            if altpunkt != neuer || neuer.is_err() {
                s.aenderungen.push(format!(
                    "Arm {} an {} · {:?} → {:?}. Versatz und Lager prüfen.",
                    i + 1,
                    arm.id,
                    altpunkt,
                    neuer
                ));
            }
        }
        s
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{entwurf, fem};
    fn teil(id: &str, a: Punkt, b: Punkt, flaeche: bool) -> Körper {
        Körper {
            id: id.into(),
            rolle: Rolle::Tragend,
            punkte: Some([a, b]),
            versatz: Some([0.; 3]),
            gelenke: Some([false; 2]),
            b: 0.2,
            h: 0.3,
            flaeche,
            material: "Test".into(),
            e_gpa: 28.,
            nu: Some(0.23),
            ..Default::default()
        }
    }
    #[test]
    fn geneigter_fluegel_mit_oeffnung() {
        let drehen = |[x, y, z]: Punkt| {
            [
                0.8 * x - 0.48 * y + 0.36 * z,
                0.6 * x + 0.64 * y - 0.48 * z,
                0.6 * y + 0.8 * z,
            ]
        };
        let mut referenz: Option<Vec<Punkt>> = None;
        for rotiert in [false, true] {
            let ort = |p| if rotiert { drehen(p) } else { p };
            let mut p = Plan::neu();
            for (id, art, rand, loch) in [
                (
                    "D",
                    "Decke",
                    vec![
                        [0., 0., 3.],
                        [6., 0., 3.],
                        [6., 2., 3.],
                        [4., 2., 3.],
                        [4., 4., 3.],
                        [0., 4., 3.],
                    ],
                    vec![vec![[1., 1., 3.], [2., 1., 3.], [2., 2., 3.], [1., 2., 3.]]],
                ),
                (
                    "W",
                    "Wand",
                    vec![
                        [0., 0., 0.],
                        [6., 0., 0.],
                        [6., 0., 3.],
                        [3., 0., 3.],
                        [0., 0., 3.],
                    ],
                    vec![],
                ),
            ] {
                let fach = crate::bilanz::Quelle {
                    kontur: rand.into_iter().map(ort).collect(),
                    aussparungen: loch
                        .into_iter()
                        .map(|v| v.into_iter().map(ort).collect())
                        .collect(),
                    material: Some("Test".into()),
                    e_gpa: Some(30.),
                    nu: Some(0.2),
                    ..Default::default()
                };
                p.teile.push(crate::plan::Bauteil {
                    token: id.into(),
                    art: art.into(),
                    geschoss: 0,
                    fach,
                    a: Default::default(),
                    b: Default::default(),
                    dicke: 0.25,
                    hoehe: 0.,
                    bezug: None,
                });
            }
            let mut s = System::quelle(&p);
            s.regeln(&p);
            s.lager = [[0., 0., 0.], [6., 0., 0.]]
                .map(|a| Lager {
                    ort: ort(a),
                    fix: [true; 6],
                    ..Default::default()
                })
                .to_vec();
            s.lasten.push(Last {
                fall: "Q".into(),
                id: "D".into(),
                v: [0., 0., -3.],
                lokal: true,
                ..Default::default()
            });
            let m = s.netz(&p).unwrap();
            let ids = |id: &str| {
                m.schalen
                    .iter()
                    .filter(|q| q.2 == id)
                    .flat_map(|q| q.0.iter().copied())
                    .collect::<BTreeSet<_>>()
            };
            assert_eq!(ids("W").intersection(&ids("D")).count(), 5);
            let l = fem::rechnen(&m, false).unwrap();
            let f = &l.faelle[0];
            for (i, w) in ort([0., 0., 57.]).iter().enumerate() {
                assert!((f.reaktion[i] - w).abs() < 1e-5);
            }
            if let Some(ref u) = referenz {
                for (a, b) in f.u.iter().zip(u) {
                    assert!(norm(minus(*a, drehen(*b))) < 1e-4);
                }
            } else {
                referenz = Some(f.u.clone());
            }
            let rand =
                crate::polygon::Rand::neu(&crate::polygon::ringe(&s.teile[0]).unwrap(), &[], &[])
                    .unwrap();
            assert!(rand.ungeteilt(ort([0., 0.5, 3.]), ort([6., 0.5, 3.])));
            assert!(crate::polygon::ueberlappung(&rand, &rand));
            s.teile[0].kontur[2][2] += 0.3;
            assert!(s.netz(&p).is_err());
        }
    }
    #[test]
    fn durchdringung_und_kurven() {
        let p = Plan::neu();
        let mut s = System::quelle(&p);
        let mut d = teil("D", [0., 0., 3.], [6., 4., 3.], true);
        d.loecher.push([[2., 1., 3.], [4., 3., 3.]]);
        s.teile.push(d);
        s.teile.push(teil("W", [-1., 2., 0.], [7., 2., 4.], true));
        s.teile.push(teil("S", [1., 1., 0.], [1., 1., 5.], false));
        let mut b = teil("B", [0., 1., 4.], [2., 1., 4.], false);
        b.gelenke = Some([false, true]);
        s.teile.push(b);
        s.lager.push(Lager {
            ort: [-1., 2., 0.],
            fix: [true; 6],
            ..Default::default()
        });
        s.lager.push(Lager {
            ort: [7., 2., 0.],
            fix: [true; 6],
            ..Default::default()
        });
        s.lasten.push(Last {
            fall: "Q".into(),
            id: "D".into(),
            v: [0., 0., -3.],
            ..Default::default()
        });
        let m = s.netz(&p).unwrap();
        let knoten = |id: &str| {
            m.schalen
                .iter()
                .filter(|q| q.2 == id)
                .flat_map(|q| q.0.iter().copied())
                .collect::<BTreeSet<_>>()
        };
        let w = knoten("W");
        let d = knoten("D");
        let mut x = w
            .intersection(&d)
            .map(|&i| m.punkte[i][0])
            .collect::<Vec<_>>();
        x.sort_by(f64::total_cmp);
        assert_eq!(x, [0., 1., 2., 4., 5., 6.]);
        assert!(d.iter().any(|&i| m.punkte[i] == [1., 1., 3.]));
        assert!(
            m.staebe
                .iter()
                .filter(|b| b.4 == "B" || b.4 == "S")
                .filter(|b| [b.0, b.1].iter().any(|&i| m.punkte[i] == [1., 1., 4.]))
                .count()
                == 4
        );
        assert_eq!(m.frei.values().filter(|g| g[1]).count(), 1);
        // Die Stütze ist zunächst nur an einem ebenen Schalenknoten gehalten.
        // Der Querträger kann sich um die Stützenachse drehen.
        let fehler = fem::rechnen(&m, false).err().unwrap();
        assert!(fehler.contains("instabil") && fehler.contains("bei ["));
        s.lager.push(Lager {
            ort: [1., 1., 0.],
            fix: [true; 6],
            ..Default::default()
        });
        let m = s.netz(&p).unwrap();
        assert!((fem::rechnen(&m, false).unwrap().faelle[0].reaktion[2] - 60.).abs() < 1e-5);
        let mut s = System::quelle(&p);
        let mut w = teil("M", [0.; 3], [4., 0., 3.], true);
        w.kontur = crate::polygon::rechteck(w.punkte.take().unwrap());
        w.loecher.push([[1., 0., 1.], [3., 0., 2.]]);
        w.bogen = Some(crate::kurve::Bogen {
            kontrolle: [2., 1., 0.],
            segmente: 4,
            mantel: true,
        });
        let (q, delta) = w.bogen.as_ref().unwrap().punkte(&w).unwrap();
        assert!((delta - 0.03125).abs() < 1e-9);
        let last: f64 = q
            .windows(2)
            .enumerate()
            .map(|(i, p)| norm(minus(p[1], p[0])) * if i == 0 || i == 3 { 3. } else { 2. })
            .sum();
        s.teile.push(w);
        s.lager.push(Lager {
            ort: [0.; 3],
            fix: [true; 6],
            ..Default::default()
        });
        s.lager.push(Lager {
            ort: [4., 0., 0.],
            fix: [true; 6],
            ..Default::default()
        });
        s.lasten.push(Last {
            fall: "Q".into(),
            id: "M".into(),
            v: [0., 0., -1.],
            ..Default::default()
        });
        let m = s.netz(&p).unwrap();
        assert!(m.schalen.iter().all(|q| q.2 == "M"));
        assert!((fem::rechnen(&m, false).unwrap().faelle[0].reaktion[2] - last).abs() < 1e-5);
    }
    #[test]
    fn zweite_ordnung_und_wiederaufnahme() {
        let p = Plan::neu();
        let mut s = System::quelle(&p);
        s.teilung = 6;
        s.iteration = Some(Iteration {
            schritte: 3,
            ..Default::default()
        });
        let mut t = teil("S", [0.; 3], [0., 0., 3.], false);
        t.verhalten = Some(Verhalten::ZweiteOrdnung);
        s.teile.push(t);
        s.lager.push(Lager {
            fix: [true; 6],
            ..Default::default()
        });
        s.lasten.push(Last {
            fall: "P".into(),
            id: "S".into(),
            punkt: Some([0., 0., 3.]),
            v: [10., 0., -1000.],
            ..Default::default()
        });
        s.pruefer = "Softwaretest".into();
        s.bestaetigt = s.stand(&p);
        let mut stand = entwurf::Stand::neu(&p);
        stand.system = s.clone();
        let path = std::env::temp_dir().join(format!("ordnung-{}.json", p.bezug.projekt_id));
        entwurf::speichern(&path, &p, &stand).unwrap();
        let quelle = entwurf::lokal(&path).unwrap();
        let gelesen = entwurf::lesen(&path, &quelle).unwrap();
        std::fs::remove_file(path).unwrap();
        assert_eq!(stand, gelesen);
        let bericht = crate::arbeit::erneut(&quelle, &gelesen).unwrap();
        let f = &bericht["results"][0];
        let k = (1000_f64 / 12600.).sqrt();
        let soll = 10. * ((3. * k).tan() / k - 3.);
        let ist = f["u"][6][0].as_f64().unwrap();
        assert!((ist - soll).abs() < 0.001, "{ist} vs {soll}");
        assert_eq!(f["schritte"].as_array().unwrap().len(), 3);
        assert!((f["reaktion"][4].as_f64().unwrap() + 30. + ist).abs() < 1e-6);
        s.iteration.as_mut().unwrap().limit = 2;
        assert!(fem::rechnen(&s.netz(&p).unwrap(), false)
            .err()
            .unwrap()
            .contains("Konvergenz"));
        s.teile[0].gelenke = Some([true, false]);
        assert!(s.netz(&p).is_err());
    }
    #[test]
    fn wechselkontakt_und_ausfall() {
        let p = Plan::neu();
        let mut s = System::quelle(&p);
        let ende = [3., 0., 0.];
        s.teile.push(teil("B", [0.; 3], ende, false));
        s.lager.push(Lager {
            fix: [true; 6],
            ..Default::default()
        });
        s.lager.push(Lager {
            ort: ende,
            fix: [false, false, true, false, false, false],
            kontakt: Some([0, 0, 1]),
            ..Default::default()
        });
        s.iteration = Some(Iteration::default());
        s.lasten.push(Last {
            fall: "Q".into(),
            id: "B".into(),
            punkt: Some(ende),
            v: [0., 0., -10.],
            ..Default::default()
        });
        s.kombinationen.push(Kombination {
            name: "Wind".into(),
            faktoren: BTreeMap::from([("Q".into(), -1.)]),
        });
        let m = s.netz(&p).unwrap();
        let l = fem::rechnen(&m, false).unwrap();
        assert_eq!(l.faelle[0].u[2][2], 0.);
        assert!(l.faelle[1].u[2][2] > 7.);
        assert!(l.kombinieren(1., 1.).is_err());
        assert!(fem::mit_abbruch(&m, false, &std::sync::atomic::AtomicBool::new(true)).is_err());
        s.lager.pop();
        let oben = [3., 0., 3.];
        s.lager.push(Lager {
            ort: oben,
            fix: [true; 6],
            ..Default::default()
        });
        let mut stab = teil("Z", ende, oben, false);
        stab.gelenke = Some([true; 2]);
        stab.verhalten = Some(Verhalten::NurZug);
        s.teile.push(stab);
        for aktiv in [0, 1] {
            if aktiv == 1 {
                s.teile[1].verhalten = Some(Verhalten::NurDruck);
            }
            let l = fem::rechnen(&s.netz(&p).unwrap(), false).unwrap();
            assert!(l.faelle[aktiv].enden[2][6].abs() > 9.);
            assert_eq!(l.faelle[1 - aktiv].enden[2], [0.; 12]);
        }
    }
    #[test]
    fn versatzarm_mit_kombination_und_stuetze() {
        use crate::anschluss::{Anschluss, Stelle};
        let p = Plan::neu();
        let mut s = System::quelle(&p);
        let mut b = teil("B", [0.; 3], [3., 0., 0.], false);
        b.versatz = Some([0., 0.4, 0.]);
        s.teile.push(b);
        s.lager.push(Lager {
            fix: [true; 6],
            ..Default::default()
        });
        s.arme.push(Anschluss {
            id: "B".into(),
            stelle: Stelle::Anfang,
            ziel: String::new(),
            bezug: Stelle::Global([0.; 3]),
        });
        s.lasten.push(Last {
            fall: "P".into(),
            id: "B".into(),
            v: [0., 0., -10.],
            punkt: Some([3., 0.4, 0.]),
            ..Default::default()
        });
        s.lasten.push(Last {
            fall: "G".into(),
            id: "B".into(),
            v: [0., 0., -2.],
            ..Default::default()
        });
        s.kombinationen.push(Kombination {
            name: "K".into(),
            faktoren: BTreeMap::from([("P".into(), 1.5), ("G".into(), 1.)]),
        });
        let m = s.netz(&p).unwrap();
        let l = fem::rechnen(&m, false).unwrap();
        let nah = |x: f64, y: f64| assert!((x - y).abs() < 1e-6, "{x} ≠ {y}");
        for (fall, z, mx, my) in [("P", 10., 4., -30.), ("K", 21., 8.4, -54.)] {
            let f = &l.faelle[m.faelle.iter().position(|k| k == fall).unwrap()];
            nah(f.lager[0][2], z);
            nah(f.lager[0][3], mx);
            nah(f.lager[0][4], my);
            nah(f.armkraefte[0].am_bezug[3], -mx);
            nah(f.armkraefte[0].am_ende[3], 0.);
        }
        let mut stand = entwurf::Stand::neu(&p);
        s.pruefer = "Softwaretest".into();
        s.bestaetigt = s.stand(&p);
        stand.system = s.clone();
        let path = std::env::temp_dir().join(format!("arm-{}.json", p.bezug.projekt_id));
        entwurf::speichern(&path, &p, &stand).unwrap();
        let quelle = entwurf::lokal(&path).unwrap();
        let geladen = entwurf::lesen(&path, &quelle).unwrap();
        std::fs::remove_file(path).unwrap();
        assert_eq!(stand, geladen);
        let bericht = crate::arbeit::erneut(&quelle, &geladen).unwrap();
        assert_eq!(bericht["rigidLinks"][0]["id"], "B");
        nah(
            bericht["results"][2]["armkraefte"][0]["am_bezug"][3]
                .as_f64()
                .unwrap(),
            -8.4,
        );
        s.teile.push(teil("S", [0., 0., -3.], [0.; 3], false));
        s.lager[0].ort = [0., 0., -3.];
        s.arme[0].ziel = "S".into();
        s.arme[0].bezug = Stelle::Ende;
        s.lasten[0].moment = Some([1., 0., 0.]);
        assert_ne!(s.stand(&p), s.bestaetigt);
        let m = s.netz(&p).unwrap();
        let l = fem::rechnen(&m, false).unwrap();
        let a = &m.arme[0];
        let f = &l.faelle[1];
        nah(f.lager[0][3], 3.);
        let du = kreuz(f.drehung[a.bezug], a.vektor);
        assert!(norm(du) > 1e-9);
        for j in 0..3 {
            nah(f.u[a.ende][j] - f.u[a.bezug][j], 1000. * du[j]);
            nah(f.drehung[a.ende][j], f.drehung[a.bezug][j]);
        }
        s.teile[0].gelenke = Some([true, false]);
        assert!(fem::rechnen(&s.netz(&p).unwrap(), false).is_err());
        s.arme.push(s.arme[0].clone());
        assert!(s
            .netz(&p)
            .err()
            .unwrap()
            .contains("mehrere starre Bindungen"));
    }
    #[test]
    fn gebaeude_und_datei() {
        let p = Plan::neu();
        let mut s = System {
            name: "Eigenes Haus".into(),
            revision: "A".into(),
            teilung: 1,
            ..Default::default()
        };
        for (i, [x, y]) in [[0., 0.], [6., 0.], [6., 4.], [0., 4.]]
            .into_iter()
            .enumerate()
        {
            s.teile
                .push(teil(&format!("S{i}"), [x, y, 0.], [x, y, 3.], false));
            s.lager.push(Lager {
                ort: [x, y, 0.],
                fix: [true; 6],
                ..Default::default()
            });
        }
        let mut d = teil("D", [0., 0., 3.], [6., 4., 3.], true);
        d.loecher.push([[2., 1., 3.], [4., 3., 3.]]);
        s.teile.push(d);
        s.teile.push(teil("W", [0., 0., 0.], [0., 4., 3.], true));
        s.lasten.push(Last {
            fall: "Q".into(),
            id: "D".into(),
            v: [0., 0., -3.],
            ..Default::default()
        });
        s.kombinationen.push(Kombination {
            name: "K".into(),
            faktoren: BTreeMap::from([("Q".into(), 1.5)]),
        });
        let m = s.netz(&p).unwrap();
        assert_eq!(m.schalen.iter().filter(|v| v.2 == "D").count(), 8);
        let l = fem::rechnen(&m, false).unwrap();
        assert!((l.faelle[0].reaktion[2] - 60.).abs() < 1e-6);
        assert!((l.faelle[1].reaktion[2] - 90.).abs() < 1e-6);
        let mut stand = entwurf::Stand::neu(&p);
        stand.system = s;
        assert!(crate::arbeit::erneut(&p, &stand).is_err());
        stand.system.pruefer = "Softwaretest".into();
        stand.system.bestaetigt = stand.system.stand(&p);
        let path = std::env::temp_dir().join(format!("{}.json", p.bezug.projekt_id));
        entwurf::speichern(&path, &p, &stand).unwrap();
        let quelle = entwurf::lokal(&path).unwrap();
        let geladen = entwurf::lesen(&path, &quelle).unwrap();
        assert_eq!(stand, geladen);
        let bericht = crate::arbeit::erneut(&quelle, &geladen).unwrap();
        assert_eq!(bericht["memberResults"].as_array().unwrap().len(), 4);
        assert_eq!(bericht["designApproved"], false);
        std::fs::remove_file(path).unwrap();
    }
    #[test]
    fn r01_mit_linienlast() {
        let mut p = Plan::neu();
        p.name = "R-01".into();
        let mut s = System::quelle(&p);
        s.teile.push(teil("B", [0.; 3], [6., 0., 0.], false));
        s.lager.push(Lager {
            fix: [true, true, true, true, false, false],
            ..Default::default()
        });
        s.lager.push(Lager {
            ort: [6., 0., 0.],
            fix: [false, true, true, false, false, false],
            ..Default::default()
        });
        s.lasten.push(Last {
            fall: "q".into(),
            id: "B".into(),
            v: [0., 0., -20.],
            ..Default::default()
        });
        let m = s.netz(&p).unwrap();
        let l = fem::rechnen(&m, false).unwrap();
        let f = &l.faelle[0];
        for r in &f.lager {
            assert!((r[2] - 60.).abs() < 1e-7);
        }
        assert!((f.enden[0][10].abs() - 90.).abs() < 1e-7);
        assert!(f.enden[0][4].abs() < 1e-7);
    }
    #[test]
    fn kragarm() {
        let p = Plan::neu();
        let mut s = System {
            name: "Kontrolle".into(),
            revision: "A".into(),
            teilung: 2,
            ..Default::default()
        };
        s.teile.push(teil("Träger", [0.; 3], [3., 0., 0.], false));
        s.lager.push(Lager {
            fix: [true; 6],
            ..Default::default()
        });
        s.lasten.push(Last {
            fall: "P".into(),
            id: "Träger".into(),
            v: [0., 0., -5.],
            punkt: Some([3., 0., 0.]),
            ..Default::default()
        });
        let m = s.netz(&p).unwrap();
        let l = fem::rechnen(&m, false).unwrap();
        let soll = 5000. * 27. / (3. * 28e6 * 0.2 * 0.3_f64.powi(3) / 12.);
        assert!((l.faelle[0].spitze().1 - soll).abs() < 1e-7);
    }
}
