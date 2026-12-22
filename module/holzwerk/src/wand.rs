//! BIM-10. Grundriss und Dach in m, Werkstück in mm.
//! Lokales X steht senkrecht. Y folgt der Wand, Z weist nach innen.
use super::{Bauteil, Eintrag, Haus, Pt, Raum};
use crate::{
    kontur::{Abtrag, Kontur},
    werk::{Teil, V},
};
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use std::collections::{BTreeMap, BTreeSet};

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
pub struct Zuschnitt {
    pub mass: V,
    pub drehung: V,
    pub versatz: V,
    pub form: Kontur,
    pub hoehen: [f64; 4],
    pub dach: Option<String>,
}
#[derive(Deserialize)]
struct Profil {
    key: String,
    bow: f64,
    lean: f64,
    end_depth: Option<f64>,
    end_height: Option<f64>,
    head: Option<Kopf>,
    #[serde(default)]
    openings: BTreeMap<u32, Laibung>,
}
#[derive(Deserialize)]
struct Kopf {
    roof: String,
    gap: f64,
}
#[derive(Deserialize)]
struct Laibung {
    start: f64,
    end: f64,
}
#[derive(Deserialize)]
struct Dach {
    kind: String,
    z: f64,
    depth: f64,
    pitch: f64,
    angle: f64,
    ridge: f64,
    ring: Vec<Pt>,
    cuts: Vec<Value>,
}
#[derive(Serialize)]
struct Loch<'a> {
    id: u32,
    token: &'a str,
    art: &'a str,
    a: Pt,
    b: Pt,
    sill: Option<f64>,
    height: f64,
}
fn diff(a: Pt, b: Pt) -> Pt {
    Pt {
        x: a.x - b.x,
        y: a.y - b.y,
    }
}
fn skalar(a: Pt, b: Pt) -> f64 {
    a.x * b.x + a.y * b.y
}
fn plus(a: Pt, b: Pt, k: f64) -> Pt {
    Pt {
        x: a.x + k * b.x,
        y: a.y + k * b.y,
    }
}
fn seite(a: Pt, b: Pt, p: Pt) -> f64 {
    let d = diff(b, a);
    let v = diff(p, a);
    d.x * v.y - d.y * v.x
}
fn kanten(r: &[Pt]) -> impl Iterator<Item = (Pt, Pt)> + '_ {
    r.iter().copied().zip(r.iter().copied().cycle().skip(1))
}
fn innen(r: &[Pt], p: Pt) -> bool {
    let mut inhalt = false;
    for (a, b) in kanten(r) {
        if seite(a, b, p).abs() < 1e-8 && skalar(diff(p, a), diff(p, b)) <= 1e-8 {
            return true;
        }
        if (a.y > p.y) != (b.y > p.y) && a.x + (b.x - a.x) * (p.y - a.y) / (b.y - a.y) > p.x {
            inhalt = !inhalt
        }
    }
    inhalt
}
// Eine konkave Dachkante kann zwischen zwei gültigen Eckpunkten durch
// den Wandkopf verlaufen. Kante am offenen Wandviereck beschneiden.
fn durchquert(a: Pt, b: Pt, wand: &[Pt; 4]) -> bool {
    let (mut l, mut r) = (0_f64, 1_f64);
    for (p, q) in kanten(wand) {
        let x = seite(p, q, a) - 1e-9;
        let y = seite(p, q, b) - 1e-9;
        if x <= 0. && y <= 0. {
            return false;
        }
        if x <= 0. {
            l = l.max(x / (x - y))
        } else if y <= 0. {
            r = r.min(x / (x - y))
        }
    }
    l < r
}
fn ebene(
    body: &Value,
    z: Option<f64>,
    kopf: &Kopf,
    wand: &[Pt; 4],
    base: Option<f64>,
) -> Result<(f64, Pt), String> {
    let d: Dach = serde_json::from_value(body.clone()).map_err(|_| "Dachdaten unvollständig")?;
    if d.kind != "roof"
        || !d.cuts.is_empty()
        || !(3..=1024).contains(&d.ring.len())
        || !(1. ..=80.).contains(&d.pitch)
        || !(0. ..=180.).contains(&d.angle)
        || !(0. ..=0.95).contains(&d.ridge)
        || !(0.02..=3.).contains(&d.depth)
        || !(0. ..=2.).contains(&kopf.gap)
    {
        return Err("Dachparameter, Ausschnitte oder Abstand prüfen".into());
    }
    let (sin, cos) = d.angle.to_radians().sin_cos();
    let n = Pt { x: -sin, y: cos };
    let (mut lo, mut hi) = (f64::INFINITY, f64::NEG_INFINITY);
    for (i, (a, b)) in kanten(&d.ring).enumerate() {
        if a == b || a.x.abs() > 100_000. || a.y.abs() > 100_000. {
            return Err("Dachumriss ungültig".into());
        }
        for (j, (p, q)) in kanten(&d.ring).enumerate().skip(i + 2) {
            if i == 0 && j + 1 == d.ring.len() {
                continue;
            }
            if a.x.min(b.x) <= p.x.max(q.x)
                && p.x.min(q.x) <= a.x.max(b.x)
                && a.y.min(b.y) <= p.y.max(q.y)
                && p.y.min(q.y) <= a.y.max(b.y)
                && seite(a, b, p) * seite(a, b, q) <= 0.
                && seite(p, q, a) * seite(p, q, b) <= 0.
            {
                return Err("Dachkontur kreuzt sich".into());
            }
        }
        let v = skalar(a, n);
        lo = lo.min(v);
        hi = hi.max(v);
    }
    let mitte = lo + (hi - lo) * d.ridge;
    let k = d.pitch.to_radians().tan();
    let seite = (wand.iter().map(|p| skalar(*p, n)).sum::<f64>() / 4. - mitte).signum();
    if wand.iter().any(|p| (skalar(*p, n) - mitte) * seite < -1e-8) {
        return Err("First kreuzt die Wand. Wand in PLAN teilen".into());
    }
    if !wand.iter().all(|p| innen(&d.ring, *p))
        || kanten(&d.ring).any(|(a, b)| durchquert(a, b, wand))
    {
        return Err("Wandkopf liegt außerhalb des Dachs".into());
    }
    let peak = z.ok_or("Dachgeschoss nicht eindeutig")? + d.z
        - base.ok_or("Höhe der Wandebene fehlt")?
        - d.depth / d.pitch.to_radians().cos()
        - kopf.gap
        + k * (mitte - lo).max(hi - mitte);
    Ok((
        peak - k * seite * (skalar(wand[0], n) - mitte),
        Pt {
            x: -k * seite * n.x,
            y: -k * seite * n.y,
        },
    ))
}
fn zuschnitt(
    r: &Raum,
    id: u32,
    token: &str,
    form: &Value,
    loecher: &[Loch],
    daecher: &[&Value],
    datum: Option<f64>,
) -> Result<Zuschnitt, String> {
    let p: Profil = serde_json::from_value(form.clone()).map_err(|_| "Profilangaben fehlen")?;
    if p.key != token && !(token == format!("item/{id}") && p.key == id.to_string()) {
        return Err("Wandkennung gegen PLAN prüfen".into());
    }
    if p.bow.abs() >= 1e-8 || p.lean != 0. {
        return Err("Bogen oder geneigte Wandachse".into());
    }
    let ab = diff(r.b, r.a);
    let l = ab.x.hypot(ab.y);
    let d = r.dicke;
    let end = p.end_depth.unwrap_or(d);
    let h = p.end_height.unwrap_or(r.hoehe);
    if !(0.04..=1000.).contains(&l)
        || ![d, end].iter().all(|x| (0.025..=3.).contains(x))
        || ![h, r.hoehe].iter().all(|x| (0.05..=100.).contains(x))
    {
        return Err("Wandmaße außerhalb der PLAN-Grenzen".into());
    }
    let t = Pt {
        x: ab.x / l,
        y: ab.y / l,
    };
    let n = Pt { x: -t.y, y: t.x };
    let breit = d.max(end);
    let wand = [
        plus(r.a, n, -d / 2.),
        plus(r.b, n, -end / 2.),
        plus(r.b, n, end / 2.),
        plus(r.a, n, d / 2.),
    ];
    let (h0, g) = if let Some(kopf) = &p.head {
        if p.end_height.is_some() || kopf.roof.trim().is_empty() || daecher.len() != 1 {
            return Err("Dach fehlt, ist mehrdeutig oder widerspricht Endhöhe".into());
        }
        ebene(daecher[0], datum, kopf, &wand, r.ffb)?
    } else {
        (
            r.hoehe,
            Pt {
                x: t.x * (h - r.hoehe) / l,
                y: t.y * (h - r.hoehe) / l,
            },
        )
    };
    let hoehen = wand.map(|a| (h0 + skalar(diff(a, wand[0]), g)) * 1000.);
    if !hoehen.iter().all(|x| (50. ..=100000.).contains(x)) {
        return Err("Unzulässige Höhe am Wandkopf".into());
    }
    let max = hoehen.into_iter().fold(0., f64::max);
    let sy = skalar(g, t);
    let sz = skalar(g, n);
    let grund = max - h0 * 1000. + sz * (breit - d) * 500.;
    let mut kontur = Kontur {
        ende: [grund, -sy, -sz],
        ..Default::default()
    };
    if d != end {
        kontur.yz = vec![
            [0., (breit - d) * 500.],
            [l * 1000., (breit - end) * 500.],
            [l * 1000., (breit + end) * 500.],
            [0., (breit + d) * 500.],
        ];
    }
    if loecher.len() > 128 {
        return Err("Zu viele Wandöffnungen".into());
    }
    let mut ids = BTreeSet::new();
    for o in loecher {
        if !ids.insert(o.id) {
            return Err("Doppelte Öffnung".into());
        }
        if p.openings
            .get(&o.id)
            .is_some_and(|s| s.start != 0. || s.end != 0.)
        {
            return Err(format!("Schräge Laibung bei {}", o.token));
        }
        let center = skalar(diff(plus(o.a, diff(o.b, o.a), 0.5), r.a), t);
        let v = diff(o.b, o.a);
        let width = v.x.hypot(v.y);
        let links = center - width / 2.;
        let rechts = center + width / 2.;
        let sill = o.sill.ok_or("Brüstungshöhe fehlt")?;
        if links < 0.001 || l - rechts < 0.001 || width < 0.01 || sill < 0. || o.height < 0.001 {
            return Err(format!("Öffnungsmaße bei {} prüfen", o.token));
        }
        for y in [links, rechts] {
            let dicke = d + (end - d) * y / l;
            if h0 + sy * y + sz * d / 2. - sz.abs() * dicke / 2. - sill - o.height < 0.001 {
                return Err(format!("{} schneidet den Wandkopf", o.token));
            }
        }
        kontur.abtrag.push(Abtrag {
            id: o.token.into(),
            start: [sill * 1000., links * 1000., 0.],
            mass: [o.height * 1000., width * 1000., breit * 1000.],
            ..Default::default()
        });
    }
    if p.openings.keys().any(|k| !ids.contains(k)) {
        return Err("Laibung ohne zugehörige Öffnung".into());
    }
    kontur
        .abtrag
        .sort_by(|a, b| a.start[1].total_cmp(&b.start[1]));
    if kontur
        .abtrag
        .windows(2)
        .any(|p| p[1].start[1] - p[0].start[1] - p[0].mass[1] < 1.)
    {
        return Err("Öffnungen überschneiden sich oder liegen zu dicht".into());
    }
    let mass = [max, l * 1000., breit * 1000.];
    if !(Teil {
        mass,
        form: kontur.clone(),
        ..Default::default()
    })
    .form_ok()
    {
        return Err("Profil oder Wandöffnungen nicht darstellbar".into());
    }
    Ok(Zuschnitt {
        mass,
        drehung: [0., -90., t.y.atan2(t.x).to_degrees() - 90.],
        versatz: [-n.x * breit * 500., -n.y * breit * 500., 0.],
        form: kontur,
        hoehen,
        dach: p.head.map(|h| h.roof),
    })
}
pub(super) fn lesen(
    h: &Haus,
    other: &[Eintrag],
    teile: &mut [Bauteil],
    ids: &[(u32, String)],
    vol: super::bim::Volumen,
) -> Result<(), String> {
    for (id, form) in vol.forms {
        let mut treffer = ids.iter().filter(|(k, _)| *k == id);
        let token = &treffer
            .next()
            .ok_or_else(|| format!("BIM-10 · Wand {id} fehlt"))?
            .1;
        if treffer.next().is_some() {
            return Err(format!("BIM-10 · Wand {id} mehrdeutig"));
        }
        let i = teile
            .iter()
            .position(|t| t.token == *token && t.art == "Wand")
            .ok_or("Wand fehlt")?;
        let mut loecher = vec![];
        for o in teile.iter().filter(|o| {
            o.bezug.as_ref() == Some(token) && matches!(o.art.as_str(), "Fenster" | "Tür")
        }) {
            let oid = ids
                .iter()
                .find(|(_, key)| key == &o.token)
                .ok_or("Öffnungskennung fehlt")?
                .0;
            loecher.push(Loch {
                id: oid,
                token: &o.token,
                art: &o.art,
                a: o.a,
                b: o.b,
                sill: o.sill,
                height: o.hoehe,
            });
        }
        loecher.sort_by_key(|x| x.id);
        let daecher: Vec<_> = vol
            .bodies
            .iter()
            .filter(|b| {
                form["head"]["roof"]
                    .as_str()
                    .is_some_and(|id| b["id"] == id)
            })
            .collect();
        let datum = match daecher.first().and_then(|d| d.get("level")) {
            Some(Value::Null) => Some(0.),
            Some(Value::String(key)) => {
                let mut hits = other
                    .iter()
                    .filter(|e| {
                        e.kind == "BUILDINGSTOREY"
                            && (e.token == *key
                                || e.token.strip_prefix("storey/") == Some(key.as_str()))
                    })
                    .filter_map(|e| e.slot.strip_prefix("storey/")?.parse::<usize>().ok());
                let first = hits.next();
                if hits.next().is_none() {
                    first.filter(|i| *i < h.levels.len()).and_then(|i| h.z(i))
                } else {
                    None
                }
            }
            _ => None,
        };
        let v = zuschnitt(&teile[i].raum, id, token, &form, &loecher, &daecher, datum);
        let quelle =
            json!({"profil":form,"oeffnungen":loecher,"daecher":daecher,"dachbezug":datum});
        let t = &mut teile[i];
        t.raum.bim = Some(quelle);
        t.raum.art = "BIM-10".into();
        match v {
            Ok(a) => {
                t.raum.wand = Some(a);
            }
            Err(e) => {
                t.raum.hinweis = format!("BIM-10 · {e}. Geometrie manuell abgleichen und belegen.");
            }
        }
    }
    Ok(())
}
impl Zuschnitt {
    pub fn text(&self) -> String {
        let [a, b, c, d] = self.hoehen;
        format!("{} · Wandlänge {:.2} mm · Rohdicke {:.2} mm · Höhen außen {:.2} → {:.2} mm, innen {:.2} → {:.2} mm · Neigung längs {:.3}°, quer {:.3}° · {} Öffnungen",self.dach.as_ref().map_or_else(||"Wandhöhe".to_string(),|d|format!("Dach {d}")),self.mass[1],self.mass[2],a,b,d,c,(-self.form.ende[1]).atan().to_degrees(),(-self.form.ende[2]).atan().to_degrees(),self.form.abtrag.len())
    }
}
impl Teil {
    pub fn bimwand(&self) -> bool {
        self.planraum.as_ref().is_some_and(|r| r.art == "BIM-10")
    }
    pub fn wandtreu(&self) -> bool {
        let Some(a) = self.planraum.as_ref().and_then(|r| r.wand.as_ref()) else {
            return false;
        };
        self.mass == a.mass
            && self.drehung == a.drehung
            && self.form.yz == a.form.yz
            && self.form.anfang == a.form.anfang
            && self.form.ende == a.form.ende
            && a.form.abtrag.iter().all(|o| {
                self.form
                    .abtrag
                    .iter()
                    .any(|b| o.id == b.id && o.start == b.start && o.mass == b.mass && !b.schlitz)
            })
    }
    pub fn wandstand(&self) -> String {
        crate::anschluss::hash(&(
            &self.plan_id,
            &self.planraum,
            &self.id,
            &self.revision,
            &self.material,
            self.holz,
            self.faser,
            self.mass,
            self.drehung,
            self.ursprung,
            self.ersatz_z,
            &self.form,
            &self.formbeleg,
        ))
    }
    pub fn wand_pruefbar(&self) -> Result<(), &'static str> {
        if !self.wandtreu() && self.formbeleg.trim().is_empty() {
            return Err("Ersatzgeometrie oder abweichende Öffnungen belegen");
        }
        if !self.holz || self.material.trim().is_empty() || crate::werk::unit(self.faser).is_none()
        {
            return Err("Holzwerkstück, Werkstoff und lokale Faserrichtung bestätigen");
        }
        if !self.geometrie() || self.revision.trim().is_empty() {
            return Err("Zuschnitt, Lage und Revision prüfen");
        }
        Ok(())
    }
    pub fn wand_geprueft(&self) -> Result<(), &'static str> {
        if !self.bimwand() {
            return Ok(());
        }
        self.wand_pruefbar()?;
        if self.wandabgleich != self.wandstand() {
            return Err("Wandzuschnitt und Öffnungen erneut bestätigen");
        }
        Ok(())
    }
    pub fn wand_bericht(&self) -> Option<String> {
        if !self.bimwand() {
            return None;
        }
        let lage = if self.wandtreu() {
            "PLAN-Zuschnitt".to_string()
        } else {
            format!("Manueller Zuschnitt · Beleg {}", self.formbeleg)
        };
        let status = self.wand_geprueft().err().unwrap_or("Abgleich bestätigt");
        let spitzen = self
            .profil()
            .into_iter()
            .map(|p| self.stirn(p)[1])
            .collect::<Vec<_>>();
        let quelle = self
            .planraum
            .as_ref()?
            .wand
            .as_ref()
            .map_or_else(|| "Quellform manuell prüfen".to_string(), Zuschnitt::text);
        Some(format!("{lage} · {status} · Quelle {quelle} · Werkstück XYZ {:.2?} mm · Eckpunkte Stirnschnitt lokal {:.2?} mm · Einbau {:.2?} mm · Winkel {:.3?}°",self.mass,spitzen,self.einbau(),self.drehung))
    }
    pub fn wand_neu(&mut self) {
        let Some(w) = self.planraum.as_ref().and_then(|r| r.wand.as_ref()) else {
            return;
        };
        let mut neu = w.form.clone();
        for o in &mut neu.abtrag {
            if let Some(alt) = self
                .form
                .abtrag
                .iter()
                .find(|x| x.id == o.id && x.start == o.start && x.mass == o.mass && !x.schlitz)
            {
                o.werkzeug = alt.werkzeug.clone();
            }
        }
        self.form = neu;
        self.mass = w.mass;
        self.drehung = w.drehung;
        self.formbeleg.clear();
        self.wandabgleich.clear();
        self.lage_bestaetigt = false;
        self.bohrbild_vollstaendig = false;
        for a in &mut self.aufspannungen {
            a.bestaetigt = false
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::werk::{norm, sub};
    #[test]
    fn dach_mit_oeffnung() {
        let h: Haus = serde_json::from_value(
            json!({"active":0,"datum":{"offset":0.6},"levels":[{"clear":3.0}]}),
        )
        .unwrap();
        let other: Vec<Eintrag> = serde_json::from_value(
            json!([{"slot":"storey/0","kind":"BUILDINGSTOREY","token":"storey/7"}]),
        )
        .unwrap();
        let a = Pt { x: 1., y: 1. };
        let b = Pt { x: 5., y: 1. };
        let r = Raum {
            art: "Wand".into(),
            ffb: Some(0.6),
            basis: Some(0.6),
            a,
            b,
            dicke: 0.2,
            hoehe: 3.,
            ..Default::default()
        };
        let dach = json!({"id":"D","kind":"roof","level":"7","pitch":45,"angle":0,"depth":0.02_f64.sqrt(),"ridge":0.5,"z":3.5,"cuts":[],
 "ring":[{"x":0,"y":0},{"x":6,"y":0},{"x":6,"y":10},{"x":0,"y":10}]});
        let form = json!({"key":"W","lean":0,"bow":0,"head":{"roof":"D","gap":0.1}});
        let modell = |form: Value, bodies: Value| {
            let mut p = crate::plan::Plan::neu();
            p.teile = vec![
                Bauteil {
                    raum: r.clone(),
                    sill: None,
                    token: "W".into(),
                    art: "Wand".into(),
                    geschoss: 0,
                    a,
                    b,
                    dicke: 0.2,
                    hoehe: 3.,
                    bezug: None,
                },
                Bauteil {
                    raum: Default::default(),
                    sill: Some(0.8),
                    token: "F".into(),
                    art: "Fenster".into(),
                    geschoss: 0,
                    a: Pt { x: 2., y: 1. },
                    b: Pt { x: 3., y: 1. },
                    dicke: 0.2,
                    hoehe: 1.2,
                    bezug: Some("W".into()),
                },
            ];
            let vol = serde_json::from_value(json!({"forms":{"1":form},"bodies":bodies})).unwrap();
            lesen(
                &h,
                &other,
                &mut p.teile,
                &[(1, "W".into()), (2, "F".into())],
                vol,
            )
            .unwrap();
            crate::werk_ui::aus_plan(&p, "W").unwrap()
        };
        let mut t = modell(form.clone(), json!([dach]));
        assert!(t.wandtreu(), "{:?}", t.planraum);
        assert!(norm(sub(t.ort([4100., 0., 0.]), [1000., 900., 4700.])) < 1e-6);
        assert!(norm(sub(t.ort(t.stirn([4000., 200.])[1]), [5000., 1100., 4900.])) < 1e-6);
        assert!((t.form.ende[2] + 1.).abs() < 1e-10);
        assert_eq!(t.form.abtrag[0].start, [800., 1000., 0.]);
        assert_eq!(t.form.abtrag[0].mass, [1200., 1000., 200.]);
        t.holz = true;
        t.material = "Holz".into();
        t.faser = [0., 1., 0.];
        t.lage_bestaetigt = true;
        t.wandabgleich = t.wandstand();
        assert!(t.wand_geprueft().is_ok());
        let mut anderes = dach.clone();
        anderes["z"] = json!(3.6);
        t.planraum = modell(form.clone(), json!([anderes])).planraum;
        assert!(t.wand_geprueft().is_err());
        t.wand_neu();
        assert!(t.wandtreu() && !t.lage_bestaetigt && (t.mass[0] - 4400.).abs() < 1e-6);
        assert!(!modell(form.clone(), json!([dach, dach])).wandtreu());
        let mut first = dach.clone();
        first["ridge"] = json!(0.1);
        assert!(modell(form.clone(), json!([first]))
            .planraum
            .unwrap()
            .hinweis
            .contains("First"));
        let mut schraeg = form;
        schraeg["openings"] = json!({"2":{"start":0.2,"end":0.}});
        assert!(modell(schraeg, json!([dach]))
            .planraum
            .unwrap()
            .hinweis
            .contains("Laibung"));
    }
}
