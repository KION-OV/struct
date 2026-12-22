//! Gemeinsame PLAN-Längeneinheit für Zeichnung, Geschosse und BIM-Profile.
//! Der Revisionsprüfwert bezieht sich weiter auf die unveränderte Quelldatei.
use super::{Element, Header};
use serde_json::Value;

pub(super) fn element(mut e: Element, mass: f64) -> Result<Element, String> {
    for v in [
        &mut e.a.x,
        &mut e.a.y,
        &mut e.b.x,
        &mut e.b.y,
        &mut e.height,
        &mut e.thick,
    ]
    .into_iter()
    .chain(e.sill.iter_mut())
    {
        *v *= mass;
        if !v.is_finite() || v.abs() > 100_000. {
            return Err(format!(
                "PLAN-Objekt {} liegt außerhalb des unterstützten Maßbereichs.",
                e.id
            ));
        }
    }
    Ok(e)
}
fn skalieren(obj: &mut Value, felder: &[&str], mass: f64) -> Result<(), String> {
    for &k in felder {
        if let Some(q) = obj.get_mut(k).filter(|v| !v.is_null()) {
            let x = q
                .as_f64()
                .ok_or_else(|| format!("PLAN-Längenangabe {k} fehlt oder ist keine Zahl."))?
                * mass;
            if !x.is_finite() || x.abs() > 100_000. {
                return Err(format!(
                    "PLAN-Längenangabe {k} liegt außerhalb des Maßbereichs."
                ));
            }
            *q = Value::from(x)
        }
    }
    Ok(())
}
fn ring(v: &mut Value, mass: f64) -> Result<(), String> {
    for p in v
        .get_mut("kontur")
        .and_then(Value::as_array_mut)
        .into_iter()
        .flatten()
    {
        skalieren(p, &["x", "y"], mass)?;
    }
    Ok(())
}
pub(super) fn normalisieren(h: &mut Header) -> Result<f64, String> {
    let mass = match h.einheit.as_deref().unwrap_or("m") {
        "m" => return Ok(1.),
        "mm" => 0.001,
        _ => return Err("Unbekannte PLAN-Längeneinheit. Meter oder Millimeter verwenden.".into()),
    };
    if let Some(haus) = &mut h.book.house {
        haus.datum.offset *= mass;
        for g in haus.levels.iter_mut().flatten() {
            g.skalieren(mass)
        }
        if let Some(dach) = &mut haus.roof {
            dach.skalieren(mass)
        }
        for tr in &mut haus.stairs {
            tr.skalieren(mass)
        }
    }
    if let Some(liste) = h
        .book
        .decken
        .get_mut("liste")
        .and_then(Value::as_object_mut)
    {
        for d in liste.values_mut() {
            skalieren(d, &["unterkante"], mass)?;
            ring(d, mass)?;
            if let Some(lagen) = d
                .pointer_mut("/typ/schichten")
                .and_then(Value::as_array_mut)
            {
                for k in lagen {
                    skalieren(k, &["dicke"], mass)?
                }
            }
            if let Some(oe) = d.get_mut("oeffnungen").and_then(Value::as_array_mut) {
                for v in oe {
                    ring(v, mass)?
                }
            }
            if let Some(raender) = d.get_mut("raender").and_then(Value::as_array_mut) {
                for r in raender {
                    if let Some(art) = r.get_mut("art") {
                        skalieren(art, &["abstand", "mass", "dicke"], mass)?
                    }
                }
            }
            if let Some(gef) = d.get_mut("gefaelle").and_then(Value::as_array_mut) {
                for g in gef {
                    // Neigung und Richtung sind dimensionslos.
                    if let Some(t) = g.get_mut("tiefpunkt") {
                        skalieren(t, &["x", "y"], mass)?
                    }
                }
            }
        }
    }
    if let Some(formen) = h
        .book
        .volumes
        .get_mut("forms")
        .and_then(Value::as_object_mut)
    {
        for v in formen.values_mut() {
            skalieren(v, &["end_depth", "end_height", "bow"], mass)?;
            if let Some(oe) = v.get_mut("openings").and_then(Value::as_object_mut) {
                for x in oe.values_mut() {
                    skalieren(x, &["start", "end"], mass)?
                }
            }
        }
    }
    // Intern gilt jetzt durchgehend Meter. Wiederholte Normalisierung bleibt idempotent.
    h.einheit = Some("m".into());
    Ok(mass)
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;
    #[test]
    fn millimeter_im_gesamten_modell() {
        let mut h:Header=serde_json::from_value(json!({
            "lengthUnit":"mm","levels":[[1]],"book":{
                "meta":{"uid":"Probe","project":"Einheiten","revision":"R1"},
                "house":{"levels":[{"clear":3200,"plate":{"slab":200,"finish":50,"outline":[{"x":2000,"y":5000}]}}],"active":0,"datum":{"offset":1000}},
                "decken":{"liste":{"1":{"id":1,"unterkante":2500,"typ":{"schichten":[{"dicke":250}]},"kontur":[{"x":2000,"y":1200}],"oeffnungen":[{"kontur":[{"x":1250,"y":500}]}],
                    "raender":[{"kante":1,"art":{"art":"ruecksprung","abstand":125}}],
                    "gefaelle":[{"neigung":0.015,"richtung":{"x":1,"y":0},"tiefpunkt":{"x":1250,"y":2000}}]}}},
                "volumes":{"forms":{"2":{"end_height":3000,"end_depth":250,"bow":125,"lean":0.5,"openings":{"1":{"start":500,"end":0}}}}}
            }
        })).unwrap();
        let m = normalisieren(&mut h).unwrap();
        let e:Element=serde_json::from_value(json!({"id":1,"kind":"column","thick":400,"height":3200,"sill":100,"host":0,"a":{"x":2000,"y":1000},"b":{"x":2000,"y":1000}})).unwrap();
        let t = element(e, m).unwrap();
        assert_eq!(
            (t.thick, t.height, t.a.x, t.b.y, t.sill),
            (0.4, 3.2, 2., 1., Some(0.1))
        );
        assert_eq!(super::super::art("COLUMN"), ("column", "Stütze"));
        let lvl =
            super::super::hoehe::lesen(h.book.house.as_ref(), None, 1, Default::default()).unwrap();
        assert_eq!(
            (
                lvl[0].ffb_mm,
                lvl[0].licht_mm,
                lvl[0].slab_mm,
                lvl[0].finish_mm
            ),
            (Some(1000), Some(3200), Some(200), Some(50))
        );
        assert_eq!(lvl[0].umriss[0].y, 5.);
        let d = &h.book.decken["liste"]["1"];
        for (k, x) in [
            ("/unterkante", 2.5),
            ("/typ/schichten/0/dicke", 0.25),
            ("/oeffnungen/0/kontur/0/x", 1.25),
            ("/raender/0/art/abstand", 0.125),
            ("/gefaelle/0/neigung", 0.015),
            ("/gefaelle/0/richtung/x", 1.),
            ("/gefaelle/0/tiefpunkt/y", 2.),
        ] {
            assert_eq!(d.pointer(k).and_then(Value::as_f64), Some(x), "{k}")
        }
        let v = &h.book.volumes["forms"]["2"];
        assert_eq!(v["lean"], 0.5);
        assert_eq!(v["bow"], 0.125);
        assert_eq!(v["openings"]["1"]["start"], 0.5);
        assert_eq!(normalisieren(&mut h).unwrap(), 1.);
        h.einheit = Some("cm".to_string());
        assert!(normalisieren(&mut h).is_err());
    }
}
