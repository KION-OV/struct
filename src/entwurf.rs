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
const LIMIT: u64 = 192 * 1024 * 1024;
#[derive(Clone, Debug, Serialize, Deserialize, PartialEq, Default)]
#[serde(deny_unknown_fields)]
pub struct Stand {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub bewehrung: Option<std::sync::Arc<crate::module::Akte<bewehrung::Stand>>>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub holzwerk: Option<std::sync::Arc<crate::module::Akte<holzwerk::Stand>>>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub facharchiv: Vec<crate::module::Archiv>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub raumansichten: Vec<crate::raum::ansichten::Ansicht>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub ansichtsplaene: Vec<crate::raum::Planbild>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub gebaeude: Option<crate::gebaeude::Eingabe>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub felder: Vec<crate::bauwerkslauf::bemessung::Feld>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub(crate) sohllinien: Vec<crate::sohllinie::Linie>,
    #[serde(default, skip_serializing_if = "std::collections::BTreeMap::is_empty")]
    pub(crate) pruefplan: crate::nachweisplan::Vorgaben,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub referenzen: Vec<crate::referenz::Serie>,
    #[serde(default, skip_serializing_if = "std::collections::BTreeMap::is_empty")]
    pub stuetzen: crate::druckglied::Liste,
    #[serde(default, skip_serializing_if = "std::collections::BTreeMap::is_empty")]
    pub ruecklaeufe: crate::druckglied::Belege,
    #[serde(default, skip_serializing_if = "std::collections::BTreeMap::is_empty")]
    pub stahlbau: crate::stahlbau::Liste,
    #[serde(default, skip_serializing_if = "std::collections::BTreeMap::is_empty")]
    pub holzbau: crate::holzbau::Liste,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub erdbeben: Option<crate::erdbeben::Eingabe>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub bebenraum: Option<crate::bebenraum::Eingabe>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub knicklast: Option<crate::knicklast::Eingabe>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub gruendung: Option<crate::gruendung::Eingabe>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub baugrund: Option<crate::baugrund::Eingabe>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub pfahlgruppe: Option<crate::pfahlgruppe::Eingabe>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub stahlermuedung: Option<crate::stahlermuedung::Eingabe>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub aluminium: Option<crate::aluminium::Eingabe>,
    #[serde(default, skip_serializing_if = "std::collections::BTreeMap::is_empty")]
    pub stahlanschluss: crate::stahlanschluss::Liste,
    #[serde(default, skip_serializing_if = "std::collections::BTreeMap::is_empty")]
    pub holzbrand: crate::holzbrand::Liste,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub verbund: Option<crate::verbund::Eingabe>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub mauerwerk: Option<crate::mauerwerk::Eingabe>,
    #[serde(default, skip_serializing_if = "std::collections::BTreeMap::is_empty")]
    pub stahlbrand: crate::stahlbrand::Liste,
    #[serde(default, skip_serializing_if = "std::collections::BTreeMap::is_empty")]
    pub holzanschluss: crate::holzanschluss::Liste,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub betonbrand: Option<crate::betonbrand::Eingabe>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub betontraeger: Option<crate::betontraeger::Eingabe>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub kaltprofil: Option<crate::kaltprofil::Eingabe>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub betonwand: Option<crate::betonwand::Eingabe>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub stabwerk: Option<crate::stabwerk::Eingabe>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub vorspannung: Option<crate::vorspannung::Eingabe>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub stuetzenfuss: Option<crate::stuetzenfuss::Eingabe>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub blech: Option<crate::blech::Eingabe>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub holzdetails: Option<crate::holzdetails::Eingabe>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub holzdecke: Option<crate::holzdecke::Eingabe>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub holztafel: Option<crate::holztafel::Eingabe>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub brettsperrholz: Option<crate::brettsperrholz::Eingabe>,
    #[serde(default)]
    pub system: crate::system::System,
    #[serde(default)]
    pub auftrag: Option<serde_json::Value>,
    pub fach: Fach,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub gespraech: Option<Vec<(String, String)>>,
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
impl Stand {
    pub fn neu(p: &Plan) -> Self {
        let mut s = Self::default();
        if !p.bezug.beispiel {
            s.system = crate::system::System::quelle(p);
            if p.lokal() {
                s.system.name.clear();
                s.system.revision.clear();
            }
        }
        s
    }
}
pub fn lokal(path: &Path) -> Option<Plan> {
    let f = fs::File::open(path).ok()?;
    let d: Datei = serde_json::from_reader(f.take(LIMIT + 1)).ok()?;
    let p = Plan::lokaler_stand(d.quelle);
    (p.lokal() && p.bezug.digest == crate::system::hash(&p.bezug.projekt_id)).then_some(p)
}
fn pruefen(p: &Plan, s: &Stand) -> Result<(), String> {
    crate::module::pruefen(p, s)?;
    crate::raum::ansichten::pruefen(&s.raumansichten)?;
    crate::referenz::umfang(&s.referenzen)?;
    if s.pruefplan.len() > 16384 {
        return Err("Zu viele Zuordnungen im Nachweisplan.".into());
    }
    if s.sohllinien.len() > 128 {
        return Err("Höchstens 128 Setzungslinien je Fachentwurf.".into());
    }
    if s.stuetzen.len()
        + s.ruecklaeufe.len()
        + s.stahlbau.len()
        + s.holzbau.len()
        + s.stahlbrand.len()
        + s.stahlanschluss.len()
        + s.holzbrand.len()
        + s.holzanschluss.len()
        > 16384
    {
        return Err("Zu viele Zuordnungen für Stabnachweise.".into());
    }
    if s.gespraech
        .as_ref()
        .is_some_and(|g| g.len() > 6 || g.iter().any(|(q, a)| q.len() > 60000 || a.len() > 60000))
    {
        return Err(
            "Der Gesprächsverlauf überschreitet sechs Dialogpaare oder 60.000 Bytes je Text."
                .into(),
        );
    }
    if s.notiz.len() > 60_000 || s.vorschlag.as_ref().is_some_and(|s| s.len() > 60_000) {
        return Err("Der Text umfasst mehr als 60.000 Bytes.".into());
    }
    if s.markierung
        .as_ref()
        .is_some_and(|k| p.index(k).is_none() && !s.system.teile.iter().any(|t| t.id == *k))
    {
        return Err("Die Objektkennung fehlt im geladenen Modell.".into());
    }
    if !s.fach.gueltig() || !s.fach.passt(p) {
        return Err("Fachwerte liegen außerhalb des unterstützten Bereichs.".into());
    }
    Ok(())
}
pub fn lesen(path: &Path, p: &Plan) -> Result<Stand, String> {
    p.aktuell()?;
    let f = fs::File::open(path).map_err(|e| e.to_string())?;
    if !f.metadata().map_err(|e| e.to_string())?.is_file() {
        return Err("Bitte eine reguläre Datei wählen.".into());
    }
    let mut b = Vec::new();
    f.take(LIMIT + 1)
        .read_to_end(&mut b)
        .map_err(|e| e.to_string())?;
    if b.len() as u64 > LIMIT {
        return Err("Der Fachentwurf ist größer als 192 MiB.".into());
    }
    let data: Datei = serde_json::from_slice(&b)
        .map_err(|_| format!("Kein gültiger {}-Entwurf.", profil::NAME))?;
    if data.format != "kionov.fach/1" || data.modul != profil::ID {
        return Err("Der Entwurf gehört zu einer anderen Anwendung oder Formatversion.".into());
    }
    if p.bezug != data.quelle {
        return Err(
            "Projekt oder Revision weichen ab. Öffne zuerst den zugehörigen PLAN-Stand.".into(),
        );
    }
    if !p.bezug.beispiel && data.entwurf.system.teile.is_empty() && !p.teile.is_empty() {
        return Err(
            "Entwurf ohne räumliches Fachmodell. PLAN neu einlesen und Zuordnung prüfen.".into(),
        );
    }
    pruefen(p, &data.entwurf)?;
    Ok(data.entwurf)
}
fn bytes(p: &Plan, s: &Stand) -> Result<Vec<u8>, String> {
    let data = Datei {
        format: "kionov.fach/1".into(),
        modul: profil::ID.into(),
        quelle: p.bezug.clone(),
        entwurf: s.clone(),
    };
    // Große Schalenprojekte brauchen die Darstellung ohne Einrückung.
    // Kleinere Entwürfe bleiben unmittelbar lesbar.
    let b = serde_json::to_vec(&data).map_err(|e| e.to_string())?;
    let b = if b.len() < 4 * 1024 * 1024 {
        serde_json::to_vec_pretty(&data).map_err(|e| e.to_string())?
    } else {
        b
    };
    if b.len() as u64 > LIMIT {
        return Err("Der Entwurf ist zu groß.".into());
    }

    Ok(b)
}
pub(crate) fn speicherbar(p: &Plan, s: &Stand) -> Result<(), String> {
    pruefen(p, s)?;
    bytes(p, s).map(drop)
}
pub fn speichern(path: &Path, p: &Plan, s: &Stand) -> Result<(), String> {
    if !path
        .extension()
        .is_some_and(|s| s.eq_ignore_ascii_case("json"))
    {
        return Err("Bitte einen neuen Dateinamen mit der Endung .json verwenden.".into());
    }
    p.aktuell()?;
    pruefen(p, s)?;
    let b = bytes(p, s)?;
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
    drop(b);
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
        s.fach = s.fach.vorschlag();
        speichern(&file, &p, &s).unwrap();
        let geladen = lesen(&file, &p).unwrap();
        assert_eq!(geladen, s);
        let antwort = geladen.fach.austausch(&p).unwrap();
        assert_eq!(antwort["result"]["type"], "structure.proposal");
        assert_eq!(antwort["result"]["automaticApproval"], false);
        assert!(antwort["result"]["payload"]["memberResult"].is_null());
        assert!(speichern(&file, &p, &Stand::default()).is_err());
        let mut bad = s.clone();
        bad.markierung = Some("fehlt".into());
        assert!(pruefen(&p, &bad).is_err());
        p.bezug.revision = "P28".into();
        assert!(lesen(&file, &p).is_err());
        fs::remove_file(file).unwrap()
    }
}
