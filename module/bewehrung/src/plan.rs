//! Eigene Träger, Teststand und schreibgeschützte PLAN-Dateien haben getrennte Quellen.
//! Das Original wird nie als Fachentwurf verwendet oder verändert.
use crate::kplan;
#[path = "hoehe.rs"]
mod hoehe;
#[path = "planmass.rs"]
mod planmass;
use hoehe::*;
use serde::{Deserialize, Serialize};
use std::{
    path::Path,
    sync::atomic::{AtomicBool, Ordering},
};
#[derive(Clone, Debug, Deserialize, Serialize, PartialEq, Eq)]
pub struct Bezug {
    pub projekt_id: String,
    pub revision: String,
    pub digest: String,
    pub beispiel: bool,
}
#[derive(Clone, Copy, Debug, Default, Deserialize, PartialEq)]
pub struct Pt {
    pub x: f64,
    pub y: f64,
}
#[derive(Clone, Debug)]
pub struct Bauteil {
    pub token: String,
    pub art: String,
    pub geschoss: usize,
    pub a: Pt,
    pub b: Pt,
    pub dicke: f64,
    pub hoehe: f64,
    pub bezug: Option<String>,
}
impl Bauteil {
    pub fn laenge(&self) -> f64 {
        (self.b.x - self.a.x).hypot(self.b.y - self.a.y)
    }
    pub fn label(&self) -> String {
        format!("{} · {}", self.art, self.token)
    }
}
#[derive(Clone, Debug, PartialEq)]
pub struct Wand {
    pub a: Pt,
    pub b: Pt,
    pub dicke: f64,
    pub hoehe: f64,
    pub loecher: Vec<Loch>,
}
#[derive(Clone, Debug, PartialEq)]
pub struct Loch {
    pub token: String,
    pub id: u32,
    pub a: Pt,
    pub b: Pt,
    pub sill: Option<f64>,
    pub hoehe: f64,
}
#[derive(Clone, Debug, PartialEq)]
pub struct Koerper {
    pub bezug: String,
    pub wand: Option<Wand>,
    pub token: Option<String>,
    pub info: String,
    pub daten: serde_json::Value,
    pub ebene: usize,
}
impl Koerper {
    pub fn beschreibung(&self) -> Vec<String> {
        let v = &self.daten;
        let mut teile = vec![];
        let mm = |z: &serde_json::Value| {
            z.as_f64()
                .map_or_else(|| "offen".into(), |m| format!("{:.1} mm", 1000. * m))
        };
        if let Some(s) = v["typ"]["schichten"].as_array() {
            for (i, k) in s.iter().enumerate() {
                teile.push(format!(
                    "Schicht {i} · {} · {} · {}",
                    k["rolle"],
                    k["stoff"],
                    mm(&k["dicke"])
                ))
            }
            if let Some(oe) = v["oeffnungen"].as_array() {
                for o in oe {
                    let schicht = if o["schichten"].is_null() {
                        "alle Schichten".into()
                    } else {
                        format!("Schichten {}", o["schichten"])
                    };
                    teile.push(format!("Öffnung {} · {} · {schicht}", o["id"], o["name"]));
                }
            }
            for (k, name) in [("gefaelle", "Gefälle"), ("raender", "Randanschluss")] {
                if let Some(e) = v[k].as_array() {
                    for x in e {
                        teile.push(format!("{name} · {x}"))
                    }
                }
            }
        } else {
            teile.push(format!(
                "Wandprofil {} · Enddicke {} · Endhöhe {} · Bogen {} · Neigung {}",
                v["key"],
                mm(&v["end_depth"]),
                mm(&v["end_height"]),
                v["bow"],
                v["lean"]
            ));
        }
        teile
    }
}
#[derive(Clone)]
pub struct Plan {
    pub(crate) ausgabesperre: bool,
    pub modell: Option<String>,
    pub koerper: Vec<Koerper>,
    pub pfad: Option<std::path::PathBuf>,
    pub revision_id: String,
    pub name: String,
    pub bezug: Bezug,
    pub teile: Vec<Bauteil>,
    pub hoehen: Vec<Ebene>,
    pub ebenen: Vec<String>,
    pub aktiv: usize,
}
#[derive(Deserialize)]
struct Header {
    #[serde(rename = "lengthUnit", default)]
    einheit: Option<String>,
    #[serde(rename = "modelId", default)]
    modell: Option<String>,
    book: Book,
    other: Option<Vec<Eintrag>>,
    levels: Vec<Vec<u32>>,
}
#[derive(Deserialize)]
struct Book {
    #[serde(default)]
    decken: serde_json::Value,
    #[serde(default)]
    volumes: serde_json::Value,
    meta: Meta,
    #[serde(default)]
    house: Option<Haus>,
}
#[derive(Deserialize)]
struct Meta {
    project: String,
    uid: String,
    revision: String,
}
#[derive(Deserialize)]
struct Haus {
    levels: Option<Vec<Niveau>>,
    roof: Option<Platte>,
    #[serde(default)]
    stairs: Vec<Treppe>,
    active: usize,
    #[serde(default)]
    datum: Datum,
}
#[derive(Deserialize, Default)]
struct Datum {
    #[serde(default)]
    offset: f64,
    #[serde(default)]
    ground: usize,
    #[serde(default)]
    names: std::collections::BTreeMap<usize, String>,
}
#[derive(Deserialize)]
struct Teil {
    item: Element,
}
#[derive(Deserialize)]
struct Element {
    id: u32,
    kind: String,
    a: Pt,
    b: Pt,
    thick: f64,
    height: f64,
    host: u32,
    sill: Option<f64>,
}
fn art(klasse: &str) -> (&str, &str) {
    match klasse {
        "COLUMN" => ("column", "Stütze"),
        "BEAM" => ("beam", "Träger"),
        "SLAB" => ("slab", "Decke"),
        "FOUNDATION" => ("foundation", "Gründung"),
        "CORE" => ("core", "Kern"),
        "ROOF" => ("roof", "Dach"),
        "OPENING" => ("opening", "Öffnung"),
        "WALL" => ("wall", "Wand"),
        "DOOR" => ("door", "Tür"),
        "WINDOW" => ("window", "Fenster"),
        "LINE" => ("line", "Linie"),
        "DIM" => ("dim", "Maß"),
        "CIRCLE" => ("circle", "Kreis"),
        "AIRTERMINAL" => ("air", "Luftauslass"),
        "LIGHTFIXTURE" => ("light", "Leuchte"),
        _ => ("", "Unbekannt"),
    }
}
pub const BEISPIEL: &str = include_str!("../../../beispiele/PLAN-P27.json");
impl Plan {
    pub fn neu() -> Self {
        let id = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap_or_default()
            .as_nanos();
        Self::lokal(format!("rebar-{id}"))
    }
    pub fn lokal(id: String) -> Self {
        Self {
            modell: None,
            ausgabesperre: false,
            pfad: None,
            revision_id: "lokal".into(),
            name: "Eigenes Projekt".into(),
            bezug: Bezug {
                projekt_id: id,
                revision: "lokal".into(),
                digest: String::new(),
                beispiel: false,
            },
            teile: vec![],
            hoehen: vec![],
            ebenen: vec!["Träger".into()],
            koerper: vec![],
            aktiv: 0,
        }
    }
    pub fn eigen(&self) -> bool {
        self.pfad.is_none() && !self.bezug.beispiel && self.bezug.projekt_id.starts_with("rebar-")
    }
    pub fn aktualisiere(&mut self, stand: &crate::entwurf::Stand) {
        if !self.eigen() {
            return;
        }
        self.name = if stand.name.is_empty() {
            "Eigenes Projekt".into()
        } else {
            stand.name.clone()
        };
        self.teile = stand
            .fach
            .alle()
            .map(|f| {
                let t = &f.quelle.plan;
                let pt = |p: [i32; 3]| Pt {
                    x: p[0] as f64 / 1000.,
                    y: p[1] as f64 / 1000.,
                };
                Bauteil {
                    token: t.member_id.clone(),
                    art: "Träger".into(),
                    geschoss: 0,
                    a: pt(t.axis_mm[0]),
                    b: pt(t.axis_mm[1]),
                    dicke: t.section_mm[0] as f64 / 1000.,
                    hoehe: t.section_mm[1] as f64 / 1000.,
                    bezug: None,
                }
            })
            .collect();
        self.teile.sort_by(|a, b| a.token.cmp(&b.token));
    }
    pub fn beispiel() -> Self {
        let d: serde_json::Value = serde_json::from_str(BEISPIEL).expect("PLAN-Beispiel");
        let s = &d["base"]["structure"];
        let mut teile = Vec::new();
        for (k, art) in [
            ("columns", "Stütze"),
            ("beams", "Träger"),
            ("roof", "Dachstab"),
            ("walls", "Wand"),
            ("slabs", "Decke"),
        ] {
            for o in s[k].as_array().expect("Baugruppe") {
                let slab = k == "slabs";
                let wert = |v: &serde_json::Value| v.as_f64().unwrap_or_default();
                let punkt = |p: &str| Pt {
                    x: wert(&o[p][0]),
                    y: wert(&o[p][1]),
                };
                let z = if slab {
                    wert(&o["topM"])
                } else {
                    wert(&o["a"][2])
                };
                let geschoss = if k == "columns" {
                    usize::from(z > 0.)
                } else {
                    usize::from(z > 4.)
                };
                teile.push(Bauteil {
                    token: o["id"].as_str().unwrap().into(),
                    art: art.into(),
                    geschoss,
                    a: punkt(if slab { "from" } else { "a" }),
                    b: punkt(if slab { "to" } else { "b" }),
                    dicke: if slab {
                        wert(&o["topM"]) - wert(&o["bottomM"])
                    } else {
                        wert(&o["bM"]).max(wert(&o["thicknessM"]))
                    },
                    hoehe: wert(&o["hM"]).max(wert(&o["topM"]) * f64::from(k == "walls")),
                    bezug: None,
                });
            }
        }
        Self {
            name: "Campus Lindenhof".into(),
            ausgabesperre: false,
            pfad: None,
            revision_id: d["base"]["revisionId"].as_str().unwrap().into(),
            modell: None,
            bezug: Bezug {
                projekt_id: d["base"]["projectId"].as_str().unwrap().into(),
                revision: d["base"]["revisionId"].as_str().unwrap().into(),
                digest: d["snapshotHash"].as_str().unwrap().into(),
                beispiel: true,
            },
            teile,
            hoehen: vec![],
            ebenen: vec!["EG".into(), "1. OG".into()],
            koerper: vec![],
            aktiv: 0,
        }
    }
    pub fn oeffnen(path: &Path, stop: &AtomicBool) -> Result<Self, String> {
        let (bild, rev) = kplan::load(path, stop)?;
        let mut h: Header = serde_json::from_slice(&bild.project)
            .map_err(|e| format!("Projektkopf unbekannt. {e}"))?;
        let mass = planmass::normalisieren(&mut h)?;
        let n = h.levels.len();
        if !(1..=512).contains(&n) || h.book.meta.uid.trim().is_empty() {
            return Err("Projekt- oder Geschosskennung fehlt.".into());
        }
        let hoehen = hoehe::lesen(
            h.book.house.as_ref(),
            h.other.as_deref(),
            n,
            bild.rows.keys().cloned().collect(),
        )?;
        let mut koerper = Vec::new();
        if let Some(liste) = h.book.decken.get("liste") {
            for (key, d) in liste.as_object().ok_or("BIM-12 · Deckenliste unlesbar.")? {
                if d["id"].as_u64().is_none_or(|id| id.to_string() != *key) {
                    return Err("BIM-12 · Decken-ID widersprüchlich.".into());
                }
                let i = d["ebene"]
                    .as_u64()
                    .filter(|i| *i < n as u64)
                    .ok_or("Decke ohne gültiges Geschoss.")? as usize;
                let slot = format!("decke/{key}");
                let token = match h.other.iter().flatten().find(|e| e.slot == slot) {
                    Some(e) if e.kind == "SLAB" => Some(e.token.clone()),
                    Some(_) => return Err(format!("PLAN · {slot} ist keine Decke.")),
                    None => None,
                };
                let id = token.clone().unwrap_or_else(|| {
                    format!("{}/{} (lokale Fachreferenz)", h.book.meta.uid, slot)
                });
                let uk = d["unterkante"]
                    .as_f64()
                    .zip(hoehen[i].ffb_mm)
                    .map(|(z, h)| format!("{:.1} mm", 1000. * z + h as f64))
                    .unwrap_or_else(|| "offen".into());
                let anzahl = |v: &serde_json::Value| v.as_array().map_or(0, Vec::len);
                let info=format!("BIM-12 · {id} · Ebene {i} · UK {uk} · {} Schichten · {} Konturpunkte · {} Gefälle · {} Öffnungen · {} Ränder",anzahl(&d["typ"]["schichten"]),anzahl(&d["kontur"]),anzahl(&d["gefaelle"]),anzahl(&d["oeffnungen"]),anzahl(&d["raender"]));
                koerper.push(Koerper {
                    bezug: id,
                    wand: None,
                    token,
                    info,
                    daten: d.clone(),
                    ebene: i,
                });
            }
        }
        let mut sonder = std::collections::BTreeSet::new();
        if let Some(forms) = h.book.volumes.get("forms") {
            for (key, v) in forms.as_object().ok_or("BIM-10 · Wandprofile unlesbar.")? {
                let mut passend = bild
                    .rows
                    .iter()
                    .filter(|(_, r)| r.class == "WALL" && r.local.to_string() == *key);
                let (token, row) = passend.next().ok_or("BIM-10 · Wand-ID ohne Zuordnung.")?;
                if passend.next().is_some() {
                    return Err(format!(
                        "BIM-10 · Wand {key} geschossübergreifend mehrdeutig."
                    ));
                }
                sonder.insert(token.clone());
                let teil: Teil =
                    serde_json::from_slice(&row.payload).map_err(|_| "Wanddaten fehlen.")?;
                let e = planmass::element(teil.item, mass)?;
                let wand = Wand {
                    a: e.a,
                    b: e.b,
                    dicke: e.thick,
                    hoehe: e.height,
                    loecher: vec![],
                };
                koerper.push(Koerper{bezug:token.clone(),wand:Some(wand),token:Some(token.clone()),info:format!("BIM-10 · Wand {token} · Ebene {} · Sonderprofil, Achse nur zur Orientierung",row.floor),daten:v.clone(),ebene:row.floor as usize});
            }
        }
        let (aktiv, datum) = h
            .book
            .house
            .map(|b| (b.active, b.datum))
            .unwrap_or_default();
        if aktiv >= n || datum.ground >= n {
            return Err("Unbekanntes aktives Geschoss.".into());
        }
        let ebenen = (0..n)
            .map(|i| {
                datum
                    .names
                    .get(&i)
                    .cloned()
                    .unwrap_or_else(|| match i.cmp(&datum.ground) {
                        std::cmp::Ordering::Equal => "EG".into(),
                        std::cmp::Ordering::Less => format!("{}. UG", datum.ground - i),
                        std::cmp::Ordering::Greater => format!("{}. OG", i - datum.ground),
                    })
            })
            .collect();
        let mut ids = std::collections::HashSet::new();
        for (i, level) in h.levels.iter().enumerate() {
            for id in level {
                if !ids.insert((i, *id)) {
                    return Err("Doppelte Objektkennung im Geschoss.".into());
                }
            }
        }
        let mut teile = Vec::with_capacity(bild.rows.len());
        for (token, row) in &bild.rows {
            if stop.load(Ordering::Relaxed) {
                return Err("Öffnen abgebrochen.".into());
            }
            let e = serde_json::from_slice::<Teil>(&row.payload)
                .map_err(|err| format!("Objekt {token} ist unlesbar. {err}"))?
                .item;
            let e = planmass::element(e, mass)?;
            let (kind, typ) = art(&row.class);
            if kind.is_empty()
                || kind != e.kind
                || row.local != e.id
                || !ids.remove(&(row.floor as usize, row.local))
                || [e.a.x, e.a.y, e.b.x, e.b.y, e.height, e.thick]
                    .iter()
                    .any(|v| !v.is_finite() || v.abs() > 100_000.)
            {
                return Err(format!(
                    "Die Zuordnung oder Geometrie von {token} stimmt nicht."
                ));
            }
            if matches!(kind, "door" | "window") {
                let wall = row
                    .host
                    .as_ref()
                    .and_then(|k| bild.rows.get(k))
                    .ok_or_else(|| format!("Wand fehlt für {token}."))?;
                if let Some(w) = koerper
                    .iter_mut()
                    .find(|k| k.token == row.host)
                    .and_then(|k| k.wand.as_mut())
                {
                    w.loecher.push(Loch {
                        token: token.clone(),
                        id: e.id,
                        a: e.a,
                        b: e.b,
                        sill: e.sill,
                        hoehe: e.height,
                    });
                }
                if wall.floor != row.floor || wall.class != "WALL" || wall.local != e.host {
                    return Err(format!("Widersprüchliche Wand für {token}."));
                }
            }
            teile.push(Bauteil {
                token: token.clone(),
                art: if sonder.contains(token) {
                    "Sonderwand · Bezugsachse".into()
                } else {
                    typ.into()
                },
                geschoss: row.floor as usize,
                a: e.a,
                b: e.b,
                dicke: e.thick,
                hoehe: e.height,
                bezug: row.host.clone(),
            })
        }
        if !ids.is_empty() {
            return Err("Der Plan enthält unaufgelöste Referenzen.".into());
        }
        for k in &mut koerper {
            if let Some(w) = &mut k.wand {
                w.loecher.sort_by_key(|x| x.id);
            }
        }
        let meta = h.book.meta;
        Ok(Self {
            koerper,
            ausgabesperre: false,
            pfad: Some(path.to_owned()),
            modell: h.modell,
            revision_id: meta.revision.clone(),
            name: meta.project,
            bezug: Bezug {
                projekt_id: meta.uid,
                revision: format!("{} · Stand {}", meta.revision, rev.number),
                digest: rev.digest,
                beispiel: false,
            },
            hoehen,
            ebenen,
            aktiv,
            teile,
        })
    }
    pub fn anzahl(&self, typ: &str) -> usize {
        self.teile
            .iter()
            .filter(|v| v.art == typ || (typ == "Wand" && v.art == "Sonderwand · Bezugsachse"))
            .count()
    }
    pub fn index(&self, token: &str) -> Option<usize> {
        self.teile.iter().position(|v| v.token == token)
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn gemeinsamer_stand() {
        let p = Plan::beispiel();
        assert_eq!(p.bezug.revision, "P27");
        assert_eq!(p.teile.len(), 111);
        assert_eq!(p.anzahl("Wand"), 2);
        assert_eq!(p.teile[p.index("UZ-04").unwrap()].laenge(), 6.);
        let request: serde_json::Value =
            serde_json::from_str(include_str!("../beispiele/uebergabe.json")).unwrap();
        assert_eq!(request["request"]["snapshotHash"], p.bezug.digest);
        assert_eq!(request["request"]["appId"], crate::profil::ID);
    }
}
