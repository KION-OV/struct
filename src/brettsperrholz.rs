//! KLH®-CLT im gemeinsamen Schalenmodell. Der mechanische Aufbau ist Teil
//! des Systems und seines Prüfwertes, die Bemessung bleibt separat prüfbar.
use crate::{
    bilanz::Rolle,
    fem::{norm, Lauf, Netz, Punkt},
    norm::{Ansatz, Art, Fall},
    polygon::{dot, ringe, Rand},
    system::{hash, kreuz, minus, Körper, System, R},
};
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use std::collections::{BTreeMap, BTreeSet};

mod laminat;
pub use laminat::Aufbau;
use laminat::{Lage, Modell, Schnitt};
mod bild;
mod gebrauch;
mod lauf;
mod netz;
mod sicht;
mod tragwerk;
pub use sicht::Sicht;
#[cfg(test)]
mod pruefung;
type Fem<'a> = Option<(&'a Netz, &'a Lauf)>;

const DE: &str = "DIN EN 1995-1-1:2010-12 + A2:2014-07 + DIN EN 1995-1-1/NA:2013-08";
const AT: &str = "ÖNORM EN 1995-1-1:2019-06-01 + ÖNORM B 1995-1-1:2023-08-15";
const ETA: &str = "KLH®-CLT · ETA-06/0138 vom 18.01.2021, Anhänge 2 bis 4";
const ETA_LINK: &str = "https://www.klh.at/wp-content/uploads/2019/07/klh-eta-de.pdf";
const DOP_LINK: &str =
    "https://www.klh.at/wp-content/uploads/2026/10/klh-leistungserklaerung-2026.pdf";
const SCOPE:&str="Einzelne ebene, symmetrische KLH-Platte aus gekreuzten Nadelholzbrettern in NK 1 oder 2. Linear-elastische schubnachgiebige FEM. Querschnitt und Verformung unter ruhenden Einwirkungen. Lager, Anschlüsse, Stabilität, Schwingungen, Brand und außergewöhnliche Bemessung gesondert untersuchen.";
const EPS: f64 = 1e-7;
fn ok(x: f64, min: f64, max: f64) -> bool {
    (min..=max).contains(&x)
}
fn beleg(s: &str) -> bool {
    (6..=3000).contains(&s.trim().len())
}
fn nah(a: f64, b: f64) -> bool {
    (a - b).abs() <= EPS * (1. + a.abs().max(b.abs()))
}

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Eingabe {
    land: String,
    region: String,
    norm: String,
    geltung: String,
    probe: bool,
    dauer: BTreeMap<String, Einwirkung>,
    platten: BTreeMap<String, Platte>,
}
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
enum Dauer {
    #[default]
    Offen,
    Staendig,
    Lang,
    Mittel,
    Kurz,
    Wind,
    SehrKurz,
}
impl Dauer {
    fn kmod(self, k: [f64; 5]) -> f64 {
        match self {
            Self::Offen => 0.,
            Self::Staendig => k[0],
            Self::Lang => k[1],
            Self::Mittel => k[2],
            Self::Kurz => k[3],
            Self::Wind => (k[3] + k[4]) * 0.5,
            Self::SehrKurz => k[4],
        }
    }
}
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct Einwirkung {
    klasse: Dauer,
    beleg: String,
}
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct National {
    quelle: String,
    gamma_m: f64,
    kmod: [f64; 5],
    kdef: f64,
    eta_anwendbar: bool,
}
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct Platte {
    name: String,
    aufbau: Aufbau,
    nk: u8,
    at: Option<National>,
    breite_mm: [f64; 2],
    kv: [f64; 2],
    detail: String,
    masse: String,
    gzg: Grenzen,
    stand: String,
}
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct Grenzen {
    quelle: String,
    netto: Netto,
    l_durch_n: [[f64; 3]; 2],
    zwischenauflager_m: [Vec<f64>; 2],
}
#[derive(Clone, Copy, Debug, PartialEq, Default, Serialize, Deserialize)]
enum Netto {
    #[default]
    Offen,
    Quasi,
    Charakteristisch,
}

fn teil<'a>(s: &'a System, id: &str) -> R<&'a Körper> {
    let mut teile = s.teile.iter().filter(|t| t.id == id);
    let t = teile
        .next()
        .ok_or("Schale im aktuellen Modell nicht vorhanden. Alte Zuordnung entfernen.")?;
    if teile.next().is_some()
        || !t.flaeche
        || t.rolle != Rolle::Tragend
        || t.gesperrt
        || t.bogen.is_some()
        || t.stahlprofil.is_some()
        || t.kaltprofil.is_some()
        || t.beton_gurt.is_some()
        || t.g_gpa.is_some()
        || t.bettung.is_some()
        || s.profile.contains_key(id)
        || s.profile.values().any(|a| a.ids.iter().any(|q| q == id))
    {
        return Err(
            "Eine eindeutige tragende ebene Schale ohne Bettung oder Sonderprofil auswählen."
                .into(),
        );
    }
    Ok(t)
}
impl Aufbau {
    fn abgleich(&self, t: &Körper) -> R<(Schnitt, [Punkt; 3], String)> {
        if !beleg(&self.produktbeleg) || t.material.trim().is_empty() {
            return Err("PLAN-Material und Produktnachweis für Holzart, Werk, Aufbau und Ausführung angeben.".into());
        }
        let mut q = self.schnitt()?;
        if !nah(t.b * 1000., q.hoehe_mm) {
            return Err(format!(
                "Die Tragplatte misst {:.2} mm, die eingegebenen Lagen ergeben {:.2} mm.",
                t.b * 1000.,
                q.hoehe_mm
            ));
        }
        let r = ringe(t)?;
        let b = Rand::neu(&r, &[], &[])?.achsen;
        let a = self.achsen(b);
        for j in 0..2 {
            let v = r[0].iter().map(|p| dot(minus(*p, r[0][0]), a[j]));
            q.mass_m[j] =
                v.clone().fold(f64::NEG_INFINITY, f64::max) - v.fold(f64::INFINITY, f64::min);
            let max = if j == usize::from(self.querformat) {
                16.50
            } else if self.werk_w {
                3.50
            } else {
                2.98
            };
            if !ok(q.mass_m[j], 0.01, max + EPS) {
                return Err(format!("Plattenmaß in {} von {:.3} m prüfen. Das gewählte Werk und Format erlauben höchstens {max:.2} m. Getrennte Elemente mit Fugen modellieren.",["x","y"][j],q.mass_m[j]));
            }
        }
        let name = t.material.trim().to_ascii_lowercase();
        if ![
            "holz",
            "clt",
            "bsp",
            "klh",
            "cross laminated timber",
            "cross-laminated timber",
        ]
        .iter()
        .any(|u| name.contains(u))
        {
            return Err(
                "Im Tragmodell zuerst die CLT-Produktschicht als Holzbauteil zuordnen.".into(),
            );
        }
        if let Some((slug, _, _)) = laminat::TYPEN
            .iter()
            .find(|t| laminat::typname(t.0).eq_ignore_ascii_case(&name))
        {
            if self.katalog().is_none_or(|(id, _)| id != *slug) {
                return Err(
                    "Die DL-Typenbezeichnung in PLAN und die Lagenfolge widersprechen sich.".into(),
                );
            }
        }
        let key = hash(&("klh-2021-1", &t.id, &t.material, t.b, &r, b));
        Ok((q, b, key))
    }
}
/// Aufgerufen nach dem Vermaschen und vor jeder Systemrechnung, unabhängig
/// davon, ob im aktuellen Entwurf schon Nachweisparameter vorhanden sind.
pub(crate) fn einsetzen(s: &System, m: &mut Netz) -> R<()> {
    if s.schichtplatten.is_empty() {
        return Ok(());
    }
    let mut felder = BTreeMap::<&str, Vec<usize>>::new();
    for (i, (_, _, id)) in m.schalen.iter().enumerate() {
        if s.schichtplatten.contains_key(id) {
            felder.entry(id).or_default().push(i);
        }
    }
    for (id, a) in &s.schichtplatten {
        let t = teil(s, id).map_err(|e| format!("{id} · {e}"))?;
        let (q, b, key) = a.abgleich(t).map_err(|e| format!("{id} · {e}"))?;
        if key != a.geometrie
            || t.e_gpa != 12.
            || t.nu != Some(0.)
            || m.rahmen.get(id) != Some(&b)
            || m.material.get(id) != Some(&[12e6, 0.])
            || felder.get(id.as_str()).is_none_or(|v| {
                v.iter().any(|i| {
                    let (nodes, d, _) = &m.schalen[*i];
                    nodes.len() != 3 || m.segmentbasis.contains_key(i) || !nah(*d, t.b)
                })
            })
        {
            return Err(format!("{id} · Geometrie, Material oder Schalenachsen geändert. Brettsperrholz prüfen und Aufbau erneut ins System übernehmen."));
        }
        m.orthotrop.insert(id.clone(), q.matrix);
    }
    Ok(())
}

impl Eingabe {
    fn neu(s: &System) -> Self {
        let mut v = Self::default();
        if let Some(n) = &s.norm {
            v.land = n.country.clone();
            v.region = n.region.clone();
            v.probe = n.probe;
            v.norm = if v.land == "DE" { DE } else { AT }.into();
            for (k, a) in &n.aktionen {
                if a.art != Art::Ad {
                    v.dauer.insert(
                        k.clone(),
                        if a.art == Art::G {
                            Einwirkung {
                                klasse: Dauer::Staendig,
                                beleg: a.quelle.clone(),
                            }
                        } else {
                            Einwirkung::default()
                        },
                    );
                }
            }
        }
        v
    }
    fn pruefen<'a>(&self, s: &'a System, run: &str) -> R<&'a Ansatz> {
        let n = s
            .norm
            .as_ref()
            .ok_or("Erst die Einwirkungen klassifizieren.")?;
        if run.is_empty()
            || run != s.bestaetigt
            || s.iteration.is_some()
            || n.generation != 1
            || n.country != self.land
            || n.region != self.region
            || n.probe && !self.probe
            || !matches!(self.land.as_str(), "AT" | "DE")
            || self.norm != if self.land == "DE" { DE } else { AT }
        {
            return Err("Land, Region, erste EC5-Generation, Prüfstatus und bestätigten linearen Rechenstand abgleichen.".into());
        }
        if !beleg(&self.geltung) {
            return Err("Bauaufsichtliche Geltung, Ausgabe und Produktanwendung belegen.".into());
        }
        for (k, a) in n.aktionen.iter().filter(|(_, a)| a.art != Art::Ad) {
            let t = self
                .dauer
                .get(k)
                .ok_or_else(|| format!("{k} · Angabe zur Einwirkungsdauer fehlt."))?;
            if !beleg(&t.beleg)
                || t.klasse == Dauer::Offen
                || (a.art == Art::G) != (t.klasse == Dauer::Staendig)
                || self.land == "AT" && t.klasse == Dauer::Wind
            {
                return Err(format!("{k} · KLED und länderspezifische Quelle prüfen. Das Windmittel ist nur für Deutschland belegt."));
            }
        }
        if self
            .dauer
            .keys()
            .any(|k| n.aktionen.get(k).is_none_or(|a| a.art == Art::Ad))
        {
            return Err("Dauerklassen mit den aktuellen Grundlasten abgleichen.".into());
        }
        Ok(n)
    }
    fn kled(&self, v: &Fall) -> R<Dauer> {
        let mut d = Dauer::Offen;
        for (k, &f) in &v.factors {
            if f != 0. {
                let u = self
                    .dauer
                    .get(k)
                    .ok_or_else(|| format!("{k} · Dauerklasse fehlt."))?;
                d = d.max(u.klasse);
            }
        }
        if d == Dauer::Offen {
            return Err("Die Kombination enthält keine wirksame Last.".into());
        }
        Ok(d)
    }
}
impl Platte {
    fn neu(s: &System, id: &str) -> Self {
        let mut aufbau = s.schichtplatten.get(id).cloned().unwrap_or_default();
        if aufbau.lagen.is_empty() {
            aufbau.drillanteil = 0.5;
            if let Some(t) = s.teile.iter().find(|t| t.id == id) {
                if let Some((slug, _, _)) = laminat::TYPEN.iter().find(|(slug, _, _)| {
                    t.material
                        .trim()
                        .eq_ignore_ascii_case(&laminat::typname(slug))
                }) {
                    aufbau.typ(slug);
                }
            }
        }
        Self {
            name: id.into(),
            aufbau,
            at: s
                .norm
                .as_ref()
                .filter(|n| n.country == "AT")
                .map(|_| National::default()),
            ..Default::default()
        }
    }
    fn uebernehmen(&mut self, s: &mut System, id: &str) -> R<()> {
        let t = teil(s, id)?;
        let (_, _, key) = self.aufbau.abgleich(t)?;
        self.aufbau.geometrie = key;
        let t = s
            .teile
            .iter_mut()
            .find(|t| t.id == id)
            .ok_or("Bauteil fehlt.")?;
        t.e_gpa = 12.;
        t.nu = Some(0.);
        s.schichtplatten.insert(id.into(), self.aufbau.clone());
        s.bestaetigt.clear();
        self.stand.clear();
        Ok(())
    }
    fn national(&self, de: bool) -> R<National> {
        if ![1, 2].contains(&self.nk) {
            return Err("Trockener Einbau in Nutzungsklasse 1 oder 2 erforderlich.".into());
        }
        if de {
            if self.at.is_some() {
                return Err("AT-Parameter im deutschen Nachweis entfernen.".into());
            }
            return Ok(National{
                quelle:"DIN EN 1995-1-1/NA:2013-08 · NA.3.5.8, Tabellen NA.1, NA.3, NA.4, NA.5, NA.5.6.2. Produktregeln nach ETA Anhang 4.".into(),
                gamma_m:1.3,kmod:[0.6,0.7,0.8,0.9,1.1],kdef:if self.nk==1{0.6}else{0.8},eta_anwendbar:true});
        }
        let a = self
            .at
            .as_ref()
            .ok_or("Österreichische Projektwerte fehlen.")?;
        if !a.eta_anwendbar
            || !a.quelle.contains("ÖNORM B 1995-1-1:2023-08-15")
            || a.quelle.contains("DIN EN")
            || a.quelle.trim().len() < 43
            || !ok(a.gamma_m, 1., 3.)
            || !ok(a.kdef, 0.01, 5.)
            || a.kmod.iter().any(|&v| !ok(v, 0.01, 2.))
            || a.kmod.windows(2).any(|p| p[0] > p[1])
        {
            return Err("AT · ÖNORM B 1995-1-1:2023-08-15 mit Abschnitten zu Brettsperrholz, γM, kmod und kdef belegen. Anwendbarkeit der ETA prüfen.".into());
        }
        Ok(a.clone())
    }
    fn key(&self, id: &str, v: &Eingabe, run: &str) -> String {
        let mut kopie = self.clone();
        kopie.stand.clear();
        hash(&(
            "klh-ec5-1",
            id,
            run,
            &v.land,
            &v.region,
            &v.norm,
            &v.geltung,
            v.probe,
            &v.dauer,
            kopie,
        ))
    }
    fn basis(&self, id: &str, v: &Eingabe, s: &System, run: &str) -> R<National> {
        v.pruefen(s, run)?;
        let a = self.national(v.land == "DE")?;
        if id.trim().is_empty()
            || self.name.trim().is_empty()
            || !beleg(&self.detail)
            || !beleg(&self.masse)
            || !beleg(&self.gzg.quelle)
            || self.gzg.netto == Netto::Offen
            || self
                .gzg
                .l_durch_n
                .iter()
                .flatten()
                .any(|&f| !ok(f, 10., 20000.))
            || self.kv.iter().any(|&x| !ok(x, 0.001, 1.))
        {
            return Err("Platte, Lastabtrag, Eigengewicht, Reduktionen kv, GZG-Grenzen, Netto-Regel und Belege ergänzen.".into());
        }
        if s.schichtplatten.get(id) != Some(&self.aufbau) {
            return Err("Dieser Aufbau fehlt im bestätigten Gesamtmodell. Erst übertragen und neu rechnen. Isotrope Ersatzwerte sind unzulässig.".into());
        }
        let (q, _, key) = self.aufbau.abgleich(teil(s, id)?)?;
        if self.aufbau.geometrie != key {
            return Err("Geometrie oder Material geändert. Zuordnung erneuern.".into());
        }
        for j in 0..2 {
            if !ok(self.breite_mm[j], 0., q.mass_m[1 - j] * 1000. + EPS) {
                return Err(
                    "Mitwirkende Breite jeweils senkrecht zur Kraftrichtung prüfen.".into(),
                );
            }
            let mut vorher = 0.;
            for &t in &self.gzg.zwischenauflager_m[j] {
                if !ok(t, vorher + 0.01, q.mass_m[j] - 0.01) {
                    return Err("Zwischenauflager in aufsteigender Reihenfolge innerhalb der Plattenabmessung angeben.".into());
                }
                vorher = t;
            }
        }
        Ok(a)
    }
}

impl Eingabe {
    pub(crate) fn ids(&self) -> impl Iterator<Item = &str> {
        self.platten.keys().map(String::as_str)
    }
}
pub fn ausgabe(v: &Eingabe, s: &System, run: &str, m: &Netz, l: &Lauf) -> Value {
    let ids: BTreeSet<_> = v.platten.keys().chain(s.schichtplatten.keys()).collect();
    let rows = ids
        .into_iter()
        .map(|id| {
            let p = v.platten.get(id);
            let mut r = p
                .ok_or("Aufbau im Modell ohne Bemessungsdaten.".to_owned())
                .and_then(|t| t.berechnen(id, v, s, run, Some((m, l))))
                .unwrap_or_else(
                    |e| json!({"blocked":e,"criteriaMet":false,"designApproved":false}),
                );
            r["memberId"] = json!(id);
            r["sourceId"] = json!(id);
            r["section"] = json!(p.map(|t| t.name.as_str()).unwrap_or(id));
            r
        })
        .collect::<Vec<_>>();
    json!({"schema":"kionov.timber-clt/1","revision":s.revision,"run":run,"input":v,"panels":rows,
        "scope":SCOPE,"product":ETA,"sources":[ETA_LINK,DOP_LINK],
        "convention":"x entlang Decklagen, y in Plattenebene rechtwinklig dazu, z = FEM-Normale. Schichten von −z nach +z. Zug positiv. N und Q in kN/m, M in kNm/m.",
        "designApproved":false})
}
