//! Höhen und Objektbezug aus dem Format-2-Projektkopf. Alle Quellmaße in m.
use super::{Bauteil, Pt};
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, HashSet};
#[path = "bim.rs"]
pub mod bim;
#[path = "wand.rs"]
pub mod wand;
#[derive(Clone, Deserialize)]
pub(super) struct Eintrag {
    pub(super) slot: String,
    kind: String,
    token: String,
}
#[derive(Default, Deserialize)]
pub(super) struct Haus {
    pub active: usize,
    #[serde(default)]
    pub datum: Datum,
    #[serde(default)]
    levels: Vec<Ebene>,
    roof: Option<Platte>,
    #[serde(default)]
    stairs: Vec<Treppe>,
}
#[derive(Default, Deserialize)]
pub(super) struct Datum {
    #[serde(default)]
    pub ground: usize,
    #[serde(default)]
    pub names: BTreeMap<usize, String>,
    #[serde(default)]
    offset: f64,
}
#[derive(Default, Deserialize)]
struct Ebene {
    clear: Option<f64>,
    #[serde(default)]
    plate: Platte,
}
#[derive(Default, Deserialize)]
struct Platte {
    #[serde(default)]
    outline: Vec<Pt>,
    slab: Option<f64>,
    finish: Option<f64>,
}
#[derive(Deserialize)]
struct Treppe {
    lower: usize,
    start: Pt,
    end: Pt,
    width: f64,
    rises: usize,
    covered: usize,
    margin: f64,
}
#[derive(Default, Clone, Debug, Serialize, Deserialize, PartialEq)]
pub struct Raum {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub wand: Option<wand::Zuschnitt>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub bim: Option<serde_json::Value>,
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub hinweis: String,
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub stoff: String,
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub lokal: bool,
    pub geschoss: Option<String>,
    pub ffb: Option<f64>,
    pub lichte: Option<f64>,
    pub basis: Option<f64>,
    pub umriss: Vec<Pt>,
    pub loecher: Vec<(Option<String>, Pt, Pt)>,
    pub art: String,
    pub a: Pt,
    pub b: Pt,
    pub dicke: f64,
    pub hoehe: f64,
}
impl Raum {
    pub fn beschreibung(&self) -> String {
        let z = |v: Option<f64>| v.map_or("offen".into(), |x| format!("{x:.3} m"));
        format!(
            "Geschoss {} · OK FFB {} · lichte Höhe {} · Objektbezug Z {} · {} Öffnungen",
            self.geschoss.as_deref().unwrap_or("ohne Kennung"),
            z(self.ffb),
            z(self.lichte),
            z(self.basis),
            self.wand.as_ref().map_or_else(
                || self
                    .bim
                    .as_ref()
                    .and_then(|b| b["oeffnungen"].as_array())
                    .map_or(self.loecher.len(), Vec::len),
                |w| w.form.abtrag.len()
            )
        )
    }
}
impl Treppe {
    fn loch(&self) -> Result<(Pt, Pt), String> {
        let dx = self.end.x - self.start.x;
        let dy = self.end.y - self.start.y;
        let l = dx.hypot(dy);
        if !(3..=48).contains(&self.rises)
            || self.covered >= self.rises - 1
            || l < 1e-8
            || self.width <= 0.
            || self.margin < 0.
        {
            return Err("Ungültige Treppenöffnung.".into());
        }
        let f = self.covered as f64 / (self.rises - 1) as f64;
        let k = (self.width / 2. + self.margin) / l;
        let (x, y) = (
            self.start.x + dx * f + dy * k,
            self.start.y + dy * f - dx * k,
        );
        let (u, v) = (self.end.x - dy * k, self.end.y + dx * k);
        Ok((
            Pt {
                x: x.min(u),
                y: y.min(v),
            },
            Pt {
                x: x.max(u),
                y: y.max(v),
            },
        ))
    }
}
impl Haus {
    fn z(&self, i: usize) -> Option<f64> {
        let g = self.datum.ground;
        let mut dz = 0.;
        for k in g.min(i)..g.max(i) {
            let pl = &self.levels.get(k + 1)?.plate;
            dz += self.levels[k].clear? + pl.slab? + pl.finish?;
        }
        Some(self.datum.offset + if i < g { -dz } else { dz })
    }
    pub fn zuordnen(
        &self,
        n: usize,
        other: Vec<Eintrag>,
        teile: &mut Vec<Bauteil>,
        haus: bool,
    ) -> Result<(), String> {
        if !self.levels.is_empty() && self.levels.len() != n {
            return Err("Geschosszahl im Haus stimmt nicht.".into());
        }
        let mut tokens: HashSet<_> = teile.iter().map(|t| t.token.clone()).collect();
        let mut slots = BTreeMap::new();
        for e in other {
            if e.token.trim().is_empty()
                || !tokens.insert(e.token.clone())
                || slots.insert(e.slot.clone(), e).is_some()
            {
                return Err("Doppelte oder leere PLAN-Kennung.".into());
            }
        }
        let lookup = |slot: String, kind: &str| -> Result<Option<String>, String> {
            if slots.is_empty() {
                return Ok(None);
            }
            let e = slots.get(&slot).filter(|e| e.kind == kind).ok_or_else(|| {
                format!("PLAN-Zuordnung für {slot} ({kind}) fehlt oder ist falsch.")
            })?;
            Ok(Some(e.token.clone()))
        };
        if self.levels.iter().any(|l| {
            l.clear.is_some_and(|x| x <= 0.)
                || l.plate.slab.is_some_and(|x| x <= 0.)
                || l.plate.finish.is_some_and(|x| x < 0.)
        }) {
            return Err("Ungültige Höhen oder Schichtdicken.".into());
        }
        for s in &self.stairs {
            if s.lower >= n - 1 {
                return Err("Treppe ohne oberes Geschoss.".into());
            }
        }
        for (slot, e) in &slots {
            let ok = match slot.as_str() {
                "roof" => haus && e.kind == "ROOF",
                "roof-slab" => haus && e.kind == "SLAB",
                _ => (0..n).any(|i| {
                    slot == &format!("storey/{i}") && e.kind == "BUILDINGSTOREY"
                        || haus
                            && (slot == &format!("slab/{i}") && e.kind == "SLAB"
                                || slot == &format!("floor/{i}")
                                    && e.kind == "COVERING"
                                    && self
                                        .levels
                                        .get(i)
                                        .is_some_and(|l| l.plate.finish != Some(0.))
                                || slot == &format!("stair/{i}")
                                    && e.kind == "STAIR"
                                    && self.stairs.iter().any(|s| s.lower == i))
                }),
            };
            if !ok {
                return Err(format!(
                    "Unbekannte oder widersprüchliche PLAN-Zuordnung {slot}."
                ));
            }
        }
        for i in 0..n {
            let level = self.levels.get(i);
            let ffb = if self.levels.is_empty() {
                None
            } else {
                self.z(i)
            };
            let base = Raum {
                geschoss: lookup(format!("storey/{i}"), "BUILDINGSTOREY")?,
                ffb,
                lichte: level.and_then(|l| l.clear),
                ..Default::default()
            };
            for t in teile.iter_mut().filter(|t| t.geschoss == i) {
                let basis = match t.art.as_str() {
                    "Fenster" | "Tür" => ffb.zip(t.sill).map(|(z, s)| z + s),
                    _ => ffb,
                };
                t.raum = Raum {
                    art: t.art.clone(),
                    a: t.a,
                    b: t.b,
                    dicke: t.dicke,
                    hoehe: t.hoehe,
                    basis,
                    ..base.clone()
                };
            }
            let mut add = |token: String,
                           art: &str,
                           pl: &Platte,
                           basis: Option<f64>,
                           d: Option<f64>,
                           holes: bool|
             -> Result<(), String> {
                let mut r = Raum {
                    art: art.into(),
                    basis,
                    hoehe: d.unwrap_or_default(),
                    umriss: pl.outline.clone(),
                    ..base.clone()
                };
                if r.umriss.len() > 1 && r.umriss.first() == r.umriss.last() {
                    r.umriss.pop();
                }
                if let Some(q) = r.umriss.first() {
                    r.a = *q;
                    r.b = *q;
                    for q in &r.umriss {
                        r.a.x = r.a.x.min(q.x);
                        r.a.y = r.a.y.min(q.y);
                        r.b.x = r.b.x.max(q.x);
                        r.b.y = r.b.y.max(q.y);
                    }
                }
                if holes {
                    for s in self.stairs.iter().filter(|s| s.lower + 1 == i) {
                        let (a, b) = s.loch()?;
                        r.loecher
                            .push((lookup(format!("stair/{}", s.lower), "STAIR")?, a, b));
                    }
                }
                teile.push(Bauteil {
                    token,
                    art: art.into(),
                    geschoss: i,
                    a: r.a,
                    b: r.b,
                    dicke: 0.,
                    hoehe: r.hoehe,
                    bezug: None,
                    sill: None,
                    raum: r,
                });
                Ok(())
            };
            if let Some(l) = level {
                let pl = &l.plate;
                let uk = ffb.zip(pl.finish).map(|(z, h)| z - h);
                if let Some(id) = lookup(format!("slab/{i}"), "SLAB")? {
                    add(
                        id,
                        "Decke",
                        pl,
                        uk.zip(pl.slab).map(|(z, h)| z - h),
                        pl.slab,
                        true,
                    )?;
                }
                if pl.finish.is_some_and(|h| h > 0.) || slots.contains_key(&format!("floor/{i}")) {
                    if let Some(id) = lookup(format!("floor/{i}"), "COVERING")? {
                        add(id, "Bodenaufbau", pl, uk, pl.finish, true)?;
                    }
                }
                if i == n - 1 {
                    if let Some(id) = lookup("roof-slab".into(), "SLAB")? {
                        add(
                            id,
                            "Dachplatte",
                            self.roof.as_ref().unwrap_or(&Platte::default()),
                            ffb.zip(l.clear).map(|(z, h)| z + h),
                            self.roof.as_ref().and_then(|r| r.slab),
                            false,
                        )?;
                    }
                }
            }
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn geschosse_und_oeffnungen() {
        let mut h:Haus=serde_json::from_str(r#"{"active":1,"datum":{"ground":1,"offset":0.4},"levels":[{"clear":2.4,"plate":{"slab":0.25,"finish":0}},{"clear":3,"plate":{"slab":0.2,"finish":0.1,"outline":[{"x":0,"y":0},{"x":5,"y":0},{"x":5,"y":5},{"x":0,"y":5}]}},{"clear":2.8,"plate":{"slab":0.3,"finish":0}}],"roof":{"slab":0.25},"stairs":[{"lower":0,"start":{"x":1,"y":1},"end":{"x":4,"y":1},"width":1,"covered":2,"rises":7,"margin":0.1}]}"#).unwrap();
        let ids = || {
            [
                ("storey/0", "BUILDINGSTOREY"),
                ("storey/1", "BUILDINGSTOREY"),
                ("storey/2", "BUILDINGSTOREY"),
                ("slab/0", "SLAB"),
                ("slab/1", "SLAB"),
                ("slab/2", "SLAB"),
                ("floor/1", "COVERING"),
                ("roof-slab", "SLAB"),
                ("stair/0", "STAIR"),
            ]
            .into_iter()
            .map(|(slot, kind)| Eintrag {
                slot: slot.into(),
                kind: kind.into(),
                token: format!("original-{slot}"),
            })
            .collect::<Vec<_>>()
        };
        let mut teile = vec![];
        h.zuordnen(3, ids(), &mut teile, true).unwrap();
        assert!((h.z(0).unwrap() + 2.3).abs() < 1e-8);
        assert!((h.z(2).unwrap() - 3.7).abs() < 1e-8);
        let mut p = crate::plan::Plan::neu();
        p.teile = teile;
        let mut t = crate::werk_ui::aus_plan(&p, "original-slab/1").unwrap();
        assert_eq!(
            t.planraum.as_ref().unwrap().geschoss.as_deref(),
            Some("original-storey/1")
        );
        assert_eq!(t.form.abtrag.len(), 1);
        assert_eq!(t.form.abtrag[0].start[1], 2000.);
        t.ursprung[2] = 15.;
        assert!((t.einbau()[2] - 115.).abs() < 1e-6);
        let decken:bim::Decken=serde_json::from_value(serde_json::json!({"liste":{"6":{
 "id":6,"ebene":1,"unterkante":-0.31,"typ":{"schichten":[{"rolle":"unterdecke","stoff":"P","dicke":0.01},{"rolle":"tragschicht","stoff":"CLT","dicke":0.2}]},
 "kontur":[{"x":0,"y":0},{"x":4,"y":0},{"x":4,"y":5},{"x":0,"y":5}],
 "oeffnungen":[{"id":7,"schichten":[0],"kontur":[]},{"id":8,"schichten":[1],"kontur":[{"x":1,"y":1},{"x":2,"y":1},{"x":2,"y":2},{"x":1,"y":2}]}]}}})).unwrap();
        decken
            .lesen(
                &h,
                "B",
                3,
                &mut ids(),
                &mut p.teile,
                Default::default(),
                &[],
            )
            .unwrap();
        let b = crate::werk_ui::aus_plan(&p, "B/decke/6").unwrap();
        assert!(b.planraum.as_ref().unwrap().lokal);
        assert_eq!(b.form.abtrag.len(), 1);
        assert_eq!(b.material, "CLT");
        assert!((b.einbau()[2] - 100.).abs() < 1e-6);
        assert!(bim::konflikt(
            t.planraum.as_ref().unwrap(),
            b.planraum.as_ref().unwrap()
        ));
        let einfach = crate::werk_ui::aus_plan(&p, "original-slab/1").unwrap();
        assert!(!einfach.planraum.as_ref().unwrap().hinweis.is_empty());
        let m = crate::werk::Projekt {
            gruppen: vec![crate::werk::Gruppe {
                teile: vec![einfach, b],
                ..Default::default()
            }],
            ..Default::default()
        };
        assert_eq!(
            crate::ausgabe::csv(&m, "Test")
                .matches("Menge offen")
                .count(),
            2
        );
        let mut bad = ids();
        bad[0].token = bad[1].token.clone();
        assert!(h.zuordnen(3, bad, &mut vec![], true).is_err());
        h.levels[1].plate.finish = None;
        assert_eq!(h.z(0), None);
    }
}
