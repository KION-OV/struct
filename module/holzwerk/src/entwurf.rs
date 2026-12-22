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
const LIMIT: u64 = 16 * 1024 * 1024;
#[derive(Clone, Debug, Serialize, Deserialize, PartialEq, Default)]
#[serde(deny_unknown_fields)]
pub struct Stand {
    pub fach: Option<Fach>,
    #[serde(default)]
    pub werk: crate::werk::Werk,
    pub notiz: String,
    pub markierung: Option<String>,
    pub vorschlag: Option<String>,
}
impl Stand {
    pub fn neu(p: &Plan) -> Self {
        Self {
            fach: p.bezug.beispiel.then(Fach::default),
            werk: if p.bezug.beispiel {
                Default::default()
            } else {
                crate::werk::Werk {
                    projekt: crate::werk::Projekt {
                        name: if p.eigen() {
                            String::new()
                        } else {
                            p.name.clone()
                        },
                        ..Default::default()
                    },
                    ..Default::default()
                }
            },
            ..Self::default()
        }
    }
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
    if !s.werk.projekt.begrenzt()
        || s.werk.verlauf.len() > 40
        || s.werk.verlauf.iter().any(|x| !x.begrenzt())
        || (p.bezug.beispiel && s.werk != Default::default())
    {
        return Err("Baugruppen oder Datenherkunft ungültig.".into());
    }
    if s.notiz.len() > 60_000 || s.vorschlag.as_ref().is_some_and(|s| s.len() > 60_000) {
        return Err("Der Text umfasst mehr als 60.000 Bytes.".into());
    }
    if s.markierung.as_ref().is_some_and(|k| p.index(k).is_none()) {
        return Err("Die Objektkennung fehlt im geladenen Modell.".into());
    }
    if s.fach.is_some() != p.bezug.beispiel || s.fach.as_ref().is_some_and(|f| !f.pruefe_stand(p)) {
        return Err(
            "Fachstand, Herkunft oder Ergebnis passen nicht zur geladenen Revision.".into(),
        );
    }
    Ok(())
}
pub fn eigen(path: &Path) -> Result<Option<Plan>, String> {
    let data = datei(path)?;
    if data.quelle.projekt_id.starts_with("timber-") && data.quelle.revision == "Lokaler Ursprung" {
        let p = Plan::lokal(
            data.quelle.projekt_id.clone(),
            data.entwurf.werk.projekt.name.clone(),
        );
        if p.bezug != data.quelle {
            return Err("Lokale Projektkennung ungültig.".into());
        }
        pruefen(&p, &data.entwurf)?;
        return Ok(Some(p));
    }
    Ok(None)
}
pub fn revision(
    path: &Path,
    p: &Plan,
) -> Result<(crate::werk::Projekt, crate::werk::Projekt), String> {
    p.aktuell()?;
    let d = datei(path)?;
    if d.quelle.beispiel
        || d.quelle.projekt_id != p.bezug.projekt_id
        || p.datei.is_none()
        || d.quelle == p.bezug
    {
        return Err("Andere Revision desselben PLAN-Projekts auswählen.".into());
    }
    abgleichen(d.entwurf.werk.projekt, p)
}
pub(crate) fn abgleichen(
    mut m: crate::werk::Projekt,
    p: &Plan,
) -> Result<(crate::werk::Projekt, crate::werk::Projekt), String> {
    p.aktuell()?;
    if !m.begrenzt() {
        return Err("Projekt zu groß.".into());
    }
    let vorher = m.clone();
    for t in m.gruppen.iter_mut().flat_map(|x| &mut x.teile) {
        if let Some(id) = &t.plan_id {
            if p.index(id).is_none() {
                return Err(format!(
                    "PLAN-Objekt {id} fehlt im aktuellen Stand. Manuell neu zuordnen."
                ));
            }
            let neu = crate::werk_ui::aus_plan(p, id)?;
            if t.planraum.is_none() {
                t.verknuepfen(id.clone(), neu.planraum.unwrap());
            } else if t.planraum != neu.planraum {
                t.formbeleg.clear();
                t.planraum = neu.planraum;
                t.ersatz_z = None;
            }
            t.wandabgleich.clear();
            for s in &mut t.aufspannungen {
                s.bestaetigt = false;
            }
            t.lage_bestaetigt = false;
            t.bohrbild_vollstaendig = false;
        }
    }
    m.pruefer.clear();
    m.nachweis.clear();
    Ok((vorher, m))
}
fn datei(path: &Path) -> Result<Datei, String> {
    let f = fs::File::open(path).map_err(|e| e.to_string())?;
    if !f.metadata().map_err(|e| e.to_string())?.is_file() {
        return Err("Bitte eine reguläre Datei wählen.".into());
    }
    let mut b = Vec::new();
    f.take(LIMIT + 1)
        .read_to_end(&mut b)
        .map_err(|e| e.to_string())?;
    if b.len() as u64 > LIMIT {
        return Err("Der Fachentwurf ist größer als 16 MiB.".into());
    }
    let data: Datei = serde_json::from_slice(&b)
        .map_err(|_| format!("Kein aktueller {}-Entwurf. Ältere Prüftabellen enthalten keine räumlichen Zuordnungen.", profil::NAME))?;
    if data.format != "kionov.fach/1" || data.modul != profil::ID {
        return Err("Der Entwurf gehört zu einer anderen Anwendung oder Formatversion.".into());
    }
    Ok(data)
}
pub fn lesen(path: &Path, p: &Plan) -> Result<Stand, String> {
    let data = datei(path)?;
    if p.bezug != data.quelle {
        return Err(
            "Projekt oder Revision weichen ab. Öffne zuerst den zugehörigen PLAN-Stand.".into(),
        );
    }
    pruefen(p, &data.entwurf)?;
    Ok(data.entwurf)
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
        format: "kionov.fach/1".into(),
        modul: profil::ID.into(),
        quelle: p.bezug.clone(),
        entwurf: s.clone(),
    };
    let b = serde_json::to_vec_pretty(&data).map_err(|e| e.to_string())?;
    if b.len() as u64 > LIMIT {
        return Err("Der Entwurf ist zu groß.".into());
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
        s.fach = Some(Fach::default().vorschlag());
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
