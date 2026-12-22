//! Fachkoordinaten in mm. Drehungen um X, Y, Z in Grad, feste Weltachsen.
use crate::{anschluss::hash, plan::Plan};
use serde::{Deserialize, Serialize};
use std::collections::BTreeSet;
pub type V = [f64; 3];
pub fn add(a: V, b: V) -> V {
    std::array::from_fn(|i| a[i] + b[i])
}
pub fn mul(a: V, f: f64) -> V {
    a.map(|x| x * f)
}
pub fn sub(a: V, b: V) -> V {
    add(a, mul(b, -1.))
}
pub fn dot(a: V, b: V) -> f64 {
    a.into_iter().zip(b).map(|(x, y)| x * y).sum()
}
pub fn norm(a: V) -> f64 {
    dot(a, a).sqrt()
}
pub fn unit(a: V) -> Option<V> {
    let n = norm(a);
    (n > 1e-10 && n.is_finite()).then(|| mul(a, 1. / n))
}
pub fn cross(a: V, b: V) -> V {
    [
        a[1] * b[2] - a[2] * b[1],
        a[2] * b[0] - a[0] * b[2],
        a[0] * b[1] - a[1] * b[0],
    ]
}
pub(crate) fn rotate(mut v: V, r: V, inv: bool) -> V {
    for i in 0..3 {
        let k = if inv { 2 - i } else { i };
        let (a, b) = ((k + 1) % 3, (k + 2) % 3);
        let (s, c) = (if inv { -r[k] } else { r[k] }).to_radians().sin_cos();
        (v[a], v[b]) = (v[a] * c - v[b] * s, v[a] * s + v[b] * c);
    }
    v
}
macro_rules! daten{
 ($name:ident{$($(#[$attr:meta])* $k:ident:$v:ty),*$(,)?})=>{
 #[derive(Clone,Debug,Default,PartialEq,Serialize,Deserialize)]
 #[serde(deny_unknown_fields)]
 pub struct $name{$($(#[$attr])* pub $k:$v),*}
 }
}
daten!(Achse {
    start: V,
    richtung: V,
    laenge: f64,
    durchmesser: f64
});
daten!(Bohrung {
    #[serde(default,skip_serializing_if="Option::is_none")]
    werkzeug:Option<crate::werkzeug::Werkzeug>,
    #[serde(default)]
    sack: bool,
    id: String,
    quelle: String,
    achse: Achse
});
daten!(Tragbezug {
    id: String,
    #[serde(default)]
    platte: bool,
    stand: String
});
daten!(Teil{#[serde(default,skip_serializing_if="Option::is_none")] tragwerk:Option<Tragbezug>,#[serde(default,skip_serializing_if="String::is_empty")] wandabgleich:String,#[serde(default,skip_serializing_if="String::is_empty")] formbeleg:String,#[serde(default,skip_serializing_if="Vec::is_empty")] aufspannungen:Vec<crate::werkzeug::maschine::Aufspannung>,#[serde(default)] planraum:Option<crate::plan::raum::Raum>,#[serde(default)] ersatz_z:Option<f64>,#[serde(default)] form:crate::kontur::Kontur,id:String,revision:String,plan_id:Option<String>,material:String,holz:bool,faser:V,mass:V,ursprung:V,drehung:V,lage_bestaetigt:bool,bohrbild_vollstaendig:bool,bohrungen:Vec<Bohrung>});
daten!(Stift{id:String,revision:String,typ:String,achse:Achse,teile:Vec<String>});
daten!(Gruppe{id:String,revision:String,toleranz:Option<f64>,teile:Vec<Teil>,stifte:Vec<Stift>});
daten!(Projekt{name:String,gruppen:Vec<Gruppe>,nachweis:String,pruefer:String});
daten!(Werk{projekt:Projekt,verlauf:Vec<Projekt>,text:String,auftrag:Option<serde_json::Value>,rueckgabe:Option<serde_json::Value>,ausgaben:Vec<String>});
daten!(Fund{material_mm:Vec<(f64,f64)>,gruppe:String,stift:String,teil:String,bohrung:String,status:String,versatz_mm:Option<f64>,eintritt:Option<V>,austritt:Option<V>});
fn gut(x: f64) -> bool {
    x.is_finite() && x.abs() <= 1e9
}
pub(crate) fn v_ok(v: V) -> bool {
    v.into_iter().all(gut)
}
impl Achse {
    pub fn ok(&self) -> bool {
        v_ok(self.start)
            && v_ok(self.richtung)
            && unit(self.richtung).is_some()
            && [self.laenge, self.durchmesser]
                .iter()
                .all(|&x| gut(x) && x > 0.)
    }
    pub fn ende(&self) -> V {
        add(
            self.start,
            mul(unit(self.richtung).unwrap_or_default(), self.laenge),
        )
    }
}
impl Teil {
    pub fn basis(&self) -> Option<V> {
        match (&self.plan_id, &self.planraum) {
            (Some(_), Some(r)) => Some(add(
                r.wand.as_ref().map_or([0.; 3], |w| w.versatz),
                [
                    r.a.x * 1000.,
                    r.a.y * 1000.,
                    r.basis.map(|x| x * 1000.).or(self.ersatz_z)?,
                ],
            )),
            (None, None) => Some([0.; 3]),
            _ => None,
        }
    }
    pub fn einbau(&self) -> V {
        add(self.basis().unwrap_or_default(), self.ursprung)
    }
    pub fn verknuepfen(&mut self, id: String, r: crate::plan::raum::Raum) {
        let vorher = self.einbau();
        self.wandabgleich.clear();
        self.formbeleg.clear();
        if self.tragwerk.as_ref().is_some_and(|q| q.id != id) {
            self.tragwerk = None;
        }
        self.plan_id = Some(id);
        self.planraum = Some(r);
        self.ersatz_z = None;
        self.ursprung = sub(vorher, self.basis().unwrap_or_default());
        self.lage_bestaetigt = false;
        self.bohrbild_vollstaendig = false;
    }

    pub fn ort(&self, v: V) -> V {
        add(self.einbau(), rotate(v, self.drehung, false))
    }
    pub fn lokal(&self, v: V) -> V {
        rotate(sub(v, self.einbau()), self.drehung, true)
    }
    pub fn geometrie(&self) -> bool {
        self.planraum
            .as_ref()
            .is_none_or(|r| r.hinweis.is_empty() || !self.formbeleg.trim().is_empty())
            && self.lage_bestaetigt
            && self.form_ok()
            && self.basis().is_some_and(v_ok)
            && v_ok(self.ursprung)
            && v_ok(self.drehung)
            && self.mass.iter().all(|&n| gut(n) && n > 0.)
    }
    pub fn lokal_richtung(&self, d: V) -> V {
        rotate(d, self.drehung, true)
    }
    fn fund(&self, s: &Stift, tol: f64) -> Fund {
        let mut f = Fund {
            teil: self.id.clone(),
            stift: s.id.clone(),
            ..Default::default()
        };
        f.status = if !self.geometrie() || !s.achse.ok() {
            "Geometrie offen"
        } else if let Some((lo, hi, mut soll)) = self.schnitt(&s.achse) {
            f.material_mm = self
                .segmente(&s.achse)
                .into_iter()
                .map(|(x, y)| (x.max(0.), y.min(s.achse.laenge)))
                .filter(|(x, y)| y - x > 1e-6)
                .collect();
            let blind = lo < -1e-6 || hi > s.achse.laenge + 1e-6;
            soll.start = add(soll.start, mul(soll.richtung, (-lo).max(0.)));
            soll.laenge = hi.min(s.achse.laenge) - lo.max(0.);

            f.eintritt = Some(self.ort(soll.start));
            f.austritt = Some(self.ort(soll.ende()));
            if f.material_mm.is_empty() || (blind && self.vorschlag(&s.achse).is_none()) {
                "Stift deckt das Teil nicht ab"
            } else {
                let mut treffer = 0;
                let mut best = f64::INFINITY;
                let mut grund = if self.bohrbild_vollstaendig {
                    "Keine passende Gegenbohrung"
                } else {
                    "Bohrdaten offen"
                };
                for b in &self.bohrungen {
                    let a = &b.achse;
                    if !a.ok() {
                        continue;
                    }
                    let u = unit(a.richtung).unwrap();
                    let ab = |v: V| dot(sub(v, a.start), u);
                    let radial = |v: V| norm(cross(sub(v, a.start), u));
                    let (x, y) = (ab(soll.start), ab(soll.ende()));
                    let delta = radial(soll.start).max(radial(soll.ende()));
                    let status = if norm(cross(u, soll.richtung)) > 1e-6 {
                        "Achse falsch"
                    } else if delta > tol + 1e-7 {
                        "Versatz"
                    } else if b.sack != blind || !self.bohrbar(b) {
                        "Bohrart oder Tiefe falsch"
                    } else if x.min(y) < -1e-6 || x.max(y) > a.laenge + 1e-6 {
                        "Tiefe oder Lage falsch"
                    } else if (a.durchmesser - soll.durchmesser).abs() > 1e-6 {
                        "Durchmesser falsch"
                    } else {
                        "Passt"
                    };
                    if status == "Passt" {
                        treffer += 1;
                    }
                    if (treffer == 0 && delta < best) || status == "Passt" {
                        best = delta;
                        grund = status;
                        f.bohrung = b.id.clone();
                        f.versatz_mm = Some(delta);
                    }
                }
                if treffer > 1 {
                    "Mehrdeutig"
                } else if treffer == 0 && best > soll.durchmesser.max(tol) && grund == "Versatz" {
                    f.bohrung.clear();
                    f.versatz_mm = None;
                    if self.bohrbild_vollstaendig {
                        "Keine passende Gegenbohrung"
                    } else {
                        "Bohrdaten offen"
                    }
                } else {
                    grund
                }
            }
        } else {
            "Achse verfehlt das Teil"
        }
        .into();
        f
    }
}
fn eindeutig<'a>(ids: impl Iterator<Item = &'a str>) -> bool {
    let mut seen = BTreeSet::new();
    ids.into_iter()
        .all(|x| !x.trim().is_empty() && x == x.trim() && seen.insert(x))
}
impl Gruppe {
    pub fn funde(&self) -> Vec<Fund> {
        let mut alle = Vec::new();
        for s in &self.stifte {
            for id in &s.teile {
                let t = self.teile.iter().find(|t| t.id == *id);
                let mut f = match (t, self.toleranz) {
                    (Some(t), Some(tol)) if gut(tol) && tol >= 0. => t.fund(s, tol),
                    _ => Fund {
                        teil: id.clone(),
                        stift: s.id.clone(),
                        status: "Teil oder Toleranz offen".into(),
                        ..Default::default()
                    },
                };
                f.gruppe = self.id.clone();
                alle.push(f)
            }
        }
        let mut mehrfach = BTreeSet::new();
        let mut belegt = BTreeSet::new();
        for f in &alle {
            if f.status == "Passt" {
                let key = (f.teil.clone(), f.bohrung.clone());
                if !belegt.insert(key.clone()) {
                    mehrfach.insert(key);
                }
            }
        }
        for f in &mut alle {
            if mehrfach.contains(&(f.teil.clone(), f.bohrung.clone())) {
                f.status = "Bohrung mehrfach belegt".into();
            }
        }
        alle
    }
    pub fn fehler(&self, p: &Plan) -> Vec<String> {
        let mut e = Vec::new();
        if self.revision.trim().is_empty() || self.toleranz.is_none_or(|x| !gut(x) || x < 0.) {
            e.push("Gruppenrevision oder Toleranz offen".into());
        }
        if self.teile.len() < 2 || self.stifte.is_empty() {
            e.push("Mindestens zwei Teile und ein Stift erforderlich".into());
        }
        if !eindeutig(
            self.teile
                .iter()
                .map(|t| t.id.as_str())
                .chain(self.stifte.iter().map(|s| s.id.as_str())),
        ) {
            e.push("Kennungen fehlen oder sind doppelt".into());
        }
        for t in &self.teile {
            if let Err(grund) = t.wand_geprueft() {
                e.push(format!("{} · {grund}", t.id));
            }
            if let Some(r) = &t.planraum {
                if !r.hinweis.is_empty() && t.formbeleg.trim().is_empty() {
                    e.push(format!("{} · {}", t.id, r.hinweis))
                }
            }
            if !t.form_ok() {
                e.push(format!(
                    "{} · Profil, Stirnschnitt oder Abtrag ungültig",
                    t.id
                ));
            }
            if !t.geometrie()
                || t.revision.trim().is_empty()
                || t.material.trim().is_empty()
                || t.holz && (!v_ok(t.faser) || unit(t.faser).is_none())
            {
                e.push(format!(
                    "{} · Lage, Maße, Material, Faser oder Revision offen",
                    t.id
                ));
            }
            if t.plan_id.as_ref().is_some_and(|id| {
                p.index(id)
                    .is_none_or(|i| Some(&p.teile[i].raum) != t.planraum.as_ref())
            }) {
                e.push(format!("{} · PLAN-Bezug fehlt oder ist veraltet", t.id));
            }
            if !eindeutig(t.bohrungen.iter().map(|b| b.id.as_str()))
                || t.bohrungen
                    .iter()
                    .any(|b| !b.achse.ok() || b.quelle.trim().is_empty() || !t.bohrbar(b))
            {
                e.push(format!(
                    "{} · Bohrung, Kennung oder Herkunft ungültig",
                    t.id
                ));
            }
        }
        for s in &self.stifte {
            if s.teile.len() < 2
                || !eindeutig(s.teile.iter().map(String::as_str))
                || s.typ.trim().is_empty()
                || s.revision.trim().is_empty()
                || !s.achse.ok()
            {
                e.push(format!(
                    "{} · Typ, Revision, Achse oder Teilezuordnung offen",
                    s.id
                ));
            }
            for t in &self.teile {
                if !s.teile.contains(&t.id)
                    && t.segmente(&s.achse)
                        .into_iter()
                        .any(|(lo, hi)| lo < s.achse.laenge && hi > 0.)
                {
                    e.push(format!("{} durchdringt zusätzlich {}", s.id, t.id));
                }
            }
        }
        e
    }
}
pub fn b_global(t: &Teil, b: &Achse) -> Achse {
    Achse {
        start: t.ort(b.start),
        richtung: rotate(b.richtung, t.drehung, false),
        ..b.clone()
    }
}
impl Projekt {
    pub fn funde(&self) -> Vec<Fund> {
        self.gruppen.iter().flat_map(Gruppe::funde).collect()
    }
    pub fn fehler(&self, p: &Plan) -> Vec<String> {
        let mut e = vec![];
        if self.name.trim().is_empty()
            || self.gruppen.is_empty()
            || !eindeutig(self.gruppen.iter().map(|g| g.id.as_str()))
        {
            e.push("Projektname oder eindeutige Baugruppe fehlt".into())
        }
        e.extend(
            self.werkzeugpruefung()
                .iter()
                .filter(|x| !x.offen.is_empty())
                .map(|x| x.text()),
        );
        let mut platten: Vec<(&String, &crate::plan::raum::Raum)> = vec![];
        let mut referenzen = BTreeSet::new();
        for g in &self.gruppen {
            for t in &g.teile {
                if let Some(id) = &t.plan_id {
                    if let Some(r) = &t.planraum {
                        if matches!(
                            r.art.as_str(),
                            "BIM-12" | "Decke" | "Bodenaufbau" | "Dachplatte"
                        ) {
                            for &(alt, x) in &platten {
                                if crate::plan::raum::bim::konflikt(r, x) {
                                    e.push(format!("Mögliche Doppelzählung {alt} und {id} · Plattenbezug bereinigen"));
                                }
                            }
                            platten.push((id, r));
                        }
                    }
                    if !referenzen.insert(id) {
                        e.push(format!("PLAN-Objekt {id} mehrfach gezählt"));
                    }
                }
            }
            e.extend(g.fehler(p).into_iter().map(|x| format!("{} · {x}", g.id)));
        }
        e.extend(
            self.funde()
                .iter()
                .filter(|x| x.status != "Passt")
                .map(|x| format!("{} / {} / {} · {}", x.gruppe, x.stift, x.teil, x.status)),
        );
        e
    }
    pub fn menge_offen(&self, t: &Teil) -> bool {
        let Some(id) = &t.plan_id else { return false };
        let Some(r) = &t.planraum else { return true };
        t.wand_geprueft().is_err()
            || (!r.hinweis.is_empty() && t.formbeleg.trim().is_empty())
            || self.gruppen.iter().flat_map(|g| &g.teile).any(|x| {
                !std::ptr::eq(x, t)
                    && (x.plan_id.as_ref() == Some(id)
                        || x.planraum
                            .as_ref()
                            .is_some_and(|a| crate::plan::raum::bim::konflikt(r, a)))
            })
    }
    pub fn begrenzt(&self) -> bool {
        self.gruppen.len() <= 256
            && self.gruppen.iter().all(|g| {
                g.teile.iter().all(|t| {
                    t.bohrungen
                        .iter()
                        .filter_map(|x| x.werkzeug.as_ref())
                        .chain(t.form.abtrag.iter().filter_map(|x| x.werkzeug.as_ref()))
                        .all(|w| {
                            w.schritt
                                .as_ref()
                                .is_none_or(|a| a.hin.len() <= 64 && a.zurueck.len() <= 64)
                        })
                        && t.aufspannungen.len() <= 64
                        && t.aufspannungen.iter().all(|s| s.zonen.len() <= 128)
                        && t.form.yz.len() <= 128
                        && t.form.abtrag.len() <= 128
                }) && g.teile.len() <= 500
                    && g.stifte.len() <= 500
                    && g.stifte.iter().all(|s| s.teile.len() <= 100)
                    && g.teile.iter().map(|t| t.bohrungen.len()).sum::<usize>() <= 5000
            })
    }
    pub fn sperren(&self, p: &Plan) -> Vec<String> {
        let mut e = self.fehler(p);
        for g in &self.gruppen {
            for t in &g.teile {
                if !t.bohrbild_vollstaendig {
                    e.push(format!(
                        "{} / {} · Bohrbild noch nicht bestätigt",
                        g.id, t.id
                    ));
                }
            }
        }
        e
    }
    pub fn bericht(&self, p: &Plan) -> String {
        let e = self.fehler(p);
        let n = self.funde().len();
        let lage = if e.is_empty() {
            format!(
                "{n} Zuordnungen geometrisch passend. Fachnachweise und Freigabe separat prüfen."
            )
        } else {
            format!(
                "Bitte diese Punkte im Modell prüfen und den korrigierten Stand angeben.\n{}",
                e.join("\n")
            )
        };
        format!(
            "{} · {} · {} Baugruppen · Schnitt und Teileliste im Prüfstand {}\n{}",
            self.name,
            p.bezug.revision,
            self.gruppen.len(),
            &hash(self)[..12],
            lage
        )
    }
}
