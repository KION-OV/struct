//! Rechteckstützen im lokalen y/z-System. Fachentwurf ohne Freigabewirkung.
use crate::plan::{Bezug, Plan};
use serde::{Deserialize, Serialize};
use serde_json::Value;
use sha2::{Digest, Sha256};
use std::{collections::BTreeSet, f64::consts::PI, path::Path};
mod ausgabe;
mod eingang;
mod korb;
#[path = "korbquer.rs"]
mod korbquer;
mod sicht;
#[cfg(test)]
mod tests;
pub use ausgabe::ausgeben;
pub(crate) use ausgabe::intern;
pub use sicht::Sicht;
type R<T> = Result<T, String>;
type Punkt = [f64; 2];
fn ok(b: bool, m: &str) -> R<()> {
    if b {
        Ok(())
    } else {
        Err(m.into())
    }
}
fn hash(x: &impl Serialize) -> String {
    format!(
        "sha256:{:x}",
        Sha256::digest(serde_json::to_vec(x).unwrap())
    )
}
fn da(s: &str) -> bool {
    !s.trim().is_empty() && s.len() <= 1024
}
fn inhalt(x: f64, a: f64, b: f64) -> bool {
    (a..=b).contains(&x)
}
fn fl(d: f64) -> f64 {
    d * d * PI / 4.
}
fn gleich(x: f64, y: f64) -> bool {
    (x - y).abs() <= 1e-6 + 1e-9 * y.abs()
}
fn dist(a: Punkt, b: Punkt) -> f64 {
    (a[0] - b[0]).hypot(a[1] - b[1])
}
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Eingabe {
    plan: Option<Bezug>,
    modell: Option<String>,
    liste: Vec<Stuetze>,
}
macro_rules! daten{($name:ident{$($k:ident:$t:ty),*$(,)?})=>{
#[derive(Clone,Debug,Default,PartialEq,Serialize,Deserialize)]
#[serde(deny_unknown_fields)] struct $name{$($k:$t,)*}
}}
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct Anker {
    kind: String,
    point: String,
    #[serde(rename = "xyM")]
    xy: Punkt,
    assumption: String,
    run: String,
}
// Reihenfolge entspricht dem bestätigten Eingabestand aus STRUCT.
daten!(Modell{land:String,region:String,regel:String,quelle:String,annahmen:String,
fck:f64,fyk:f64,gamma_c:f64,gamma_s:f64,alpha:f64,l0:Punkt,phi:Punkt,imperfektion:Punkt,
korb:Korb,grenzen:Grenzen,braced:bool,bestaetigt:String,manuell:bool,werte:Vec<Satz>});
daten!(Satz {
    name: String,
    n: f64,
    my: f64,
    mz: f64
});
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct Korb {
    ny: usize,
    nz: usize,
    d: f64,
    c: f64,
    buegel: f64,
    s: f64,
    s_ende: f64,
    abstand_min: f64,
    // Am Ende belassen. Ohne Zuschlag bleibt der bisherige STRUCT-Hash unverändert.
    #[serde(
        default,
        skip_serializing_if = "Option::is_none",
        deserialize_with = "einrueckung"
    )]
    innen: Option<f64>,
}
fn einrueckung<'de, D: serde::Deserializer<'de>>(d: D) -> Result<Option<f64>, D::Error> {
    let x = f64::deserialize(d)?;
    if x > 0. && x <= 300. {
        Ok(Some(x))
    } else {
        Err(serde::de::Error::custom(
            "Positive Einrückung bis 300 mm angeben oder Feld weglassen.",
        ))
    }
}
impl Korb {
    fn einzug(&self) -> f64 {
        self.innen.unwrap_or(0.)
    }
}
daten!(Grenzen {
    seite: f64,
    d_min: f64,
    as_n: f64,
    as_ac: f64,
    rho_max: f64,
    stab_max: f64,
    s_faktor: f64,
    s_max: f64,
    buegel_min: f64
});
daten!(Last {
    name: String,
    x: f64,
    seite: String,
    n: f64,
    vy: f64,
    vz: f64,
    mt: f64,
    my: f64,
    mz: f64
});
daten!(Bemessung{id:String,b:f64,h:f64,l:f64,modell:Modell,faelle:Vec<Last>,lastquelle:String});
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct Herkunft {
    anker: Option<Anker>,
    modell: String,
    snapshot: String,
    run: String,
    datei: String,
    achse: [[i32; 3]; 2],
    versatz: [i32; 3],
    basis: [[f64; 3]; 3],
    daten: Bemessung,
    ergebnis: Value,
    hinweise: Vec<String>,
    stand: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    schief: Option<Value>,
}

daten!(Ende {
    art: String,
    ueberstand: f64,
    raum: f64,
    stoss: f64,
    versatz: f64,
    alpha6: f64,
    min_l: f64,
    sigma: f64,
    fbd: f64,
    quelle: String
});
daten!(Detail {
    stahl: String,
    exposition: String,
    beleg: String,
    detail: String,
    deckung: f64,
    vorhalt: f64,
    korn: f64,
    k2: f64,
    rolle: f64,
    haken: f64,
    spalt: f64,
    schloss: f64,
    innen: f64,
    zwischen: bool,
    rueckhalt: f64,
    anfang: f64,
    ende: f64,
    zone_a: f64,
    zone_b: f64,
    unten: Ende,
    oben: Ende,
    zy: f64,
    zz: f64,
    nu: f64,
    cw: f64,
    rho: f64,
    schub_s: f64,
    schub_t: f64,
    schubquelle: String
});
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct Stuetze {
    daten: Bemessung,
    detail: Detail,
    referenz: Option<Herkunft>,
    pruefung: String,
    stand: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    quer: Option<korbquer::Eingabe>,
}

const DIREKT: &str = "Gerade Verankerung";
const STOSS: &str = "Übergreifung am Anschluss";
impl Eingabe {
    fn neu(p: &Plan) -> Self {
        Self {
            plan: Some(p.bezug.clone()),
            modell: p.modell.clone(),
            liste: vec![],
        }
    }
    pub(crate) fn passt(&self, p: &Plan) -> bool {
        self.plan.as_ref() == Some(&p.bezug)
            && self.modell == p.modell
            && self.liste.len() <= 128
            && self
                .liste
                .iter()
                .all(|s| s.referenz.as_ref().is_none_or(|r| r.passt(p)))
    }
    fn pruefen(&self, p: &Plan) -> R<()> {
        ok(
            self.passt(p),
            "PLAN, Modell, Referenz oder Revision abweichend.",
        )?;
        ok(!self.liste.is_empty(), "Stützen fehlen.")?;
        let mut ids = BTreeSet::new();
        for s in &self.liste {
            ok(
                da(&s.daten.id) && ids.insert(s.daten.id.trim()),
                "Eindeutige Stützenkennungen angeben.",
            )?;
            ok(
                s.daten.modell.land == self.liste[0].daten.modell.land
                    && s.daten.modell.region == self.liste[0].daten.modell.region,
                "Land und Bundesland im Projekt einheitlich wählen.",
            )?;
        }
        Ok(())
    }
}
impl Herkunft {
    fn schluessel(&self) -> String {
        let mut x = self.clone();
        x.stand.clear();
        hash(&x)
    }
    fn passt(&self, p: &Plan) -> bool {
        let b = &p.bezug;
        !p.eigen()
            && !b.beispiel
            && p.index(&self.daten.id).is_some()
            && p.modell.as_ref().is_none_or(|m| m == &self.modell)
            && self.snapshot
                == crate::planauftrag::snapshot(&b.projekt_id, &self.modell, &b.revision, &b.digest)
            && self.schluessel() == self.stand
            && eingang::bezug(p, self).is_ok()
    }
}
impl Stuetze {
    fn sonderfall(&self) -> bool {
        self.detail.schloss != 0. || self.detail.unten.art == STOSS || self.detail.oben.art == STOSS
    }
    fn deckungsgleich(&self, r: &Herkunft) -> bool {
        !self.sonderfall()
            && self.daten == r.daten
            && self.detail.innen == r.daten.modell.korb.einzug()
    }
    fn schluessel(&self, p: &Plan) -> String {
        if let Some(q) = &self.quer {
            return hash(&(
                "stuetzenkorb/1",
                &p.bezug,
                &p.modell,
                &self.daten,
                &self.detail,
                &self.referenz,
                &self.pruefung,
                q,
            ));
        }
        hash(&(
            "stuetzenkorb/1",
            &p.bezug,
            &p.modell,
            &self.daten,
            &self.detail,
            &self.referenz,
            &self.pruefung,
        ))
    }
}
impl Grenzen {
    fn de() -> Self {
        Self {
            seite: 200.,
            d_min: 12.,
            as_n: 0.15,
            as_ac: 0.,
            rho_max: 0.09,
            stab_max: 300.,
            s_faktor: 12.,
            s_max: 300.,
            buegel_min: 6.,
        }
    }
}
impl Bemessung {
    fn achsen(&self, innen: f64) -> R<Vec<Punkt>> {
        let m = &self.modell;
        let k = &m.korb;
        let g = &m.grenzen;
        ok(
            da(&self.id)
                && da(&m.region)
                && da(&m.regel)
                && da(&m.quelle)
                && da(&m.annahmen)
                && matches!(m.land.as_str(), "AT" | "DE")
                && m.braced,
            "Kennung, Land, Region, EC2-Ausgabe, Nachweisquelle und Aussteifung erforderlich.",
        )?;
        ok(
            inhalt(m.fck, 12., 50.)
                && inhalt(m.fyk, 400., 600.)
                && inhalt(m.gamma_c, 1., 3.)
                && inhalt(m.gamma_s, 1., 2.)
                && inhalt(m.alpha, 0.5, 1.)
                && m.l0.iter().all(|x| inhalt(*x, 0.05, 100.))
                && m.phi.iter().all(|x| inhalt(*x, 0., 20.))
                && m.imperfektion.iter().all(|x| inhalt(*x, 0., 2000.)),
            "Festigkeiten, Beiwerte, Knicklängen, Kriechen oder Imperfektionen unplausibel.",
        )?;
        ok(
            m.land != "DE"
                || (*g == Grenzen::de()
                    && m.alpha == 0.85
                    && m.gamma_c == 1.5
                    && m.gamma_s == 1.15
                    && m.fyk == 500.),
            "DE · Profil für Ortbeton B500 im ständigen oder vorübergehenden GZT prüfen.",
        )?;
        ok(
            inhalt(g.seite, 50., 2000.)
                && inhalt(g.d_min, 6., 32.)
                && inhalt(g.as_n, 0., 1.)
                && inhalt(g.as_ac, 0., 0.1)
                && g.as_n + g.as_ac > 0.
                && inhalt(g.rho_max, 0.001, 0.15)
                && g.rho_max > g.as_ac
                && inhalt(g.stab_max, 10., 600.)
                && inhalt(g.s_faktor, 1., 40.)
                && inhalt(g.s_max, 20., 800.)
                && inhalt(g.buegel_min, 4., 32.),
            "Nationale Grenzen nach 9.5 vollständig belegen.",
        )?;
        ok(
            inhalt(self.b, g.seite, 5000.)
                && inhalt(self.h, g.seite, 5000.)
                && self.b.max(self.h) < 4. * self.b.min(self.h)
                && inhalt(self.l, 100., 100000.),
            "Stützenabmessungen prüfen. Wandgrenze und Systemlänge beachten.",
        )?;
        ok(
            (2..=32).contains(&k.ny)
                && (2..=32).contains(&k.nz)
                && inhalt(k.d, g.d_min, 32.)
                && inhalt(k.buegel, 6f64.max(g.buegel_min).max(k.d / 4.), 32.)
                && inhalt(k.s, 1., 1000.)
                && inhalt(k.s_ende, 1., 1000.)
                && inhalt(k.c, 1., 300.)
                && inhalt(k.abstand_min, 1., 300.)
                && inhalt(innen, 0., 300.),
            "9.5 · Ø, Anzahl, Deckung, Abstände und Einrückung prüfen.",
        )?;
        let a = k.c + k.buegel + k.d / 2. + innen;
        let dy = (self.b - 2. * a) / (k.ny - 1) as f64;
        let dz = (self.h - 2. * a) / (k.nz - 1) as f64;
        ok(
            dy.min(dz) - k.d >= k.abstand_min.max(k.d).max(20.) - 1e-7,
            "8.2 · lichter Abstand oder Platz zwischen Längsstäben zu klein.",
        )?;
        let mut punkte = vec![];
        for j in 0..k.nz {
            for i in 0..k.ny {
                if i == 0 || j == 0 || i + 1 == k.ny || j + 1 == k.nz {
                    punkte.push([a + i as f64 * dy, a + j as f64 * dz])
                }
            }
        }
        Ok(punkte)
    }
}

impl Eingabe {
    pub(crate) fn kennungen(&self) -> impl Iterator<Item = &str> {
        self.liste.iter().map(|f| f.daten.id.as_str())
    }
    pub(crate) fn laeufe(&self) -> impl Iterator<Item = &str> {
        self.liste
            .iter()
            .filter_map(|x| x.referenz.as_ref().map(|q| q.run.as_str()))
    }
}

impl Eingabe {
    pub(crate) fn uebertrag(&self, p: &Plan, bytes: &[u8]) -> R<Self> {
        let mut neu = eingang::lesen(p, bytes)?;
        neu.liste.retain(|s| {
            self.liste
                .iter()
                .any(|a| a.referenz.is_some() && s.daten.id == a.daten.id)
        });
        for n in &mut neu.liste {
            let alt = self
                .liste
                .iter()
                .find(|a| a.daten.id == n.daten.id)
                .ok_or("Stützenkennung fehlt.")?;
            if alt.daten.b != n.daten.b
                || alt.daten.h != n.daten.h
                || alt.daten.l != n.daten.l
                || alt.daten.modell.korb != n.daten.modell.korb
                || !alt
                    .referenz
                    .as_ref()
                    .zip(n.referenz.as_ref())
                    .is_some_and(|(a, b)| {
                        a.achse == b.achse && a.versatz == b.versatz && a.basis == b.basis
                    })
            {
                return Err(format!(
                    "{} · Korb, Querschnitt oder Lage verändert. Stütze neu zuordnen.",
                    n.daten.id
                ));
            }
            n.detail = alt.detail.clone();
            n.stand.clear();
            n.pruefung.clear();
        }
        neu.pruefen(p)?;
        Ok(neu)
    }
}

impl Eingabe {
    pub(crate) fn bild(&self, p: &Plan, b: &mut crate::bild::Bild) {
        use crate::{bild::Lage, Bereich};
        for s in &self.liste {
            let d = &s.daten;
            let id = &d.id;
            let Some(r) = &s.referenz else {
                b.problem(id, "Manuelle Stütze ohne Raumachse.");
                continue;
            };
            let global = |x: f64, [y, z]: Punkt| -> [f64; 3] {
                std::array::from_fn(|i| {
                    (f64::from(r.achse[0][i])
                        + f64::from(r.versatz[i])
                        + x * r.basis[0][i]
                        + (y - d.b / 2.) * r.basis[1][i]
                        + (z - d.h / 2.) * r.basis[2][i])
                        * 0.001
                })
            };
            match s.rechnen(p) {
                Ok(t) => {
                    for m in t.fehler.iter().take(2) {
                        b.problem(id, m)
                    }
                    for a in t.pos {
                        let pos = format!("{} · {}", a.nr, a.form);
                        for q in a.stab {
                            b.stab(
                                id,
                                Bereich::Stuetzen,
                                pos.clone(),
                                Lage::Laengs,
                                a.d,
                                vec![global(a.von, q), global(a.bis, q)],
                            );
                        }
                        for x in a.x {
                            b.stab(
                                id,
                                Bereich::Stuetzen,
                                pos.clone(),
                                Lage::Buegel,
                                a.d,
                                a.plan.iter().map(|q| global(x, *q)).collect(),
                            );
                        }
                    }
                }
                Err(e) => b.problem(id, e),
            }
        }
    }
}
