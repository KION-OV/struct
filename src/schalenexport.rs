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

pub(crate) const FELDGRENZE: &str = gleichungen::feld::MITTENSPERRE;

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
        if zeile.get("blocked").is_none() && ids.iter().all(|&i| m.schalen[i].0.len() == 3) {
            let [e, nu] = *m.material.get(&t.id).ok_or("Schalenmaterial fehlt.")?;
            zeile["fieldModel"] = json!({
               "schema":gleichungen::feld::SCHEMA,"run":run,
               "element":"triangle","rotationUnit":"rad","source":"results.drehung",
               "youngKnM2":e,"poisson":nu,"rotationBubble":m.innenrotation,
               "bendingDegree":if m.innenrotation{2}else{0},"transverseShearDegree":1,
               "parameters":"element-local","smoothed":false,"designApproved":false
            });
            // Ein Leser ohne Feldauswertung muss die Sperre weiterhin
            // beachten. Andere Sperrgründe dürfen niemals überdeckt werden.
            if m.innenrotation {
                zeile["blocked"] = json!(FELDGRENZE);
            }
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

#[derive(Default)]
pub(crate) struct Auswahl {
    pub ids: std::collections::BTreeSet<String>,
    knoten: Vec<bool>,
    schalen: Vec<bool>,
}
impl Auswahl {
    pub fn neu(s: &System, m: &Netz, id: Option<&str>, an: bool) -> R<Self> {
        if !an {
            return Ok(Self::default());
        }
        let mut a = Self {
            knoten: vec![false; m.punkte.len()],
            schalen: vec![false; m.schalen.len()],
            ..Self::default()
        };
        let mut umfang = 0usize;
        for (i, (k, _, name)) in m.schalen.iter().enumerate() {
            if id.is_some_and(|p| {
                name != p && !s.profile.get(p).is_some_and(|g| g.ids.contains(name))
            }) {
                continue;
            }
            a.ids.insert(name.clone());
            a.schalen[i] = true;
            for &j in k {
                a.knoten[j] = true;
            }
            umfang += 1;
        }
        if umfang == 0 {
            return Err("Für die Bewehrung eine berechnete Wand oder Platte wählen.".into());
        }
        if umfang.saturating_mul(m.faelle.len()) > 185_000 {
            return Err("Für den Auszug bei diesem Netz eine einzelne Platte, Wand oder Teilfläche wählen. Der Gesamtlauf und alle Kombinationen bleiben erhalten.".into());
        }
        Ok(a)
    }

    /// Die globalen Indizes bleiben auch im Teilauszug unverändert. null
    /// kennzeichnet Werte außerhalb der Zuordnung, niemals eine Last von null.
    pub fn ergebnis(&self, f: &crate::fem::Fall) -> R<Value> {
        if f.mitte.len() != self.schalen.len() || f.drehung.len() != self.knoten.len() {
            return Err("Feldwerte oder Drehungen im Gesamtmodell fehlen.".into());
        }
        let mitte: Vec<_> = self
            .schalen
            .iter()
            .zip(&f.mitte)
            .map(|(aktiv, v)| aktiv.then_some(v))
            .collect();
        let drehung: Vec<_> = self
            .knoten
            .iter()
            .zip(&f.drehung)
            .map(|(aktiv, v)| aktiv.then_some(v))
            .collect();
        Ok(
            json!({"mitte":mitte,"drehung":drehung,"fehler":f.fehler,"last":f.last,"reaktion":f.reaktion,"schritte":f.schritte}),
        )
    }

    pub fn begrenzen(&self, data: &mut Value) -> R<()> {
        let liste = data["surfaceMembers"]["members"]
            .as_array_mut()
            .ok_or("Schalenbezug fehlt.")?;
        liste.retain(|v| {
            v["memberId"]
                .as_str()
                .is_some_and(|id| self.ids.contains(id))
        });
        if liste.len() != self.ids.len() {
            return Err("Schalenbezug nicht eindeutig.".into());
        }
        data["surfaceSelection"] = json!({"schema":"kionov.surface-selection/1","ids":self.ids,
           "run":data["run"],"excludedResults":null,"indices":"global","allCases":true,
           "nodeCount":self.knoten.iter().filter(|v|**v).count(),
           "elementCount":self.schalen.iter().filter(|v|**v).count()});
        Ok(())
    }
}
