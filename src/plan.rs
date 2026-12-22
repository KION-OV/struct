//! Eingaben kommen entweder aus dem mitgelieferten Teststand oder aus genau einer .kplan.
//! Das Original wird nie als Fachentwurf verwendet oder verändert.
pub(crate) mod bim;
mod haus;
#[cfg(test)]
pub(crate) use haus::Geschoss;
pub(crate) mod raumdaten;
use crate::kplan;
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
#[derive(Clone, Copy, Debug, Default, Deserialize, Serialize, PartialEq)]
pub struct Pt {
    pub x: f64,
    pub y: f64,
}
#[derive(Clone, Debug, Serialize, PartialEq)]
pub struct Bauteil {
    pub token: String,
    pub fach: crate::bilanz::Quelle,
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
#[derive(Clone)]
pub struct Plan {
    pub raummodell: ansicht3d::plan::Grundlage,
    pub raumkennung: String,
    pub name: String,
    pub modell: Option<String>,
    pub pfad: Option<std::path::PathBuf>,
    pub bezug: Bezug,
    pub teile: Vec<Bauteil>,
    pub ebenen: Vec<String>,
    pub geschosse: Vec<haus::Geschoss>,
    pub aktiv: usize,
    pub klimakoerper: Vec<serde_json::Value>,
    pub klimaeinheit: f64,
    pub raeume: Vec<raumdaten::Raum>,
}
#[derive(Deserialize)]
struct Header {
    #[serde(rename = "lengthUnit")]
    einheit: Option<String>,
    #[serde(rename = "modelId")]
    modell: Option<String>,
    book: Book,
    levels: Vec<Vec<u32>>,
    #[serde(default)]
    other: Vec<haus::Eintrag>,
}
#[derive(Deserialize)]
struct Book {
    meta: Meta,
    #[serde(default)]
    rooms: raumdaten::Buch,
    #[serde(default)]
    decken: bim::Decken,
    #[serde(default)]
    volumes: bim::Volumen,
    #[serde(default)]
    house: Option<haus::Haus>,
}
#[derive(Deserialize)]
struct Meta {
    #[serde(rename = "modelId")]
    model_id: Option<String>,
    project: String,
    uid: String,
    revision: String,
}
#[derive(Deserialize, Default)]
struct Datum {
    #[serde(default)]
    ground: usize,
    offset: f64,
    #[serde(default)]
    names: std::collections::BTreeMap<usize, String>,
}
#[derive(Deserialize)]
struct Teil {
    #[serde(default)]
    structure: crate::bilanz::Quelle,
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
        "SLAB" => ("slab", "Decke"),
        "COLUMN" => ("column", "Stütze"),
        "BEAM" => ("beam", "Träger"),
        "FOUNDATION" => ("foundation", "Gründung"),
        "ROOF" => ("roof", "Dach"),
        "OPENING" => ("opening", "Öffnung"),
        "CORE" => ("core", "Kern"),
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
pub const BEISPIEL: &str = include_str!("../beispiele/PLAN-P27.json");
impl Plan {
    pub fn lokal(&self) -> bool {
        !self.bezug.beispiel
            && self.pfad.is_none()
            && self.bezug.projekt_id.starts_with("struct-local-")
    }
    pub fn neu() -> Self {
        let id = format!(
            "struct-local-{}",
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .unwrap_or_default()
                .as_nanos()
        );
        Self::lokaler_stand(Bezug {
            digest: crate::system::hash(&id),
            projekt_id: id,
            revision: "Lokal".into(),
            beispiel: false,
        })
    }
    pub fn lokaler_stand(bezug: Bezug) -> Self {
        Self {
            raummodell: Default::default(),
            raumkennung: String::new(),
            name: "Eigenes Tragwerk".into(),
            modell: None,
            pfad: None,
            bezug,
            teile: vec![],
            geschosse: Vec::new(),
            ebenen: vec!["Lokal".into()],
            aktiv: 0,
            klimakoerper: Vec::new(),
            klimaeinheit: 1.,
            raeume: Vec::new(),
        }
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
                let wert =
                    |v: &serde_json::Value| v.as_f64().expect("Pflichtmaß im eingebetteten P27");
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
                    fach: crate::bilanz::Quelle {
                        linie: if slab {
                            None
                        } else {
                            Some(
                                serde_json::from_value(serde_json::json!([o["a"], o["b"]]))
                                    .unwrap(),
                            )
                        },
                        bereich: if slab {
                            Some([wert(&o["bottomM"]), z])
                        } else {
                            None
                        },
                        ..Default::default()
                    },
                    token: o["id"].as_str().unwrap().into(),
                    art: art.into(),
                    geschoss,
                    a: punkt(if slab { "from" } else { "a" }),
                    b: punkt(if slab { "to" } else { "b" }),
                    dicke: if slab {
                        wert(&o["topM"]) - wert(&o["bottomM"])
                    } else {
                        if k == "walls" {
                            wert(&o["thicknessM"])
                        } else {
                            wert(&o["bM"])
                        }
                    },
                    hoehe: if k == "walls" {
                        wert(&o["topM"]) - z
                    } else if slab {
                        0.
                    } else {
                        wert(&o["hM"])
                    },
                    bezug: None,
                });
            }
        }
        Self {
            raummodell: ansicht3d::plan::Grundlage::beispiel(BEISPIEL),
            raumkennung: d["base"]["modelId"].as_str().unwrap_or_default().into(),
            modell: d["base"]["modelId"].as_str().map(String::from),
            pfad: None,
            name: "Campus Lindenhof".into(),
            bezug: Bezug {
                projekt_id: d["base"]["projectId"].as_str().unwrap().into(),
                revision: d["base"]["revisionId"].as_str().unwrap().into(),
                digest: d["snapshotHash"].as_str().unwrap().into(),
                beispiel: true,
            },
            teile,
            geschosse: Vec::new(),
            ebenen: vec!["EG".into(), "1. OG".into()],
            aktiv: 0,
            klimakoerper: Vec::new(),
            klimaeinheit: 1.,
            raeume: Vec::new(),
        }
    }
    pub fn oeffnen(path: &Path, stop: &AtomicBool) -> Result<Self, String> {
        let (bild, rev) = kplan::load(path, stop)?;
        // Das geprüfte Abbild wird genau einmal gelesen. Die Ansicht hat
        // keinen eigenen Dateizugriff und erhält nur die Objektgeometrie.
        let raummodell = ansicht3d::plan::Grundlage::kplan(
            &bild.project,
            bild.rows.iter().map(|(token, row)| ansicht3d::plan::Zeile {
                token,
                geschoss: row.floor,
                lokal: row.local,
                klasse: &row.class,
                wand: row.host.as_deref(),
                daten: &row.payload,
            }),
            rev.number,
            &rev.digest,
        );
        let h: Header = serde_json::from_slice(&bild.project)
            .map_err(|e| format!("Projektkopf unbekannt. {e}"))?;
        let raumkennung = h
            .modell
            .as_ref()
            .or(h.book.meta.model_id.as_ref())
            .unwrap_or(&h.book.meta.uid)
            .clone();
        let faktor = match h.einheit.as_deref().unwrap_or("m") {
            "m" => 1.,
            "mm" => 0.001,
            _ => return Err("Unbekannte PLAN-Längeneinheit.".into()),
        };
        let n = h.levels.len();
        if !(1..=512).contains(&n) || h.book.meta.uid.trim().is_empty() {
            return Err("Projekt- oder Geschosskennung fehlt.".into());
        }
        let leer = Datum::default();
        let (aktiv, datum) = h
            .book
            .house
            .as_ref()
            .map(|b| (b.active, &b.datum))
            .unwrap_or((0, &leer));
        if aktiv >= n || datum.ground >= n {
            return Err("Unbekanntes aktives Geschoss.".into());
        }
        let ebenen: Vec<String> = (0..n)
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
        let mut formen = h.book.volumes.forms;
        let mut raumachsen = raumdaten::Waende::default();
        let mut teile = Vec::with_capacity(bild.rows.len());
        for (token, row) in &bild.rows {
            if stop.load(Ordering::Relaxed) {
                return Err("Öffnen abgebrochen.".into());
            }
            let teil = serde_json::from_slice::<Teil>(&row.payload)
                .map_err(|err| format!("Objekt {token} ist unlesbar. {err}"))?;
            let mut e = teil.item;
            for v in [
                &mut e.a.x,
                &mut e.a.y,
                &mut e.b.x,
                &mut e.b.y,
                &mut e.height,
                &mut e.thick,
            ] {
                *v *= faktor;
            }
            let (kind, typ) = art(&row.class);
            if (!kind.is_empty() && kind != e.kind)
                || (kind.is_empty() && !row.class.eq_ignore_ascii_case(&e.kind))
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
                if wall.floor != row.floor || wall.class != "WALL" || wall.local != e.host {
                    return Err(format!("Widersprüchliche Wand für {token}."));
                }
            }
            let mut fach = teil.structure.meter(faktor);
            if kind == "wall" {
                if let Some(profil) = formen.remove(&e.id) {
                    if bild
                        .rows
                        .values()
                        .filter(|r| r.class == "WALL" && r.local == e.id)
                        .count()
                        != 1
                    {
                        return Err(format!("BIM-10 · Wand-ID {} mehrdeutig", e.id));
                    }
                    fach.bim = Some(profil);
                    fach.annahmen.push("BIM-10 · Wandprofil samt Öffnungen, Dicken, Neigung und Kopfanschluss manuell idealisieren".into());
                    fach.rolle = crate::bilanz::Rolle::Offen;
                    fach.kontur.clear();
                    fach.linie = None;
                    fach.bereich = None;
                    fach.bogen = None;
                    fach.bim_faktor = Some(faktor);
                }
            }
            if matches!(kind, "door" | "window") {
                fach.oeffnungs_id = Some(e.id);
            }
            if let Some(h) = e.sill {
                fach.bruestung_m = Some(h * faktor);
            }
            if kind == "wall" {
                raumachsen.hinzu(row.floor as usize, e.id, token, e.a, e.b, e.thick);
            }
            teile.push(Bauteil {
                token: token.clone(),
                fach,
                art: if kind.is_empty() {
                    format!("Unbekannt · {}", row.class)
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
        let geschosse = if let Some(haus) = h.book.house {
            haus.lesen(&h.other, &ebenen, faktor, &mut teile)?
        } else {
            if h.other.iter().any(|e| e.gebaeudeteil()) {
                return Err(
                    "PLAN-Gebäudedaten für registrierte Platten oder Treppen fehlen".into(),
                );
            }
            Vec::new()
        };
        for t in &mut teile {
            let Some(v) = t.fach.bim.as_ref() else {
                continue;
            };
            if v["head"].is_null() {
                continue;
            }
            let key = &v["head"]["roof"];
            let mut treffer = h.book.volumes.bodies.iter().filter(|b| &b["id"] == key);
            let dach = match (treffer.next(), treffer.next()) {
                (Some(b), None)
                    if key.as_str().is_some_and(|s| !s.trim().is_empty())
                        && b["kind"] == "roof" =>
                {
                    b.clone()
                }
                _ => serde_json::json!({"error":"Bezugsdach fehlt oder ist nicht eindeutig"}),
            };
            t.fach.bezugsdach = Some(dach);
        }
        if let Some(id) = formen.keys().next() {
            return Err(format!("BIM-10 · Wand {id} fehlt im PLAN-Stand"));
        }
        let meta = h.book.meta;
        h.book
            .decken
            .lesen(&meta.uid, &h.other, &geschosse, faktor, &mut teile)?;
        Ok(Self {
            raummodell,
            raumkennung,
            modell: h.modell,
            pfad: Some(path.into()),
            name: meta.project,
            bezug: Bezug {
                projekt_id: meta.uid,
                revision: format!("{} · Stand {}", meta.revision, rev.number),
                digest: rev.digest,
                beispiel: false,
            },
            ebenen,
            geschosse,
            aktiv,
            klimakoerper: h.book.volumes.bodies,
            klimaeinheit: faktor,
            raeume: h.book.rooms.aufloesen(&h.levels, &h.other, raumachsen),
            teile,
        })
    }
    pub fn aktuell(&self) -> Result<(), String> {
        if let Some(path) = &self.pfad {
            let (_, rev) = kplan::load(path, &AtomicBool::new(false))?;
            if rev.digest != self.bezug.digest {
                return Err("PLAN-Stand geändert. Bitte neu öffnen und Änderungen prüfen.".into());
            }
        }
        Ok(())
    }
    pub fn anzahl(&self, typ: &str) -> usize {
        self.teile.iter().filter(|v| v.art == typ).count()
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
