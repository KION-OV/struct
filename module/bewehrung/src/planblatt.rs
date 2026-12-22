use crate::fach::{Feld, Layout, Vorgabe};
use eframe::egui::*;
use serde::{Deserialize, Serialize};

#[derive(Default, Serialize, Deserialize, PartialEq, Clone, Debug)]
#[serde(default, deny_unknown_fields)]
pub struct Blatt {
    #[serde(skip_serializing_if = "std::collections::BTreeMap::is_empty")]
    pub profile: std::collections::BTreeMap<String, crate::norm::Profil>,
    pub massstab: String,
    pub land: String,
    pub bundesland: String,
    pub grundlage: String,
    pub beton: String,
    pub exposition: String,
    pub nummer: String,
    pub index: String,
    pub datum: String,
    pub zeichner: String,
    pub pruefer: String,
    pub deckung: String,
    pub abstand: String,
    pub licht: String,
    pub rolle: String,
    pub anker: String,
    pub anschluss: String,
    pub stoss: String,
    pub hinweis: String,
}
impl Blatt {
    pub fn bezug(&self) -> &'static str {
        match self.land.as_str() {
            "DE" => "DIN EN ISO 3766 · Landes-VV TB und Nationalen Anhang prüfen",
            "AT" => {
                "ÖNORM EN ISO 3766 · ÖNORM A 6220 · Landesrecht und nationale Ergänzungen prüfen"
            }
            _ => "Land und Regelwerksstand offen",
        }
    }
    pub fn daten(&self) -> [(&'static str, &str); 18] {
        [
            ("Land", &self.land),
            ("Bundesland", &self.bundesland),
            ("Regelwerk und Ausgabe", &self.grundlage),
            ("Beton", &self.beton),
            ("Exposition", &self.exposition),
            ("Plannummer", &self.nummer),
            ("Index", &self.index),
            ("Datum", &self.datum),
            ("Bearbeitung", &self.zeichner),
            ("Prüfperson", &self.pruefer),
            ("Deckung Projekt ≥ mm", &self.deckung),
            ("Bügelabstand ≤ mm", &self.abstand),
            ("Lichter Abstand parallel ≥ mm", &self.licht),
            ("Biegerolle Ø ≥ mm", &self.rolle),
            ("Verankerung je Ende ≥ mm", &self.anker),
            ("Anschlussdetail", &self.anschluss),
            ("Stoß / Übergreifung", &self.stoss),
            ("Hinweise", &self.hinweis),
        ]
    }
    pub fn ui(&mut self, ui: &mut Ui, feld: Option<&Feld>) {
        let vorher = (
            self.bundesland.clone(),
            self.grundlage.clone(),
            self.beton.clone(),
        );
        ui.horizontal_wrapped(|ui| {
            for (code, name) in [("", "Offen"), ("DE", "Deutschland"), ("AT", "Österreich")] {
                if ui.selectable_label(self.land == code, name).clicked() && self.land != code {
                    self.land = code.into();
                    for p in self.profile.values_mut() {
                        p.aktiv = false;
                        p.mehrlagig = None;
                        p.quelle.clear();
                        p.ausnutzung.clear();
                        for abschnitt in &mut p.abschnitte {
                            abschnitt.eta.clear();
                        }
                        p.verlegemass.clear();
                        p.cmin.clear();
                        p.vorhalt.clear();
                    }
                    self.bundesland.clear();
                    self.grundlage.clear();
                    self.deckung.clear();
                    self.abstand.clear();
                    self.licht.clear();
                    self.rolle.clear();
                    self.anker.clear();
                }
            }
        });
        ui.label(self.bezug());
        ui.horizontal_wrapped(|ui| {
            ui.label("A3 quer · Maßstab 1 :");
            ui.add(
                TextEdit::singleline(&mut self.massstab)
                    .hint_text("Nenner")
                    .desired_width(70.)
                    .char_limit(4),
            );
            ui.label("Leer für schematische Vorschau");
        });
        ui.label("Prüfwerte aus dem Projekt übernehmen. Ein Länderwechsel leert die regionalen Angaben und Prüfwerte.");
        let labels = self.daten().map(|(n, _)| n);
        for (i, s) in [
            &mut self.bundesland,
            &mut self.grundlage,
            &mut self.beton,
            &mut self.exposition,
            &mut self.nummer,
            &mut self.index,
            &mut self.datum,
            &mut self.zeichner,
            &mut self.pruefer,
            &mut self.deckung,
            &mut self.abstand,
            &mut self.licht,
            &mut self.rolle,
            &mut self.anker,
            &mut self.anschluss,
            &mut self.stoss,
            &mut self.hinweis,
        ]
        .into_iter()
        .enumerate()
        {
            ui.horizontal_wrapped(|ui| {
                ui.add_sized([220., 22.], Label::new(labels[i + 1]).halign(Align::Min));
                ui.add(
                    TextEdit::singleline(s)
                        .desired_width(230.)
                        .hint_text("offen")
                        .char_limit(180),
                );
            });
        }
        if vorher
            != (
                self.bundesland.clone(),
                self.grundlage.clone(),
                self.beton.clone(),
            )
        {
            for p in self.profile.values_mut() {
                p.aktiv = false;
            }
        }
        if let Some(f) = feld {
            if matches!(self.land.as_str(), "AT" | "DE") {
                ui.separator();
                ui.heading(format!(
                    "Detailprüfung · {} · {}",
                    self.land, f.quelle.plan.member_id
                ));
                let mut profil = self.profil(f);
                let alt = profil.clone();
                profil.ui(ui, &self.land);
                if profil != alt {
                    self.profile.insert(crate::norm::schluessel(f), profil);
                }
            } else {
                ui.label("Für die Detailprüfung das Projektland wählen.");
            }
        }
    }
    pub fn projektwerte(&self, f: &Feld, v: &Vorgabe, z: &Layout) -> Vec<String> {
        let mut fehler = vec![];
        let mut wert = |s: &str, t: &str| {
            if s.trim().is_empty() {
                return None;
            }
            let n = s
                .trim()
                .replace(',', ".")
                .parse::<f64>()
                .ok()
                .filter(|x| x.is_finite() && *x > 0.);
            if n.is_none() {
                fehler.push(format!("{t} · positiven Wert angeben."))
            }
            n
        };
        let deck = wert(&self.deckung, "Deckung");
        let ab = wert(&self.abstand, "Achsabstand");
        let licht = wert(&self.licht, "Lichter Abstand");
        let rolle = wert(&self.rolle, "Biegerolle");
        let anker = wert(&self.anker, "Verankerung");
        if deck.is_some_and(|n| f.quelle.plan.cover_mm.iter().any(|d| (*d as f64) < n)) {
            fehler.push("Eine Deckungsangabe unterschreitet den Projektwert.".into())
        }
        let mut prev = None;
        for (&x, &(i, _)) in &z.stellen {
            let (name, _, form) = f.bereich(v, i);
            if let Some((a, d)) = prev {
                if ab.is_some_and(|n| (x - a) as f64 > n) {
                    fehler.push(format!("{a}–{x} mm · Achsabstand über Projektwert."))
                }
                if licht.is_some_and(|n| ((x - a) as f64) - ((d + form.diameter) as f64) / 2. < n) {
                    fehler.push(format!("{a}–{x} mm · lichte Weite zu klein."))
                }
            }
            prev = Some((x, form.diameter));
            if rolle.is_some_and(|n| {
                form.haken.as_ref().is_some_and(|h| {
                    [h.links, h.rechts]
                        .iter()
                        .any(|e| 2. * e[1] as f64 - (form.diameter as f64) < n)
                }) || form
                    .radius
                    .is_none_or(|r| (2. * r as f64 - form.diameter as f64) < n)
            }) {
                fehler.push(format!(
                    "{name} · Biegerollendurchmesser offen oder zu klein."
                ))
            }
            if anker.is_some_and(|n| {
                form.anchorage
                    .is_none_or(|a| a.iter().any(|d| (*d as f64) < n))
            }) {
                fehler.push(format!("{name} · Verankerung offen oder zu kurz."))
            }
            if fehler.len() > 20 {
                break;
            }
        }
        if let Some(min) = licht {
            for (i, (id, x, y, d)) in f.quelle.structure.longitudinal_mm.iter().enumerate() {
                for (k, a, b, e) in &f.quelle.structure.longitudinal_mm[..i] {
                    if !f.parallel(id, k) {
                        continue;
                    }
                    if ((x - a) as f64).hypot((y - b) as f64) - ((d + e) as f64) / 2. < min {
                        fehler.push(format!("{id} ↔ {k} · lichte Weite zu klein."))
                    }
                }
            }
        }
        fehler.sort();
        fehler.dedup();
        fehler
    }
    pub fn sperre(&self, f: &Feld, v: &Vorgabe) -> Result<(), String> {
        let z = f.layout(v)?;
        if let Some(e) = self.bericht(f, v, &z).fehler.first() {
            return Err(e.clone());
        }
        Ok(())
    }
}
