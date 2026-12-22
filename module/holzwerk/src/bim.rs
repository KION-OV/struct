//! Fachreferenzen für BIM-10 und BIM-12. Rohdaten bleiben am Quellstand.
use super::{Bauteil, Eintrag, Haus, Pt, Raum};
use serde::Deserialize;
use serde_json::Value;
use std::collections::{BTreeMap, HashSet};
#[derive(Deserialize, Default)]
pub(crate) struct Decken {
    #[serde(default)]
    liste: BTreeMap<u32, Value>,
}
#[derive(Deserialize, Default)]
pub(crate) struct Volumen {
    #[serde(default)]
    pub bodies: Vec<Value>,
    #[serde(default)]
    pub forms: BTreeMap<u32, Value>,
}
#[derive(Deserialize)]
struct Decke {
    id: u32,
    ebene: usize,
    unterkante: f64,
    kontur: Vec<Pt>,
    typ: Typ,
    #[serde(default)]
    oeffnungen: Vec<Loch>,
    #[serde(default)]
    gefaelle: Vec<Value>,
    #[serde(default)]
    raender: Vec<Value>,
}
#[derive(Deserialize)]
struct Typ {
    schichten: Vec<Schicht>,
}
#[derive(Deserialize)]
struct Schicht {
    rolle: String,
    stoff: String,
    dicke: f64,
}
#[derive(Deserialize)]
struct Loch {
    id: u32,
    kontur: Vec<Pt>,
    schichten: Option<Vec<usize>>,
}
fn rahmen(p: &[Pt]) -> Option<(Pt, Pt)> {
    let mut a = *p.first()?;
    let mut b = a;
    for q in p {
        a.x = a.x.min(q.x);
        a.y = a.y.min(q.y);
        b.x = b.x.max(q.x);
        b.y = b.y.max(q.y);
    }
    Some((a, b))
}
impl Decken {
    pub(in crate::plan) fn lesen(
        self,
        h: &Haus,
        projekt: &str,
        n: usize,
        other: &mut Vec<Eintrag>,
        teile: &mut Vec<Bauteil>,
        vol: Volumen,
        ids: &[(u32, String)],
    ) -> Result<(), String> {
        super::wand::lesen(h, other, teile, ids, vol)?;
        let mut tokens: HashSet<_> = teile.iter().map(|t| t.token.clone()).collect();
        for e in other.iter().filter(|e| e.slot.starts_with("decke/")) {
            if e.token.trim().is_empty() || !tokens.insert(e.token.clone()) {
                return Err("BIM · Doppelte oder leere Referenz".into());
            }
        }
        let anfang = teile.len();
        for e in other.iter().filter(|e| !e.slot.starts_with("decke/")) {
            tokens.insert(e.token.clone());
        }
        for (id, raw) in self.liste {
            let d: Decke = serde_json::from_value(raw.clone())
                .map_err(|e| format!("BIM-12 · Decke {id} unlesbar. {e}"))?;
            if id != d.id || d.ebene >= n {
                return Err(format!("BIM-12 · Decke {id} ohne eindeutige Ebene oder ID"));
            }
            let slot = format!("decke/{id}");
            let (token, lokal) = if let Some(i) = other.iter().position(|e| e.slot == slot) {
                let e = other.remove(i);
                if e.kind != "SLAB" {
                    return Err(format!("{slot} ist keine Platte"));
                }
                (e.token, false)
            } else {
                let key = format!("{projekt}/{slot}");
                if !tokens.insert(key.clone()) {
                    return Err(format!("Kollision bei {key}"));
                }
                (key, true)
            };
            let z = if h.levels.is_empty() {
                None
            } else {
                h.z(d.ebene)
            };
            let (a, b) = rahmen(&d.kontur).unwrap_or_default();
            let mut r = Raum {
                art: "BIM-12".into(),
                geschoss: other
                    .iter()
                    .find(|e| e.slot == format!("storey/{}", d.ebene))
                    .map(|e| e.token.clone()),
                ffb: z,
                lichte: h.levels.get(d.ebene).and_then(|l| l.clear),
                basis: z.map(|x| x + d.unterkante),
                umriss: d.kontur,
                a,
                b,
                bim: Some(raw),
                lokal,
                ..Default::default()
            };
            let sch = &d.typ.schichten;
            let trag: Vec<_> = sch
                .iter()
                .enumerate()
                .filter(|(_, l)| l.rolle == "tragschicht")
                .collect();
            let mut offen = vec![];
            if r.umriss.len() < 3 || !d.gefaelle.is_empty() || !d.raender.is_empty() {
                offen.push("Kontur, Gefälle oder Randanschlüsse")
            }
            if trag.len() == 1
                && sch
                    .iter()
                    .all(|l| l.dicke > 0. && !l.stoff.trim().is_empty())
            {
                let (i, l) = trag[0];
                r.hoehe = l.dicke;
                r.basis = r
                    .basis
                    .map(|z| z + sch[..i].iter().map(|v| v.dicke).sum::<f64>());
                r.stoff = l.stoff.clone();
                let mut loch_ids = HashSet::new();
                for loch in d.oeffnungen {
                    if !loch_ids.insert(loch.id)
                        || loch
                            .schichten
                            .as_ref()
                            .is_some_and(|s| s.is_empty() || s.iter().any(|k| *k >= sch.len()))
                    {
                        offen.push("Öffnungsbezug");
                        continue;
                    }
                    if loch.schichten.as_ref().is_some_and(|s| !s.contains(&i)) {
                        continue;
                    }
                    let p = &loch.kontur;
                    let Some((u, v)) = rahmen(p) else {
                        offen.push("Öffnung");
                        continue;
                    };
                    if p.len() != 4
                        || !(0..4).all(|k| {
                            let a = p[k];
                            let b = p[(k + 1) % 4];
                            (a.x == b.x) ^ (a.y == b.y)
                        })
                        || u.x >= v.x
                        || u.y >= v.y
                    {
                        offen.push("freie Öffnung");
                        continue;
                    }
                    r.loecher.push((Some(format!("Öffnung {}", loch.id)), u, v));
                }
            } else {
                offen.push("Tragschicht nicht eindeutig")
            }
            if !offen.is_empty() {
                r.hinweis=format!("BIM-12 · {} manuell nachbilden und belegen. Bezugshöhe nach Quelle kontrollieren.",offen.join(", "));
            }
            teile.push(Bauteil {
                token,
                art: if lokal {
                    "BIM-12 · lokale Fachreferenz"
                } else {
                    "BIM-12 · Decke"
                }
                .into(),
                geschoss: d.ebene,
                a,
                b,
                dicke: 0.,
                hoehe: r.hoehe,
                bezug: None,
                sill: None,
                raum: r,
            });
        }
        let (einfach, details) = teile.split_at_mut(anfang);
        for t in einfach
            .iter_mut()
            .filter(|t| matches!(t.raum.art.as_str(), "Decke" | "Bodenaufbau" | "Dachplatte"))
        {
            let betroffene: Vec<_> = details
                .iter()
                .filter(|d| konflikt(&t.raum, &d.raum))
                .map(|d| d.token.clone())
                .collect();
            if !betroffene.is_empty() {
                t.raum.hinweis=format!("Mögliche Überlagerung mit BIM-12 {}. Plattenbezug prüfen und die verwendete Geometrie belegen.",betroffene.join(", "));
            }
        }
        if other.iter().any(|e| e.slot.starts_with("decke/")) {
            return Err("BIM-12 · nicht aufgelöster Deckentoken".into());
        }
        Ok(())
    }
}
pub fn konflikt(a: &Raum, b: &Raum) -> bool {
    if a.art != "BIM-12" && b.art != "BIM-12" {
        return false;
    }
    if ![a, b].iter().all(|r| {
        matches!(
            r.art.as_str(),
            "BIM-12" | "Decke" | "Bodenaufbau" | "Dachplatte"
        )
    }) {
        return false;
    }
    if a.geschoss != b.geschoss {
        return false;
    }
    if !a.umriss.is_empty()
        && !b.umriss.is_empty()
        && (a.b.x <= b.a.x || b.b.x <= a.a.x || a.b.y <= b.a.y || b.b.y <= a.a.y)
    {
        return false;
    }
    if [a, b]
        .iter()
        .all(|r| r.art != "BIM-12" || r.hinweis.is_empty())
    {
        if let Some((x, y)) = a.basis.zip(b.basis) {
            return x + a.hoehe > y + 1e-8 && y + b.hoehe > x + 1e-8;
        }
    }
    true
}
