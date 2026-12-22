//! EC2-Balken. Positive x-Schnittfläche, z nach oben, Zug positiv.
use crate::{
    bilanz::Rolle,
    fem::{norm, Lauf, Netz},
    stabschnitt,
    system::{hash, minus, Körper, System, R},
};
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use std::collections::BTreeSet;
mod ebene;
mod fuge;
mod nachweis;
mod raum;
mod schnitt;
mod sicht;
#[cfg(test)]
mod test;
use schnitt::Q;
pub use sicht::{profil_ui, Sicht};
const DE: &str = "DIN EN 1992-1-1:2011-01 + A1:2015-03 + NA:2013-04 + NA/A1:2015-12";
const AT: &str = "ÖNORM EN 1992-1-1:2015-02-15 + ÖNORM B 1992-1-1:2018-01-01";
#[derive(Default, Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct Gurt {
    pub steg_m: f64,
    pub dicke_m: f64,
    pub j_m4: f64,
    pub beleg: String,
}
impl Gurt {
    pub fn fem(&self, b: f64, h: f64) -> R<[f64; 4]> {
        let (w, t) = (self.steg_m, self.dicke_m);
        if !(0.05..b).contains(&w)
            || !(0.03..h).contains(&t)
            || self.beleg.trim().len() < 12
            || !self.j_m4.is_finite()
            || self.j_m4 <= 0.
        {
            return Err("T-Profil · Steg, obere Platte, J und Beleg für mitwirkende Breite, Schwerpunktachse und Eigenlast prüfen".into());
        }
        let a = w * (h - t);
        let c = b * t;
        let iy = (a * (h - t).powi(2) + c * t * t) / 12. + a * c / (a + c) * h * h / 4.;
        let iz = (a * w * w + c * b * b) / 12.;
        if self.j_m4 > iy + iz {
            return Err("T-Profil · J über polarem Flächenmoment".into());
        }
        Ok([a + c, iy, iz, self.j_m4])
    }
}
#[derive(Default, Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct Eingabe {
    land: String,
    region: String,
    norm: String,
    geltung: String,
    beleg: String,
    traeger: Vec<Balken>,
}
#[derive(Default, Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
struct Balken {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    raum: Option<raum::Raum>,
    id: String,
    stand: String,
    material: String,
    detail: String,
    klima: String,
    fck: f64,
    fctm: f64,
    fcteff: f64,
    fctd: f64,
    acc: f64,
    gc: f64,
    fyk: f64,
    gs: f64,
    anzahl: [usize; 2],
    phi: [f64; 2],
    deckung: f64,
    buegel: f64,
    abstand: f64,
    korn: f64,
    achsgrenze: f64,
    as_min: [f64; 2],
    rho_max: f64,
    rho_w: f64,
    vr: [f64; 3],
    z: f64,
    cot: f64,
    nu: f64,
    tef: f64,
    seiten_as: f64,
    flansch_as: f64,
    cot_f: f64,
    anker: [f64; 2],
    linie: [f64; 2],
    verbund: [f64; 2],
    mind_l: f64,
    spann: [f64; 3],
    wmax: f64,
    riss: [f64; 3],
    kt: f64,
    kriechen: f64,
    schwinden: f64,
    grenze: [f64; 2],
}
impl Balken {
    fn key(&self, v: &Eingabe, run: &str) -> String {
        let mut t = self.clone();
        t.stand.clear();
        hash(&(
            "EC2-Balken-1",
            run,
            &v.land,
            &v.region,
            &v.norm,
            &v.geltung,
            &v.beleg,
            t,
        ))
    }
    fn basis<'a>(&self, v: &Eingabe, s: &'a System) -> R<(&'a Körper, Q)> {
        let n = s.norm.as_ref().ok_or("EN 1990 fehlt")?;
        if n.generation != 1
            || n.country != v.land
            || n.region != v.region
            || !matches!(v.land.as_str(), "AT" | "DE")
            || v.norm != if v.land == "DE" { DE } else { AT }
        {
            return Err(
                "Land, Bundesland und EC2-Ausgabensatz der ersten Generation abgleichen".into(),
            );
        }
        if [
            &v.beleg,
            &v.geltung,
            &self.detail,
            &self.material,
            &self.klima,
        ]
        .iter()
        .any(|a| a.trim().len() < 12)
        {
            return Err(
                "Geltung, nationale Abschnitte, Material, Zeitansatz und Detailbelege ergänzen"
                    .into(),
            );
        }
        let t = s
            .teile
            .iter()
            .find(|t| t.id == self.id)
            .ok_or("Bauteil fehlt")?;
        if t.rolle != Rolle::Tragend
            || t.flaeche
            || t.stahlprofil.is_some()
            || t.kaltprofil.is_some()
            || t.verhalten.is_some()
            || t.bogen.is_some()
            || s.iteration.is_some()
            || v.traeger.iter().filter(|x| x.id == self.id).count() != 1
        {
            return Err(
                "Eindeutiger gerader Stahlbetonstab und linearer Gesamtmodelllauf erforderlich"
                    .into(),
            );
        }
        let [a, b] = t.punkte.ok_or("Achse fehlt")?;
        if (a[2] - b[2]).abs() > 1e-7 || norm(minus(b, a)) < 3. * t.h {
            return Err("Nur horizontale Balken ab L/h = 3. D-Bereich separat.".into());
        }
        if !(12. ..=50.).contains(&self.fck)
            || !t.material.starts_with(&format!("C{}/", self.fck))
            || !(10. ..=60.).contains(&t.e_gpa)
            || !(0.5..=6.).contains(&self.fctm)
            || !(0.1..=self.fctm).contains(&self.fcteff)
            || !(0.1..=self.fctm).contains(&self.fctd)
            || !(0.5..=1.).contains(&self.acc)
            || !(400. ..=600.).contains(&self.fyk)
            || ![self.gc, self.gs].iter().all(|x| (1. ..=3.).contains(x))
        {
            return Err("Normalbeton C12 bis C50, E, Stahl und Festigkeitsbeiwerte prüfen".into());
        }
        let q = Q::neu(t, self);
        if !(10. ..=150.).contains(&self.deckung)
            || !(6. ..=20.).contains(&self.buegel)
            || !(1. ..=64.).contains(&self.korn)
            || !(25. ..=self.achsgrenze).contains(&self.abstand)
            || self.achsgrenze > q.h
            || !(0.001..=0.1).contains(&self.rho_max)
            || !(0.0001..=0.02).contains(&self.rho_w)
            || !(0. ..=1.).contains(&self.nu)
            || self.nu == 0.
            || !(1. ..=3.).contains(&self.cot)
            || !(1. ..=2.).contains(&self.cot_f)
            || !(0. ..=q.bw / 2.).contains(&self.tef)
            || self.tef == 0.
            || self.tef >= q.h / 2.
            || self.seiten_as < 0.
            || self.flansch_as < 0.
        {
            return Err("Bewehrungsabstände, Bügel, Schub- und Torsionsansatz prüfen".into());
        }
        for i in 0..2 {
            let clear =
                (q.bw - 2. * (self.deckung + self.buegel) - self.anzahl[i] as f64 * self.phi[i])
                    / (self.anzahl[i] as f64 - 1.);
            if !(2..=100).contains(&self.anzahl[i])
                || !(6. ..=32.).contains(&self.phi[i])
                || clear < 20f64.max(self.korn + 5.).max(self.phi[i])
                || self.as_min[i] <= 0.
                || !(0.3..=1.).contains(&self.verbund[i])
                || self.linie[i] <= 0.
                || self.anker[i] <= 0.
                || self.grenze[i] <= 0.
            {
                return Err("Einlagige Längsstäbe, lichte Abstände, Mindeststahl, Verbund, Auflager und Verformungsgrenzen prüfen".into());
            }
        }
        if !(0.5 * q.h..=0.9 * (q.h - q.c[0].max(q.c[1])) + 1e-7).contains(&self.z)
            || self.mind_l < 10.
            || !(0.01..=1.).contains(&self.wmax)
            || !(0.1..=0.6).contains(&self.kt)
            || !(0. ..=8.).contains(&self.kriechen)
            || !(0. ..=2.).contains(&self.schwinden)
            || self.spann.iter().any(|x| !(0.1..=1.).contains(x))
            || self.riss.iter().any(|x| !(0. ..=10.).contains(x))
            || self.riss[0] * self.riss[2] <= 0.
        {
            return Err(
                "Hebelarm, Verankerung, Spannungs-, Riss- und Langzeitansatz prüfen".into(),
            );
        }
        let cv = self.deckung + self.buegel;
        if v.land == "DE" && self.z > q.h - q.c[0].max(q.c[1]) - cv - cv.min(30.) + 1e-6 {
            return Err("DE · z mit Druckranddeckung nach 6.2.3 begrenzen".into());
        }
        if v.land == "AT" && !self.vr.iter().all(|x| (0.001..=1.).contains(x)) {
            return Err("AT · CRd,c, k1 und Vorwert vmin für die wirksame Tiefe belegen".into());
        }
        if v.land == "DE"
            && ((self.nu - 0.75 * (1.1 - self.fck / 500.).min(1.)).abs() > 1e-5
                || self.cot > 1.2
                || self
                    .riss
                    .iter()
                    .zip([1., 0., 1. / 3.6])
                    .any(|(x, y)| (x - y).abs() > 1e-7)
                || self.kt != 0.4
                || self.rho_w + 1e-9 < 0.16 * self.fctm / self.fyk)
        {
            return Err(
                "DE · vereinfachter Schubansatz, Mindestbügel oder Rissregel widerspricht dem NA"
                    .into(),
            );
        }
        if let Some(r) = &self.raum {
            r.staebe(self, &q)?;
        }
        Ok((t, q))
    }
}
pub fn ausgabe(v: &Eingabe, s: &System, run: &str, m: &Netz, l: &Lauf) -> Value {
    let members:Vec<_>=v.traeger.iter().map(|t|{
if t.stand.is_empty()||t.stand!=t.key(v,run)||s.bestaetigt!=run||run.is_empty(){return json!({"memberId":t.id,"block":"Eingaben oder Lauf geändert. Erneut bestätigen."})}
t.rechnen(v,s,m,l).unwrap_or_else(|e|json!({"memberId":t.id,"block":e}))
}).collect();
    json!({"schema":"kionov.concrete-beam/1","run":run,"input":v,"revision":s.revision,"synthetic":s.norm.as_ref().map(|a|a.probe),"members":members,"designApproved":false,"convention":"positive-x-face","units":"x m, Querschnitt mm, As mm², kN, kNm, MPa, Krümmung 1/mm, Bügel mm²/mm"})
}

impl Eingabe {
    pub(crate) fn ids(&self) -> impl Iterator<Item = &str> {
        self.traeger.iter().map(|t| t.id.as_str())
    }
    pub(crate) fn vorlage(&mut self, von: &str, id: &str) -> R<usize> {
        if self.ids().any(|k| k == id) {
            return Err("Ziel hat bereits einen Trägerentwurf.".into());
        }
        let mut teile = self.traeger.iter().filter(|t| t.id == von);
        let mut t = teile.next().ok_or("Trägervorlage fehlt.")?.clone();
        if teile.next().is_some() {
            return Err("Trägervorlage ist mehrdeutig.".into());
        }
        t.id = id.into();
        t.stand.clear();
        t.detail.clear();
        self.traeger.push(t);
        Ok(self.traeger.len() - 1)
    }
    pub(crate) fn raumkorb(&self, t: &Körper, run: &str) -> R<crate::raum::stahl::Korb> {
        use crate::raum::stahl::{Korb, Rahmen};
        let mut treffer = self.traeger.iter().filter(|b| b.id == t.id);
        let b = treffer.next().ok_or("Trägereingabe fehlt")?;
        if treffer.next().is_some() {
            return Err("Mehrere Trägereingaben für dieselbe Achse".into());
        }
        let r = Rahmen::neu(t)?;
        if let Some(g) = &t.beton_gurt {
            g.fem(t.b, t.h)?;
        }
        let q = Q::neu(t, b);
        if b.anzahl.iter().any(|n| !(2..=100).contains(n))
            || b.phi.iter().any(|d| !(1. ..=100.).contains(d))
            || b.deckung <= 0.
            || b.buegel <= 0.
            || q.c[0] + q.c[1] + (b.phi[0] + b.phi[1]) / 2. > q.h
        {
            return Err("Lagen, Betondeckung, Ø und Querschnitt prüfen".into());
        }
        let mut k = Korb::neu(
            &t.id,
            "Träger",
            !run.is_empty() && b.stand == b.key(self, run),
        );
        if let Some(raum) = &b.raum {
            for p in raum.staebe(b, &q)? {
                r.laengs(
                    &mut k,
                    ["Steg", "Gurt −y", "Gurt +y"][p.teil],
                    p.d,
                    p.y,
                    p.z - q.y,
                )?;
            }
            if q.hf > 0. {
                for side in [-1., 1.] {
                    r.buegel(
                        &mut k,
                        "Gurtbügel",
                        [side * (q.b + q.bw) / 4., q.h - q.hf / 2. - q.y],
                        [(q.b - q.bw) / 2., q.hf],
                        b.deckung,
                        raum.db,
                        raum.sf,
                        None,
                    )?;
                }
            }
        } else {
            for i in 0..2 {
                let pitch = (q.bw - 2. * q.c[i]) / (b.anzahl[i] - 1) as f64;
                if pitch <= b.phi[i] {
                    return Err("Steg zu schmal für die Längslage".into());
                }
                let z = if i == 0 { q.c[i] } else { q.h - q.c[i] };
                for j in 0..b.anzahl[i] {
                    r.laengs(
                        &mut k,
                        ["Unten", "Oben"][i],
                        b.phi[i],
                        q.c[i] + pitch * j as f64 - q.bw / 2.,
                        z - q.y,
                    )?;
                }
            }
            if b.seiten_as > 0. || b.flansch_as > 0. {
                k.quelle
                    .push_str(" · Zusatzflächen ohne Stabposition bleiben offen");
            }
        }
        r.buegel(
            &mut k,
            "Stegbügel",
            [0., q.h / 2. - q.y],
            [q.bw, q.h],
            b.deckung,
            b.buegel,
            b.abstand,
            None,
        )?;
        Ok(k)
    }
}
