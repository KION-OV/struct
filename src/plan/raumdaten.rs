//! PLAN-Raumbuch, aktuelle Wandkontur und dauernder Raumschlüssel bleiben
//! unterscheidbar. Ein Sollwert oder die historische Fläche wird nie zur Last.
use super::{haus::Eintrag, Pt};
use serde::Deserialize;
use std::collections::{BTreeMap, BTreeSet};

mod raeume;
impl Pt {
    fn new(x: f64, y: f64) -> Self {
        Self { x, y }
    }
    fn dist(self, b: Self) -> f64 {
        (self.x - b.x).hypot(self.y - b.y)
    }
}
impl std::ops::Add for Pt {
    type Output = Self;
    fn add(self, v: Self) -> Self {
        Self::new(self.x + v.x, self.y + v.y)
    }
}
impl std::ops::Sub for Pt {
    type Output = Self;
    fn sub(self, v: Self) -> Self {
        Self::new(self.x - v.x, self.y - v.y)
    }
}
impl std::ops::Mul<f64> for Pt {
    type Output = Self;
    fn mul(self, v: f64) -> Self {
        Self::new(self.x * v, self.y * v)
    }
}
#[derive(Clone, Copy)]
struct Item {
    id: u32,
    a: Pt,
    b: Pt,
    thick: f64,
}

#[derive(Default, Deserialize)]
#[serde(default)]
pub(super) struct Buch {
    records: Vec<EintragRaum>,
}
#[derive(Default, Deserialize)]
#[serde(default)]
struct EintragRaum {
    key: String,
    slot: String,
    ix: usize,
    info: Info,
    state: String,
    last_area: Option<f64>,
}
#[derive(Default, Deserialize)]
#[serde(default)]
struct Info {
    number: String,
    name: String,
    usage: String,
    finish: String,
}
#[derive(Clone, Debug)]
pub(crate) struct Raum {
    pub key: String,
    pub slot: String,
    pub geschoss: usize,
    pub nummer: String,
    pub name: String,
    pub nutzung: String,
    pub belag: String,
    pub punkte: Vec<[f64; 2]>,
    pub achsen: Vec<[f64; 2]>,
    pub flaeche: f64,
    pub waende: Vec<String>,
    pub offen: String,
    pub hinweis: String,
}
impl Raum {
    pub fn titel(&self) -> String {
        let v = format!("{} {}", self.nummer, self.name);
        if v.trim().is_empty() {
            format!("Raum · {:.2} m²", self.flaeche)
        } else {
            v.trim().to_owned()
        }
    }
}
/// Die Reihenfolge entspricht book.levels, nicht der Datenbankabfrage.
#[derive(Default)]
pub(super) struct Waende(BTreeMap<(usize, u32), (Item, String)>);
impl Waende {
    pub fn hinzu(&mut self, ix: usize, id: u32, token: &str, a: Pt, b: Pt, thick: f64) {
        self.0
            .insert((ix, id), (Item { id, a, b, thick }, token.to_owned()));
    }
}
impl Buch {
    pub fn aufloesen(&self, geschosse: &[Vec<u32>], other: &[Eintrag], w: Waende) -> Vec<Raum> {
        let mut aus = Vec::new();
        let mut schluessel = BTreeMap::<&str, usize>::new();
        let mut vorhanden = BTreeMap::<(usize, &str), Vec<usize>>::new();
        let mut gesehen = BTreeSet::new();
        for (i, s) in self.records.iter().enumerate() {
            *schluessel.entry(&s.key).or_default() += 1;
            if s.state == "linked" {
                vorhanden.entry((s.ix, &s.slot)).or_default().push(i);
            }
        }
        let mut budget = 8_000_000usize;
        for (ix, ids) in geschosse.iter().enumerate() {
            let teile = ids
                .iter()
                .filter_map(|&id| w.0.get(&(ix, id)).map(|q| q.0))
                .collect::<Vec<_>>();
            let slot_ebene = format!("storey/{ix}");
            let key_ebene = other
                .iter()
                .find(|e| e.slot == slot_ebene && e.kind == "BUILDINGSTOREY")
                .map(|e| {
                    e.token
                        .strip_prefix("storey/")
                        .unwrap_or(&e.token)
                        .to_owned()
                })
                .unwrap_or_else(|| ix.to_string());
            let mut gleiche = BTreeMap::<String, usize>::new();
            for (nr, r) in raeume::erkennen(&teile).into_iter().enumerate() {
                let waende: Vec<_> = r
                    .waende
                    .iter()
                    .map(|&id| w.0[&(ix, id)].1.clone())
                    .collect();
                let teile = waende
                    .iter()
                    .zip(&r.waende)
                    .map(|(k, id)| {
                        if *k == format!("item/{id}") {
                            id.to_string()
                        } else {
                            k.to_owned()
                        }
                    })
                    .collect::<Vec<_>>()
                    .join("-");
                let n = gleiche.entry(teile.clone()).or_default();
                *n += 1;
                let slot = format!("room/{key_ebene}/{teile}/{n}");
                let bezug = vorhanden
                    .get(&(ix, slot.as_str()))
                    .map_or(&[][..], Vec::as_slice);
                let mut offen = String::new();
                let mut hinweis = String::new();
                let rec = match bezug {
                    [i] => {
                        gesehen.insert(*i);
                        Some(&self.records[*i])
                    }
                    [] => {
                        hinweis = "Geschlossener Wandzug ohne bestätigten Raumbuchstempel".into();
                        None
                    }
                    _ => {
                        offen = "Mehrdeutige Zuordnung im PLAN-Raumbuch".into();
                        None
                    }
                };
                if !r.innen {
                    offen = "Nur Wandachsen verfügbar. Innenrand oder Lastfläche manuell festlegen."
                        .into()
                }
                if rec.is_some_and(|s| s.key.is_empty() || schluessel[s.key.as_str()] != 1) {
                    offen = "Raumschlüssel in PLAN fehlt oder ist nicht eindeutig.".into();
                }
                if let Some(alt) = rec
                    .and_then(|s| s.last_area)
                    .filter(|a| (a - r.flaeche).abs() > 0.01)
                {
                    hinweis=format!("Letzte PLAN-Fläche {alt:.2} m² weicht vom aktuellen Innenrand ab. Öffnungen und Zuordnung prüfen.");
                }
                let key = rec.map_or_else(|| format!("wandzug/{slot}"), |s| s.key.clone());
                let Some(rest) = budget.checked_sub(key.len() + slot.len()) else {
                    return vec![Raum::fehler(
                        "Umfang der PLAN-Raumbezüge überschritten. Räume manuell festlegen.",
                    )];
                };
                budget = rest;
                aus.push(Raum {
                    key,
                    slot,
                    geschoss: ix,
                    nummer: rec.map_or_else(
                        || format!("R{}.{}", ix + 1, nr + 1),
                        |s| s.info.number.clone(),
                    ),
                    name: rec.map(|s| s.info.name.clone()).unwrap_or_default(),
                    nutzung: rec.map(|s| s.info.usage.clone()).unwrap_or_default(),
                    belag: rec.map(|s| s.info.finish.clone()).unwrap_or_default(),
                    punkte: r.punkte.iter().map(|p| [p.x, p.y]).collect(),
                    achsen: r.achsen.iter().map(|p| [p.x, p.y]).collect(),
                    flaeche: r.flaeche,
                    waende,
                    offen,
                    hinweis,
                });
            }
        }
        for (i, r) in self.records.iter().enumerate() {
            if gesehen.contains(&i) || r.state == "archived" {
                continue;
            }
            aus.push(Raum{
                key:r.key.clone(),slot:r.slot.clone(),geschoss:r.ix,nummer:r.info.number.clone(),
                name:r.info.name.clone(),nutzung:r.info.usage.clone(),belag:r.info.finish.clone(),
                ..Raum::fehler("Raumbuch ohne eindeutigen aktuellen Innenrand. Manuell zuordnen oder in PLAN klären.")
            });
        }
        aus
    }
}
impl Raum {
    fn fehler(text: &str) -> Self {
        Self {
            key: String::new(),
            slot: String::new(),
            geschoss: 0,
            nummer: String::new(),
            name: String::new(),
            nutzung: String::new(),
            belag: String::new(),
            punkte: vec![],
            achsen: vec![],
            flaeche: 0.,
            waende: vec![],
            offen: text.into(),
            hinweis: String::new(),
        }
    }
}
