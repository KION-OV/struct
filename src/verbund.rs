//! EC4 · Vollbetongurt und Stahl-I-Träger im positiven Momentenbereich.
use crate::{
    bilanz::Rolle,
    fem::{norm, Lauf, Netz},
    stabschnitt,
    system::{hash, minus, Körper, System, R},
};
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use std::collections::BTreeMap;
mod lauf;
mod querschnitt;
mod sicht;
#[cfg(test)]
mod tests;
pub use sicht::Sicht;
type Fem<'a> = Option<(&'a Netz, &'a Lauf)>;
const DE: &str = "DIN EN 1994-1-1:2010-12 + DIN EN 1994-1-1/NA:2010-12";
const AT: &str = "ÖNORM EN 1994-1-1:2005-06-01 + ÖNORM B 1994-1-1:2007-02-01";
const ES: f64 = 210000.;
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct Eingabe {
    pub land: String,
    pub region: String,
    pub norm: String,
    pub geltung: String,
    pub parameter: String,
    pub probe: bool,
    pub traeger: Vec<Traeger>,
}
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct Traeger {
    pub id: String,
    pub material: String,
    pub platte: String,
    pub bau: String,
    pub duebel: String,
    pub gzg: String,
    pub lasten: String,
    pub h: f64,
    pub links: f64,
    pub rechts: f64,
    pub lastbreite: f64,
    pub stahlwichte: f64,
    pub betonwichte: f64,
    pub frisch: f64,
    pub schalung: Option<f64>,
    pub montage: Option<f64>,
    pub gamma_g: f64,
    pub gamma_q: f64,
    pub gestuetzt: bool,
    pub fy: f64,
    pub fck: f64,
    pub ecm: f64,
    pub fyk: f64,
    pub gm: f64,
    pub gc: f64,
    pub gs: f64,
    pub acc: f64,
    pub d: f64,
    pub hoehe: f64,
    pub kopf: f64,
    pub dicke: f64,
    pub fu: f64,
    pub gv_stahl: f64,
    pub gv_beton: f64,
    pub reihen: u32,
    pub abstand: f64,
    pub je_haelfte: u32,
    pub rand: f64,
    pub deckung: f64,
    pub unten: f64,
    pub quer_d: f64,
    pub quer_s: f64,
    pub as_oben: f64,
    pub as_biegung: Option<f64>,
    pub v_anteil: Option<f64>,
    pub cot: f64,
    pub nu: f64,
    pub rho_min: f64,
    pub kriechen: Option<f64>,
    pub schwinden: Option<f64>,
    pub zulaessig: [f64; 4],
    pub ueberhoehung: Option<f64>,
    pub stahl_limit: f64,
    pub beton_limit: f64,
    pub fct: f64,
    pub anteile: BTreeMap<usize, Anteil>,
    pub national: bool,
    pub gehalten: bool,
    pub details: bool,
    pub nutzung: bool,
    pub stand: String,
}
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct Anteil {
    pub zeile: String,
    pub art: Art,
    pub lang: Option<f64>,
}
#[derive(Clone, Copy, Debug, Default, PartialEq, Serialize, Deserialize, Eq)]
pub enum Art {
    #[default]
    Offen,
    Stahl,
    Platte,
    Ausbau,
    Nutzlast,
}
#[derive(Clone, Copy, Debug, Serialize)]
struct Stahl {
    b: f64,
    h: f64,
    tw: f64,
    tf: f64,
    r: f64,
    a: f64,
    iy: f64,
}
fn positiv(x: f64) -> bool {
    x.is_finite() && x > 0.
}
fn ok(x: Option<f64>) -> bool {
    x.is_some_and(|x| x.is_finite() && x >= 0.)
}
fn pruefe(a: &mut Vec<String>, gut: bool, info: &str) {
    if !gut {
        a.push(info.into())
    }
}
impl Stahl {
    fn lesen(t: &Körper) -> R<Self> {
        let p = serde_json::to_value(
            t.stahlprofil
                .as_ref()
                .ok_or("Stahlprofil I/H am Stab eingeben")?,
        )
        .map_err(|x| x.to_string())?;
        if !matches!(p["form"].as_str(), Some("Walz" | "Geschweisst")) {
            return Err("Nur symmetrische gewalzte oder geschweißte I/H-Profile".into());
        }
        let [a, iy, ..] = t.stabwerte()?;
        let wert = |key: &str| p[key].as_f64().ok_or("Profilabmessung fehlt");
        Ok(Self {
            b: t.b * 1000.,
            h: t.h * 1000.,
            tw: wert("steg_mm")?,
            tf: wert("gurt_mm")?,
            r: wert("radius_mm")?,
            a: a * 1e6,
            iy: iy * 1e12,
        })
    }
}
impl Traeger {
    fn key(&self, e: &Eingabe, run: &str) -> String {
        let mut t = self.clone();
        t.stand.clear();
        hash(&(
            "EC4-1",
            run,
            &e.land,
            &e.region,
            &e.norm,
            &e.geltung,
            &e.parameter,
            e.probe,
            t,
        ))
    }
    fn basis<'a>(&self, e: &Eingabe, s: &'a System, run: &str) -> R<(&'a Körper, Stahl, f64)> {
        let de = e.land == "DE";
        let n = s.norm.as_ref().ok_or("EN 1990 klassifizieren")?;
        if run.is_empty()
            || run != s.bestaetigt
            || s.iteration.is_some()
            || n.country != e.land
            || n.region != e.region
            || n.generation != 1
            || n.probe && !e.probe
            || !matches!(e.land.as_str(), "DE" | "AT")
            || e.norm != if de { DE } else { AT }
        {
            return Err("Bestätigten linearen Stand mit passendem Land, Region, Prüfstatus und erster Normgeneration verwenden".into());
        }
        if [
            &e.region,
            &e.parameter,
            &e.geltung,
            &self.material,
            &self.platte,
            &self.bau,
            &self.duebel,
            &self.gzg,
            &self.lasten,
        ]
        .iter()
        .any(|a| a.trim().is_empty())
        {
            return Err("Quellen und Belege zu nationaler Geltung, Material, Platte, Bauablauf, Lasten, Verbund und Gebrauch ergänzen".into());
        }
        let t = s
            .teile
            .iter()
            .find(|t| t.id == self.id)
            .ok_or("Modellstab auswählen")?;
        if t.rolle != Rolle::Tragend
            || t.gesperrt
            || t.flaeche
            || t.bogen.is_some()
            || t.verhalten.is_some()
            || t.e_gpa != 210.
            || t.versatz != Some([0.; 3])
            || e.traeger.iter().filter(|v| v.id == self.id).count() != 1
        {
            return Err("Eindeutiger horizontaler Stahlstab mit E = 210 GPa ohne Sonderverhalten oder Versatz erforderlich".into());
        }
        let [a, b] = t.punkte.ok_or("Stabachse fehlt")?;
        let l = norm(minus(b, a));
        if (a[2] - b[2]).abs() > 1e-8 || !positiv(l) {
            return Err("Horizontaler Einfeldträger erforderlich".into());
        }
        if ![
            self.links,
            self.rechts,
            self.lastbreite,
            self.h,
            self.stahlwichte,
            self.betonwichte,
            self.frisch,
            self.fyk,
            self.fu,
            self.d,
            self.kopf,
            self.dicke,
            self.hoehe,
            self.rand,
            self.deckung,
            self.unten,
            self.quer_d,
            self.quer_s,
            self.as_oben,
            self.rho_min,
            self.fct,
            self.beton_limit,
            self.stahl_limit,
        ]
        .into_iter()
        .chain(self.zulaessig)
        .all(positiv)
            || ![
                self.montage,
                self.schalung,
                self.kriechen,
                self.schwinden,
                self.ueberhoehung,
                self.as_biegung,
                self.v_anteil,
            ]
            .into_iter()
            .all(ok)
        {
            return Err("Positive Geometrie, Material und Grenzwerte sowie explizite Bau-, Platten- und Langzeitangaben erforderlich".into());
        }
        if ![
            self.gm,
            self.gc,
            self.gs,
            self.gv_stahl,
            self.gv_beton,
            self.gamma_g,
            self.gamma_q,
        ]
        .iter()
        .all(|v| (1.0..=3.).contains(v))
            || !(0.0 < self.acc
                && self.acc <= 1.
                && self.nu > 0.
                && self.nu <= 1.
                && self.rho_min <= 0.05)
            || !(1.0..=2.).contains(&self.cot)
            || de
                && (self.gv_stahl != 1.25
                    || self.gv_beton != 1.5
                    || self.gm != 1.
                    || self.cot != 1.2)
        {
            return Err("Teilbeiwerte, αcc, ν, ρmin und cot θ prüfen. DE · γV Stahl 1,25 und Beton 1,50, γM0 1,0 und cot θ 1,2".into());
        }
        if !(235.0..=355.).contains(&self.fy)
            || !(20.0..=50.).contains(&self.fck)
            || !(20000.0..=50000.).contains(&self.ecm)
            || !(400.0..=600.).contains(&self.fyk)
            || !(16.0..=25.).contains(&self.d)
            || !(350.0..=600.).contains(&self.fu)
            || self.fct >= self.fck
            || self.stahl_limit > self.fy
            || self.beton_limit > self.fck
            || self.schwinden.unwrap() > 3.
            || self.ueberhoehung.unwrap() > l * 10.
            || !(70.0..=85.).contains(&self.stahlwichte)
            || !(20.0..=28.).contains(&self.betonwichte)
            || !(20.0..=30.).contains(&self.frisch)
        {
            return Err("Normalbeton C20/25 bis C50/60, Stahl bis S355, Betonstahl, Wichten, Spannungsgrenzen und Schwindmaß in ‰ prüfen".into());
        }
        if self.quer_s <= self.quer_d
            || !(4.0..=40.).contains(&self.quer_d)
            || self.h > 1000.
            || self.h < 70.
            || self.as_oben >= self.h * 100.
            || self.kriechen.unwrap() > 10.
            || self.fct > 0.25 * self.fck
            || self.v_anteil.unwrap() > 1.
            || self.lastbreite > 100.
            || self.links > 100000.
            || self.rechts > 100000.
            || self.schalung.unwrap() > 1e5
            || self.montage.unwrap() > 1e5
        {
            return Err(
                "Maße, Bewehrung, Spannungen oder Lastfaktoren außerhalb des Rechenbereichs".into(),
            );
        }
        if !(1..=2).contains(&self.reihen)
            || !(2..=1000).contains(&self.je_haelfte)
            || self.rand >= 250. * l
            || self.reihen == 1 && self.abstand != 0.
            || self.reihen == 2 && self.abstand < 2.5 * self.d
            || self.h <= self.hoehe
            || self.hoehe <= self.dicke
            || self.dicke < 0.4 * self.d
            || self.kopf < 1.5 * self.d
            || self.hoehe < 4. * self.d
            || self.lastbreite * 1000. > self.links + self.rechts + self.abstand + 1e-5
        {
            return Err(
                "Dübelhöhe ≥ 4d, Kopf, Reihen, Einzugsbreite und Plattenhöhe prüfen".into(),
            );
        }
        Ok((t, Stahl::lesen(t)?, l))
    }
}
pub fn ausgabe(e: &Eingabe, s: &System, run: &str, m: &Netz, l: &Lauf) -> Value {
    let rows: Vec<_> = e
        .traeger
        .iter()
        .map(|t| {
            let mut v = t
                .rechnen(e, s, run, Some((m, l)))
                .unwrap_or_else(|x| json!({"blocked":x,"criteriaMet":false}));
            v["id"] = json!(t.id);
            v
        })
        .collect();
    json!({"schema":"kionov.composite-beams/1","generation":1,"run":run,"input":e,"members":rows,"units":"mm, mm², mm⁴, MPa, kN, kNm, kN/m. Spannweite und Einzugsbreite in m. Schwinden in ‰.","designApproved":false,"scope":"Linearer Einfeldträger unter Gleichlast. FEM mit Stahl-EI nur zur Schnittkraftermittlung. Verformungen separat nach Bauphasen, keine globale Verbundsteifigkeit."})
}
