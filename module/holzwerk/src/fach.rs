//! Lokaler Prüfstand H-08. Die Fachgeometrie gehört ausschließlich zum P27-Beispiel.
use crate::{anschluss::*, plan::Plan};
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
#[serde(deny_unknown_fields)]
pub struct Fach {
    pub modell: Modell,
    pub vorher: Vec<Modell>,
    pub korrektur: Option<Bild>,
    pub frage: String,
    pub ausgaben: Vec<Ausgabe>,
    pub entwurf: Option<Value>,
    pub kopiert: Option<String>,
}
#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
#[serde(deny_unknown_fields)]
pub struct Ausgabe {
    pub stand: Modell,
    pub name: String,
    pub pruefwert: String,
}
impl Default for Fach {
    fn default() -> Self {
        Self {
            modell: Modell::muster(),
            vorher: vec![],
            korrektur: None,
            frage: String::new(),
            ausgaben: vec![],
            entwurf: None,
            kopiert: None,
        }
    }
}
pub fn auftrag(p: &Plan) -> Result<Value, String> {
    let q: Value = serde_json::from_str(include_str!("../beispiele/uebergabe.json")).unwrap();
    static BASIS: std::sync::LazyLock<Value> =
        std::sync::LazyLock::new(|| serde_json::from_str(crate::plan::BEISPIEL).unwrap());
    let b = &*BASIS;
    let r = &q["request"];
    let a = &b["base"];
    let ok = p.bezug.beispiel
        && q["fixtureOnly"] == true
        && b["fixtureOnly"] == true
        && r["schemaVersion"] == "kionov.plan-handoff/1"
        && r["appId"] == "timber"
        && r["source"] == "KIONOV.plan"
        && r["scope"] == "selectionWithContext"
        && r["tool"] == "inspectJoint"
        && r["projectId"] == p.bezug.projekt_id
        && r["projectId"] == a["projectId"]
        && r["modelId"] == a["modelId"]
        && r["revisionId"] == p.bezug.revision
        && r["revisionId"] == a["revisionId"]
        && r["snapshotHash"] == p.bezug.digest
        && r["snapshotHash"] == b["snapshotHash"]
        && r["operationId"]
            .as_str()
            .is_some_and(|s| !s.trim().is_empty())
        && r["focus"] == json!(["S-03", "T-08"])
        && [("S-03", "column"), ("T-08", "timberBeam")]
            .iter()
            .all(|&(id, kind)| {
                let mut hits = a["objects"]
                    .as_array()
                    .unwrap()
                    .iter()
                    .filter(|o| o["id"] == id);
                hits.next()
                    .is_some_and(|o| o["kind"] == kind && o["objectVersion"] == 1)
                    && hits.next().is_none()
            });
    if !ok {
        return Err("Übergabe gesperrt. Modell, Revision, Prüfwert oder Objektbezug fehlen oder weichen ab.".into());
    }
    Ok(r.clone())
}
impl Fach {
    pub fn gueltig(&self) -> bool {
        let m = &self.modell;
        self.frage.len() <= 4096
            && self.vorher.len() <= 32
            && self.ausgaben.len() <= 32
            && self
                .vorher
                .iter()
                .chain([m])
                .enumerate()
                .all(|(i, x)| x.gueltig() && x.blech.revision == i as u32 + 1)
            && self.korrektur.as_ref().is_none_or(|b| {
                b.revision == m.blech.revision + 1 && m.mit_blech(b.clone()).gueltig()
            })
            && self.ausgaben.iter().all(|a| {
                !a.name.trim().is_empty()
                    && a.name.len() <= 200
                    && a.stand.gueltig()
                    && a.stand.offen().is_empty()
                    && a.pruefwert == hash(&a.stand)
                    && self
                        .vorher
                        .iter()
                        .chain([m])
                        .any(|x| x.blech == a.stand.blech)
            })
    }
    pub fn pruefe_stand(&self, p: &Plan) -> bool {
        self.gueltig()
            && auftrag(p).is_ok()
            && self.entwurf.as_ref().is_none_or(|v| {
                Self {
                    korrektur: None,
                    ..self.clone()
                }
                .rueckgabe(p)
                .as_ref()
                    == Ok(v)
            })
    }
    pub fn empfehlung(&self) -> String {
        let m = &self.modell;
        let n = m.offen();
        if n.is_empty() {
            return format!("H-08 · Blech R{} · Alle vier Achsen passen bei ±{} mm. Die Werkstattfreigabe bleibt separat.",m.blech.revision,m.toleranz);
        }
        let details = m
            .pruefen()
            .into_iter()
            .filter(|b| b.status != "Passt")
            .map(|b| format!("{} · {}", b.stift, b.status))
            .collect::<Vec<_>>()
            .join(", ");
        format!("H-08 · S-03 / T-08 · Schnitt B-08 R{} · ±{} mm. {}. Bitte die markierten Achsen und Bohrdaten im Blechmodell prüfen und den korrigierten Stand angeben.",m.blech.revision,m.toleranz,details)
    }
    pub fn vorschlag(&self) -> Self {
        Self {
            frage: self.empfehlung(),
            entwurf: None,
            ..self.clone()
        }
    }
    pub fn fakten(&self) -> Vec<(&'static str, String)> {
        let n = self.modell.offen().len();
        vec![
            (
                "Schlitzblech",
                format!("B-08 · R{}", self.modell.blech.revision),
            ),
            ("Passend", format!("{} von 4", 4 - n)),
            ("Offen", n.to_string()),
            ("Werkstatt", "Gesperrt".into()),
        ]
    }
    pub fn uebernehmen(&mut self) {
        if self.vorher.len() >= 32 || !self.gueltig() {
            return;
        }
        if let Some(b) = self.korrektur.take() {
            self.vorher.push(self.modell.clone());
            self.modell = self.modell.mit_blech(b);
            self.frage.clear();
            self.entwurf = None;
        }
    }
    pub fn ausgeben(&mut self, name: &str, geprueft: bool) -> bool {
        if !geprueft
            || name.trim().is_empty()
            || name.len() > 200
            || !self.gueltig()
            || !self.modell.offen().is_empty()
            || self.korrektur.is_some()
            || self.ausgaben.len() >= 32
            || self.ausgaben.iter().any(|a| a.stand == self.modell)
        {
            return false;
        }
        self.ausgaben.push(Ausgabe {
            stand: self.modell.clone(),
            name: name.trim().into(),
            pruefwert: hash(&self.modell),
        });
        true
    }
    pub fn kopie(&mut self, p: &Plan) -> Result<String, String> {
        let v = self.rueckgabe(p)?;
        if self.entwurf.as_ref() != Some(&v) {
            return Err("Entwurf erneut prüfen.".into());
        }
        let h = hash(&v);
        if self.kopiert.as_ref().is_some_and(|k| k != &h) {
            return Err("Vorgang bereits mit anderem Inhalt kopiert. Für einen neuen Export wird ein neuer PLAN-Auftrag benötigt.".into());
        }
        self.kopiert = Some(h);
        Ok(serde_json::to_string_pretty(&v).unwrap())
    }
    pub fn rueckgabe(&self, p: &Plan) -> Result<Value, String> {
        let r = auftrag(p)?;
        if !self.gueltig() || self.korrektur.is_some() || self.frage.trim().is_empty() {
            return Err("Erst die Korrektur abschließen und den Prüftext prüfen.".into());
        }
        let m = &self.modell;
        Ok(
            json!({"request":r,"result":{"type":"timber.check","baseRevision":r["revisionId"],"undoRef":r["operationId"],"automaticApproval":false,"automaticPublication":false,
 "payload":{"fixtureOnly":true,"joint":"H-08","unit":"mm","frame":"joint-XYZ-Zup","sourceOriginM":[0,0,0],"northDeg":0,"model":m,"findingsByConnector":m.pruefen(),"parts":m.liste(),"section":"B-08 / XZ","review":self.frage,"workshopBlocked":true,"transformationHash":m.transformation()}}}),
        )
    }
}
pub fn pruefe(p: &Plan) -> String {
    if p.eigen() {
        return "Lokales Projekt. Baugruppen hinzufügen oder Fachdaten importieren.".into();
    }
    if p.bezug.beispiel {
        return "H-08 verwendet synthetische Detailmaße und Bohrungen.".into();
    }
    format!("PLAN liefert {} Zeichenobjekte auf {} Geschossen. Ergänze die Fachgeometrie unter Bearbeiten. Unter Austausch lässt sich ein aktiver PLAN-Auftrag verknüpfen.",p.teile.len(),p.ebenen.len())
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn h08_korrektur_und_rueckgabe() {
        let p = Plan::beispiel();
        let mut f = Fach::default();
        assert_eq!(f.modell.offen(), [0, 1, 2, 3]);
        assert!(!f.ausgeben("Prüfung", true));
        for (rev, count, falsch, offen) in [(2, 3, false, 1), (3, 4, true, 1), (4, 4, false, 0)] {
            let mut b = Bild {
                revision: rev,
                bohrungen: std::array::from_fn(|i| (i < count).then(|| f.modell.soll(i))),
            };
            if falsch {
                b.bohrungen[3].as_mut().unwrap().richtung = [1, 0, 0];
            }
            f.korrektur = Some(b);
            f.uebernehmen();
            assert_eq!(f.modell.offen().len(), offen);
            if falsch {
                assert_eq!(f.modell.pruefen()[7].status, "Achse falsch");
            }
        }
        assert!(!f.ausgeben("Prüfung", false));
        assert!(f.ausgeben("Prüfung", true));
        f = f.vorschlag();
        let v = f.rueckgabe(&p).unwrap();
        assert_eq!(v["request"]["operationId"], v["result"]["undoRef"]);
        assert_eq!(v["result"]["payload"]["model"], json!(f.modell));
        assert_eq!(v["result"]["automaticApproval"], false);
        f.entwurf = Some(v);
        let kopie = f.kopie(&p).unwrap();
        assert_eq!(f.kopie(&p).unwrap(), kopie);
        f.frage.push('!');
        f.entwurf = Some(f.rueckgabe(&p).unwrap());
        assert!(f.kopie(&p).is_err());
        let mut alt = Plan::beispiel();
        alt.bezug.revision = "P28".into();
        assert!(f.rueckgabe(&alt).is_err());
        let mut b = f.modell.blech.clone();
        b.revision += 1;
        b.bohrungen[1].as_mut().unwrap().start[0] -= 2;
        f.korrektur = Some(b);
        f.uebernehmen();
        assert_eq!(f.modell.offen(), [1]);
        f.modell.toleranz = 2;
        assert!(f.modell.offen().is_empty());
        assert_eq!(f.ausgaben[0].stand.blech.revision, 4);
        assert!(f.pruefe_stand(&p));
    }
}
