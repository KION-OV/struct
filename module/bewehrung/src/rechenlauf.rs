//! STRUCT-Analyse als prüfbare Referenz. Keine Bemessungsfreigabe.
use crate::{fach::Quelle, plan::Plan, projekt::Formular};
use eframe::egui::Ui;
use serde::{Deserialize, Serialize};
use serde_json::Value;
use sha2::{Digest, Sha256};
use std::collections::{BTreeMap, BTreeSet};
type R<T> = Result<T, String>;
#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
#[serde(deny_unknown_fields)]
pub struct Lauf {
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub lager: BTreeMap<String, [Option<(usize, [f64; 6])>; 2]>,
    #[serde(
        default,
        rename = "designBasis",
        skip_serializing_if = "Option::is_none"
    )]
    pub design: Option<crate::bemessung::Basis>,
    #[serde(
        default,
        rename = "sectionForces",
        skip_serializing_if = "Option::is_none"
    )]
    pub schnitte: Option<crate::schnittkraft::Daten>,
    #[serde(default)]
    pub bereiche: BTreeMap<usize, [f64; 2]>,
    pub projekt: String,
    pub modell: String,
    pub revision: String,
    pub snapshot: String,
    pub id: String,
    pub run: String,
    pub analyse: String,
    pub dateihash: String,
    pub geprueft: bool,
    pub achse: [[i32; 3]; 2],
    pub versatz: [i32; 3],
    pub schnitt: [i32; 2],
    pub faelle: BTreeMap<String, BTreeMap<usize, [f64; 12]>>,
}
fn mm<const N: usize>(v: &Value) -> R<[i32; N]> {
    let a = v
        .as_array()
        .filter(|a| a.len() == N)
        .ok_or("STRUCT · Geometrie unvollständig.")?;
    let mut m = [0; N];
    for (n, x) in m.iter_mut().zip(a) {
        let y = x
            .as_f64()
            .filter(|x| x.abs() <= 100000.)
            .ok_or("STRUCT · ungültige Länge in m.")?
            * 1000.;
        if (y - y.round()).abs() > 1e-5 {
            return Err("STRUCT · Geometrie nicht in ganzen Millimetern darstellbar.".into());
        }
        *n = y.round() as i32;
    }
    Ok(m)
}
impl Lauf {
    pub fn lesen(bytes: &[u8], p: &Plan, id: &str, modell: &str) -> R<Self> {
        let doc: Value = serde_json::from_slice(bytes).map_err(|e| format!("STRUCT-JSON · {e}"))?;
        let b = &p.bezug;
        let snap = crate::planauftrag::snapshot(&b.projekt_id, modell, &b.revision, &b.digest);
        let r = if let Some(r) = doc.pointer("/result/payload") {
            let req = &doc["request"];
            if req["appId"] != "struct"
                || req["projectId"] != b.projekt_id
                || req["modelId"] != modell
                || req["revisionId"] != b.revision
                || req["snapshotHash"] != snap
            {
                return Err("STRUCT-Auftrag passt nicht zum PLAN-Stand.".into());
            }
            r
        } else {
            &doc
        };
        if r["fixtureOnly"] != false
            || r["designApproved"] != false
            || !r["release"].is_null()
            || r["source"] != serde_json::json!(b)
            || modell.trim().is_empty()
            || b.beispiel
            || !(b.digest.len() == 64
                || p.intern() && b.digest.len() == 71 && b.digest.starts_with("sha256:"))
        {
            return Err("Echter STRUCT-Analysebericht, passende PLAN-Revision und Modellkennung erforderlich.".into());
        }
        let u = &r["units"];
        if u["axes"] != "XYZ"
            || u["forces"] != "kN"
            || u["moments"] != "kNm"
            || u["endForces"] != "A/B local N Vy Vz Mt My Mz"
        {
            return Err("STRUCT · XYZ und lokale Endkräfte in kN / kNm erforderlich.".into());
        }
        let mut ms = r["memberResults"]
            .as_array()
            .ok_or("memberResults fehlt.")?
            .iter()
            .filter(|m| m["memberId"] == id);
        let m = ms
            .next()
            .ok_or("Kein Stabergebnis zur gewählten PLAN-Achse.")?;
        if ms.next().is_some()
            || m["projectId"] != b.projekt_id
            || m["revisionId"] != b.revision
            || m["modelId"] != modell
            || m["snapshotHash"] != snap
        {
            return Err("STRUCT · Tragteil nicht eindeutig oder Modell/Snapshot abweichend. Einen mit PLAN verknüpften Bericht verwenden.".into());
        }
        if !m["steelSection"].is_null() {
            return Err(format!("STRUCT · {id} ist ein Stahlprofil (steelSection). Für die Bewehrung einen Stahlbetonträger mit Rechteckquerschnitt wählen."));
        }
        if !m["curveM"].is_null()
            || m["axisM"].as_array().is_none_or(|a| a.len() != 2)
            || m["designApproved"] != false
            || !m["release"].is_null()
        {
            return Err("Nur gerade Stabachsen aus der globalen Analyse verwendbar.".into());
        }
        let run = r["run"]
            .as_str()
            .filter(|s| {
                s.strip_prefix("sha256:")
                    .is_some_and(|x| x.len() == 64 && x.bytes().all(|c| c.is_ascii_hexdigit()))
            })
            .ok_or("Rechenlauf fehlt.")?;
        if m["run"] != run {
            return Err("Tragteil und Bericht stammen aus unterschiedlichen Läufen.".into());
        }
        let mut obj = r["objectResults"]
            .as_array()
            .ok_or("Objektbezug fehlt.")?
            .iter()
            .filter(|o| o["objectId"] == id);
        let o = obj.next().ok_or("Tragteil im Objektbericht fehlt.")?;
        if obj.next().is_some()
            || o["role"] != "Tragend"
            || o["sourceRevision"] != b.revision
            || o["run"] != run
            || o["barIndices"] != m["elementIndices"]
            || o["designApproved"] != false
        {
            return Err("Tragteil, Rolle, Revision oder Rechenlauf widersprüchlich.".into());
        }
        let analyse = match r.get("analysis").and_then(Value::as_str) {
            Some("linear") => "linear",
            Some("incremental") => "inkrementell",
            None => "Verfahren offen",
            _ => return Err("Unbekanntes Analyseverfahren.".into()),
        };
        let bars = r["bars"].as_array().ok_or("STRUCT · Elemente fehlen.")?;
        let idx = serde_json::from_value::<Vec<usize>>(m["elementIndices"].clone())
            .map_err(|_| "Elementverweise fehlen.")?;
        let soll = bars
            .iter()
            .enumerate()
            .filter_map(|(i, a)| (a[4] == id).then_some(i))
            .collect::<BTreeSet<_>>();
        if idx.is_empty()
            || idx.len() != soll.len()
            || idx.iter().copied().collect::<BTreeSet<_>>() != soll
        {
            return Err("Elementzuordnung zum Tragteil widersprüchlich.".into());
        }
        let cases = r["cases"].as_array().ok_or("Lastfälle fehlen.")?;
        let results = r["results"]
            .as_array()
            .filter(|a| a.len() == cases.len() && !a.is_empty())
            .ok_or("Lastfälle und Ergebnisse unvollständig.")?;
        let mut faelle = BTreeMap::new();
        for (fall, res) in cases.iter().zip(results) {
            let key = fall
                .as_str()
                .filter(|s| !s.trim().is_empty())
                .ok_or("Lastfall ohne Kennung.")?;
            if res["enden"]
                .as_array()
                .is_none_or(|e| e.len() != bars.len())
            {
                return Err("Endkräfte passen nicht zum Netz.".into());
            }
            let mut werte = BTreeMap::new();
            for i in &idx {
                werte.insert(
                    *i,
                    serde_json::from_value(res["enden"][*i].clone())
                        .map_err(|_| "Je Element zwölf Endkräfte erforderlich.")?,
                );
            }
            if faelle.insert(key.to_owned(), werte).is_some() {
                return Err("Doppelter Lastfall.".into());
            }
        }
        let mut l = Self {
            lager: BTreeMap::new(),
            design: r
                .get("designBasis")
                .map(|v| serde_json::from_value(v.clone()))
                .transpose()
                .map_err(|e| format!("STRUCT · designBasis · {e}"))?,
            schnitte: m
                .get("sectionForces")
                .map(|v| serde_json::from_value(v.clone()))
                .transpose()
                .map_err(|e| format!("Schnittdaten ungültig · {e}"))?,
            bereiche: Default::default(),
            analyse: analyse.into(),
            projekt: b.projekt_id.clone(),
            modell: modell.into(),
            revision: b.revision.clone(),
            snapshot: snap,
            id: id.into(),
            run: run.into(),
            dateihash: format!("{:x}", Sha256::digest(bytes)),
            geprueft: r["reviewed"].as_bool().ok_or("Prüfstatus fehlt.")?,
            achse: [mm(&m["axisM"][0])?, mm(&m["axisM"][1])?],
            versatz: mm(&m["offsetM"])?,
            schnitt: mm(&m["sectionM"])?,
            faelle,
        };
        l.pruefen(p, id)?;
        if let Some(v) = m.get("localAxesXYZ") {
            let xyz: [[f64; 3]; 3] =
                serde_json::from_value(v.clone()).map_err(|_| "Lokale STRUCT-Achsen fehlen.")?;
            if xyz
                .into_iter()
                .flatten()
                .zip(l.basis().into_iter().flatten())
                .any(|(a, b)| (a - b).abs() > 1e-8)
            {
                return Err("Lokale STRUCT-Achsen stimmen nicht überein.".into());
            }
        }
        l.netz(r, &idx)?;
        if let (Some(nodes), Some(_)) = (r["supportNodes"].as_array(), &l.schnitte) {
            let len = l.bereiche.values().map(|v| v[1]).fold(0., f64::max);
            let mut paar = [None, None];
            for (i, [a, b]) in &l.bereiche {
                for (j, rand) in [a.abs() < 1e-5, (*b - len).abs() < 1e-5]
                    .into_iter()
                    .enumerate()
                {
                    if !rand {
                        continue;
                    }
                    let node = &bars[*i][j];
                    let mut treff = nodes.iter().enumerate().filter(|(_, n)| *n == node);
                    if let Some((pos, _)) = treff.next() {
                        if treff.next().is_none()
                            && bars
                                .iter()
                                .filter(|bar| &bar[0] == node || &bar[1] == node)
                                .count()
                                == 1
                        {
                            paar[j] = Some((
                                pos,
                                node.as_u64().ok_or("Ungültiger Lagerknoten")? as usize,
                            ));
                        }
                    }
                }
            }
            for (name, result) in cases.iter().zip(results) {
                if let Some(werte) = result["lager"]
                    .as_array()
                    .filter(|a| a.len() == nodes.len())
                {
                    let lokal = paar.map(|p| -> Option<_> {
                        let (pos, knoten) = p?;
                        let v: [f64; 6] = serde_json::from_value(werte[pos].clone()).ok()?;
                        let basis = l.basis();
                        let kraft = std::array::from_fn(|j| {
                            (0..3)
                                .map(|k| basis[j % 3][k] * v[3 * (j / 3) + k])
                                .sum::<f64>()
                        });
                        Some((knoten, kraft))
                    });
                    l.lager
                        .insert(name.as_str().ok_or("Lastfall fehlt")?.into(), lokal);
                }
            }
        }
        l.validieren()?;
        Ok(l)
    }
    fn pruefen(&self, p: &Plan, id: &str) -> R<()> {
        let b = &p.bezug;
        if self.modell.trim().is_empty()
            || b.beispiel
            || !(b.digest.len() == 64
                || p.intern() && b.digest.len() == 71 && b.digest.starts_with("sha256:"))
            || self.run.len() != 71
            || !self.run.starts_with("sha256:")
            || self.dateihash.len() != 64
            || self.faelle.values().any(|v| v.is_empty())
        {
            return Err("Unvollständige STRUCT-Referenz.".into());
        }
        let t = &p.teile[p.index(id).ok_or("PLAN-Träger fehlt.")?];
        if self.id != id
            || self.projekt != b.projekt_id
            || self.revision != b.revision
            || self.snapshot
                != crate::planauftrag::snapshot(&b.projekt_id, &self.modell, &b.revision, &b.digest)
            || self.faelle.is_empty()
            || self.schnitt.iter().any(|d| *d <= 0)
            || self
                .achse
                .iter()
                .flatten()
                .chain(&self.versatz)
                .any(|x| x.unsigned_abs() > 100_000_000)
        {
            return Err("STRUCT · Modell, Lauf oder Querschnitt ungültig.".into());
        }
        for (a, o) in self.achse.iter().zip([t.a, t.b]) {
            if (a[0] as f64 - o.x * 1000.).abs() > 0.50001
                || (a[1] as f64 - o.y * 1000.).abs() > 0.50001
            {
                return Err("STRUCT-Grundachse oder Richtung weicht von PLAN ab.".into());
            }
        }
        Ok(())
    }
    pub fn abgleich(&self, p: &Plan, q: &Quelle) -> R<()> {
        self.pruefen(p, &q.plan.member_id)?;
        self.validieren()?;
        if q.plan.ffb_versatz_mm.is_some()
            || self.schnitt != q.plan.section_mm
            || !q.plan.sections_mm.is_empty()
            || self.achse.map(|x| x[2] + self.versatz[2]) != q.plan.axis_mm.map(|x| x[2])
        {
            return Err("STRUCT hat eine andere Höhenlage oder keinen passenden konstanten Querschnitt. Zuordnung prüfen oder lösen.".into());
        }
        Ok(())
    }
    pub fn text(&self) -> String {
        format!("STRUCT · {} · {} · {} · {} · {} Lastfälle · Versatz XYZ {} mm · {} · keine Bemessungsfreigabe",self.modell,self.id,self.run,self.analyse,self.faelle.len(),crate::schnittkraft::punkt(self.versatz),if self.geprueft{"Analyse geprüft"}else{"Analyse ungeprüft"})
    }
}
impl Formular {
    pub fn import_ui(&mut self, ui: &mut Ui, p: &Plan) {
        if p.pfad.is_none() && !p.intern() {
            return;
        }
        eframe::egui::CollapsingHeader::new("Gesamtlauf · Zuordnung und Schnittgrößen").open(self.vorschau.as_ref().map(|_|true)).show(ui,|ui|{
 ui.label("Dateipfad zum Bericht oder PLAN-Ergebnis und Modellkennung aus PLAN. Die Bewehrung wird separat eingegeben.");
 if ui.add(eframe::egui::TextEdit::singleline(&mut self.datei).hint_text("Bericht.json")).changed(){self.vorschau=None}
 if ui.add(eframe::egui::TextEdit::singleline(&mut self.modell).hint_text("Modellkennung")).changed(){self.vorschau=None}
 if ui.button("Bericht lesen und Zuordnung prüfen").clicked(){
 let ergebnis=(||->R<Lauf>{
 let path=std::path::Path::new(self.datei.trim().trim_matches('"'));
 if self.datei.trim().trim_matches('"').starts_with(r"\"){return Err("Lokale Berichtsdatei wählen.".into())}
 let meta=path.metadata().map_err(|e|e.to_string())?;
 if !meta.is_file()||meta.len()>64*1024*1024{return Err("Lokale Berichtsdatei bis 64 MiB wählen.".into())}
 let b=std::fs::read(path).map_err(|e|e.to_string())?;
 Lauf::lesen(&b,p,&self.id,self.modell.trim())
 })();
 match ergebnis{Ok(l)=>{self.vorschau=Some(l);self.meldung.clear()},Err(e)=>{self.meldung=e;self.vorschau=None}}
 }
 ui.label(&self.meldung);
 if let Some(l)=&self.vorschau{
 ui.label(l.text());ui.label(format!("Achse {} · b/h {} × {} mm · Die PLAN-Linie bleibt als Bezug erhalten. Für die Verlegung gilt die STRUCT-Achse mit XYZ-Versatz.",crate::schnittkraft::achse(l.achse),l.schnitt[0],l.schnitt[1]));
 if ui.button("Zuordnen und XYZ-Versatz sowie b/h übernehmen").clicked(){
 self.relativ=false;self.hoehe=format!("{} {}",l.achse[0][2]+l.versatz[2],l.achse[1][2]+l.versatz[2]);
 self.schnitt=format!("{} {}",l.schnitt[0],l.schnitt[1]);self.lauf=Some(l.clone());
 }
 }
 if let Some(l)=&self.lauf{
 ui.label(l.text());
 for (k,v) in &l.faelle{ui.collapsing(format!("{k} · lokale Endkräfte A/B · kN, kNm"),|ui|{for (i,x) in v{for (ende,w) in ["A","B"].into_iter().zip(x.chunks_exact(6)){ui.label(format!("Element {i} · {ende} · {}",crate::schnittkraft::vektor(w)));}}});}
 if ui.button("Zuordnung lösen · Eingaben behalten").clicked(){self.lauf=None}
 }
 });
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;
    #[test]
    fn bericht_auf_planachse() {
        let mut p = Plan::lokal("projekt".into());
        p.pfad = Some("test.kplan".into());
        p.bezug.digest = "a".repeat(64);
        p.teile.push(crate::plan::Bauteil {
            token: "T".into(),
            art: "Linie".into(),
            geschoss: 0,
            a: crate::plan::Pt { x: 0., y: 0. },
            b: crate::plan::Pt { x: 6., y: 0. },
            dicke: 0.,
            hoehe: 0.,
            bezug: None,
        });
        let b = &p.bezug;
        let run = format!("sha256:{}", "b".repeat(64));
        let snap = crate::planauftrag::snapshot(&b.projekt_id, "M", &b.revision, &b.digest);
        let r = json!({"fixtureOnly":false,"source":b,"reviewed":true,"designApproved":false,"units":{"forces":"kN","moments":"kNm","axes":"XYZ","endForces":"A/B local N Vy Vz Mt My Mz"},"run":run,"cases":["G"],"results":[{"enden":[[1,2,3,4,5,6,7,8,9,10,11,12]]}],"bars":[[0,1,1,1,"T"]],"objectResults":[{"objectId":"T","role":"Tragend","sourceRevision":b.revision,"barIndices":[0],"run":run,"designApproved":false}],"memberResults":[{"memberId":"T","projectId":b.projekt_id,"modelId":"M","snapshotHash":snap,"revisionId":b.revision,"axisM":[[0,0,2.4],[6,0,2.4]],"offsetM":[0,0,0.12],"sectionM":[0.3,0.55],"elementIndices":[0],"run":run,"designApproved":false}]});
        let read = |v: &Value| Lauf::lesen(&serde_json::to_vec(v).unwrap(), &p, "T", "M");
        let l = read(&r).unwrap();
        let mut stahl = r.clone();
        stahl["memberResults"][0]["steelSection"] = json!({"profile":"IPE 300"});
        assert!(read(&stahl).unwrap_err().contains("Stahlprofil"));
        let mut m = r.clone();
        m["pointsM"] = json!([[0.01, -0.02, 2.52], [6.01, -0.02, 2.52]]);
        m["memberResults"][0]["offsetM"] = json!([0.01, -0.02, 0.12]);
        m["results"][0]["enden"] = json!([[0, 0, 6, 0, 0, 0, 0, 0, 6, 0, 0, 0]]);
        m["memberResults"][0]["sectionForces"] = json!({"schema":"kionov.member-sections/1","convention":"positive-x-face","cases":[{"case":"G","samples":[{"xM":0,"elementIndex":0,"side":"right","values":[0,0,-6,0,0,0]},{"xM":3,"elementIndex":0,"side":"inside","values":[0,0,0,0,-9,0]},{"xM":6,"elementIndex":0,"side":"left","values":[0,0,6,0,0,0]}]}]});
        assert_eq!(read(&m).unwrap().welt()[0], [10, -20, 2520]);
        for j in 0..6 {
            let mut falsch = m.clone();
            falsch["memberResults"][0]["sectionForces"]["cases"][0]["samples"][1]["values"][j] =
                json!(1.);
            assert!(read(&falsch).is_err());
        }
        m["memberResults"][0]["sectionForces"]["cases"][0]["samples"][2]["values"][4] = json!(1.);
        m["results"][0]["enden"][0][10] = json!(1.);
        assert!(read(&m).is_err());
        let mut form = Formular::von(&crate::fach::Fach::beispiel().feld.unwrap());
        form.id = "T".into();
        form.anfang = "0 0".into();
        form.ende = "6000 0".into();
        form.relativ = false;
        form.hoehe = "2520".into();
        form.lauf = Some(l.clone());
        let f = form.bauen(&p).unwrap();
        assert_eq!(f.quelle.plan.axis_mm[0][2], 2520);
        assert!(!f.freigegeben());
        let mut v = json!({"request":{"appId":"struct","projectId":b.projekt_id,"revisionId":b.revision,"snapshotHash":snap,"modelId":"M"},"result":{"payload":r}});
        assert_eq!(read(&v).unwrap().faelle["G"][&0][11], 12.);
        v["result"]["payload"]["memberResults"][0]["run"] = "alt".into();
        assert!(read(&v).is_err());
        form.hoehe = "2400".into();
        assert!(form.bauen(&p).is_err());
    }
}
