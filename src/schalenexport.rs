//! Explizite Zuordnung von Schalen, Öffnungen und Schnittgrößen im Gesamtmodell.
//! Die Ergebnisvektoren stehen bereits in results[Fall].mitte[Element].
//! Für ebene Flächen gilt ein einziges rechtsgängiges Achsensystem je Bauteil.
use crate::{
    bilanz::Rolle,
    fem::Netz,
    plan::Plan,
    system::{System, R},
};
use serde_json::{json, Value};
use std::collections::BTreeMap;

pub(crate) const FELDGRENZE:&str="Schale mit inneren Drehungen. Ein Bemessungsansatz mit konstantem Dreiecksmoment würde örtliche Biegung übersehen. Feldverlauf und Schnittstreifen auswerten. Kein automatischer Querschnittsnachweis mit Schwerpunktwerten.";

pub fn schreiben(
    s: &System,
    p: &Plan,
    auftrag: Option<&Value>,
    m: &Netz,
    run: &str,
    out: &mut Value,
) -> R<()> {
    if m.schalen.is_empty() {
        return Ok(());
    }
    let modell = s.modell(p, auftrag)?.or_else(|| {
        (p.lokal() && out["sourceModel"]["origin"] == "struct-local")
            .then_some(p.bezug.projekt_id.as_str())
    });
    let snap = modell.map(|v| {
        crate::planauftrag::snapshot(&p.bezug.projekt_id, v, &p.bezug.revision, &p.bezug.digest)
    });
    let mut gruppen: BTreeMap<&str, Vec<usize>> = BTreeMap::new();
    for (i, (_, _, id)) in m.schalen.iter().enumerate() {
        gruppen.entry(id.as_str()).or_default().push(i);
    }
    let eltern: BTreeMap<_, _> = s
        .profile
        .iter()
        .flat_map(|(id, profil)| profil.ids.iter().map(move |teil| (teil, id)))
        .collect();
    let mut teile = Vec::new();
    for t in s
        .teile
        .iter()
        .filter(|t| t.rolle == Rolle::Tragend && t.flaeche)
    {
        let Some(ids) = gruppen.remove(t.id.as_str()) else {
            continue;
        };
        let parent = eltern.get(&t.id).copied().unwrap_or(&t.id);
        let mut zeile = json!({
          "memberId":t.id,"sourceId":parent,
          "projectId":p.bezug.projekt_id,"modelId":modell,
          "revisionId":p.bezug.revision,"snapshotHash":snap,
          "run":run,"faceIndices":ids,"thicknessM":t.b,
          "material":t.material,"designApproved":false
        });
        if t.bogen.is_some()
            || !m.rahmen.contains_key(&t.id)
            || ids.iter().any(|i| m.segmentbasis.contains_key(i))
        {
            zeile["blocked"]=json!("Gekrümmte Schale mit abschnittsweise wechselnden Achsen. Flächenbewehrung je ebenem Teil gesondert untersuchen.");
        } else {
            zeile["basisXYZ"] = json!(m.rahmen[&t.id]);
            zeile["ringsM"] = json!(crate::polygon::ringe(t)?);
        }
        if let Some(c) = m.orthotrop.get(&t.id) {
            zeile["materialSystem"] = json!("CLT");
            zeile["orthotropicStiffness"] = json!(c);
            zeile["blocked"] =
                json!("Brettsperrholz mit Schichtsteifigkeit. Keine Stahlbetonfläche.");
        }
        if m.innenrotation {
            zeile["blocked"] = json!(FELDGRENZE);
        }
        teile.push(zeile);
    }
    if !gruppen.is_empty() {
        return Err("Es gibt Schalen ohne eindeutiges Tragteil. Objektzuordnung prüfen.".into());
    }
    out["surfaceMembers"] = json!({
       "schema":"kionov.surface-sections/1","run":run,
       "axes":"local-right-handed","location":"triangle-centroid",
       "values":"Nx Ny Nxy Mx My Mxy Qx Qy",
       "units":["kN/m","kN/m","kN/m","kNm/m","kNm/m","kNm/m","kN/m","kN/m"],
       "convention":"tension-positive;positive-moment-tension-at-plus-z",
       "members":teile
    });
    if m.innenrotation {
        out["surfaceMembers"]["formulation"] = json!({
            "type":"flat-isotropic-rotation-bubble/1",
            "delta":0.0001,"interiorRotations":2,"condensed":true,
            "bendingField":"quadratic","shearField":"affine",
            "centroidIsAreaMean":true,"centroidIsExtremum":false,
            "designApproved":false
        });
    }
    Ok(())
}
