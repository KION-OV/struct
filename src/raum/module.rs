//! Fachgeometrie benutzt dieselbe Kamera, Schnitte und Trefferprüfung wie das FE-Modell.
//! Sie ergänzt das Bild und ändert weder Lasten noch Steifigkeit.
use super::*;
use crate::module::{Eisen, Holz};
use serde::{Deserialize, Serialize};
use std::sync::Arc;
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum Fach {
    Holz,
    Stahl,
    Grund,
    Montage,
}
impl Fach {
    pub fn titel(self) -> &'static str {
        match self {
            Self::Holz => "Holzwerk",
            Self::Stahl => "Stahlbau",
            Self::Grund => "Geotechnik",
            Self::Montage => "Montage",
        }
    }
}
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, Default)]
#[serde(default, deny_unknown_fields)]
pub(super) struct Optionen {
    pub ohne_modell: bool,
    pub durchsichtig: bool,
    pub stifte_aus: bool,
    pub bohrung_aus: bool,
    pub schichten_aus: bool,
    pub wasser_aus: bool,
    pub bearbeitung_aus: bool,
    pub pegel: usize,
    pub erddruck: Option<String>,
    pub gruppe: Option<usize>,
}
#[derive(Default)]
pub(super) struct Details {
    pub optionen: Optionen,
    eisen: Option<Arc<Eisen>>,
    holz: Option<Arc<Holz>>,
    lauf: String,
    veraltet: Vec<bewehrung::Bereich>,
    pub staebe: bewehrung::bild::Bild,
    pub generation: u64,
    pub ziel: Option<(usize, usize)>,
    pub suche: Option<(usize, usize, Option<holzwerk::Auswahl>)>,
    pub werkziel: Option<holzwerk::Auswahl>,
    pub stabziel: Option<(String, Option<usize>)>,
}
impl Details {
    pub fn aenderung(&mut self, d: &Daten, key: &str) -> String {
        let Some(s) = d.stand else {
            return String::new();
        };
        let lauf = if s.system.bestaetigt == key { key } else { "" };
        let gleich = match (&s.bewehrung, &self.eisen) {
            (None, None) => true,
            (Some(a), Some(b)) => Arc::ptr_eq(a, b),
            _ => false,
        };
        let veraltet: Vec<_> = s
            .bewehrung
            .as_ref()
            .map(|b| {
                bewehrung::Bereich::ALLE
                    .into_iter()
                    .filter(|z| b.verschieden(s, *z))
                    .collect()
            })
            .unwrap_or_default();
        if !gleich || self.lauf != lauf || self.veraltet != veraltet {
            self.veraltet = veraltet;
            self.eisen = s.bewehrung.clone();
            self.lauf = lauf.into();
            self.generation = self.generation.wrapping_add(1);
            self.staebe = Default::default();
            if let Some(b) = &s.bewehrung {
                match b.plan(d.p) {
                    Ok(p) => {
                        self.staebe = b.daten.bild(&p, lauf);
                        self.staebe
                            .eisen
                            .retain(|e| !self.veraltet.contains(&e.bereich));
                        for a in &self.veraltet {
                            self.staebe.offen.push(format!(
                                "{} · geänderte Bemessung mit Bewehrung abgleichen.",
                                a.titel()
                            ));
                        }
                    }
                    Err(e) => self.staebe.offen.push(e),
                }
            }
        }
        let gleich = match (&s.holzwerk, &self.holz) {
            (None, None) => true,
            (Some(a), Some(b)) => Arc::ptr_eq(a, b),
            _ => false,
        };
        if !gleich {
            self.holz = s.holzwerk.clone();
            self.generation = self.generation.wrapping_add(1)
        }
        format!(
            "|{}:{:?}:{}",
            self.generation,
            self.optionen,
            bauteilstand(s)
        )
    }
    pub fn menue(&mut self, ui: &mut Ui, d: &Daten, f: Fach) {
        let e = &mut self.optionen;
        ui.menu_button("Details", |ui| {
            ui.checkbox(&mut e.ohne_modell, "Fachdetails allein");
            ui.checkbox(&mut e.durchsichtig, "Kanten statt Vollkörper");
            if matches!(f, Fach::Holz | Fach::Stahl | Fach::Montage) {
                ui.checkbox(&mut e.stifte_aus, "Verbindungsmittel ausblenden");
            }
            if matches!(f, Fach::Holz | Fach::Montage) {
                ui.checkbox(&mut e.bohrung_aus, "Bohrungen ausblenden");

                ui.checkbox(&mut e.bearbeitung_aus, "Bearbeitungen ausblenden");
                if let Some(h) = d.stand.and_then(|s| s.holzwerk.as_ref()) {
                    ui.separator();
                    ui.selectable_value(&mut e.gruppe, None, "Alle Baugruppen");
                    for (i, g) in h.daten.werk.projekt.gruppen.iter().enumerate() {
                        ui.selectable_value(
                            &mut e.gruppe,
                            Some(i),
                            format!("{} · {}", i + 1, g.id),
                        );
                    }
                }
            }
            if matches!(f, Fach::Grund | Fach::Montage) {
                ui.checkbox(&mut e.schichten_aus, "Schichtprofil ausblenden");
                ui.checkbox(&mut e.wasser_aus, "Wasserstände ausblenden");
                if let Some(w) = &d.system.stuetzwand {
                    ui.separator();
                    ui.label("Lastverteilung an der Stützwand");
                    ui.selectable_value(&mut e.erddruck, None, "Nur Schichten");
                    for a in w.faelle() {
                        ui.selectable_value(&mut e.erddruck, Some(a.clone()), a);
                    }
                }
                if let Some(b) = d.stand.and_then(|s| s.baugrund.as_ref()) {
                    for (i, w) in b.wasser.iter().enumerate() {
                        ui.selectable_value(&mut e.pegel, i, &w.name);
                    }
                }
            }
        });
    }
}
pub(super) fn bauteilstand(s: &crate::entwurf::Stand) -> String {
    crate::system::hash(&(
        &s.stahlanschluss,
        &s.stuetzenfuss,
        &s.gruendung,
        &s.baugrund,
        &s.pfahlgruppe,
        &s.holzanschluss,
        &s.holzdetails,
        &s.system.stuetzwand,
    ))
}
impl Raum {
    pub(crate) fn fach_finden(
        &mut self,
        seite: usize,
        index: usize,
        werk: Option<holzwerk::Auswahl>,
        id: &str,
        stand: &crate::entwurf::Stand,
    ) {
        let s = &stand.system;
        let modus = match seite {
            2 => Modus::Last,
            34 => Modus::Bewehrung,
            11 | 20 | 35 => Modus::Detail(Fach::Holz),
            16 | 26 => Modus::Detail(Fach::Stahl),
            _ => Modus::Detail(Fach::Grund),
        };
        self.startmodus(modus, seite);
        if seite == 2 {
            self.raumkarte = true;
        }
        self.solo = false;
        self.details.optionen = Default::default();
        if seite == 34 {
            self.korb.aus = [false; 5];
            self.korb.nur_struct = false;
        }
        if seite == 24 {
            if let Some(b) = &stand.baugrund {
                self.details.optionen.pegel = index.saturating_sub(b.schichten.len());
            }
        }
        if seite == 32 && index > 0 {
            self.details.optionen.erddruck = s
                .stuetzwand
                .as_ref()
                .and_then(|w| w.faelle().into_iter().nth(index - 1));
        }
        self.finden(id, s, true);
        self.details.suche = Some((seite, if seite == 32 { 0 } else { index }, werk));
    }
    pub(crate) fn werk_fokussieren(&mut self, gruppe: usize, id: &str, s: &System) {
        self.startmodus(Modus::Detail(Fach::Holz), 35);
        self.aus = false;
        self.details.optionen = Default::default();
        self.details.optionen.gruppe = Some(gruppe);
        self.solo = false;
        self.finden(id, s, true);
        self.details.suche = None;
    }
    pub(crate) fn detailwahl(&mut self) -> Option<(usize, usize)> {
        self.details.ziel.take()
    }
    pub(crate) fn stabziel(&mut self) -> Option<(String, Option<usize>)> {
        self.details.stabziel.take()
    }
    pub(crate) fn werkziel(&mut self) -> Option<holzwerk::Auswahl> {
        self.details.werkziel.take()
    }
}
impl Szene {
    pub(super) fn detail(&mut self, id: &str, info: String, seite: usize, index: usize) -> u32 {
        let schluessel = crate::system::hash(&(id, seite, &info));
        let nr = self.teil(id, info, None);
        self.obj[nr as usize - 1].fach_id = Some(format!("{seite}/{schluessel}"));
        self.obj[nr as usize - 1].fach = Some((seite, index));
        nr
    }
    pub(super) fn rohr3d(&mut self, a: Punkt, b: Punkt, d_mm: f64, farbe: Rgb, id: u32) {
        if !(0.1..=20000.).contains(&d_mm)
            || norm(minus(a, b)) < 1e-8
            || a.iter().chain(&b).any(|x| !x.is_finite() || x.abs() > 1e7)
        {
            return;
        }
        let stab = stahl::Stab {
            art: stahl::Art::Rand,
            pos: String::new(),
            d: d_mm,
            punkte: vec![a, b],
        };
        if self.flaechen.len() < 360000 {
            self.rohr(&stab, id, farbe, 12);
        }
        self.linie(a, b, farbe, id, 1.35)
    }
    pub(super) fn detailbild(
        &mut self,
        k: &Raum,
        d: &Daten,
        wahl: Option<&str>,
        fall: &str,
        fach: Fach,
    ) {
        let Some(s) = d.stand else { return };
        if !k.details.optionen.ohne_modell {
            self.modell(k, d, wahl, fall);
            for t in &mut self.flaechen {
                t.1 = mix(t.1, [211, 219, 226], 0.65)
            }
            if k.details.optionen.durchsichtig {
                self.flaechen.clear()
            }
        }
        if matches!(fach, Fach::Holz | Fach::Montage) {
            self.holzwerk(k, d, wahl);
            self.holzanschluesse(k, d, wahl)
        }
        if matches!(fach, Fach::Stahl | Fach::Montage) {
            self.stahlwerk(k, d, wahl)
        }
        if matches!(fach, Fach::Grund | Fach::Montage) {
            self.baugrund(k, d, wahl)
        }
        if fach == Fach::Montage && s.bewehrung.is_some() {
            self.verlegung(k, d, wahl, &Default::default())
        }
    }
    pub(super) fn verlegung(
        &mut self,
        k: &Raum,
        d: &Daten,
        wahl: Option<&str>,
        probe: &std::collections::BTreeSet<&str>,
    ) {
        use bewehrung::bild::Lage;
        use stahl::{Art, Stab};
        let bild = &k.details.staebe;
        self.offen.extend_from_slice(&bild.offen);
        let ziel: std::collections::BTreeMap<_, _> =
            d.system.teile.iter().map(|t| (t.id.as_str(), t)).collect();
        let mut kontur = std::collections::BTreeSet::new();
        let umfang: usize = bild.eisen.iter().map(|x| x.punkte_m.len()).sum();
        let n = if k.korb.achsen || umfang > 38000 {
            0
        } else if umfang > 12000 {
            6
        } else {
            10
        };
        for (index, r) in bild.eisen.iter().enumerate() {
            if probe.contains(r.teil.as_str())
                || r.partner.as_deref().is_some_and(|id| probe.contains(id))
            {
                continue;
            }
            let t = ziel.get(r.teil.as_str());
            let partner = r.partner.as_deref().and_then(|id| ziel.get(id));
            if !t.into_iter().chain(partner).any(|t| k.sichtbar(t, wahl))
                && (t.is_some() || partner.is_some() || k.solo || !k.filter.is_empty())
            {
                continue;
            }
            let art = match r.lage {
                Lage::Laengs => Art::Laengs,
                Lage::Buegel => Art::Buegel,
                Lage::MinusX => Art::MinusX,
                Lage::MinusY => Art::MinusY,
                Lage::PlusX => Art::PlusX,
                Lage::PlusY => Art::PlusY,
                Lage::Rand | Lage::Spannstahl => Art::Rand,
            };
            if k.korb.aus[art.gruppe()] {
                continue;
            }
            let info = format!(
                "{} · {} · {} · Ø {:.1} mm\nDetailentwurf · {} → {}",
                r.teil,
                r.bereich.titel(),
                r.position,
                r.d,
                ort(r.punkte_m[0]),
                ort(*r.punkte_m.last().unwrap())
            );
            let j = bewehrung::Bereich::ALLE
                .iter()
                .position(|b| *b == r.bereich)
                .unwrap_or_default();
            let id = self.detail(
                if partner.is_some_and(|p| wahl == Some(p.id.as_str())) || t.is_none() {
                    partner.map(|x| x.id.as_str()).unwrap_or_default()
                } else {
                    &r.teil
                },
                info,
                crate::module::BEWEHRUNG,
                j,
            );
            let element = &mut self.obj[id as usize - 1];
            element.stabziel = Some(index);
            for v in std::iter::once(&r.teil).chain(r.partner.as_ref()) {
                if v != &element.id && !element.zuordnung.contains(v) {
                    element.zuordnung.push(v.clone());
                }
            }
            self.obj[id as usize - 1].fach_id = Some(format!(
                "{}/{}/{}",
                r.teil,
                r.position,
                crate::system::hash(&(r.d, &r.punkte_m))
            ));
            if kontur.insert(&r.teil) {
                self.namen.push((r.punkte_m[0], r.teil.clone()));
                if let Some(t) = t.filter(|_| !k.korb.ohne_rand) {
                    // Der Umriss gehört zum Bauteil. Eine Wahl seiner Kante
                    // darf nicht willkürlich den ersten Bewehrungsstab öffnen.
                    let rand =
                        self.teil(&t.id, format!("{} · Umriss · {}", t.id, t.geschoss), None);
                    if let Err(e) = self.draht(t, rand) {
                        self.offen.push(format!("{} · {e}", t.id));
                    }
                }
            }
            let c = if r.lage == Lage::Spannstahl {
                [179, 47, 105]
            } else {
                art.farbe()
            };
            if n > 0 {
                self.rohr(
                    &Stab {
                        art,
                        pos: r.position.clone(),
                        d: r.d,
                        punkte: r.punkte_m.clone(),
                    },
                    id,
                    c,
                    n,
                );
            }
            for w in r.punkte_m.windows(2) {
                self.linie(w[0], w[1], c, id, if n == 0 { 1.5 } else { 0.8 })
            }
            self.stahlzahl += 1;
        }
        self.verlegt = self.stahlzahl;
        if self.verlegt > 0 && n == 0 {
            self.stahltext = "Stabachsen".into();
        }
    }
}
