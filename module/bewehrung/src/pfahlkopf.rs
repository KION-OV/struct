//! Pfahlkopfplatte, x/y ab Mitte, z aufwärts ab Unterkante, mm.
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
mod ausgabe;
mod import;
mod nachweis;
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
    liste: Vec<Platte>,
}
type Kraft = [f64; 6];
daten!(Platte{quelle:Option<Referenz>,kern:Kern,detail:Detail,stand:String});
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
struct Referenz {
    quelle: Bezug,
    modell: String,
    snapshot: String,
    run: String,
    revision: String,
    pruefwert: String,
    bericht: String,
    probe: bool,
    gruppe: Gruppe,
    ursprung: Kern,
    offen: Vec<String>,
    stand: String,
}
daten!(Kern{id:String,land:String,region:String,beleg:String,xyz:Punkt,masse:Punkt,punkte:Vec<Ort>,faelle:Vec<Fall>});
daten!(Ort {
    id: String,
    pfahl: bool,
    xy: P,
    d: f64
});
daten!(Fall{name:String,art:String,beleg:String,gewicht:f64,zusatz:f64,last:BTreeMap<String,Kraft>,eta:f64,setzung:f64});
daten!(Detail{nummer:String,index:String,norm:String,quelle:String,guete:String,fck:f64,fyk:f64,gc:f64,gs:f64,acc:f64,fbd:f64,deckung:f64,korn:f64,licht:f64,phi:f64,asmin:f64,lb:f64,rho:f64,nu:f64,knoten:f64,strebe:f64,spalt:f64,grenze:f64,band:f64,strebenbreite:f64,strebenhoehe:f64,winkel:f64,beleg:String,ebenen:P,lagen:Vec<Lage>,anschluss:BTreeMap<String,Kopf>,schnitt:f64,massstab:f64});
daten!(Lage {
    oben: bool,
    y: bool,
    zusatz: bool,
    n: usize,
    d: f64,
    rand: f64,
    start: f64,
    ende: f64,
    einzug: P
});
daten!(Kopf{profil:P,einstand:f64,toleranz:f64,d:f64,n:usize,r:f64,grad:f64,in_platte:f64,aussen:f64,lb:f64,schub:f64,beleg:String,beta:f64,vrand:f64,rund:Vec<Rund>});
daten!(Rund { a: f64, vrd: f64 });
#[derive(Default, Serialize)]
struct Ergebnis {
    pos: Vec<Position>,
    faelle: Vec<Pruefung>,
    bericht: Vec<String>,
    fehler: BTreeSet<String>,
    offen: BTreeSet<String>,
    kg: f64,
    luft: Option<(f64, String)>,
}
#[derive(Default, Serialize)]
struct Pruefung {
    name: String,
    art: String,
    zeilen: Vec<String>,
    staebe: Vec<Stab>,
    eta: f64,
    leitend: String,
}
#[derive(Serialize)]
struct Stab {
    a: Punkt,
    b: Punkt,
    n: f64,
}
#[derive(Serialize)]
struct Position {
    nr: String,
    art: String,
    d: f64,
    a: Punkt,
    b: Punkt,
    laenge: f64,
    kg: f64,
    lage: Option<usize>,
}
impl Ergebnis {
    fn test(&mut self, ok: bool, msg: impl Into<String>) {
        if !ok && self.fehler.len() < 200 {
            self.fehler.insert(msg.into());
        }
    }
    fn offen(&mut self, msg: impl Into<String>) {
        self.offen.insert(msg.into());
    }
}
fn norm(land: &str) -> &'static str {
    match land {
        "DE" => "DIN EN 1992-1-1:2011-01 + A1:2015-03 + NA:2013-04 + NA/A1:2015-12",
        "AT" => "ÖNORM EN 1992-1-1:2015-02-15 + ÖNORM B 1992-1-1:2018-01-01",
        _ => "",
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
                b.detail.lagen.len() <= 64
                    && b.kern.punkte.len() <= 48
                    && b.kern.faelle.len() <= 128
                    && b.quelle.as_ref().map_or_else(
                        || p.eigen(),
                        |r| {
                            r.stand == r.key()
                                && r.ursprung == b.kern
                                && if p.eigen() {
                                    r.quelle.projekt_id.starts_with("struct-local-")
                                        && r.modell.is_empty()
                                } else {
                                    !r.probe
                                        && p.bezug == r.quelle
                                        && p.modell.as_ref().is_none_or(|m| m == &r.modell)
                                        && r.snapshot
                                            == crate::planauftrag::snapshot(
                                                &p.bezug.projekt_id,
                                                &r.modell,
                                                &p.bezug.revision,
                                                &p.bezug.digest,
                                            )
                                }
                        },
                    )
            })
    }
}
impl Referenz {
    fn key(&self) -> String {
        let mut b = self.clone();
        b.stand.clear();
        hash(&b)
    }
}
fn moment([x, y, z]: Punkt, [a, b, c, ..]: Kraft) -> Punkt {
    [y * c - z * b, z * a - x * c, x * b - y * a]
}
impl Kern {
    fn pruefen(&self) -> R<()> {
        let [x, y, h] = self.masse;
        check(
            da(&self.id)
                && da(norm(&self.land))
                && da(&self.region)
                && da(&self.beleg)
                && [x, y].iter().all(|v| (500. ..=50000.).contains(v))
                && (200. ..=5000.).contains(&h),
            "Platte, Abmessungen, Land, Region und Lastquelle angeben",
        )?;
        let mut ids = BTreeSet::new();
        let n = self.punkte.iter().filter(|a| a.pfahl).count();
        check(
            n >= 3 && n < self.punkte.len() && self.punkte.len() <= 48,
            "Mindestens drei Pfähle und ein Lastknoten, maximal 48 Punkte",
        )?;
        for o in &self.punkte {
            check(
                da(&o.id)
                    && ids.insert(o.id.trim())
                    && (!o.pfahl || (100. ..=5000.).contains(&o.d))
                    && (0..2).all(|j| o.xy[j].abs() < self.masse[j] / 2.),
                "Punkt fehlt, liegt außerhalb oder Kennung ist doppelt",
            )?
        }
        let mut namen = BTreeSet::new();
        check(
            self.faelle.len() <= 128 && self.faelle.iter().any(|a| a.art == "ULS_STR"),
            "Mindestens ein STR-Fall, maximal 128 Fälle",
        )?;
        for f in &self.faelle {
            check(
                da(&f.name)
                    && namen.insert(f.name.trim())
                    && da(&f.beleg)
                    && matches!(
                        f.art.as_str(),
                        "ULS_STR" | "SLS_CHAR" | "SLS_FREQ" | "SLS_QP"
                    )
                    && f.last.len() == ids.len()
                    && f.gewicht > 0.
                    && f.gewicht < 1e8
                    && f.zusatz.abs() < 1e8,
                "Fall, Beleg, Eigengewicht und vollständige Knotenlasten prüfen",
            )?;
            let mut res = [0.; 6];
            res[2] = -f.gewicht - f.zusatz;
            for o in &self.punkte {
                let l = *f.last.get(&o.id).ok_or("Knotenlast fehlt")?;
                check(
                    l.iter().all(|a| a.abs() < 1e8)
                        && (!o.pfahl || l[3..].iter().all(|a| a.abs() < 1e-8)),
                    "Unplausible Last oder Moment am Gelenkpfahl",
                )?;
                let m = moment(
                    [
                        o.xy[0] / 1000.,
                        o.xy[1] / 1000.,
                        if o.pfahl { 0. } else { h / 1000. },
                    ],
                    l,
                );
                for j in 0..3 {
                    res[j] += l[j];
                    res[j + 3] += l[j + 3] + m[j]
                }
            }
            check(
                res.iter().all(|v| v.abs() < 1e-5),
                &format!(
                    "{} · Kräfte und Momente im Raum nicht im Gleichgewicht",
                    f.name
                ),
            )?
        }
        Ok(())
    }
}
impl Platte {
    fn key(&self, p: &Plan) -> String {
        hash(&(
            "rebar-pile/1",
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
            e.offen("Detailstand noch nicht bestätigt")
        }
        if let Some(r) = &self.quelle {
            if r.probe {
                e.offen("Synthetische Eingaben ohne Projektgeltung")
            }
            for s in &r.offen {
                e.offen(format!("STRUCT · {s}"))
            }
        } else {
            e.offen("Manuelle Kräfte ohne STRUCT- oder Baugrundnachweis")
        }
        raum::bauen(self, &mut e)?;
        nachweis::rechnen(self, &mut e)?;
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
            let mut q = Ergebnis::default();
            if let Err(e) = k.pruefen().and_then(|_| raum::bauen(f, &mut q)) {
                b.problem(&k.id, e);
                continue;
            }
            let ort = |a: Punkt| std::array::from_fn(|i| (k.xyz[i] + a[i]) * 0.001);
            for r in q.pos {
                b.stab(
                    &k.id,
                    Bereich::Pfahlkopf,
                    format!("{} · {}", r.nr, r.art),
                    if r.lage.is_some() {
                        Lage::Laengs
                    } else {
                        Lage::Rand
                    },
                    r.d,
                    vec![ort(r.a), ort(r.b)],
                )
            }
            for m in q.fehler.iter().take(2) {
                b.problem(&k.id, m)
            }
        }
    }
}
