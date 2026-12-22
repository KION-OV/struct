//! PLAN-Maße bleiben bis zur Übergabe an die Stabachse in Metern.
use super::{Haus, Plan, Pt};
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, HashSet};

#[derive(Deserialize)]
pub(super) struct Eintrag {
    pub(super) slot: String,
    pub(super) kind: String,
    pub(super) token: String,
}
#[derive(Deserialize)]
pub(super) struct Niveau {
    clear: Option<f64>,
    plate: Option<Platte>,
}
#[derive(Deserialize)]
pub(super) struct Platte {
    slab: Option<f64>,
    finish: Option<f64>,
    #[serde(default)]
    outline: Vec<Pt>,
}
impl Platte {
    pub(super) fn skalieren(&mut self, mass: f64) {
        if let Some(x) = &mut self.slab {
            *x *= mass
        }
        if let Some(x) = &mut self.finish {
            *x *= mass
        }
        for p in &mut self.outline {
            p.x *= mass;
            p.y *= mass
        }
    }
    fn tiefe(&self) -> Option<f64> {
        Some(self.slab.filter(|x| *x > 0.)? + self.finish.filter(|x| *x >= 0.)?)
    }
}
#[derive(Deserialize)]
pub(super) struct Treppe {
    lower: usize,
    start: Pt,
    end: Pt,
    width: f64,
    margin: f64,
    rises: usize,
    covered: usize,
}
impl Treppe {
    pub(super) fn skalieren(&mut self, mass: f64) {
        for p in [&mut self.start, &mut self.end] {
            p.x *= mass;
            p.y *= mass
        }
        self.width *= mass;
        self.margin *= mass;
    }
    fn loch(&self) -> Result<Vec<Pt>, String> {
        let (dx, dy) = (self.end.x - self.start.x, self.end.y - self.start.y);
        let l = dx.hypot(dy);
        if l < 1e-8
            || self.rises < 2
            || self.covered >= self.rises
            || self.width <= 0.
            || self.margin < 0.
        {
            return Err("Treppenöffnung ist nicht eindeutig.".into());
        }
        let t = self.covered as f64 / (self.rises - 1) as f64;
        let r = (self.width / 2. + self.margin) / l;
        let (x, y) = (
            self.start.x + t * dx + dy * r,
            self.start.y + t * dy - dx * r,
        );
        let (u, v) = (self.end.x - dy * r, self.end.y + dx * r);
        Ok(vec![
            Pt { x, y },
            Pt { x: u, y },
            Pt { x: u, y: v },
            Pt { x, y: v },
        ])
    }
}
#[derive(Default, Debug, Clone, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Ebene {
    pub token: Option<String>,
    pub ffb_mm: Option<i32>,
    pub licht_mm: Option<i32>,
    pub platte: Option<String>,
    pub belag: Option<String>,
    pub dach: Option<String>,
    pub slab_mm: Option<i32>,
    pub finish_mm: Option<i32>,
    pub dach_ok_mm: Option<i32>,
    #[serde(skip)]
    pub umriss: Vec<Pt>,
    #[serde(skip)]
    pub loecher: Vec<Vec<Pt>>,
    #[serde(skip)]
    pub dachrand: Vec<Pt>,
}
impl Niveau {
    pub(super) fn skalieren(&mut self, mass: f64) {
        if let Some(v) = &mut self.clear {
            *v *= mass
        }
        if let Some(pl) = &mut self.plate {
            pl.skalieren(mass)
        }
    }
}
fn mm(m: f64) -> Option<i32> {
    (m.abs() <= 100000.).then(|| (m * 1000.).round() as i32)
}
impl Ebene {
    pub fn info(&self) -> String {
        let wert = |x: Option<i32>| x.map_or("offen".into(), |n| format!("{n} mm"));
        let mut s = format!(
            "{} · OK FFB {} · lichte Höhe {}",
            self.token.as_deref().unwrap_or("Geschosskennung offen"),
            wert(self.ffb_mm),
            wert(self.licht_mm)
        );
        if self.platte.is_some() || self.slab_mm.is_some() {
            s += &format!(
                " · Platte {} · Aufbau {}",
                wert(self.slab_mm),
                wert(self.finish_mm)
            )
        }
        if self.dach.is_some() || self.dach_ok_mm.is_some() {
            s += &format!(" · OK Dachplatte {}", wert(self.dach_ok_mm))
        }
        s
    }
}
pub(super) fn lesen(
    h: Option<&Haus>,
    other: Option<&[Eintrag]>,
    n: usize,
    mut alle: HashSet<String>,
) -> Result<Vec<Ebene>, String> {
    if h.is_some_and(|h| h.datum.ground >= n || h.active >= n) {
        return Err("Aktives Geschoss oder Bezugsgeschoss fehlt.".into());
    }
    // Frühe Format-2-Stände haben noch kein Register oder eine leere Liste.
    let other = other.filter(|entries| !entries.is_empty());
    let mut slots = BTreeMap::new();

    for e in other.unwrap_or_default() {
        if e.token.trim().is_empty()
            || !alle.insert(e.token.clone())
            || slots.insert(e.slot.as_str(), e).is_some()
        {
            return Err("Doppelte PLAN-Kennung oder leere Zuordnung.".into());
        }
    }
    let mut take = |key: String, kind: &str, required: bool| -> Result<Option<String>, String> {
        match slots.remove(key.as_str()) {
            Some(e) if e.kind == kind => Ok(Some(e.token.clone())),
            None if !required || other.is_none() => Ok(None),
            _ => Err(format!(
                "PLAN-Zuordnung für {key} ({kind}) fehlt oder ist widersprüchlich."
            )),
        }
    };
    let levels = h.and_then(|h| h.levels.as_deref());
    if levels.is_some_and(|l| l.len() != n) {
        return Err("Geschosse und PLAN-Zeichnungen passen nicht zusammen.".into());
    }
    let mut out = vec![];
    for i in 0..n {
        let mut e = Ebene {
            token: take(format!("storey/{i}"), "BUILDINGSTOREY", true)?,
            ..Default::default()
        };
        let z = (|| {
            let h = h?;
            let l = levels?;
            let g = h.datum.ground;
            let mut dz = 0.;
            for j in g.min(i)..g.max(i) {
                dz += l[j].clear.filter(|x| *x > 0.)? + l[j + 1].plate.as_ref()?.tiefe()?;
            }
            Some(h.datum.offset + if i < g { -dz } else { dz })
        })();
        e.ffb_mm = z.and_then(mm);
        let level = levels.map(|l| &l[i]);
        let clear = level.and_then(|l| l.clear).filter(|x| *x > 0.);
        e.licht_mm = clear.and_then(mm);
        let pl = level.and_then(|l| l.plate.as_ref());
        e.platte = take(format!("slab/{i}"), "SLAB", pl.is_some())?;
        e.belag = take(
            format!("floor/{i}"),
            "COVERING",
            pl.and_then(|v| v.finish).is_some_and(|v| v > 0.),
        )?;
        if let Some(pl) = pl {
            e.slab_mm = pl.slab.filter(|x| *x > 0.).and_then(mm);
            e.finish_mm = pl.finish.filter(|x| *x >= 0.).and_then(mm);
            e.umriss = pl.outline.clone();
        }
        if i + 1 == n {
            let roof = h.and_then(|x| x.roof.as_ref());
            e.dach = take("roof-slab".into(), "SLAB", roof.is_some())?;
            if let Some(r) = roof {
                e.dachrand = r.outline.clone();
                e.dach_ok_mm = (|| mm(z? + clear? + r.slab.filter(|v| *v > 0.)?))();
            }
        }
        out.push(e);
    }
    if slots.keys().any(|k| {
        *k == "roof-slab"
            || ["storey/", "floor/", "slab/"]
                .iter()
                .any(|p| k.starts_with(p))
    }) {
        return Err("PLAN-Geschossbezug außerhalb des Modells.".into());
    }
    if let Some(h) = h {
        for s in &h.stairs {
            let i = s
                .lower
                .checked_add(1)
                .and_then(|i| out.get_mut(i))
                .ok_or("Treppenbezug außerhalb der Geschosse.")?;
            i.loecher.push(s.loch()?);
        }
    }
    for e in &out {
        if e.umriss
            .iter()
            .chain(&e.dachrand)
            .chain(e.loecher.iter().flatten())
            .any(|p| mm(p.x).is_none() || mm(p.y).is_none())
        {
            return Err("Plattenkontur außerhalb des Modellbereichs.".into());
        }
    }
    Ok(out)
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Lage<'a> {
    pub name: &'a str,
    pub storey: &'a Ebene,
    pub source: &'static str,
    pub z_mm: [i32; 2],
    pub offset_mm: Option<[i32; 2]>,
}
impl Lage<'_> {
    pub fn text(&self) -> String {
        let [a, b] = self.z_mm;
        let rel = self.offset_mm.map_or("FFB-Bezug offen".into(), |[x, y]| {
            format!("Δ FFB {x:+} / {y:+} mm")
        });
        format!(
            "{} · {} · {} · Z {a} / {b} mm · {rel}",
            self.name,
            self.storey.info(),
            self.source
        )
    }
}
impl Plan {
    pub fn niveau(&self, id: &str) -> Option<(&str, &Ebene)> {
        let i = self.teile[self.index(id)?].geschoss;
        Some((self.ebenen.get(i)?, self.hoehen.get(i)?))
    }
    pub fn kontext(&self, id: &str) -> bool {
        self.koerper.iter().any(|k| k.token.as_deref() == Some(id))
            || self.index(id).is_some()
            || self.hoehen.iter().any(|e| {
                [&e.token, &e.platte, &e.belag, &e.dach]
                    .iter()
                    .any(|k| k.as_deref() == Some(id))
            })
    }
    pub fn lage(&self, f: &crate::fach::Feld) -> Option<Lage<'_>> {
        let t = &f.quelle.plan;
        let (name, storey) = self.niveau(&t.member_id)?;
        let z_mm = t.axis_mm.map(|p| p[2]);
        let source = if f.lauf.is_some() {
            "STRUCT-Analyse · Z inkl. Versatz"
        } else if f.quelle.manuell() {
            if t.ffb_versatz_mm.is_some() {
                "Manueller FFB-Versatz"
            } else {
                "Z manuell absolut"
            }
        } else if f.freigegeben() {
            "STRUCT-Z bestätigt"
        } else {
            "STRUCT-Z unbestätigt"
        };
        Some(Lage {
            name,
            storey,
            source,
            z_mm,
            offset_mm: storey
                .ffb_mm
                .and_then(|z| Some([z_mm[0].checked_sub(z)?, z_mm[1].checked_sub(z)?])),
        })
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    use crate::{fach::Fach, projekt::Formular};
    #[test]
    fn kette_tokens_und_geneigte_achse() {
        let mut h:Haus=serde_json::from_value(serde_json::json!({"active":1,"datum":{"ground":1,"offset":0.45},"levels":[{"clear":2.4},{"clear":2.7,"plate":{"slab":0.21,"finish":0.09}},{"clear":2.8,"plate":{"slab":0.24,"finish":0.10}}],"roof":{"slab":0.19},"stairs":[{"lower":1,"start":{"x":0,"y":0},"end":{"x":3,"y":0},"width":1,"margin":0.05,"rises":16,"covered":3}]})).unwrap();
        let mut entries = vec![];
        for (slot, kind) in [
            ("storey/0", "BUILDINGSTOREY"),
            ("storey/1", "BUILDINGSTOREY"),
            ("storey/2", "BUILDINGSTOREY"),
            ("slab/1", "SLAB"),
            ("slab/2", "SLAB"),
            ("floor/1", "COVERING"),
            ("floor/2", "COVERING"),
            ("roof-slab", "SLAB"),
        ] {
            entries.push(Eintrag {
                slot: slot.into(),
                kind: kind.into(),
                token: format!("original-{slot}"),
            })
        }
        let mut p = Plan::neu();
        p.pfad = Some("test.kplan".into());
        p.hoehen = lesen(Some(&h), Some(&entries), 3, HashSet::new()).unwrap();
        assert_eq!(
            p.hoehen
                .iter()
                .map(|e| e.ffb_mm.unwrap())
                .collect::<Vec<_>>(),
            [-2250, 450, 3490]
        );
        assert_eq!(p.hoehen[2].dach_ok_mm, Some(6480));
        assert_eq!(p.hoehen[2].loecher.len(), 1);
        assert!(p.hoehen[1].loecher.is_empty());
        assert!(p.kontext("original-storey/2") && !p.kontext("storey/2"));
        p.ebenen = vec!["UG".into(), "EG".into(), "OG".into()];
        p.teile.push(super::super::Bauteil {
            token: "Linie".into(),
            geschoss: 2,
            art: "Linie".into(),
            a: Pt { x: 12., y: 8. },
            b: Pt { x: 18., y: 8. },
            dicke: 0.,
            hoehe: 0.,
            bezug: None,
        });
        let mut a = Formular::von(&Fach::beispiel().feld.unwrap());
        a.id = "Linie".into();
        a.relativ = true;
        a.hoehe = "120 240".into();
        let f = a.bauen(&p).unwrap();
        let l = p.lage(&f).unwrap();
        assert_eq!(l.z_mm, [3610, 3730]);
        assert_eq!(Formular::von(&f).hoehe, "120 240");
        assert!(!f.freigegeben());
        p.hoehen[2].ffb_mm = Some(3500);
        assert!(f.quelle.pruefen(&p).is_err());
        h.levels.as_mut().unwrap()[1].clear = None;
        assert_eq!(
            lesen(Some(&h), None, 3, HashSet::new()).unwrap()[2].ffb_mm,
            None
        );
        assert!(lesen(Some(&h), Some(&entries[..7]), 3, HashSet::new()).is_err());
        assert!(lesen(
            Some(&h),
            Some(&entries),
            3,
            HashSet::from(["original-storey/1".into()])
        )
        .is_err());
    }
}
