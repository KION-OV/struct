//! EC2, internes nachträglich verpresstes Spannglied im freien Einfeldträger.
use crate::{
    bilanz::Rolle,
    fem::{norm, Lauf, Netz},
    stabschnitt,
    system::{hash, minus, Körper, System, R},
};
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
mod kabel;
mod lauf;
mod schnitt;
mod sicht;
#[cfg(test)]
mod test;
pub use sicht::Sicht;
const DE: &str = "DIN EN 1992-1-1:2011-01 + A1:2015-03 + NA:2013-04 + NA/A1:2015-12";
const AT: &str = "ÖNORM EN 1992-1-1:2015-02-15 + ÖNORM B 1992-1-1:2018-01-01";
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct Eingabe {
    pub land: String,
    pub region: String,
    pub norm: String,
    pub geltung: String,
    pub quelle: String,
    pub regeln: Regeln,
    pub traeger: Vec<Träger>,
}
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct Regeln {
    pub press: [f64; 2],
    pub sofort: [f64; 2],
    pub streu: [f64; 2],
    pub druck: [f64; 2],
    pub spann: f64,
    pub passiv: f64,
    pub spannfall: String,
    pub deko: f64,
    pub gc: f64,
    pub gs: f64,
    pub acc: f64,
}
impl Regeln {
    fn de() -> Self {
        Self {
            press: [0.8, 0.9],
            sofort: [0.75, 0.85],
            streu: [0.9, 1.1],
            druck: [0.6, 0.45],
            spann: 0.65,
            passiv: 0.8,
            spannfall: "SLS_QP".into(),
            deko: 100.,
            gc: 1.5,
            gs: 1.15,
            acc: 0.85,
        }
    }
}
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct Gruppe {
    pub name: String,
    pub paar: bool,
    pub seite: f64,
    pub von_b: bool,
    pub kraft: f64,
    pub schlupf: Option<f64>,
}
impl Gruppe {
    fn anzahl(&self) -> f64 {
        if self.paar {
            2.
        } else {
            1.
        }
    }
}
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct Träger {
    pub id: String,
    pub stand: String,
    pub uebergabe: String,
    pub dauer: String,
    pub lastbeleg: String,
    pub zulassung: String,
    pub beton: String,
    pub verlust: String,
    pub exposition: String,
    pub frei: bool,
    pub fck: f64,
    pub fct: f64,
    pub ec: f64,
    pub ec0: f64,
    pub fc0: f64,
    pub fcm0: f64,
    pub minimum: f64,
    pub fyk: f64,
    pub stahl: [f64; 2],
    pub abstand: [f64; 2],
    pub fpk: f64,
    pub fp01: f64,
    pub ep: f64,
    pub ap: f64,
    pub rohr: f64,
    pub rand: f64,
    pub licht: f64,
    pub radius: f64,
    pub anker: f64,
    pub achse: f64,
    pub anker_rand: f64,
    pub profil: [f64; 3],
    pub mu: f64,
    pub k: Option<f64>,
    pub phi: f64,
    pub schwinden: f64,
    pub stunden: f64,
    pub rho: f64,
    pub gruppen: Vec<Gruppe>,
}
#[derive(Clone, Copy)]
struct Geo {
    b: f64,
    h: f64,
    l: f64,
}
impl Geo {
    fn a(self) -> f64 {
        self.b * self.h
    }
    fn i(self) -> f64 {
        self.a() * self.h.powi(2) / 12.
    }
}
fn leer(s: &str) -> bool {
    s.trim().is_empty()
}
fn ok(x: f64, a: f64, b: f64) -> bool {
    (a..=b).contains(&x)
}
impl Träger {
    fn key(&self, e: &Eingabe, run: &str) -> String {
        let mut t = self.clone();
        t.stand.clear();
        hash(&(
            "EC2-pt-1", run, &e.land, &e.region, &e.norm, &e.geltung, &e.quelle, &e.regeln, t,
        ))
    }
    fn basis<'a>(&self, e: &Eingabe, s: &'a System, run: &str) -> R<(&'a Körper, Geo)> {
        let n = s.norm.as_ref().ok_or("Normlauf fehlt")?;
        if n.generation != 1
            || n.country != e.land
            || n.region != e.region
            || leer(&e.region)
            || !matches!(e.land.as_str(), "DE" | "AT")
            || e.norm != if e.land == "DE" { DE } else { AT }
            || e.quelle
                .contains(if e.land == "DE" { "ÖNORM" } else { "DIN " })
        {
            return Err(
                "Nationale Ausgabe, Region und erste Generation mit dem Normlauf abgleichen".into(),
            );
        }
        if leer(run)
            || run != s.bestaetigt
            || leer(&s.pruefer)
            || s.iteration.is_some()
            || !self.frei
            || [
                &e.geltung,
                &e.quelle,
                &self.lastbeleg,
                &self.zulassung,
                &self.beton,
                &self.verlust,
                &self.exposition,
            ]
            .into_iter()
            .any(|v| leer(v))
        {
            return Err("Bestätigten linearen Lauf, Abgrenzung der Vorspannung und sämtliche Belege ergänzen".into());
        }
        let r = &e.regeln;
        if !matches!(r.spannfall.as_str(), "SLS_QP" | "SLS_CHAR" | "SLS_FREQ")
            || e.land == "DE" && r != &Regeln::de()
            || !r
                .press
                .into_iter()
                .chain(r.sofort)
                .chain(r.druck)
                .chain([r.spann, r.passiv, r.acc])
                .all(|x| ok(x, 0.1, 1.))
            || r.sofort[0] > r.press[0]
            || r.sofort[1] > r.press[1]
            || !ok(r.streu[0], 0.5, 1.)
            || !ok(r.streu[1], 1., 1.5)
            || !ok(r.deko, 1., 1000.)
            || !ok(r.gs, 1., 2.)
            || !ok(r.gc, 1., 2.5)
            || r.druck[1] > r.druck[0]
        {
            return Err("Nationale Faktoren, Grenzwerte und Dekompressionsabstand prüfen".into());
        }
        if self.fcm0 < self.minimum {
            return Err("Übertragung gesperrt · fcm(t0) unter Zulassungsminimum".into());
        }
        let t = s
            .teile
            .iter()
            .find(|t| t.id == self.id)
            .ok_or("Stab wählen")?;
        let [a, b] = t.punkte.ok_or("Gerade Achse erforderlich")?;
        let g = Geo {
            b: t.b * 1000.,
            h: t.h * 1000.,
            l: norm(minus(b, a)),
        };
        if e.traeger.iter().filter(|v| v.id == t.id).count() != 1
            || t.flaeche
            || t.rolle != Rolle::Tragend
            || t.stahlprofil.is_some()
            || t.kaltprofil.is_some()
            || t.beton_gurt.is_some()
            || t.g_gpa.is_some()
            || t.verhalten.is_some()
            || t.versatz != Some([0.; 3])
            || t.bogen.is_some()
            || t.gelenke != Some([false; 2])
            || (a[2] - b[2]).abs() > 1e-8
            || !ok(g.l, 1., 200.)
            || !ok(g.b, 100., 5000.)
            || !ok(g.h, 100., g.l * 250.)
        {
            return Err("Eindeutiger horizontaler Rechteckstab ohne Sonderprofil, Gelenke oder Versatz mit L ≥ 4h erforderlich".into());
        }
        if !ok(self.fck, 20., 50.)
            || !t
                .material
                .split(|c: char| !c.is_ascii_alphanumeric())
                .any(|x| x == format!("C{}", self.fck))
            || !ok(self.fc0, 10., self.fck)
            || !ok(self.fcm0, self.fc0, 100.)
            || !ok(self.minimum, 10., 100.)
            || !ok(self.ec, 15000., 50000.)
            || !ok(self.ec0, 10000., self.ec)
            || (self.ec - t.e_gpa * 1000.).abs() > 1e-5
            || !ok(self.fct, 0.1, 6.)
            || !ok(self.fyk, 400., 600.)
            || !self.stahl.iter().all(|&x| ok(x, 1., 0.04 * g.a()))
            || !self.abstand.iter().all(|&x| ok(x, 10., 0.45 * g.h))
        {
            return Err("Normalbeton C20 bis C50, Festigkeit und E-Modul im Lauf, Übertragungswerte und Randbewehrung prüfen".into());
        }
        if !ok(self.ep, 150000., 220000.)
            || !ok(self.fpk, 1000., 2300.)
            || !ok(self.fp01, 0.65 * self.fpk, self.fpk)
            || !ok(self.ap, 10., 0.785 * self.rohr.powi(2))
            || !ok(self.mu, 0., 1.)
            || !self.k.is_some_and(|x| ok(x, 0., 0.1))
            || !ok(self.phi, 0.001, 8.)
            || !ok(self.schwinden, 0.001, 2000.)
            || !ok(self.stunden, 1., 500000.)
            || !ok(self.rho, 0.01, 10.)
        {
            return Err("Spannstahl, Hüllrohr, Reibung, Welligkeit oder Zeitwerte außerhalb des Rechenbereichs".into());
        }
        self.lage(g)?;
        Ok((t, g))
    }
}
pub fn ausgabe(e: &Eingabe, s: &System, run: &str, m: &Netz, l: &Lauf) -> Value {
    let beams: Vec<_> = e
        .traeger
        .iter()
        .map(|t| {
            let mut a = if t.key(e, run) != t.stand {
                json!({"blocked":"Eingabe oder Lauf geändert · erneut bestätigen"})
            } else {
                t.rechnen(e, s, run, m, l)
                    .unwrap_or_else(|x| json!({"blocked":x}))
            };
            a["memberId"] = json!(t.id);
            a["reviewCurrent"] = json!(a["blocked"].is_null());
            a
        })
        .collect();
    json!({"schema":"kionov.prestress/1","input":e,"run":run,"revision":s.revision,"synthetic":s.norm.as_ref().map(|n|n.probe),"beams":beams,"designApproved":false,"units":"x m ab A, Tiefe mm ab OK, Kraft kN, Moment kNm, Spannung MPa (Zug positiv), Dehnung absolut","use":"Zusatzdaten zu memberResults. Keine erneute Gewichtung. Keine Freigabe der Bewehrungsplanung."})
}
