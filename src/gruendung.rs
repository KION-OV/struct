//! EC7 · Flachgründung, getrennte Laststellungen ohne automatische Freigabe.
use crate::{
    fem::{self, Lauf, Netz, Punkt},
    norm::{Art, Muster},
    system::{hash, kreuz, minus, System, R},
};
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use std::collections::{BTreeMap, BTreeSet};
mod sicht;
mod sohle;
pub use sicht::Sicht;

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct Eingabe {
    pub land: String,
    pub region: String,
    pub ausgabe: String,
    pub geltung: String,
    pub fundamente: Vec<Fundament>,
}
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct Fundament {
    pub id: String,
    pub ort: Punkt,
    pub winkel: f64,
    pub bx: f64,
    pub by: f64,
    pub dicke: f64,
    pub tiefe: f64,
    pub beton: f64,
    pub erde: f64,
    pub satt: f64,
    pub wasser: f64,
    pub gutachten: String,
    pub annahmen: String,
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub oberbau_allein: bool,
    pub knoten: BTreeMap<usize, Punkt>,
    pub bindung: String,
    pub faelle: Vec<Fall>,
    pub stand: String,
}
#[derive(Clone, Copy, Debug, Default, PartialEq, Serialize, Deserialize)]
pub enum ArtFall {
    #[default]
    Offen,
    Geo,
    Str,
    Equ,
    Charakteristisch,
    Haeufig,
    Quasi,
}
impl ArtFall {
    fn klasse(self) -> &'static str {
        match self {
            Self::Geo => "ULS_GEO",
            Self::Str => "ULS_STR",
            Self::Equ => "ULS_EQU",
            Self::Charakteristisch => "SLS_CHAR",
            Self::Haeufig => "SLS_FREQ",
            Self::Quasi => "SLS_QP",
            Self::Offen => "Offen",
        }
    }
    fn gzg(self) -> bool {
        matches!(self, Self::Charakteristisch | Self::Haeufig | Self::Quasi)
    }
}
#[derive(Clone, Copy, Debug, Default, PartialEq, Serialize, Deserialize)]
pub enum Boden {
    #[default]
    Offen,
    Gutachten,
    AnhangD,
}
#[derive(Clone, Copy, Debug, Default, PartialEq, Serialize, Deserialize)]
pub enum Bezug {
    #[default]
    Offen,
    Manuell,
    Lauf,
    Basis,
}
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct Fall {
    pub name: String,
    pub art: ArtFall,
    pub situation: String,
    pub quelle: String,
    pub bezug: Bezug,
    pub fall: String,
    pub ort: Punkt,
    pub aktion: [f64; 6],
    pub faktoren: BTreeMap<String, f64>,
    pub stern: bool,
    pub charakteristisch: [f64; 6],
    pub k_faktoren: BTreeMap<String, f64>,
    pub gw: Option<f64>,
    pub trocken: bool,
    pub g_beton: f64,
    pub g_erde: f64,
    pub g_wasser: f64,
    pub boden: Boden,
    pub rd: f64,
    pub phi: f64,
    pub c: f64,
    pub wichte: f64,
    pub delta: f64,
    pub rv: f64,
    pub rh: f64,
    pub ks: f64,
    pub s_limit: f64,
    pub neigung_limit: f64,
    pub kontakt_min: f64,
}
fn positiv(x: f64) -> bool {
    x.is_finite() && x > 0.
}
fn leer(s: &str) -> bool {
    s.trim().is_empty()
}
fn sum(mut a: [f64; 6], b: [f64; 6], x: f64) -> [f64; 6] {
    for i in 0..6 {
        a[i] += b[i] * x;
    }
    a
}
type Fem<'a> = Option<(&'a Netz, &'a Lauf)>;
#[derive(Serialize, Debug)]
struct Wirkung {
    kraft: [f64; 6],
    n: f64,
    h: f64,
    ex_m: f64,
    ey_m: f64,
    effektiv_m: [f64; 2],
    flaeche_m2: f64,
    resttorsion_knm: f64,
    randmomente_knm: [f64; 4],
    grosse_ausmitte: bool,
}
impl Fundament {
    pub(crate) fn schluessel(&self, e: &Eingabe, run: &str) -> String {
        let mut v = self.clone();
        v.stand.clear();
        hash(&("EC7-1", run, &e.land, &e.region, &e.ausgabe, &e.geltung, v))
    }
    fn basis(&self, e: &Eingabe, s: &System, run: &str, fem: Fem) -> R<()> {
        let de = e.land == "DE";
        if (!de && e.land != "AT")
            || leer(&e.region)
            || leer(&e.geltung)
            || e.ausgabe.contains(if de { "ÖNORM" } else { "DIN" })
            || !(if de {
                e.ausgabe.contains("DIN EN 1997-1/NA:2010-12")
                    && e.ausgabe.contains("DIN 1054:2021-04")
            } else {
                e.ausgabe.contains("ÖNORM B 1997-1-1:2021-06-01")
                    && e.ausgabe.contains("ÖNORM B 1997-1-2:2021-08-15")
            })
        {
            return Err(
                "Land, Bundesland, Geltung und nationale Ausgaben der ersten Generation prüfen"
                    .into(),
            );
        }
        if let Some(n) = &s.norm {
            if n.country != e.land || n.region != e.region || n.generation != 1 {
                return Err("Widerspruch zu EN 1990 · Land, Region oder Generation".into());
            }
        }
        if leer(&self.id)
            || e.fundamente
                .iter()
                .filter(|v| v.id.trim() == self.id.trim())
                .count()
                != 1
            || leer(&self.gutachten)
            || leer(&self.annahmen)
        {
            return Err(
                "Eindeutige Kennung, Baugrundgutachten und Lastabgrenzung erforderlich".into(),
            );
        }
        if ![
            self.bx, self.by, self.dicke, self.beton, self.tiefe, self.erde,
        ]
        .into_iter()
        .all(positiv)
            || self.beton > 40.
            || self.erde > 35.
            || self.satt > 40.
            || self.wasser > 15.
            || self.tiefe < self.dicke
            || self.tiefe > 3. * self.bx.min(self.by)
            || !self.winkel.is_finite()
            || !self.ort.iter().all(|x| x.is_finite())
        {
            return Err("Rechteck, Dicke, Wichten und Tiefe prüfen · Dicke ≤ Tiefe ≤ dreifache kleinere Seite".into());
        }
        if self.faelle.is_empty() {
            return Err("Mindestens eine Bemessungssituation anlegen".into());
        }
        if self
            .faelle
            .iter()
            .any(|f| matches!(f.bezug, Bezug::Lauf | Bezug::Basis))
        {
            let (m, l) = fem.ok_or("Aktuellen FEM-Lauf laden")?;
            if leer(run)
                || run != s.bestaetigt
                || self.bindung != run
                || self.knoten.is_empty()
                || l.faelle.len() != m.faelle.len()
            {
                return Err(
                    "Lagergruppe für diesen geprüften Gesamtlauf auswählen und bestätigen".into(),
                );
            }
            crate::polster::zusammen(m, &self.knoten)?;
            for (i, p) in &self.knoten {
                if !m.lager.contains(i) || m.punkte.get(*i) != Some(p) {
                    return Err(format!("K{i} · Lager oder Lage geändert"));
                }
                if e.fundamente
                    .iter()
                    .filter(|a| {
                        a.knoten.contains_key(i)
                            && a.faelle
                                .iter()
                                .any(|f| matches!(f.bezug, Bezug::Basis | Bezug::Lauf))
                    })
                    .count()
                    != 1
                {
                    return Err(format!("K{i} · mehreren Fundamenten zugeordnet"));
                }
            }
        }
        Ok(())
    }
    fn transform(&self, p: Punkt, x: [f64; 6]) -> [f64; 6] {
        let [fx, fy, fz, mx, my, mz] = x;
        let [u, v, w] = kreuz(minus(p, self.ort), [fx, fy, fz]);
        let (s, c) = self.winkel.to_radians().sin_cos();
        [
            c * fx + s * fy,
            -s * fx + c * fy,
            fz,
            c * (mx + u) + s * (my + v),
            -s * (mx + u) + c * (my + v),
            mz + w,
        ]
    }
    fn eingang(&self, f: &Fall, s: &System, fem: Fem, k: bool) -> R<([f64; 6], Vec<Value>)> {
        if f.bezug == Bezug::Manuell {
            let a = if k { f.charakteristisch } else { f.aktion };
            if !a.iter().all(|x| x.is_finite())
                || a.iter().all(|x| *x == 0.)
                || !f.ort.iter().all(|x| x.is_finite())
            {
                return Err(
                    "Vollständigen globalen Einwirkungssatz und Angriffspunkt angeben".into(),
                );
            }
            return Ok((
                self.transform(f.ort, a),
                vec![json!({"globalAction":a,"pointM":f.ort})],
            ));
        }
        let (m, l) = fem.ok_or("FEM-Reaktionen fehlen")?;
        let mut ziel = [0.; 6];
        let mut beitraege = vec![];
        let mut add = |name: &str, faktor: f64| -> R<()> {
            let j = m
                .faelle
                .iter()
                .position(|a| a == name)
                .ok_or_else(|| format!("{name} · Lastfall fehlt"))?;
            let r = l.faelle.get(j).ok_or("Ergebnis fehlt")?;
            if r.lager.len() != m.lager.len() || !r.fehler.is_finite() || r.fehler > 1e-5 {
                return Err("Lagerreaktionen oder Gleichgewichtsprüfung unvollständig".into());
            }
            for (idx, i) in m.lager.iter().enumerate() {
                if let Some(&ort) = self.knoten.get(i) {
                    let x = r.lager[idx];
                    let v = self.transform(ort, x.map(|z| -z));
                    ziel = sum(ziel, v, faktor);
                    beitraege.push(json!({"case":name,"node":i,"factor":faktor,"reactionXYZ":x,"atBaseLocalUnfactored":v,"pointM":ort}));
                }
            }
            Ok(())
        };
        match f.bezug {
            Bezug::Lauf => {
                if f.stern
                    || !m
                        .design
                        .iter()
                        .any(|d| d.case == f.fall && d.kind == f.art.klasse())
                {
                    return Err("Nur vollständig klassifizierte gleichartige Fälle. STR ist kein GEO. DA2* braucht getrennte Lastsätze.".into());
                }
                add(&f.fall, 1.)?;
            }
            Bezug::Basis => {
                if m.iteration.is_some()
                    || s.iteration.is_some()
                    || !m.kontakt.is_empty()
                    || !m.verhalten.is_empty()
                    || f.art != ArtFall::Geo
                {
                    return Err("Eigene GEO-Faktoren nur im linearen Gesamtmodell".into());
                }
                let n = s.norm.as_ref().ok_or("EN-1990-Basisfälle klassifizieren")?;
                let werte = if k { &f.k_faktoren } else { &f.faktoren };
                if n.aktionen.keys().ne(werte.keys())
                    || s.faelle().iter().ne(werte.keys())
                    || !werte.values().any(|x| *x > 0.)
                {
                    return Err("Alle Basisfälle einschließlich Ausschlüssen mit expliziten Faktoren versehen".into());
                }
                for (id, a) in &n.aktionen {
                    let x = werte[id];
                    if !x.is_finite()
                        || x < 0.
                        || x > 10.
                        || a.art == Art::Offen
                        || a.art == Art::Ad && x != 0.
                        || a.art == Art::G && (x == 0. || k && x != 1.)
                        || k && x > 1.
                    {
                        return Err(format!("{id} · Faktoren und Einwirkungsart prüfen"));
                    }
                    if k && a.art == Art::Q
                        && f.faktoren.get(id).is_none_or(|d| (*d == 0.) != (x == 0.))
                    {
                        return Err(
                            "DA2* · Laststellungen von E und K müssen korrespondieren".into()
                        );
                    }
                    for (name, b) in &n.aktionen {
                        if id == name {
                            continue;
                        }
                        let y = werte[name];
                        let gruppe =
                            !a.gruppe.trim().is_empty() && a.gruppe.trim() == b.gruppe.trim();
                        if x * y > 0.
                            && (a.ausschluss.contains(name)
                                || gruppe && a.muster == Muster::Alternativ)
                            || gruppe && x != y && (a.muster == Muster::Zusammen || x * y > 0.)
                        {
                            return Err(format!(
                                "{id} und {name} · Lastgruppe oder Ausschluss verletzt"
                            ));
                        }
                    }
                    if x > 0. {
                        add(id, x)?
                    }
                }
            }
            _ => return Err("Manuelle Eingabe, Gesamtfall oder GEO-Faktoren wählen".into()),
        }
        Ok((ziel, beitraege))
    }
    fn wirkung(&self, mut kraft: [f64; 6], gewicht: f64) -> R<Wirkung> {
        kraft[2] -= gewicht;
        let [x, y, z, mx, my, mz] = kraft;
        let n = -z;
        if !kraft.iter().all(|x| x.is_finite()) || !positiv(n) {
            return Err(format!(
                "Abheben · resultierende Druckkraft {n:.4} kN, Auftrieb und UPL prüfen"
            ));
        }
        let ex = my / n;
        let ey = -mx / n;
        let bx = self.bx - 2. * ex.abs();
        let by = self.by - 2. * ey.abs();
        if !positiv(bx) || !positiv(by) {
            return Err(format!("Resultierende außerhalb der Sohle oder auf der Kippkante · ex {ex:.4}, ey {ey:.4} m"));
        }
        Ok(Wirkung {
            kraft,
            n,
            h: x.hypot(y),
            ex_m: ex,
            ey_m: ey,
            effektiv_m: [bx, by],
            flaeche_m2: bx * by,
            resttorsion_knm: mz - ex * y + ey * x,
            randmomente_knm: [
                n * self.bx / 2. - my,
                n * self.bx / 2. + my,
                n * self.by / 2. + mx,
                n * self.by / 2. - mx,
            ],
            grosse_ausmitte: ex.abs() > self.bx / 3. || ey.abs() > self.by / 3.,
        })
    }
}

impl Fundament {
    fn rechnen(&self, f: &Fall, s: &System, fem: Fem) -> R<Value> {
        if leer(&f.name)
            || self
                .faelle
                .iter()
                .filter(|a| a.name.trim() == f.name.trim())
                .count()
                != 1
            || leer(&f.situation)
            || leer(&f.quelle)
            || f.art == ArtFall::Offen
            || f.bezug == Bezug::Offen
        {
            return Err("Eindeutiger Fallname, Nachweisart, Situation, Herkunft und Faktorbeleg erforderlich".into());
        }
        if f.stern && f.art != ArtFall::Geo {
            return Err("Getrennter charakteristischer Widerstandsansatz nur für GEO".into());
        }
        if f.art == ArtFall::Str && !self.oberbau_allein {
            return Err(
                "STR · Abgrenzung zu Fundamentgewicht, Überdeckung und Sohlenwasser bestätigen."
                    .into(),
            );
        }
        let h = if f.trocken {
            0.
        } else {
            f.gw.ok_or("Grundwasserstand oder trockene Situation angeben")?
        };
        if !h.is_finite() || h < 0. || h > self.tiefe {
            return Err("Druckhöhe von Sohle bis Gelände angeben".into());
        }
        if h > 0.
            && (!positiv(self.wasser)
                || !positiv(self.satt)
                || self.satt <= self.wasser
                || self.satt < self.erde)
        {
            return Err("Gesättigte Wichte und Wasserwichte prüfen".into());
        }
        let a = self.bx * self.by;
        let luft = self.tiefe - self.dicke;
        let nass = (h - self.dicke).max(0.);
        let beton = self.dicke * self.beton * a;
        let last = ((luft - nass) * self.erde + nass * self.satt) * a;
        let auftrieb = h * self.wasser * a;
        let surcharge = (self.tiefe - h) * self.erde + h * (self.satt - self.wasser);
        let (gb, ge, gw) = if f.art.gzg() {
            (1., 1., 1.)
        } else {
            (
                f.g_beton,
                if last > 0. { f.g_erde } else { 0. },
                if auftrieb > 0. { f.g_wasser } else { 0. },
            )
        };
        if !positiv(gb)
            || last > 0. && !positiv(ge)
            || auftrieb > 0. && !positiv(gw)
            || gb.max(ge).max(gw) > 5.
        {
            return Err(
                "Faktoren für Beton, Überdeckung und Wasserdruck je Situation angeben".into(),
            );
        }
        let (kraft, anteile) = self.eingang(f, s, fem, false)?;
        let z = gb * beton + ge * last - gw * auftrieb;
        let mut out = json!({"name":f.name,"kind":f.art.klasse(),"contributions":anteile,"atBaseLocal":kraft,"concreteCoverUpliftKN":[beton,last,auftrieb],"factors":[gb,ge,gw],"additionalCompressionKN":z,"netCompressionKN":z-kraft[2],"surchargeEffectiveKPa":surcharge});
        out["atBaseExcludesFootingCoverWater"] = json!(self.oberbau_allein);
        out["sourceCombination"] = if f.bezug == Bezug::Lauf {
            json!(&f.fall)
        } else {
            Value::Null
        };
        let n = z - kraft[2];
        out["edgeMarginKNm"] = json!([
            n * self.bx / 2. - kraft[4],
            n * self.bx / 2. + kraft[4],
            n * self.by / 2. + kraft[3],
            n * self.by / 2. - kraft[3]
        ]);
        let w = match self.wirkung(kraft, z) {
            Ok(w) => w,
            Err(e) => {
                out["block"] = json!(e);
                return Ok(out);
            }
        };
        let kontakt = sohle::kontakt(self.bx, self.by, w.n, w.ex_m, w.ey_m)?;
        out["contact"] = json!(kontakt);
        out["design"] = json!(w);
        let mut offen = Vec::<String>::new();
        if w.grosse_ausmitte {
            offen.push(
                "Große Ausmitte über einem Drittel · besondere Maßnahmen und Toleranzen prüfen"
                    .into(),
            )
        }
        if w.resttorsion_knm.abs() > 1e-7 * w.n.max(1.) {
            offen.push("Resttorsion · kombinierter Torsions- und Gleitwiderstand offen".into())
        }
        if f.art == ArtFall::Geo {
            let mut ansatz = None;
            if f.stern {
                let (k, beitraege) = self.eingang(f, s, fem, true)?;
                let ka = self.wirkung(k, beton + last - auftrieb)?;
                if ka.grosse_ausmitte {
                    offen.push("Große charakteristische Ausmitte · Toleranzen prüfen".into())
                }
                out["characteristic"] = json!({"effects":ka,"contributions":beitraege});
                ansatz = Some(ka);
            }
            let mass = ansatz.as_ref().unwrap_or(&w);
            let druck = w.n / mass.flaeche_m2;
            out["effectivePressureKPa"] = json!(druck);
            if !(0.0..=50.).contains(&f.delta) || f.delta == 0. || !positiv(f.rh) || f.rh < 1. {
                offen.push("δ und γRh für drainiertes Gleiten angeben".into());
            } else {
                let widerstand = w.n * f.delta.to_radians().tan() / f.rh;
                let eta = w.h / widerstand;
                out["sliding"] =
                    json!({"HdKN":w.h,"RdKN":widerstand,"ratio":eta,"exceeded":eta>1.});
                if eta > 1. {
                    offen.push("Gleitwiderstand überschritten".into())
                }
            }
            match sohle::tragfaehigkeit(f, mass, surcharge) {
                Ok((rd, details)) => {
                    out["bearing"] = json!({"calculation":details,"RdKN":rd*mass.flaeche_m2,"ratio":druck/rd,"exceeded":druck>rd});
                    if druck > rd {
                        offen.push("Grundbruchwiderstand überschritten".into())
                    }
                }
                Err(e) => offen.push(e),
            }
        } else if f.art == ArtFall::Str {
            out["scope"]=json!("Einwirkungen am starren Einzelfundament für EC2. Geotechnische Widerstände und Gleichgewicht gesondert untersuchen.");
        } else if f.art == ArtFall::Equ {
            let eta = [2. * w.ex_m.abs() / self.bx, 2. * w.ey_m.abs() / self.by];
            out["equilibrium"] = json!({"edgeMarginKNm":w.randmomente_knm,"edgeRatios":eta,"governing":eta[0].max(eta[1])});
        } else {
            if !positiv(f.kontakt_min) || f.kontakt_min > 1. {
                offen.push("Erforderlichen Druckflächenanteil angeben".into())
            } else if kontakt.anteil + 1e-9 < f.kontakt_min {
                offen.push("Geforderte Kontaktfläche unterschritten".into())
            }
            if !positiv(f.ks)
                || !positiv(f.s_limit)
                || !positiv(f.neigung_limit)
                || f.neigung_limit > 1.
            {
                offen.push("Bettungsmodul sowie Setzungs- und Verdrehungsgrenze angeben".into());
            } else {
                let [p, x, y] = kontakt.ebene_kpa;
                let max = 1000. * kontakt.maximum_kpa / f.ks;
                let neigung = x.hypot(y) / f.ks;
                let ecken = [(-1., -1.), (1., -1.), (1., 1.), (-1., 1.)]
                    .map(|(i, j)| 1000. * (p + x * i * self.bx / 2. + y * j * self.by / 2.) / f.ks);
                out["settlement"] = json!({"method":"rigid foundation, no-tension Winkler","centreMm":1000.*p/f.ks,"cornersMm":ecken,"maxMm":max,"tilt":neigung,"ratio":[max/f.s_limit,neigung/f.neigung_limit]});
                if max > f.s_limit || neigung > f.neigung_limit {
                    offen.push("Setzungs- oder Verdrehungsgrenze überschritten".into())
                }
            }
        }
        out["open"] = json!(offen);
        Ok(out)
    }
    fn auswerten(&self, e: &Eingabe, s: &System, run: &str, fem: Fem) -> R<Value> {
        self.basis(e, s, run, fem)?;
        let mut faelle = vec![];
        let mut probleme = vec![];
        let mut fehlend = BTreeSet::from(["ULS_GEO", "ULS_EQU", "SLS_CHAR", "SLS_QP"]);
        let mut huelle: BTreeMap<String, (String, f64)> = BTreeMap::new();
        for f in &self.faelle {
            let r = self
                .rechnen(f, s, fem)
                .unwrap_or_else(|x| json!({"name":f.name,"kind":f.art.klasse(),"block":x}));
            if r["block"].is_null() && r["open"].as_array().is_some_and(|x| x.is_empty()) {
                fehlend.remove(f.art.klasse());
            } else {
                probleme.push(&f.name);
            }
            for (name, wert) in [
                ("Gleiten", &r["sliding"]["ratio"]),
                ("Grundbruch", &r["bearing"]["ratio"]),
                ("Kippen", &r["equilibrium"]["governing"]),
                ("Setzung", &r["settlement"]["ratio"][0]),
                ("Verdrehung", &r["settlement"]["ratio"][1]),
            ] {
                if let Some(q) = wert.as_f64() {
                    let key = format!("{} · {name}", f.art.klasse());
                    if huelle.get(&key).is_none_or(|(_, x)| q > *x) {
                        huelle.insert(key, (f.name.clone(), q));
                    }
                }
            }
            faelle.push(r);
        }
        Ok(
            json!({"cases":faelle,"maxima":huelle,"familiesWithoutUnblockedCase":fehlend,"casesToReview":probleme,"status":"Fachprüfung und Vollständigkeit offen"}),
        )
    }
}
pub fn ausgabe(e: &Eingabe, s: &System, run: &str, m: &Netz, l: &Lauf) -> Value {
    let werte: Vec<_> = e
        .fundamente
        .iter()
        .map(|f| {
            let mut r = if leer(run) || run != s.bestaetigt || f.schluessel(e, run) != f.stand {
                json!({"block":"Fundament für aktuellen Stand neu prüfen und bestätigen"})
            } else {
                f.auswerten(e, s, run, Some((m, l)))
                    .unwrap_or_else(|x| json!({"block":x}))
            };
            r["id"] = json!(f.id);
            r["designApproved"] = json!(false);
            r
        })
        .collect();
    json!({"schema":"kionov.footings/1","run":run,"input":e,"foundations":werte,"designApproved":false,"units":"m, kN, kNm, kPa, degrees. Local actions +z up, N compression positive. Corners --,+-,++,-+. Edge margins +x,-x,+y,-y.","limits":"Starre Einzelfundamente, horizontale Sohle. Gesamtstabilität, HYD, UPL, Frost, Interaktion, Setzungsverlauf und EC2 einschließlich Durchstanzen separat prüfen."})
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{
        bilanz::Rolle,
        norm::{Aktion, Ansatz},
        plan::Plan,
        system::{Körper, Lager, Last},
    };
    fn nah(x: f64, y: f64) {
        assert!((x - y).abs() < 1e-6, "{x} ≠ {y}")
    }
    fn daten() -> Fundament {
        Fundament {
            id: "F1".into(),
            bx: 4.,
            by: 2.,
            dicke: 0.5,
            tiefe: 1.,
            beton: 24.,
            erde: 18.,
            satt: 20.,
            wasser: 10.,
            gutachten: "Test".into(),
            annahmen: "Test".into(),
            ..Default::default()
        }
    }
    fn situation() -> Fall {
        Fall {
            name: "Test".into(),
            art: ArtFall::Geo,
            situation: "Test".into(),
            quelle: "Softwaretest".into(),
            bezug: Bezug::Manuell,
            aktion: [0., 0., -200., 0., 0., 0.],
            g_beton: 1.,
            g_erde: 1.,
            g_wasser: 1.,
            gw: Some(0.75),
            boden: Boden::AnhangD,
            phi: 30.,
            wichte: 10.,
            delta: 25.,
            rv: 1.4,
            rh: 1.1,
            ..Default::default()
        }
    }
    #[test]
    fn sohlgleichgewicht() {
        // N = 600 kN, e = 1 m. Dreieck von x = −1 bis +2, quer 2 m.
        let k = sohle::kontakt(4., 2., 600., 1., 0.).unwrap();
        nah(k.flaeche_m2, 6.);
        nah(k.maximum_kpa, 200.);
        nah(k.ecken_kpa[0], 0.);
        // Dreieckige Druckzone mit beiden Achsen ausmittig, Spitze +x/+y.
        let k = sohle::kontakt(4., 2., 300., 1.5, 0.75).unwrap();
        nah(k.flaeche_m2, 1.);
        nah(k.maximum_kpa, 900.);
        assert!(sohle::kontakt(4., 2., 300., 2., 0.).is_err());
        let mut f = daten();
        let mut a = situation();
        f.faelle.push(a.clone());
        let r = f.rechnen(&a, &System::default(), None).unwrap();
        // 200 + 96 + 76 - 60 = 312 kN, wirksame Überlagerung 12 kPa.
        nah(r["design"]["n"].as_f64().unwrap(), 312.);
        nah(r["contact"]["maximum_kpa"].as_f64().unwrap(), 39.);
        nah(r["surchargeEffectiveKPa"].as_f64().unwrap(), 12.);
        let nq = 18.401122218708668;
        let ng = 20.093085194346052;
        nah(
            r["bearing"]["calculation"]["qRdKPa"].as_f64().unwrap(),
            (12. * nq * 1.25 + 10. * ng * 0.85) / 1.4,
        );
        a.art = ArtFall::Quasi;
        a.ks = 10000.;
        a.s_limit = 10.;
        a.neigung_limit = 0.005;
        a.kontakt_min = 1.;
        let r = f.rechnen(&a, &System::default(), None).unwrap();
        nah(r["settlement"]["maxMm"].as_f64().unwrap(), 3.9);
        a.art = ArtFall::Equ;
        a.aktion[2] = 300.;
        assert!(f.rechnen(&a, &System::default(), None).unwrap()["block"].is_string());
    }
    #[test]
    fn gruppe_und_transport() {
        let p = Plan::neu();
        let mut s = System {
            name: "Test".into(),
            revision: "F".into(),
            teilung: 1,
            pruefer: "Test".into(),
            ..Default::default()
        };
        for (x, id) in [(-1., "S1"), (1., "S2")] {
            let a = [x, 0., 0.];
            let b = [x, 0., 3.];
            s.teile.push(Körper {
                id: id.into(),
                rolle: Rolle::Tragend,
                punkte: Some([a, b]),
                versatz: Some([0.; 3]),
                gelenke: Some([false; 2]),
                b: 0.3,
                h: 0.3,
                e_gpa: 30.,
                nu: Some(0.2),
                material: "Test".into(),
                ..Default::default()
            });
            s.lager.push(Lager {
                ort: a,
                fix: [true; 6],
                ..Default::default()
            });
            for (k, v) in [("G", [0., 0., -100.]), ("Q", [5., 0., 0.])] {
                s.lasten.push(Last {
                    fall: k.into(),
                    id: id.into(),
                    punkt: Some(b),
                    v,
                    ..Default::default()
                });
            }
        }
        let mut n = Ansatz {
            country: "DE".into(),
            region: "Bayern".into(),
            basis: "DIN EN 1990:2010-12 + DIN EN 1990/NA:2010-12".into(),
            geltung: "Test".into(),
            generation: 1,
            probe: true,
            ..Default::default()
        };
        n.aktionen.insert(
            "G".into(),
            Aktion {
                art: Art::G,
                gamma: [1., 1.35],
                quelle: "Test".into(),
                kategorie: "G".into(),
                ..Default::default()
            },
        );
        n.aktionen.insert(
            "Q".into(),
            Aktion {
                art: Art::Q,
                gamma: [0., 1.5],
                psi: Some([0.7, 0.6, 0.5]),
                alpha: 1.,
                quelle: "Test".into(),
                kategorie: "Q".into(),
                ..Default::default()
            },
        );
        s.norm = Some(n);
        s.bestaetigt = s.stand(&p);
        let m = s.netz(&p).unwrap();
        let l = fem::rechnen(&m, false).unwrap();
        let mut f = daten();
        f.ort = [0., 0., -1.];
        f.winkel = 90.;
        f.bindung = s.bestaetigt.clone();
        f.knoten = m.lager.iter().map(|&i| (i, m.punkte[i])).collect();
        let mut a = situation();
        a.bezug = Bezug::Basis;
        a.stern = true;
        a.faktoren = BTreeMap::from([("G".into(), 1.2), ("Q".into(), 1.5)]);
        a.k_faktoren = BTreeMap::from([("G".into(), 1.), ("Q".into(), 1.)]);
        f.faelle.push(a.clone());
        let mut e = Eingabe {
            land: "DE".into(),
            region: "Bayern".into(),
            ausgabe: "DIN EN 1997-1/NA:2010-12 + DIN 1054:2021-04".into(),
            geltung: "Test".into(),
            fundamente: vec![f],
        };
        e.fundamente[0].stand = e.fundamente[0].schluessel(&e, &s.bestaetigt);
        let mut e: Eingabe = serde_json::from_slice(&serde_json::to_vec(&e).unwrap()).unwrap();
        let r = ausgabe(&e, &s, &s.bestaetigt, &m, &l);
        let c = &r["foundations"][0]["cases"][0];
        assert!(c["design"].is_object(), "{r}");
        for (x, y) in c["atBaseLocal"]
            .as_array()
            .unwrap()
            .iter()
            .zip([0., -15., -240., 60., 0., 0.])
        {
            nah(x.as_f64().unwrap(), y)
        }
        nah(
            c["characteristic"]["effects"]["ey_m"].as_f64().unwrap(),
            -40. / 312.,
        );
        nah(c["design"]["ey_m"].as_f64().unwrap(), -60. / 352.);
        let mut sicht = Sicht::default();
        let mut eingabe = Some(e.clone());
        let ctx = eframe::egui::Context::default();
        crate::design::style(&ctx);
        for (w, h) in [(720., 620.), (1280., 720.), (1440., 900.)] {
            use eframe::egui::*;
            let _ = ctx.run(
                RawInput {
                    screen_rect: Some(Rect::from_min_size(Pos2::ZERO, vec2(w, h))),
                    ..Default::default()
                },
                |ctx| {
                    CentralPanel::default().show(ctx, |ui| {
                        ScrollArea::vertical().show(ui, |ui| {
                            sicht.zeigen(ui, &s, &mut eingabe, &s.bestaetigt, Some((&m, &l)))
                        });
                    });
                },
            );
        }
        e.fundamente[0].winkel = 0.;
        assert!(ausgabe(&e, &s, &s.bestaetigt, &m, &l)["foundations"][0]["block"].is_string());
        a.bezug = Bezug::Lauf;
        a.stern = false;
        a.fall = m
            .design
            .iter()
            .find(|f| f.kind == "ULS_STR")
            .unwrap()
            .case
            .clone();
        assert!(e.fundamente[0]
            .eingang(&a, &s, Some((&m, &l)), false)
            .is_err());
    }
}
