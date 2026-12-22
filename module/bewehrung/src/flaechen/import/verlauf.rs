//! Schalenfüllung aus dem geprüften statischen Lauf. Die Eingangsteile
//! bleiben in den FEM-Achsen, bis Lage und Linearkombination geprüft sind.
use super::*;
use gleichungen::feld::{rekonstruieren, Randwerte, MITTENSPERRE, SCHEMA};

pub(super) struct Param {
    innen: bool,
    e: f64,
    nu: f64,
    h: f64,
    achsen: [Ort; 3],
}

pub(super) fn lesen(
    r: &Value,
    teil: &Value,
    t: &Value,
    achsen: [Ort; 3],
    lauf: &str,
) -> R<Option<Param>> {
    let innen = match r["system"].get("innenrotation") {
        None => false,
        Some(q) => q.as_bool().ok_or("Schalenansatz nicht eindeutig.")?,
    };
    let form = &r["surfaceMembers"]["formulation"];
    if innen
        && (form["type"] != "flat-isotropic-rotation-bubble/1"
            || form["delta"] != 0.0001
            || form["interiorRotations"] != 2
            || form["condensed"] != true
            || form["centroidIsAreaMean"] != true
            || form["centroidIsExtremum"] != false
            || form["bendingField"] != "quadratic"
            || form["shearField"] != "affine"
            || form["designApproved"] != false)
        || !innen && !form.is_null()
    {
        return Err("Angabe zum Schalenansatz widerspricht dem Gesamtmodell.".into());
    }
    let Some(q) = teil.get("fieldModel") else {
        return if innen {
            Err(
                "Innere Rotationen erfordern die Feldübergabe aus einem neuen STRUCT-Bericht."
                    .into(),
            )
        } else {
            Ok(None)
        };
    };
    let e = wert::<f64>(&t["e_gpa"], "E-Modul")? * 1e6;
    let nu = wert(&t["nu"], "Querdehnung")?;
    let h = wert(&t["b"], "Schalendicke")?;
    if q["schema"] != SCHEMA
        || q["run"] != lauf
        || q["parameters"] != "element-local"
        || q["smoothed"] != false
        || q["rotationUnit"] != "rad"
        || q["source"] != "results.drehung"
        || q["element"] != "triangle"
        || q["rotationBubble"] != innen
        || q["transverseShearDegree"] != 1
        || q["bendingDegree"] != (if innen { 2 } else { 0 })
        || q["designApproved"] != false
        || q["youngKnM2"] != e
        || q["poisson"] != nu
        || r["units"]["drehung"] != "rad"
        || r["units"]["mitte"] != "Nx Ny Nxy [kN/m] Mx My Mxy [kNm/m] Qx Qy [kN/m]"
        || (innen && teil["blocked"] != MITTENSPERRE)
        || teil.get("orthotropicStiffness").is_some()
        || !t["bogen"].is_null()
    {
        return Err(
            "Definition des Feldverlaufs, Sperre oder Einheiten widersprechen der Tragwerksfläche."
                .into(),
        );
    }
    Ok(Some(Param {
        innen,
        e,
        h,
        nu,
        achsen,
    }))
}

impl Param {
    pub(super) fn auswerten(
        &self,
        werte: [f64; 8],
        ecken: [usize; 3],
        punkte: &[Value],
        k: &Fall,
        rows: &[Value],
    ) -> R<Randwerte> {
        let [a, b, _] = self.achsen;
        let ort = |p| [dot(p, a), dot(p, b)];
        let o: Ort = wert(&punkte[ecken[0]], "Dreieck")?;
        let mut p = [[0.; 2]; 3];
        let mut theta = [[0.; 2]; 3];
        for (i, key) in ecken.into_iter().enumerate() {
            p[i] = ort(minus(wert(&punkte[key], "Dreieck")?, o));
            let rot = |idx: usize| -> R<Ort> {
                let w = liste(&rows[idx], "drehung")?;
                if w.len() != punkte.len() {
                    return Err("Knotendrehungen unvollständig.".into());
                }
                wert(&w[key], "Drehung")
            };
            let w = rot(k.index)?;
            let mut bezug = [0.; 3];
            let mut sum = [0.; 3];
            for &(j, f) in &k.anteile {
                let u = rot(j)?;
                for l in 0..3 {
                    bezug[l] += u[l] * f;
                    sum[l] += (u[l] * f).abs();
                }
            }
            if (0..3).any(|l| {
                !w[l].is_finite()
                    || !(bezug[l] - w[l]).is_finite()
                    || (bezug[l] - w[l]).abs() > 2e-10 + 2e-6 * sum[l]
            }) {
                return Err(format!(
                    "{} · Knoten {key} · Drehung weicht von den Basisfällen ab.",
                    k.name
                ));
            }
            theta[i] = ort(w);
        }
        rekonstruieren(
            p,
            theta,
            self.e,
            self.h,
            self.nu,
            self.innen,
            [werte[6], werte[7]],
        )
    }
}
