use super::{
    haus::{Eintrag, Geschoss},
    Bauteil, Pt,
};
use crate::bilanz::Quelle;
use serde::Deserialize;
use serde_json::Value;
use std::collections::BTreeMap;

#[derive(Default, Deserialize)]
pub(super) struct Volumen {
    #[serde(default)]
    pub bodies: Vec<Value>,
    #[serde(default)]
    pub forms: BTreeMap<u32, Value>,
}
#[derive(Default, Deserialize)]
pub(super) struct Decken {
    #[serde(default)]
    liste: BTreeMap<u32, Value>,
}
#[derive(Deserialize)]
pub struct Decke {
    pub id: u32,
    pub ebene: usize,
    pub unterkante: f64,
    pub typ: Typ,
    pub kontur: Vec<Pt>,
    #[serde(default)]
    pub oeffnungen: Vec<Loch>,
    #[serde(default)]
    pub gefaelle: Vec<Value>,
    #[serde(default)]
    pub raender: Vec<Value>,
}
#[derive(Deserialize)]
pub struct Typ {
    pub schichten: Vec<Schicht>,
}
#[derive(Deserialize)]
pub struct Schicht {
    pub rolle: String,
    pub stoff: String,
    pub dicke: f64,
}
#[derive(Deserialize)]
pub struct Loch {
    pub kontur: Vec<Pt>,
    pub schichten: Option<Vec<usize>>,
}
impl Decken {
    pub(super) fn lesen(
        self,
        projekt: &str,
        other: &[Eintrag],
        geschosse: &[Geschoss],
        f: f64,
        teile: &mut Vec<Bauteil>,
    ) -> Result<(), String> {
        for e in other.iter().filter(|e| e.slot.starts_with("decke/")) {
            if !self.liste.keys().any(|k| e.slot == format!("decke/{k}")) {
                return Err(format!("{} · Deckenbezug fehlt", e.slot));
            }
        }
        for (id, raw) in self.liste {
            let d: Decke = serde_json::from_value(raw.clone())
                .map_err(|e| format!("BIM-12 · Decke {id} · {e}"))?;
            let slot = format!("decke/{id}");
            let g = geschosse
                .get(d.ebene)
                .ok_or_else(|| format!("{slot} · Geschoss fehlt"))?;
            if id != d.id || d.kontur.len() < 3 {
                return Err(format!("{slot} · ID oder Kontur ungültig"));
            }
            let mut fach = Quelle {
                bim: Some(raw),
                bim_faktor: Some(f),
                ..Default::default()
            };
            let token = if let Some(e) = other.iter().find(|e| e.slot == slot) {
                if e.kind != "SLAB" {
                    return Err(format!("{slot} · PLAN-Klasse abgleichen"));
                }
                e.token.clone()
            } else {
                fach.annahmen
                    .push(format!("Lokale Fachreferenz {slot} ohne CAD-Token"));
                format!("lokal/{projekt}/{slot}")
            };
            if teile.iter().any(|t| t.token == token) {
                return Err(format!("{slot} · doppelte Kennung"));
            }
            let layers = &d.typ.schichten;
            let trag: Vec<_> = layers
                .iter()
                .enumerate()
                .filter(|(_, l)| l.rolle == "tragschicht")
                .collect();
            let mut dicke = 0.;
            let ort = |p: Pt| Pt {
                x: p.x * f,
                y: p.y * f,
            };
            if let [(i, s)] = trag.as_slice() {
                if layers.iter().any(|l| l.dicke <= 0.)
                    || d.oeffnungen.iter().any(|o| {
                        o.schichten
                            .as_ref()
                            .is_some_and(|v| v.is_empty() || v.iter().any(|&j| j >= layers.len()))
                    })
                {
                    fach.annahmen.push(
                        "Ungültige Schichtdicke oder Öffnungszuordnung · manuell idealisieren"
                            .into(),
                    );
                } else if !d.gefaelle.is_empty() || !d.raender.is_empty() {
                    fach.annahmen.push("Gefälle oder Schichtränder · tatsächliche Mittelfläche, Dicke und Aussparungen manuell eingeben".into());
                } else {
                    let unten = g.ffb
                        + f * (d.unterkante + layers[..*i].iter().map(|l| l.dicke).sum::<f64>());
                    dicke = s.dicke * f;
                    let z = unten + dicke / 2.;
                    fach.bereich = Some([unten, unten + dicke]);
                    let ring =
                        |v: &[Pt]| v.iter().map(|p| [p.x * f, p.y * f, z]).collect::<Vec<_>>();
                    fach.kontur = ring(&d.kontur);
                    fach.material = Some(s.stoff.clone());
                    fach.aussparungen = d
                        .oeffnungen
                        .iter()
                        .filter(|o| o.schichten.as_ref().is_none_or(|v| v.contains(i)))
                        .map(|o| ring(&o.kontur))
                        .collect();
                    for t in teile
                        .iter()
                        .filter(|t| matches!(t.art.as_str(), "Gründung" | "Decke" | "Dach"))
                    {
                        if t.fach
                            .bereich
                            .is_some_and(|[a, b]| a < unten + dicke - 1e-8 && b > unten + 1e-8)
                        {
                            fach.annahmen.push(format!("Höhenüberschneidung mit {} · Doppelansatz ausschließen, ggf. als ersetzt zuordnen",t.token));
                        }
                    }
                }
            } else {
                fach.annahmen
                    .push("Tragschicht nicht eindeutig · Schale manuell definieren".into());
            }
            fach.annahmen.push("BIM-12 · Abgrenzung zur Geschossplatte, Öffnungen und Lasten der übrigen Schichten prüfen".into());
            teile.push(Bauteil {
                token,
                fach,
                art: "Decke".into(),
                geschoss: d.ebene,
                a: ort(d.kontur[0]),
                b: ort(d.kontur[1]),
                dicke,
                hoehe: 0.,
                bezug: None,
            });
        }
        Ok(())
    }
}
