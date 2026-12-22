//! Fachentwürfe und Quellenbindung innerhalb eines STRUCT-Projekts.
use crate::{
    entwurf::Stand,
    plan::{Bezug, Plan},
    system::{Körper, System, R},
};
use serde::{Deserialize, Serialize};
use std::{
    path::Path,
    sync::{atomic::AtomicBool, Arc},
};

mod holzplatte;
pub const BEWEHRUNG: usize = 34;
pub const WERK: usize = 35;
pub const AUSFUEHRUNG: usize = 36;
pub const DOKU: usize = 37;

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
#[serde(deny_unknown_fields)]
pub struct Akte<T> {
    pub quelle: Bezug,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub eigen: Option<String>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub achsen: Vec<Achse>,
    #[serde(default, skip_serializing_if = "std::collections::BTreeMap::is_empty")]
    pub abgleich: std::collections::BTreeMap<String, Abgleich>,
    pub daten: T,
}
#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
#[serde(deny_unknown_fields)]
pub struct Abgleich {
    pub fachstand: String,
    pub anlass: String,
}
#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
pub struct Achse {
    id: String,
    art: String,
    punkte: [[f64; 3]; 2],
    b: f64,
    h: f64,
}
#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
pub enum Archiv {
    Bewehrung(Arc<Akte<bewehrung::Stand>>),
    Holzwerk(Arc<Akte<holzwerk::Stand>>),
}
impl Archiv {
    pub fn quelle(&self) -> &Bezug {
        match self {
            Self::Bewehrung(x) => &x.quelle,
            Self::Holzwerk(x) => &x.quelle,
        }
    }
    pub fn titel(&self) -> String {
        match self {
            Self::Bewehrung(x) => format!("Bewehrung · {} Zuordnungen", x.daten.anzahl()),
            Self::Holzwerk(x) => format!(
                "Werkplanung · {} Baugruppen",
                x.daten.werk.projekt.gruppen.len()
            ),
        }
    }
}
pub type Eisen = Akte<bewehrung::Stand>;
pub type Holz = Akte<holzwerk::Stand>;

fn achsen(s: &System) -> Vec<Achse> {
    s.teile
        .iter()
        .filter_map(|t| {
            let punkte = t.punkte.or_else(|| {
                let a = *t.kontur.first()?;
                Some([a, *t.kontur.get(1)?])
            })?;
            Some(Achse {
                id: t.id.clone(),
                art: if t.flaeche { "Fläche" } else { "Linie" }.into(),
                punkte,
                b: t.b,
                h: t.h,
            })
        })
        .collect()
}
fn gleich(q: &Bezug, projekt: &str, rev: &str, hash: &str, probe: bool) -> R<()> {
    if q.projekt_id != projekt || q.revision != rev || q.digest != hash || q.beispiel != probe {
        return Err(
            "Fachdaten und Tragwerk gehören zu unterschiedlichen Projekten oder Revisionen.".into(),
        );
    }
    Ok(())
}
impl<T> Akte<T> {
    fn passt(&self, p: &Plan, prefix: &str) -> R<()> {
        if self.quelle != p.bezug
            || p.bezug.beispiel
            || self
                .eigen
                .as_deref()
                .is_some_and(|id| !p.lokal() || !id.starts_with(prefix) || id.len() > 512)
            || (!p.lokal() && !self.achsen.is_empty())
        {
            return Err("Die Fachakte ist nicht an diese Projektquelle gebunden. Projekt, Revision und Datenart prüfen.".into());
        }
        Ok(())
    }
}
fn fachstand(s: &Stand, b: bewehrung::Bereich) -> String {
    use crate::system::hash;
    use bewehrung::Bereich::*;
    // Eine Änderung am Nachweis kann den globalen FEM-Schlüssel unverändert
    // lassen. Entsprechend der gelieferten Fachwerte separat verfolgen.
    let x = match b {
        Traeger => hash(&s.betontraeger),
        Flaechen
            if s.mauerwerk.is_some() || s.holztafel.is_some() || s.brettsperrholz.is_some() =>
        {
            hash(&(
                &s.betonwand,
                &s.gebaeude,
                &s.mauerwerk,
                &s.holztafel,
                &s.brettsperrholz,
            ))
        }
        Flaechen => hash(&(&s.betonwand, &s.gebaeude)),
        Stuetzen => hash(&s.stuetzen),
        Fundamente => hash(&(&s.gruendung, &s.baugrund)),
        Pfahlkopf => hash(&s.pfahlgruppe),
        Spannstahl => hash(&s.vorspannung),
        Zugband => hash(&s.stabwerk),
    };
    hash(&(x, &s.auftrag, &s.system.norm))
}
impl Eisen {
    pub fn anlegen(p: &Plan, stand: &Stand, path: Option<&Path>) -> R<Self> {
        let s = &stand.system;
        p.aktuell()?;
        let mut a = Self {
            abgleich: Default::default(),
            quelle: p.bezug.clone(),
            eigen: None,
            achsen: if p.lokal() { achsen(s) } else { Vec::new() },
            daten: Default::default(),
        };
        if let Some(path) = path {
            if let Some((quelle, x)) = bewehrung::lokal(path)? {
                a.eigen = Some(quelle.bezug.projekt_id);
                a.achsen.clear();
                a.daten = x;
            } else {
                let b = a.plan(p)?;
                a.daten = bewehrung::lesen(path, &b)?;
            }
        }
        a.daten.pruefen(&a.plan(p)?)?;
        a.zuordnen(stand, "Stand bei der Übernahme des Fachentwurfs");
        Ok(a)
    }
    pub fn zuordnen(&mut self, stand: &Stand, anlass: &str) {
        for b in bewehrung::Bereich::ALLE {
            if !self.daten.laeufe(b).is_empty() {
                self.abgleich.insert(
                    b.titel().into(),
                    Abgleich {
                        fachstand: fachstand(stand, b),
                        anlass: anlass.into(),
                    },
                );
            }
        }
    }
    pub fn basis(s: &Stand, b: bewehrung::Bereich) -> String {
        fachstand(s, b)
    }
    pub fn verschieden(&self, s: &Stand, b: bewehrung::Bereich) -> bool {
        !self.daten.laeufe(b).is_empty()
            && self
                .abgleich
                .get(b.titel())
                .is_none_or(|a| a.fachstand != fachstand(s, b))
    }
    pub fn passt_zu(&self, s: &Stand, p: &Plan, b: bewehrung::Bereich) -> bool {
        self.aktuell(&s.system, p, b) && !self.verschieden(s, b)
    }
    pub fn plan(&self, p: &Plan) -> R<bewehrung::Plan> {
        self.passt(p, "rebar-")?;
        if let Some(id) = &self.eigen {
            let mut b = bewehrung::Plan::lokal(id.clone());
            b.aktualisiere(&self.daten);
            return Ok(b);
        }
        let b = if let Some(datei) = &p.pfad {
            bewehrung::Plan::oeffnen(datei, &AtomicBool::new(false))?
        } else {
            let q = &p.bezug;
            let quelle = bewehrung::Bezug {
                projekt_id: q.projekt_id.clone(),
                revision: q.revision.clone(),
                digest: q.digest.clone(),
                beispiel: q.beispiel,
            };
            bewehrung::tragwerk(
                quelle,
                p.name.clone(),
                self.achsen
                    .iter()
                    .map(|t| (t.id.clone(), t.art.clone(), 0, t.punkte, t.b, t.h))
                    .collect(),
            )?
        };
        let q = &b.bezug;
        gleich(&p.bezug, &q.projekt_id, &q.revision, &q.digest, q.beispiel)?;
        if p.modell != b.modell && !p.lokal() {
            return Err("Modellkennung der Bewehrung weicht ab.".into());
        }
        Ok(b)
    }
    pub fn neuere_achsen(&mut self, s: &System) {
        if self.eigen.is_none() && self.quelle.projekt_id.starts_with("struct-local-") {
            self.achsen = achsen(s);
        }
    }
    pub fn aktuell(&self, s: &System, p: &Plan, b: bewehrung::Bereich) -> bool {
        if self.quelle != p.bezug {
            return false;
        }
        let kennungen = self.daten.laeufe(b);
        if kennungen.is_empty() {
            return true;
        }
        let lauf = s.stand(p);
        s.bestaetigt == lauf && kennungen.iter().all(|l| *l == lauf)
    }
}
impl Holz {
    pub fn anlegen(p: &Plan, s: &System, path: Option<&Path>) -> R<Self> {
        p.aktuell()?;
        let mut a = Self {
            abgleich: Default::default(),
            quelle: p.bezug.clone(),
            eigen: None,
            achsen: vec![],
            daten: Default::default(),
        };
        if let Some(f) = path {
            if let Some(b) = holzwerk::eigen(f)? {
                a.eigen = Some(b.bezug.projekt_id)
            }
            a.daten = holzwerk::lesen(f, &a.plan(p)?)?;
        } else {
            a.daten = holzwerk::Stand::neu(&a.plan(p)?);
            if !s.name.is_empty() {
                a.daten.werk.projekt.name = s.name.clone()
            }
        }
        Ok(a)
    }
    pub fn plan(&self, p: &Plan) -> R<holzwerk::Plan> {
        self.passt(p, "timber-")?;
        if let Some(path) = &p.pfad {
            let b = holzwerk::Plan::oeffnen(path, &AtomicBool::new(false))?;
            let q = &b.bezug;
            gleich(&p.bezug, &q.projekt_id, &q.revision, &q.digest, q.beispiel)?;
            Ok(b)
        } else {
            Ok(holzwerk::Plan::lokal(
                self.eigen
                    .clone()
                    .unwrap_or_else(|| format!("timber-{}", p.bezug.projekt_id)),
                self.daten.werk.projekt.name.clone(),
            ))
        }
    }
    pub fn konflikte(&self, s: &System) -> Vec<String> {
        self.daten
            .werk
            .projekt
            .gruppen
            .iter()
            .flat_map(|g| {
                g.teile.iter().filter_map(|t| {
                    let q = t.tragwerk.as_ref()?;
                    let id = &q.id;
                    (!werkbezug_ok(t, s)).then(|| {
                        format!(
                            "{} · {id} · Tragwerksgeometrie, Werkstoff oder Revision geändert",
                            g.id
                        )
                    })
                })
            })
            .collect()
    }
}
fn holzstand(t: &Körper, s: &System) -> String {
    let grund = crate::system::hash(&(
        &s.revision,
        &t.id,
        t.rolle,
        t.punkte,
        t.versatz,
        t.b,
        t.h,
        &t.material,
        &t.bogen,
        t.flaeche,
        &t.stahlprofil,
        &t.kaltprofil,
    ));
    if !t.flaeche && t.beton_gurt.is_none() && !s.profile.contains_key(&t.id) {
        return grund;
    }
    crate::system::hash(&(
        grund,
        &t.kontur,
        &t.aussparungen,
        &t.loecher,
        s.profile.get(&t.id),
        s.schichtplatten.get(&t.id),
        &t.beton_gurt,
    ))
}
pub(super) fn werkbezug_ok(t: &holzwerk::Teil, s: &System) -> bool {
    t.tragwerk.as_ref().is_none_or(|q| {
        s.teile
            .iter()
            .find(|x| x.id == q.id)
            .is_some_and(|x| holzstand(x, s) == q.stand)
            && t.plan_id.as_ref().is_none_or(|id| id == &q.id)
    })
}
pub fn holzteil(s: &System, id: &str, p: &holzwerk::Plan) -> R<holzwerk::Teil> {
    let t = s
        .teile
        .iter()
        .find(|t| t.id == id)
        .ok_or("Bitte einen geraden Holzstab oder eine ebene Tafel in 3D wählen.")?;
    if t.flaeche {
        return holzplatte::rohteil(s, t, p);
    }
    if t.bogen.is_some()
        || t.stahlprofil.is_some()
        || t.kaltprofil.is_some()
        || t.beton_gurt.is_some()
    {
        return Err(
            "Für den Abbund aus einer Stabachse ist ein gerader Rechteckstab erforderlich.".into(),
        );
    }
    let [a, b] = t.punkte.ok_or("Stabachse fehlt.")?;
    let delta = crate::system::minus(b, a);
    let l = crate::fem::norm(delta);
    if l < 0.001 {
        return Err("Stablänge fehlt.".into());
    }
    let start = crate::system::plus(a, t.versatz.unwrap_or_default()).map(|x| x * 1000.);
    holzwerk::Teil::aus_tragwerk(
        p,
        id,
        holzstand(t, s),
        s.revision.clone(),
        t.material.clone(),
        [l * 1000., t.b * 1000., t.h * 1000.],
        start,
        crate::stabschnitt::achsen(delta),
    )
}
pub fn pruefen(p: &Plan, s: &Stand) -> R<()> {
    if let Some(b) = &s.bewehrung {
        b.daten.pruefen(&b.plan(p)?)?;
        if b.abgleich.iter().any(|(name, v)| {
            !bewehrung::Bereich::ALLE.iter().any(|t| t.titel() == name)
                || v.fachstand.is_empty()
                || v.anlass.trim().is_empty()
                || v.anlass.len() > 4096
        }) {
            return Err("Angaben zum Fachabgleich sind unvollständig.".into());
        }
    }
    if let Some(h) = &s.holzwerk {
        h.daten.pruefen(&h.plan(p)?)?
    }
    if s.facharchiv.len() > 64
        || s.facharchiv.iter().any(|a| {
            a.quelle().projekt_id != p.bezug.projekt_id || a.quelle().beispiel || p.bezug.beispiel
        })
    {
        return Err(
            "Facharchiv gehört nicht zu diesem Projekt oder umfasst mehr als 64 Stände.".into(),
        );
    }
    Ok(())
}
pub fn bei_revision(alt: &Stand, neu: &mut Stand, p: &Plan) {
    if alt
        .facharchiv
        .iter()
        .any(|a| a.quelle().projekt_id != p.bezug.projekt_id)
    {
        return;
    }
    neu.facharchiv = alt.facharchiv.clone();
    if let Some(x) = &alt.bewehrung {
        if x.quelle.projekt_id == p.bezug.projekt_id {
            neu.facharchiv.push(Archiv::Bewehrung(x.clone()))
        }
    }
    if let Some(x) = &alt.holzwerk {
        if x.quelle.projekt_id == p.bezug.projekt_id {
            neu.facharchiv.push(Archiv::Holzwerk(x.clone()))
        }
    }
}

pub fn bericht(s: &Stand, p: &Plan, out: &mut serde_json::Value) {
    use serde_json::json;
    if s.bewehrung.is_none() && s.holzwerk.is_none() {
        return;
    }
    let eisen=s.bewehrung.as_ref().map(|b|{
        let module:Vec<_>=bewehrung::Bereich::ALLE.iter().map(|&z|{
            let laeufe=b.daten.laeufe(z);
            json!({"area":z.titel(),"references":laeufe,"basis":b.abgleich.get(z.titel()),"currentBasis":fachstand(s,z),"state":if laeufe.is_empty(){"no-run"}else if b.passt_zu(s,p,z){"linked"}else{"outdated"}})
        }).collect();
        json!({"source":b.quelle,"independentSource":b.eigen,"items":b.daten.anzahl(),"assignments":module,"digest":crate::system::hash(&b.daten)})
    });
    let holz=s.holzwerk.as_ref().map(|h|{
        let g:Vec<_>=h.daten.werk.projekt.gruppen.iter().map(|g|json!({
            "group":g.id,"revision":g.revision,
            "parts":g.teile.iter().map(|t|json!({"part":t.id,"source":t.objekt(),"originMm":t.basis().map(|_|t.einbau()),"sizeMm":t.mass,"rotationDeg":t.drehung,"geometryConfirmed":t.geometrie(),"drillings":t.bohrungen.len()})).collect::<Vec<_>>(),
            "fasteners":g.stifte.len(),"findings":g.funde()
        })).collect();
        json!({"source":h.quelle,"independentSource":h.eigen,"outdated":h.konflikte(&s.system),"assemblies":g,"digest":crate::system::hash(&h.daten.werk.projekt)})
    });
    out["detailing"] = json!({"schema":"kionov.struct-detailing/1","run":s.system.stand(p),"reinforcement":eisen,"workshop":holz,"designApproved":false,"release":null});
}

pub fn bauteilliste(p: &Plan, s: &Stand, path: &Path) -> R<()> {
    use std::{fmt::Write as _, io::Write as _};
    p.aktuell()?;
    if !path
        .extension()
        .is_some_and(|x| x.eq_ignore_ascii_case("csv"))
    {
        return Err("Neuer Dateiname mit .csv erforderlich.".into());
    }
    if s.system.teile.is_empty() {
        return Err("Noch keine Bauteile erfasst.".into());
    }
    let mut t=String::from("\u{feff}Projekt;Revision;Modellstand;Bauteil;Geschoss;Rolle;Material;Querschnitt;Gerade Achse [m];Breite bzw. Dicke [m];Höhe [m];Bezug\r\n");
    let zelle = |s: &str| {
        let schutz = if s.trim_start().starts_with(['=', '+', '-', '@']) {
            "'"
        } else {
            ""
        };
        format!("\"{schutz}{}\"", s.replace('"', "\"\""))
    };
    let k = s.system.stand(p);
    for b in &s.system.teile {
        let zahl = |x: f64| {
            if x > 0. && x.is_finite() {
                format!("{x:.6}").replace('.', ",")
            } else {
                String::new()
            }
        };
        let l = if b.flaeche || b.bogen.is_some() {
            String::new()
        } else {
            b.punkte
                .map(|[a, b]| zahl(crate::fem::norm(crate::system::minus(a, b))))
                .unwrap_or_default()
        };
        let q = if let Some(v) = &b.stahlprofil {
            serde_json::to_string(v).unwrap_or_default()
        } else if let Some(v) = &b.kaltprofil {
            serde_json::to_string(v).unwrap_or_default()
        } else if b.flaeche {
            "Fläche".into()
        } else if b.beton_gurt.is_some() {
            "Plattenbalken".into()
        } else {
            "Rechteck".into()
        };
        let _ = write!(
            t,
            "{};{};{};{};{};{:?};{};{};{};{};{};{}\r\n",
            zelle(&p.bezug.projekt_id),
            zelle(&s.system.revision),
            k,
            zelle(&b.id),
            zelle(&b.geschoss),
            b.rolle,
            zelle(&b.material),
            zelle(&q),
            l,
            zahl(b.b),
            if b.flaeche { String::new() } else { zahl(b.h) },
            if p.index(&b.id).is_some() {
                "PLAN"
            } else {
                "lokal"
            }
        );
    }
    let mut f = std::fs::OpenOptions::new()
        .create_new(true)
        .write(true)
        .open(path)
        .map_err(|e| e.to_string())?;
    f.write_all(t.as_bytes())
        .and_then(|_| f.sync_all())
        .map_err(|e| e.to_string())?;
    drop(f);
    if std::fs::read(path).map_err(|e| e.to_string())? != t.as_bytes() {
        return Err("Wiederlesen der Liste fehlgeschlagen.".into());
    }
    Ok(())
}

/// Nur die Formaterkennung. Die eigentliche Prüfung erfolgt immer im
/// zugehörigen vollständigen Leser mit Bezug auf die geöffnete Quelle.
pub fn fremd(path: &Path) -> R<Option<usize>> {
    use std::io::Read;
    #[derive(Deserialize)]
    struct Kopf {
        format: String,
        modul: String,
    }
    let f = std::fs::File::open(path).map_err(|e| e.to_string())?;
    let m = f.metadata().map_err(|e| e.to_string())?;
    if !m.is_file() || m.len() > 192 * 1024 * 1024 {
        return Err("Reguläre Entwurfsdatei bis 192 MiB auswählen.".into());
    }
    let kopf: Kopf = serde_json::from_reader(f.take(192 * 1024 * 1024 + 1))
        .map_err(|e| format!("Fachentwurf nicht lesbar. {e}"))?;
    match (kopf.format.as_str(), kopf.modul.as_str()) {
        ("kionov.fach/1", "struct") => Ok(None),
        ("kionov.fach/1" | "kionov.rebar/1", "rebar") => Ok(Some(BEWEHRUNG)),
        ("kionov.fach/1", "timber") => Ok(Some(WERK)),
        _ => Err("Unbekannter Modultyp oder Entwurfsstand.".into()),
    }
}
pub fn seite(name: &str) -> R<usize> {
    let s = name.trim().to_lowercase();
    Ok(match s.as_str() {
        "modell" => 0,
        "lasten" | "lastmanager" => 2,
        "fem" => 3,
        "ergebnisse" => 4,
        "messfelder" | "feldpruefung" => 38,
        "holzwerk" | "timber" | "abbund" => WERK,
        "rebar" => BEWEHRUNG,
        _ => crate::nachweise::BEREICHE
            .iter()
            .find(|(n, _, id, _)| *id == s || n.to_lowercase() == s)
            .map(|(_, i, _, _)| *i)
            .or_else(|| {
                crate::nachweise::liste(&Stand::default())
                    .iter()
                    .find(|f| f.name.to_lowercase() == s)
                    .map(|f| f.id)
            })
            .ok_or("Fachbereich unbekannt. --help zeigt die Auswahl.")?,
    })
}
#[cfg(test)]
pub(crate) mod tests;
