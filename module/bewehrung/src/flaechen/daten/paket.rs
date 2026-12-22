//! Bei großen FEM-Feldern werden die unveränderlichen Lasten im Entwurf
//! ohne Rundung abgelegt. Einzelwerte und kleine Altentwürfe bleiben Listen.
//! Berichte und Prüftabellen verwenden weiterhin lesbare Dezimalzahlen.
use super::{Last, Liste};
use base64::prelude::*;
use serde::{
    de::{self, MapAccess, SeqAccess, Visitor},
    Deserialize, Serialize,
};
use std::collections::BTreeMap;

const FORMAT: &str = "kionov.surface-loads/1";
const MAX: usize = super::super::MAX_LASTEN;
const BREITE: usize = 2 * 4 + 18 * 8;
#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct Paket {
    schema: String,
    faelle: Vec<(String, String)>,
    anzahl: usize,
    zeilen_le: String,
}

pub(in crate::flaechen) fn serialize<S: serde::Serializer>(
    liste: &Liste<Last>,
    s: S,
) -> Result<S::Ok, S::Error> {
    if liste.len() < 2048 || liste.iter().any(|l| l.feld.is_none()) {
        return liste.serialize(s);
    }
    use serde::ser::Error;
    if liste.len() > MAX {
        return Err(S::Error::custom("Zu viele Flächensätze."));
    }
    let mut faelle = vec![];
    let mut index = BTreeMap::new();
    let mut daten = Vec::with_capacity(liste.len() * BREITE);
    for l in liste {
        let id = index
            .entry((l.fall.as_str(), l.art.as_str()))
            .or_insert_with(|| {
                faelle.push((l.fall.clone(), l.art.clone()));
                (faelle.len() - 1) as u32
            });
        let element = u32::try_from(l.element).map_err(S::Error::custom)?;
        daten.extend_from_slice(&element.to_le_bytes());
        daten.extend_from_slice(&id.to_le_bytes());
        for v in l
            .werte
            .iter()
            .chain(l.feld.as_deref().unwrap().iter().flatten())
        {
            if !v.is_finite() {
                return Err(S::Error::custom("Ungültiger Schalenwert."));
            }
            daten.extend_from_slice(&v.to_le_bytes());
        }
    }
    Paket {
        schema: FORMAT.into(),
        faelle,
        anzahl: liste.len(),
        zeilen_le: BASE64_STANDARD.encode(daten),
    }
    .serialize(s)
}

struct Lesen;
impl<'de> Visitor<'de> for Lesen {
    type Value = Liste<Last>;
    fn expecting(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("Flächenlasten oder kionov.surface-loads/1")
    }
    fn visit_seq<A: SeqAccess<'de>>(self, mut seq: A) -> Result<Self::Value, A::Error> {
        let mut v = vec![];
        while let Some(q) = seq.next_element::<Last>()? {
            if v.len() >= MAX {
                return Err(de::Error::custom("Zu viele Flächensätze."));
            }
            v.push(q);
        }
        Ok(v.into())
    }
    fn visit_map<A: MapAccess<'de>>(self, map: A) -> Result<Self::Value, A::Error> {
        let p = Paket::deserialize(de::value::MapAccessDeserializer::new(map))?;
        let n = p.anzahl;
        if p.schema != FORMAT
            || !(1..=MAX).contains(&n)
            || p.faelle.is_empty()
            || p.faelle.len() > n
            || p.zeilen_le.len() != (n * BREITE).div_ceil(3) * 4
            || p.faelle
                .iter()
                .any(|(f, a)| f.trim().is_empty() || f.len() > 1024 || a.is_empty() || a.len() > 64)
        {
            return Err(de::Error::custom(
                "Unplausibler Umfang oder Bezug der Schalenwerte.",
            ));
        }
        let daten = BASE64_STANDARD
            .decode(p.zeilen_le)
            .map_err(de::Error::custom)?;
        if daten.len() != n * BREITE {
            return Err(de::Error::custom("Schalensätze unvollständig."));
        }
        let mut last = Vec::with_capacity(n);
        let mut zeichen = 0;
        for z in daten.chunks_exact(BREITE) {
            let element = u32::from_le_bytes(z[..4].try_into().unwrap()) as usize;
            let index = u32::from_le_bytes(z[4..8].try_into().unwrap()) as usize;
            let (f, a) = p
                .faelle
                .get(index)
                .ok_or_else(|| de::Error::custom("Fallbezug fehlt."))?;
            zeichen += f.len() + a.len();
            if zeichen > 32 * 1024 * 1024 {
                return Err(de::Error::custom("Zu umfangreiche Fallbezeichnungen."));
            }
            let mut v = z[8..]
                .chunks_exact(8)
                .map(|w| f64::from_le_bytes(w.try_into().unwrap()));
            let satz: [f64; 8] = std::array::from_fn(|_| v.next().unwrap());
            let feld: [[f64; 5]; 2] =
                std::array::from_fn(|_| std::array::from_fn(|_| v.next().unwrap()));
            if !satz
                .iter()
                .chain(feld.iter().flatten())
                .all(|v| v.is_finite())
            {
                return Err(de::Error::custom("Ungültige Schnittgröße in der Fläche."));
            }
            last.push(Last {
                element,
                fall: f.clone(),
                art: a.clone(),
                werte: satz,
                feld: Some(Box::new(feld)),
            });
        }
        Ok(last.into())
    }
}
pub(in crate::flaechen) fn deserialize<'de, D: serde::Deserializer<'de>>(
    d: D,
) -> Result<Liste<Last>, D::Error> {
    d.deserialize_any(Lesen)
}

#[test]
fn verlustfrei_und_kein_fehlender_fall() {
    use super::super::Feld;
    let mut f = Feld::default();
    for i in 0..2150 {
        f.lasten.push(Last {
            fall: format!("K{}", i % 4),
            art: "SLS_QP".into(),
            element: i / 4,
            werte: [(i as f64).sin(); 8],
            feld: Some(Box::new([[0.5, -1., -(i as f64), 0., 0.]; 2])),
        })
    }
    let mut v = serde_json::to_value(&f).unwrap();
    assert_eq!(v["lasten"]["schema"], FORMAT);
    assert_eq!(serde_json::from_value::<Feld>(v.clone()).unwrap(), f);
    v["lasten"]["faelle"].as_array_mut().unwrap().pop();
    assert!(serde_json::from_value::<Feld>(v).is_err());
}
