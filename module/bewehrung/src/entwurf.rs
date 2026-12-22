//! Lokale, an Projekt und Revisionsprüfwert gebundene Facharbeit.
use crate::{
    fach::Fach,
    plan::{Bezug, Plan},
    profil,
};
use serde::{Deserialize, Serialize};
use std::{
    fs,
    io::{Read, Write},
    path::Path,
};
// Ein vollständiger Gebäudelauf enthält je Feld alle zugehörigen Kombinationen.
const LIMIT: u64 = 128 * 1024 * 1024;
#[derive(Clone, Debug, Serialize, Deserialize, PartialEq, Default)]
#[serde(deny_unknown_fields)]
pub struct Stand {
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub flaechen: Vec<crate::flaechen::Feld>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub(crate) plattenanschluesse: Vec<crate::flaechen::plattenanschluss::Eingabe>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub fundament: Option<crate::fundament::Eingabe>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub stuetzenkorb: Option<crate::stuetzenkorb::Eingabe>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub pfahlkopf: Option<crate::pfahlkopf::Eingabe>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub spannstahl: Option<crate::spannstahl::Eingabe>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub zugband: Option<crate::zugband::Eingabe>,
    #[serde(default)]
    pub blatt: crate::planblatt::Blatt,
    #[serde(default)]
    pub bindung: Option<(String, serde_json::Value)>,
    #[serde(default)]
    pub name: String,
    pub fach: Fach,
    pub notiz: String,
    pub markierung: Option<String>,
    pub vorschlag: Option<String>,
}
#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct Datei {
    format: String,
    modul: String,
    quelle: Bezug,
    entwurf: Stand,
}
pub(crate) fn pruefen(p: &Plan, s: &Stand) -> Result<(), String> {
    crate::flaechen::pruefe_zuordnung(&s.flaechen, p)?;
    crate::flaechen::plattenanschluss::zuordnung(&s.flaechen, &s.plattenanschluesse)?;
    if s.pfahlkopf.as_ref().is_some_and(|v| !v.passt(p)) {
        return Err("Pfahlkopfprojekt oder Revision abweichend.".into());
    }
    if s.spannstahl.as_ref().is_some_and(|v| !v.passt(p)) {
        return Err("Spannstahlprojekt oder Revision abweichend.".into());
    }
    if s.zugband.as_ref().is_some_and(|v| !v.passt(p)) {
        return Err("Zugbandprojekt oder Revision abweichend.".into());
    }
    if s.stuetzenkorb.as_ref().is_some_and(|v| !v.passt(p)) {
        return Err("Stützen und PLAN-Revision oder Modellkennung passen nicht zusammen.".into());
    }
    if s.fundament.as_ref().is_some_and(|f| !f.passt(p)) {
        return Err(
            "Die Fundamente gehören zu einer anderen PLAN-Revision oder einem anderen Modell."
                .into(),
        );
    }
    if s.notiz.len() > 60_000 || s.vorschlag.as_ref().is_some_and(|s| s.len() > 60_000) {
        return Err("Der Text umfasst mehr als 60.000 Bytes.".into());
    }
    if s.markierung.as_ref().is_some_and(|k| {
        if p.eigen() {
            !s.fach.alle().any(|f| &f.quelle.plan.member_id == k)
        } else {
            p.index(k).is_none()
        }
    }) {
        return Err("Die Objektkennung fehlt im geladenen Modell.".into());
    }
    if s.name.len() > 512 {
        return Err("Projektname zu lang.".into());
    }
    s.fach.aktuell(p)?;
    Ok(())
}
pub fn lokal(path: &Path) -> Result<Option<(Plan, Stand)>, String> {
    let file = fs::File::open(path).map_err(|e| e.to_string())?;
    if file.metadata().map_err(|e| e.to_string())?.len() > LIMIT {
        return Err("Projekt größer als 128 MiB.".into());
    }
    let mut bytes = Vec::new();
    file.take(LIMIT + 1)
        .read_to_end(&mut bytes)
        .map_err(|e| e.to_string())?;
    if bytes.len() as u64 > LIMIT {
        return Err("Projekt größer als 128 MiB.".into());
    }
    let data = match serde_json::from_slice::<Datei>(&bytes) {
        Ok(d) => d,
        Err(e)
            if serde_json::from_slice::<serde_json::Value>(&bytes)
                .ok()
                .is_some_and(|v| v["format"] == "kionov.rebar/1") =>
        {
            return Err(format!("Bewehrungsentwurf prüfen. {e}"))
        }
        Err(_) => return Ok(None),
    };
    if data.format != "kionov.rebar/1" {
        return Ok(None);
    }
    let mut plan = Plan::lokal(data.quelle.projekt_id.clone());
    if !plan.eigen() || data.modul != profil::ID || plan.bezug != data.quelle {
        return Err("Ungültiges lokales Projekt.".into());
    }
    pruefen(&plan, &data.entwurf)?;
    plan.aktualisiere(&data.entwurf);
    Ok(Some((plan, data.entwurf)))
}
pub fn lesen(path: &Path, p: &Plan) -> Result<Stand, String> {
    let f = fs::File::open(path).map_err(|e| e.to_string())?;
    if !f.metadata().map_err(|e| e.to_string())?.is_file() {
        return Err("Bitte eine reguläre Datei wählen.".into());
    }
    let mut b = Vec::new();
    f.take(LIMIT + 1)
        .read_to_end(&mut b)
        .map_err(|e| e.to_string())?;
    if b.len() as u64 > LIMIT {
        return Err("Der Fachentwurf ist größer als 128 MiB.".into());
    }
    let raw: serde_json::Value = serde_json::from_slice(&b).map_err(|e| e.to_string())?;
    if raw.get("schemaVersion").is_some() || raw.get("request").is_some() || raw.is_array() {
        let pakete = crate::fach::pakete(p)?;
        let mut stand = Stand::default();
        for input in raw
            .as_array()
            .map(Vec::as_slice)
            .unwrap_or(std::slice::from_ref(&raw))
        {
            let request = input.get("request").unwrap_or(input);
            let q = pakete
                .iter()
                .find(|q| serde_json::to_value(&q.request).unwrap() == *request)
                .ok_or("Kein passender PLAN-Auftrag im Fachpaket.")?;
            if input.get("expected").is_some() {
                if !p.bezug.beispiel
                    || input
                        != &serde_json::from_str::<serde_json::Value>(include_str!(
                            "../beispiele/uebergabe.json"
                        ))
                        .unwrap()
                {
                    return Err("Ungültige Testhülle.".into());
                }
            } else if input.get("request").is_some()
                && serde_json::from_value::<crate::fach::Quelle>(input.clone())
                    .map_err(|e| e.to_string())?
                    != *q
            {
                return Err("Paket weicht vom Quellstand ab.".into());
            }
            stand.fach.hinzufuegen(Fach::neu(q.clone()).feld.unwrap())?;
        }
        let first = stand
            .fach
            .feld
            .as_ref()
            .ok_or("Leerer Auftrag.")?
            .quelle
            .plan
            .member_id
            .clone();
        stand.markierung = Some(first);
        pruefen(p, &stand)?;
        return Ok(stand);
    }
    if raw.pointer("/entwurf/fach/teilung").is_some() {
        return Err(
            "Früherer Teilungsversuch ohne Trägerbezug. Bitte den Fachauftrag neu öffnen.".into(),
        );
    }
    let data: Datei = serde_json::from_slice(&b)
        .map_err(|_| format!("Kein gültiger {}-Entwurf.", profil::NAME))?;
    if data.format != format(p) || data.modul != profil::ID {
        return Err("Der Entwurf gehört zu einer anderen Anwendung oder Formatversion.".into());
    }
    if p.bezug != data.quelle {
        return Err(
            "Projekt oder Revision weichen ab. Öffne zuerst den zugehörigen PLAN-Stand.".into(),
        );
    }
    pruefen(p, &data.entwurf)?;
    Ok(data.entwurf)
}
fn format(p: &Plan) -> &'static str {
    if p.eigen() {
        "kionov.rebar/1"
    } else {
        "kionov.fach/1"
    }
}
pub fn speichern(path: &Path, p: &Plan, s: &Stand) -> Result<(), String> {
    if !path
        .extension()
        .is_some_and(|s| s.eq_ignore_ascii_case("json"))
    {
        return Err("Bitte einen neuen Dateinamen mit der Endung .json verwenden.".into());
    }
    pruefen(p, s)?;
    let data = Datei {
        format: format(p).into(),
        modul: profil::ID.into(),
        quelle: p.bezug.clone(),
        entwurf: s.clone(),
    };
    let b = serde_json::to_vec_pretty(&data).map_err(|e| e.to_string())?;
    if b.len() as u64 > LIMIT {
        return Err("Der Entwurf ist größer als 128 MiB.".into());
    }
    let mut f = fs::OpenOptions::new()
        .write(true)
        .create_new(true)
        .open(path)
        .map_err(|e| format!("Bitte einen neuen Namen wählen. {e}"))?;
    let result = f.write_all(&b).and_then(|_| f.sync_all());
    drop(f);
    result.map_err(|e| {
        format!("Speichern fehlgeschlagen. Die neue Datei kann unvollständig sein. {e}")
    })?;
    if &lesen(path, p)? != s {
        return Err("Beim Wiederlesen ist eine Abweichung aufgefallen.".into());
    }
    Ok(())
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn getrennte_entwuerfe() {
        let mut p = Plan::beispiel();
        let file = std::env::temp_dir().join(format!(
            "{}-{}-{:?}.json",
            profil::ID,
            std::process::id(),
            std::thread::current().id()
        ));
        let mut s = Stand {
            notiz: "Außenwand – Handnotiz".into(),
            markierung: Some("UZ-04".into()),
            ..Default::default()
        };
        s.fach = Fach::beispiel();
        s.fach.feld.as_mut().unwrap().anwenden().unwrap();
        speichern(&file, &p, &s).unwrap();
        assert_eq!(lesen(&file, &p).unwrap(), s);
        assert!(speichern(&file, &p, &Stand::default()).is_err());
        let mut bad = s.clone();
        bad.markierung = Some("fehlt".into());
        assert!(pruefen(&p, &bad).is_err());
        p.bezug.revision = "P28".into();
        assert!(lesen(&file, &p).is_err());
        fs::remove_file(file).unwrap()
    }
}

pub fn auftrag(p: &Plan, id: &str) -> Result<serde_json::Value, String> {
    let b = &p.bezug;
    if p.pfad.is_none() {
        return Err("Zuerst eine PLAN-Datei öffnen.".into());
    }
    let r = crate::planauftrag::auftrag(profil::ID, &b.projekt_id, &b.revision, &b.digest)?;
    let focus = r["focus"].as_array().ok_or("Auswahl fehlt.")?;
    if !focus.iter().any(|x| x.as_str() == Some(id))
        || focus
            .iter()
            .any(|x| !x.as_str().is_some_and(|k| p.kontext(k)))
    {
        return Err("Träger fehlt im Auftragsfokus oder eine Kennung ist nicht auflösbar.".into());
    }
    Ok(r)
}
pub fn rueckgabe(
    ordner: &Path,
    p: &Plan,
    s: &Stand,
    register: bool,
) -> Result<std::path::PathBuf, String> {
    use sha2::{Digest, Sha256};
    pruefen(p, s)?;
    if s.fach.formular.is_some() {
        return Err("Trägereingabe erst abschließen.".into());
    }
    let feld = s.fach.feld.as_ref().ok_or("Kein Feld ausgewählt.")?;
    let raum = p.abgleich(feld)?;
    s.blatt.sperre(feld, &feld.entwurf)?;
    let mut result = if register {
        let (id, request) = s
            .bindung
            .as_ref()
            .ok_or("PLAN-Auftrag zuerst verknüpfen.")?;
        if id != &feld.quelle.plan.member_id || &auftrag(p, id)? != request {
            return Err("Auftrag oder Auswahl hat sich geändert.".into());
        }
        if feld.lauf.as_ref().is_some_and(|l| {
            request["snapshotHash"] != l.snapshot || request["modelId"] != l.modell
        }) {
            return Err(
                "Rechenlauf und PLAN-Auftrag beziehen sich auf verschiedene Modelle.".into(),
            );
        }
        let mut payload = feld.payload()?;
        payload["draftOnly"] = true.into();
        payload["linkedMember"] = id.clone().into();
        payload["contextOnly"] = serde_json::json!(request["focus"]
            .as_array()
            .unwrap()
            .iter()
            .filter(|v| v.as_str() != Some(id.as_str()))
            .collect::<Vec<_>>());
        for bar in payload["bars"].as_array_mut().unwrap() {
            for key in ["modelId", "projectId", "snapshotHash", "operationId"] {
                bar[key] = request[key].clone()
            }
            bar["revision"] = request["revisionId"].clone();
        }
        crate::planauftrag::rueckgabe(request, &p.bezug.digest, payload)?
    } else {
        feld.auszug()?
    };
    if !p.koerper.is_empty() {
        result["result"]["payload"]["spatialReview"] =
            serde_json::json!({"reference":feld.einbau,"digest":p.bezug.digest,"report":raum});
    }
    if let Some(lage) = p.lage(feld) {
        result["result"]["payload"]["axisReference"] = serde_json::json!(lage);
    }
    let mut blatt = s.blatt.clone();
    let id = crate::norm::schluessel(feld);
    blatt.profile.retain(|k, _| *k == id);
    result["result"]["payload"]["detailReview"] =
        serde_json::json!(blatt.bericht(feld, &feld.entwurf, &feld.layout(&feld.entwurf)?));
    result["result"]["payload"]["sheet"] = serde_json::json!(&blatt);
    let key = Sha256::digest(
        result["request"]["operationId"]
            .as_str()
            .ok_or("Vorgang fehlt.")?
            .as_bytes(),
    );
    let path = ordner.join(format!("rebar-{key:x}.json"));
    let bytes = serde_json::to_vec_pretty(&result).map_err(|e| e.to_string())?;
    match fs::OpenOptions::new()
        .create_new(true)
        .write(true)
        .open(&path)
    {
        Ok(mut f) => f
            .write_all(&bytes)
            .and_then(|_| f.sync_all())
            .map_err(|e| e.to_string())?,
        Err(e) if e.kind() == std::io::ErrorKind::AlreadyExists => {}
        Err(e) => return Err(e.to_string()),
    }
    let mut existing = Vec::new();
    fs::File::open(&path)
        .map_err(|e| e.to_string())?
        .take(bytes.len() as u64 + 1)
        .read_to_end(&mut existing)
        .map_err(|e| e.to_string())?;
    if existing != bytes {
        return Err(
            "Andere Rückgabe zur gleichen Vorgangskennung. Neuen PLAN-Auftrag anfordern.".into(),
        );
    }
    Ok(path)
}
