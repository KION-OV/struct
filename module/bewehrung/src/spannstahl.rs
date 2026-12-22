//! Achse x von A nach B, y ab linker Seite, z ab Oberkante, mm.
use crate::plan::{Bezug, Plan};
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use sha2::{Digest, Sha256};
use std::{
    collections::{BTreeMap, BTreeSet},
    f64::consts::PI,
    path::Path,
};
mod schema;
use schema::*;
mod anker;
mod ausgabe;
mod import;
mod raum;
mod sicht;
pub use ausgabe::ausgeben;
pub use sicht::Sicht;
#[cfg(test)]
mod tests;
type Punkt = [f64; 3];
type P = [f64; 2];
type R<T> = Result<T, String>;
fn check(b: bool, text: &str) -> R<()> {
    if b {
        Ok(())
    } else {
        Err(text.into())
    }
}
fn hash(x: &impl Serialize) -> String {
    format!(
        "sha256:{:x}",
        Sha256::digest(serde_json::to_vec(x).unwrap())
    )
}
fn da(s: &str) -> bool {
    !s.trim().is_empty() && s.len() < 4096
}
fn nah(x: f64, y: f64) -> bool {
    (x - y).abs() <= 1e-6 + y.abs() * 1e-8
}
fn fl(d: f64) -> f64 {
    d * d * PI / 4.
}
fn plus(a: Punkt, b: Punkt, f: f64) -> Punkt {
    std::array::from_fn(|i| a[i] + b[i] * f)
}
fn diff(a: Punkt, b: Punkt) -> Punkt {
    plus(a, b, -1.)
}
fn sk(a: Punkt, b: Punkt) -> f64 {
    (0..3).map(|i| a[i] * b[i]).sum()
}
fn len(a: Punkt) -> f64 {
    sk(a, a).sqrt()
}
macro_rules! daten{($name:ident{$($k:ident:$t:ty),*$(,)?})=>{
#[derive(Clone,Debug,Default,PartialEq,Serialize,Deserialize)]
#[serde(deny_unknown_fields)] struct $name{$($k:$t,)*}
}}
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Eingabe {
    plan: Option<Bezug>,
    modell: Option<String>,
    liste: Vec<Balken>,
}
daten!(Balken{quelle:Option<Referenz>,kern:Kern,detail:Detail,stand:String});
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct Referenz {
    eingabe: Träger,
    regeln: Regeln,
    quelle: Bezug,
    modell: String,
    snapshot: String,
    run: String,
    systemrevision: String,
    bericht: String,
    ursprung: Kern,
    annahme: bool,
    achse_m: [Punkt; 2],
    anker: Value,
    stationen: Vec<Station>,
    faelle: Vec<Fall>,
    offen: Vec<String>,
    stand: String,
}
daten!(Station{x:f64,seite:String,z:f64,neigung:f64,p0:f64,pmt:f64,eta:f64,gruppen:Vec<Verlust>});
daten!(Verlust {
    vor: f64,
    nach: f64,
    reibung: f64,
    setzen: f64,
    elastisch: f64,
    kriechen: f64,
    schwinden: f64,
    relaxation: f64,
    wirksam: f64
});
daten!(Fall{name:String,art:String,faktoren:Value,eta:f64,x:f64,seite:String,deko:Option<Kritisch>,anzahl:usize});
daten!(Kritisch {
    x: f64,
    seite: String,
    faktor: f64,
    rand: f64,
    druck: f64
});
daten!(Kern{id:String,land:String,region:String,norm:String,beleg:String,system:String,beton:String,fck:f64,fck0:f64,fyk:f64,gs:f64,fpk:f64,fp01:f64,ap:f64,rohr:f64,rand:f64,licht:f64,radius:f64,anker:f64,achse:f64,press:P,anker_rand:f64,b:f64,h:f64,l:f64,profil:Punkt,gruppen:Vec<Gruppe>,stahl:P,abstand:P});
daten!(Detail{nummer:String,index:String,quelle:String,guete:String,korn:f64,deckung:f64,frei:f64,rohrlicht:f64,kg_m:f64,rho:f64,litzen:usize,litze:f64,enden:[Ende;2],spannung:f64,gamma:f64,rolle_min:f64,naht:f64,nahtbeleg:String,lagen:Vec<Lage>,buegel:Vec<Raster>,schnitt:f64,massstab:f64,umlenkung:f64,umlenkbeleg:String,auflager:P});
daten!(Ende {
    platte: P,
    netto: f64,
    tiefe: f64,
    breite: P,
    hoehe: P,
    beta: f64,
    zone: f64,
    sigma: f64,
    beleg: String,
    zugabe: P,
    teilkraft: P,
    gesamt: P,
    min_as: P,
    max_s: f64,
    anker_kg: f64,
    ringe: Ring,
    block: Ring
});
daten!(Ring {
    erste: f64,
    n: usize,
    s: f64,
    b: f64,
    h: f64,
    d: f64,
    rolle: f64
});
daten!(Lage {
    unten: bool,
    n: usize,
    d: f64,
    z: f64,
    y: f64,
    von: f64,
    bis: f64,
    lb: P,
    fbd: f64,
    sigma: f64,
    beleg: String
});
daten!(Raster {
    von: f64,
    bis: f64,
    s: f64,
    d: f64,
    rolle: f64,
    rand: P,
    beleg: String
});
#[derive(Default, Serialize)]
struct Ergebnis {
    pos: Vec<Position>,
    anker: Vec<Kasten>,
    bericht: Vec<String>,
    fehler: BTreeSet<String>,
    offen: BTreeSet<String>,
    massen: BTreeMap<String, f64>,
    luft: Option<(f64, String)>,
}
#[derive(Serialize)]
struct Position {
    nr: String,
    art: String,
    text: String,
    d: f64,
    laenge: f64,
    kg: f64,
    achse: Vec<Punkt>,
    toleranz: f64,
}
#[derive(Serialize)]
struct Kasten {
    nr: String,
    von: Punkt,
    bis: Punkt,
    kg: f64,
    gruppe: usize,
}
impl Ergebnis {
    fn test(&mut self, ok: bool, msg: impl Into<String>) {
        if !ok && self.fehler.len() < 250 {
            self.fehler.insert(msg.into());
        }
    }
    fn offen(&mut self, msg: impl Into<String>) {
        self.offen.insert(msg.into());
    }
    fn add(&mut self, p: Position) {
        *self.massen.entry(p.art.clone()).or_default() += p.kg;
        self.pos.push(p)
    }
}
impl Kern {
    fn form(&self, x: f64) -> P {
        let [a, m, b] = self.profil;
        let u = x / self.l;
        let f = 4. * (m - (a + b) / 2.);
        [
            a + (b - a) * u + f * u * (1. - u),
            (b - a + f * (1. - 2. * u)) / self.l,
        ]
    }
    fn kabel(&self) -> Vec<(usize, f64)> {
        let mut a = vec![];
        for (i, g) in self.gruppen.iter().enumerate() {
            if g.paar {
                a.push((i, self.b / 2. - g.seite))
            }
            a.push((i, self.b / 2. + g.seite))
        }
        a.sort_by(|x, y| x.1.total_cmp(&y.1));
        a
    }
    fn weg(&self, x: f64) -> f64 {
        let p = self.form(0.)[1];
        let q = self.form(x)[1];
        let f = |v: f64| 0.5 * (v * v.hypot(1.) + v.asinh());
        if (p - q).abs() < 1e-8 {
            x * ((p + q) / 2.).hypot(1.)
        } else {
            x * (f(q) - f(p)) / (q - p)
        }
    }
    fn pruefen(&self) -> R<()> {
        check(
            da(&self.id)
                && da(&self.region)
                && da(&self.norm)
                && da(&self.beleg)
                && da(&self.system)
                && da(&self.beton)
                && matches!(self.land.as_str(), "DE" | "AT")
                && self.norm == if self.land == "DE" { DE } else { AT },
            "Bauteil, Land, Ausgabe, Beton und Zulassungsbeleg ergänzen",
        )?;
        check(
            (100. ..=5000.).contains(&self.b)
                && (100. ..=5000.).contains(&self.h)
                && (1000. ..=200000.).contains(&self.l)
                && self.l >= 4. * self.h,
            "Gerader Rechteckträger, 1 bis 200 m und L ≥ 4h erforderlich",
        )?;
        check(
            (20. ..=50.).contains(&self.fck)
                && (1. ..=self.fck).contains(&self.fck0)
                && (400. ..=600.).contains(&self.fyk)
                && (1. ..=2.).contains(&self.gs)
                && (1000. ..=2500.).contains(&self.fpk)
                && (0.65 * self.fpk..=self.fpk).contains(&self.fp01)
                && [
                    self.rohr,
                    self.rand,
                    self.licht,
                    self.radius,
                    self.anker,
                    self.achse,
                    self.anker_rand,
                ]
                .iter()
                .all(|v| (0.01..=100000.).contains(v))
                && (10. ..=fl(self.rohr)).contains(&self.ap)
                && self.stahl.iter().all(|x| *x > 0.)
                && self.abstand.iter().all(|x| *x > 0. && *x < self.h / 2.),
            "Material, Querschnitte, Rand- und Systemabstände prüfen",
        )?;
        check((1..=16).contains(&self.gruppen.len())&&self.gruppen.iter().enumerate().all(|(i,g)|da(&g.name)&&!self.gruppen[..i].iter().any(|a|g.name.trim()==a.name.trim())&&(0.01..=100000.).contains(&g.kraft)&&g.schlupf.is_some_and(|x|(0. ..=100.).contains(&x))&&if g.paar{g.seite>0.&&g.seite<self.b/2.}else{g.seite==0.}),"1–16 eindeutige Schritte mit Kraft je Kabel, Schlupf und symmetrischer Lage erforderlich")?;
        check(
            self.profil.iter().all(|x| (0. ..=self.h).contains(x)),
            "Profil außerhalb der Trägerhöhe",
        )
    }
}
impl Referenz {
    fn key(&self) -> String {
        let mut r = self.clone();
        r.stand.clear();
        hash(&r)
    }
    fn passt(&self, p: &Plan) -> bool {
        if self.stand != self.key() {
            return false;
        }
        if p.eigen() {
            return self.quelle.projekt_id.starts_with("struct-local-")
                && self.quelle.revision == "Lokal"
                && self.modell.is_empty()
                && self.snapshot.is_empty();
        }
        let b = &p.bezug;
        self.quelle == *b
            && !self.annahme
            && p.index(&self.ursprung.id).is_some()
            && p.modell.as_ref().is_none_or(|x| x == &self.modell)
            && self.snapshot
                == crate::planauftrag::snapshot(&b.projekt_id, &self.modell, &b.revision, &b.digest)
    }
}
impl Eingabe {
    fn neu(p: &Plan) -> Self {
        Self {
            plan: Some(p.bezug.clone()),
            modell: p.modell.clone(),
            ..Default::default()
        }
    }
    pub(crate) fn passt(&self, p: &Plan) -> bool {
        self.plan.as_ref() == Some(&p.bezug)
            && self.modell == p.modell
            && self.liste.len() <= 16
            && self.liste.iter().all(|b| {
                b.quelle
                    .as_ref()
                    .map_or_else(|| p.eigen(), |r| r.passt(p) && r.ursprung.id == b.kern.id)
                    && b.detail.lagen.len() <= 64
                    && b.detail.buegel.len() <= 64
            })
    }
}
impl Balken {
    fn key(&self, p: &Plan) -> String {
        hash(&(
            "rebar-pt/1",
            &p.bezug,
            &p.modell,
            &self.quelle,
            &self.kern,
            &self.detail,
        ))
    }
    fn rechnen(&self, p: &Plan) -> R<Ergebnis> {
        self.kern.pruefen()?;
        let mut e = Ergebnis::default();
        if self.stand != self.key(p) {
            e.offen("Detailänderungen noch nicht geprüft")
        }
        if let Some(r) = &self.quelle {
            if r.annahme {
                e.offen("Synthetische Eingaben ohne Projektgeltung")
            }
            if self.kern != r.ursprung {
                e.offen("Vorgaben geändert · STRUCT-Bemessung und Verluste nicht übertragbar")
            }
            for t in &r.offen {
                e.offen(format!("STRUCT · {t}"))
            }
            for f in &r.faelle {
                if let Some(a) = &f.deko {
                    e.offen(format!("STRUCT · Dekompression nicht eingehalten · {} · x {:.2} mm {} · r {:.3} · z {:.2} mm · {:.4} MPa Druck",f.name,a.x,a.seite,a.faktor,a.rand,a.druck))
                }
            }
        } else {
            e.offen("Manueller Entwurf ohne STRUCT-Bemessung und Verlustrechnung")
        }
        raum::bauen(self, &mut e)?;
        anker::rechnen(self, &mut e)?;
        raum::pruefen(self, &mut e)?;
        Ok(e)
    }
}

impl Eingabe {
    pub(crate) fn kennungen(&self) -> impl Iterator<Item = &str> {
        self.liste.iter().map(|f| f.kern.id.as_str())
    }
    pub(crate) fn laeufe(&self) -> impl Iterator<Item = &str> {
        self.liste
            .iter()
            .filter_map(|x| x.quelle.as_ref().map(|q| q.run.as_str()))
    }
}

impl Eingabe {
    pub(crate) fn bild(&self, b: &mut crate::bild::Bild) {
        use crate::{bild::Lage, Bereich};
        for f in &self.liste {
            let k = &f.kern;
            let Some(r) = &f.quelle else {
                b.problem(&k.id, "Spannträger ohne räumliche Zuordnung.");
                continue;
            };
            let [a, z] = r.achse_m;
            let richtung = diff(z, a);
            let l = len(richtung);
            if l < 0.001 || richtung[2].abs() > 1e-8 || !nah(l * 1000., k.l) {
                b.problem(&k.id, "Achse des Spannträgers prüfen.");
                continue;
            }
            let (c, s) = (richtung[0] / l, richtung[1] / l);
            let ort = |[x, y, z]: Punkt| {
                let yl = k.b * 0.5 - y;
                [
                    a[0] + (x * c - yl * s) * 0.001,
                    a[1] + (x * s + yl * c) * 0.001,
                    a[2] + (k.h * 0.5 - z) * 0.001,
                ]
            };
            let mut q = Ergebnis::default();
            if let Err(e) = k.pruefen().and_then(|_| raum::bauen(f, &mut q)) {
                b.problem(&k.id, e);
                continue;
            }
            if let Err(e) = anker::rechnen(f, &mut q) {
                b.problem(&k.id, e)
            }
            for r in q.pos {
                b.stab(
                    &k.id,
                    Bereich::Spannstahl,
                    format!("{} · {}", r.nr, r.art),
                    if r.art == "Spannstahl" {
                        Lage::Spannstahl
                    } else {
                        Lage::Rand
                    },
                    r.d,
                    r.achse.into_iter().map(ort).collect(),
                )
            }
            for m in q.fehler.iter().take(2) {
                b.problem(&k.id, m)
            }
        }
    }
}
