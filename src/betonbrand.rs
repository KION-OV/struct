//! EN 1992-1-2, Generation 1, Abschnitt 5. Ein Datensatz je Schnitt und Brandfall.
use crate::{
    bilanz::Rolle,
    fem::{Lauf, Netz},
    system::{hash, Körper, System, R},
};
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
mod sicht;
mod tabellen;
#[cfg(test)]
mod tests;
pub use sicht::Sicht;
use tabellen::*;
type Fem<'a> = Option<(&'a Netz, &'a Lauf)>;

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct Eingabe {
    pub land: String,
    pub region: String,
    pub norm: String,
    pub geltung: String,
    pub ndp: String,
    pub eta: f64,
    pub web: String,
    pub emax: f64,
    pub zuschlag: Option<f64>,
    pub teile: Vec<Nachweis>,
}
#[derive(Debug, Default, Copy, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub enum Typ {
    #[default]
    Offen,
    Balken,
    Durchlaufbalken,
    Stuetze,
    Wand,
    Trennwand,
    Platte,
    Durchlaufplatte,
    Flachdecke,
    Rippe,
    RippeFest,
}
use Typ::*;
impl Typ {
    fn rippe(self) -> bool {
        matches!(self, Rippe | RippeFest)
    }
    fn stab(self) -> bool {
        matches!(self, Balken | Durchlaufbalken | Stuetze | Rippe | RippeFest)
    }
    fn balken(self) -> bool {
        matches!(self, Balken | Durchlaufbalken | Rippe | RippeFest)
    }
    fn druck(self) -> bool {
        matches!(self, Stuetze | Wand)
    }
    fn durch(self) -> bool {
        matches!(self, Durchlaufbalken | Durchlaufplatte | RippeFest)
    }
}
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct Reihe {
    pub n: u32,
    pub d: f64,
    pub x: f64,
    pub y: f64,
    pub teilung: f64,
}
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct Nachweis {
    pub flansch: f64,
    pub flansch_a: f64,
    pub gleichlast: bool,
    pub flanschbeleg: String,
    pub id: String,
    pub typ: Typ,
    pub objekt: String,
    pub b: f64,
    pub h: f64,
    pub zeit: u32,
    pub seiten: u32,
    pub ei: bool,
    pub stoss: bool,
    pub konzept: String,
    pub detail: String,
    pub material: String,
    pub fck: f64,
    pub dichte: f64,
    pub oben_geschuetzt: bool,
    pub etk: bool,
    pub kalt: bool,
    pub anschluss: bool,
    pub abplatzen: bool,
    pub raum: bool,
    pub fugen: bool,
    pub spalt: f64,
    pub tiefe: f64,
    pub fem: bool,
    pub fall: String,
    pub referenz: String,
    pub station: usize,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub feldpunkt: Option<[f64; 2]>,
    pub y_achse: bool,
    pub quelle: String,
    pub brand: bool,
    pub ed: f64,
    pub fi: f64,
    pub my: f64,
    pub mz: f64,
    pub nrd: f64,
    pub ausgesteift: bool,
    pub laenge: f64,
    pub deckung: f64,
    pub buegel: f64,
    pub stahl: Vec<Reihe>,
    pub gleich: bool,
    pub netz_d: f64,
    pub netz_s: f64,
    pub versuch: String,
    pub as_kalt: f64,
    pub gamma_s: f64,
    pub lx: f64,
    pub ly: f64,
    pub vier: bool,
    pub umlagerung: Option<f64>,
    pub oben: f64,
    pub vorhanden: f64,
    pub durch_as: [f64; 2],
    pub kalt_laenge: [f64; 2],
    pub weiter: [f64; 2],
    pub kaltstahl: bool,
    pub zwei: bool,
    pub quer: bool,
    pub endmoment: bool,
    pub ved: Option<f64>,
    pub vrd: f64,
    pub stuetzdetail: bool,
    pub stand: String,
}
fn regionen(land: &str) -> &'static [&'static str] {
    match land {
        "DE" => &[
            "Baden-Württemberg",
            "Bayern",
            "Berlin",
            "Brandenburg",
            "Bremen",
            "Hamburg",
            "Hessen",
            "Mecklenburg-Vorpommern",
            "Niedersachsen",
            "Nordrhein-Westfalen",
            "Rheinland-Pfalz",
            "Saarland",
            "Sachsen",
            "Sachsen-Anhalt",
            "Schleswig-Holstein",
            "Thüringen",
        ],
        "AT" => &[
            "Burgenland",
            "Kärnten",
            "Niederösterreich",
            "Oberösterreich",
            "Salzburg",
            "Steiermark",
            "Tirol",
            "Vorarlberg",
            "Wien",
        ],
        _ => &[],
    }
}
impl Nachweis {
    fn key(&self, e: &Eingabe, run: &str) -> String {
        let mut n = self.clone();
        n.stand.clear();
        hash(&(
            "EC2-fire-1",
            run,
            &e.land,
            &e.region,
            &e.norm,
            &e.geltung,
            &e.ndp,
            e.eta,
            &e.web,
            e.emax,
            e.zuschlag,
            n,
        ))
    }
    fn objekt<'a>(&self, s: &'a System) -> R<Option<&'a Körper>> {
        if self.objekt.is_empty() && !self.fem {
            return Ok(None);
        }
        let t = s
            .teile
            .iter()
            .find(|t| t.id == self.objekt)
            .ok_or("Bauteil im Modell fehlt")?;
        if t.stahlprofil.is_some()
            || t.kaltprofil.is_some()
            || t.beton_gurt.is_some()
            || t.flaeche == self.typ.stab()
            || t.bogen.is_some()
            || s.profile.contains_key(&t.id)
            || t.gesperrt
            || (self.typ != Trennwand && t.rolle != Rolle::Tragend)
            || (self.typ == Trennwand && t.rolle != Rolle::Nichttragend)
            || s.teile.iter().filter(|x| x.id == t.id).count() != 1
        {
            return Err("Nur eindeutiger passender Betonquerschnitt ohne Stahlprofil, Kurve oder Teilprofil".into());
        }
        if (self.b - t.b * 1000.).abs() > 1e-5
            || self.typ.stab() && (self.h - t.h * 1000.).abs() > 1e-5
        {
            return Err("Querschnitt mit Modell abgleichen".into());
        }
        Ok(Some(t))
    }
    fn lasten(&self, s: &System, f: Fem) -> R<(f64, f64, f64, f64, Value)> {
        let t = self.objekt(s)?;
        if self.typ == Trennwand {
            if self.fem {
                return Err("EI-Trennwand ohne tragende Funktion ansetzen".into());
            }
            return Ok((0., 0., 0., 0., Value::Null));
        }
        if self.fall.trim().is_empty() || self.quelle.trim().is_empty() || !self.brand {
            return Err("Brandkombination mit Lastansätzen, Herkunft und Freigabe zur Verwendung im Brandfall belegen".into());
        }
        if !self.fem {
            return Ok((
                self.fi,
                self.ed,
                self.my,
                self.mz,
                json!({"manual":true,"case":self.fall,"reference":self.referenz}),
            ));
        }
        let t = t.ok_or("Modellbezug fehlt")?;
        let (m, l) = f.ok_or("Gesamtmodell rechnen")?;
        if s.norm.is_none() || m.faelle.len() != l.faelle.len() || m.iteration.is_some() {
            return Err("Klassifizierter Lauf fehlt".into());
        }
        let reihe = if t.flaeche {
            None
        } else {
            Some(crate::stabschnitt::auswerten(t, m, l, &indices(m, t))?)
        };
        let lesen = |name: &str, kind: &str| -> R<(f64, f64, f64, Value)> {
            let d = m
                .design
                .iter()
                .find(|d| d.case == name && d.kind == kind)
                .ok_or_else(|| format!("{kind} aus dem aktuellen Lauf auswählen"))?;
            let i = m
                .faelle
                .iter()
                .position(|k| k == name)
                .ok_or("Lastfall fehlt")?;
            let j = self.station;
            if let Some(r) = &reihe {
                let p = r.cases[i].samples.get(j).ok_or("Stabstation neu wählen")?;
                let [n, _, _, _, my, mz] = p.values;
                Ok((
                    if self.typ == Stuetze { -n } else { my },
                    my,
                    mz,
                    json!({"combination":d,"section":p}),
                ))
            } else {
                let (knoten, _, id) = m.schalen.get(j).ok_or("Schale fehlt")?;
                if *id != t.id || m.orthotrop.contains_key(id) || knoten.len() != 3 {
                    return Err("Schale gehört zu einem anderen Bauteil".into());
                }
                let [x,y]=match self.feldpunkt {
                    Some(p)=>p,
                    None if m.innenrotation=>return Err("Prüfort im Dreieck für beide Kombinationen festlegen. Bei veränderlichen Momenten genügt die voreingestellte Mitte nicht.".into()),
                    None=>[1./3.;2]
                };
                if !(x >= 0. && y >= 0. && x + y <= 1.) {
                    return Err("Prüfort außerhalb des Dreiecks. Anteile ab null und Summe bis eins wählen.".into());
                }
                let [a, b, c] = [0, 1, 2].map(|i| m.punkte[knoten[i]]);
                let xyz = std::array::from_fn(|r| a[r] + x * (b[r] - a[r]) + y * (c[r] - a[r]));
                let vf = crate::fem::Verlauf::neu(m, &l.faelle[i], j)?;
                let v = vf.bei(xyz);
                let k = self.y_achse as usize;
                Ok((
                    if self.typ == Wand { -v[k] } else { v[k + 3] },
                    v[k + 3],
                    0.,
                    json!({"combination":d,"shell":j,"local":v,"xyzM":xyz,"basis":vf.achsen,"axis":k,"nodes":knoten,"barycentric":[1.-x-y,x,y],"pointOnly":true}),
                ))
            }
        };
        let (fi, my, mz, a) = lesen(&self.fall, "ULS_ACC")?;
        let (ed, b) = if self.typ.druck() {
            (0., Value::Null)
        } else {
            let (ed, _, _, b) = lesen(&self.referenz, "ULS_STR")?;
            (ed, b)
        };
        Ok((fi, ed, my, mz, json!({"fire":a,"ambient":b})))
    }
}
fn indices(m: &Netz, t: &Körper) -> Vec<usize> {
    m.staebe
        .iter()
        .enumerate()
        .filter_map(|(i, a)| (a.4 == t.id).then_some(i))
        .collect()
}

#[derive(Default, Serialize)]
struct Stahl {
    anzahl: usize,
    as_mm2: f64,
    a_min: f64,
    a_mittel: f64,
    a_max: f64,
    seite: f64,
    mehrlagig: bool,
    achsen_mm: Vec<f64>,
}
impl Nachweis {
    fn bewehrung(&self) -> R<Stahl> {
        let stab = self.typ.stab();
        let (w, h) = if stab {
            (self.b, self.h)
        } else {
            (1000., self.b)
        };
        if self.deckung <= 0.
            || self.buegel < 0.
            || stab && self.buegel <= 0.
            || self.stahl.is_empty()
            || self.stahl.len() > 128
        {
            return Err("Betondeckung, Bügel und 1 bis 128 Stabgruppen eingeben".into());
        }
        let mut p: Vec<(f64, f64, f64)> = vec![];
        let mut a = Stahl {
            a_min: h,
            seite: w,
            ..Default::default()
        };
        let mut ecken = [false; 4];
        for r in &self.stahl {
            if !(1..=100).contains(&r.n)
                || !(4.0..=40.).contains(&r.d)
                || r.n > 1 && r.teilung <= r.d
                || p.len() + r.n as usize > 512
            {
                return Err(
                    "Stabzahl, Teilung oder Durchmesser prüfen (4–40 mm, höchstens 512 Stäbe)"
                        .into(),
                );
            }
            for i in 0..r.n {
                let x = r.x + i as f64 * r.teilung;
                let y = r.y;
                let rand = x.min(w - x);
                let tief = y.min(h - y);
                if tief < self.deckung + self.buegel + r.d / 2.
                    || rand
                        < if stab {
                            self.deckung + self.buegel + r.d / 2.
                        } else {
                            r.d / 2.
                        }
                    || p.iter()
                        .any(|&(u, v, d)| (x - u).hypot(y - v) <= (r.d + d) / 2.)
                {
                    return Err(format!(
                        "Stab bei {x:.1}/{y:.1} mm kollidiert oder verletzt die Betondeckung"
                    ));
                }
                if self.typ.balken() && y >= h / 2. || !stab && !self.typ.druck() && y >= h / 2. {
                    return Err("Nur untere Feldzugbewehrung ansetzen".into());
                }
                ecken[(x > w / 2.) as usize + 2 * (y > h / 2.) as usize] = true;
                let dist = match self.typ {
                    Stuetze if self.seiten > 1 => tief.min(rand),
                    Balken | Durchlaufbalken | Rippe | RippeFest => {
                        rand.min(if self.seiten == 4 { tief } else { y })
                    }
                    Wand if self.seiten == 2 => tief,
                    _ => y,
                };
                let area = std::f64::consts::PI * r.d * r.d / 4.;
                a.as_mm2 += area;
                a.a_mittel += dist * area;
                a.a_min = a.a_min.min(dist);
                a.a_max = a.a_max.max(dist);
                a.seite = a.seite.min(rand);
                a.mehrlagig |= (y - self.stahl[0].y).abs() > 1e-6;
                a.achsen_mm.push(dist);
                p.push((x, y, r.d));
            }
        }
        if self.typ == Stuetze && !ecken.iter().all(|v| *v)
            || self.typ.balken() && (!ecken[0] || !ecken[1])
        {
            return Err("Eckstäbe auf beiden Seiten des Querschnitts anordnen".into());
        }
        a.anzahl = p.len();
        a.a_mittel /= a.as_mm2;
        Ok(a)
    }
    fn rechnung(&self, e: &Eingabe, s: &System, run: &str, f: Fem) -> R<Value> {
        let t = self.typ;
        let de = e.land == "DE";
        if run.trim().is_empty()
            || self.id.trim().is_empty()
            || e.teile
                .iter()
                .filter(|n| n.id.trim() == self.id.trim())
                .count()
                != 1
        {
            return Err("Aktueller Modellstand und eindeutige Nachweiskennung erforderlich".into());
        }
        if !regionen(&e.land).contains(&e.region.as_str())
            || [
                &e.region,
                &e.geltung,
                &e.ndp,
                &self.detail,
                &self.material,
                &self.konzept,
            ]
            .iter()
            .any(|x| x.trim().is_empty())
            || de && !e.norm.contains("DIN EN 1992-1-2:2010-12")
            || !e.norm.contains(if de {
                "DIN EN 1992-1-2/NA:2010-12"
            } else {
                "ÖNORM B 1992-1-2:2011-11-15"
            })
            || de && !e.norm.contains("NA/A1:2015-09")
            || e.norm.contains(if de { "ÖNORM" } else { "DIN" })
            || e.norm.contains("2025-11")
            || e.norm.contains("1992-1-2:2023")
        {
            return Err("Land, Standort, Geltung, Normen der 1. Generation mit NA, Abschnitte und Belege ergänzen".into());
        }
        if let Some(n) = &s.norm {
            if n.country != e.land || n.region != e.region || n.generation != 1 {
                return Err("Land, Region oder Generation weicht von EN 1990 ab".into());
            }
        }
        if !self.etk
            || !(12.0..=50.).contains(&self.fck)
            || !(2000.0..=2600.).contains(&self.dichte)
            || self.b <= 0.
            || t.stab() && self.h <= 0.
            || self.zeit == 0
        {
            return Err(
                "Nur Normbrand, Normalbeton bis C50/60, positive Maße und Branddauer".into(),
            );
        }
        let i = ZEIT
            .iter()
            .position(|&x| x >= self.zeit)
            .ok_or("Erforderliche Dauer über 240 min")?;
        if !match t {
            Rippe | RippeFest => self.seiten == 3 && self.ei,
            Balken | Durchlaufbalken => matches!(self.seiten, 3 | 4) && !self.ei,
            Stuetze => (1..=4).contains(&self.seiten) && !self.ei,
            Wand => matches!(self.seiten, 1 | 2),
            Trennwand => self.seiten == 1 && self.ei,
            Platte | Durchlaufplatte | Flachdecke => self.seiten == 1,
            Offen => false,
        } || self.stoss && (!self.ei || !matches!(t, Wand | Trennwand))
        {
            return Err("Exposition und Schutzziel passen nicht zum Tabellenverfahren".into());
        }
        if matches!(t, Balken | Durchlaufbalken) && de && e.web != "WC"
            || t == Stuetze && !de && !(0.15..=0.4).contains(&e.emax)
            || !t.druck() && t != Trennwand && (!(e.eta > 0. && e.eta <= 0.7) || de && e.eta != 0.7)
        {
            return Err("Nationale Werte für ηfi, Stegklasse oder emax prüfen".into());
        }
        let (fi, ed, my, mz, quelle) = self.lasten(s, f)?;
        let mut fehler = Vec::new();
        if self.fem && !t.stab() && t != Trennwand && f.is_some_and(|(m, _)| m.innenrotation) {
            fehler.push("Auswertung am festgelegten Schalenpunkt. Weitere maßgebende Stellen und räumliche Momentenverteilung für die gesamte Fläche prüfen.".to_string());
        }
        let mut check = |ok: bool, msg: &str| {
            if !ok {
                fehler.push(msg.to_string())
            }
        };
        if t.balken() && self.seiten == 3 {
            check(
                self.oben_geschuetzt,
                "Dämmwirkung oben für die gesamte Dauer belegen",
            )
        }
        check(
            self.kalt,
            "Kaltbemessung einschließlich Betondeckung und konstruktiver Regeln fehlt",
        );
        check(
            self.anschluss,
            "Lagerung, Anschlüsse, Verankerung und Zwang offen",
        );
        check(self.abplatzen, "Abplatzen und Feuchte beurteilen");
        check(
            !self.ei || self.raum,
            "Raumabschluss, Fugen und Durchdringungen offen",
        );
        if self.ei && self.fugen {
            let dicke = if t.rippe() { self.flansch } else { self.b };
            check(
                self.spalt > 0. && self.spalt <= 20. && self.tiefe > 0. && self.tiefe <= dicke / 2.,
                "Fugenspalt oder Tiefe außerhalb 4.6(4)",
            )
        }
        let mut mu = 0.;
        let mut details = json!({});
        let st = if t == Trennwand {
            Stahl::default()
        } else {
            self.bewehrung()?
        };
        if matches!(t, Wand | Trennwand | Stuetze) {
            if self.laenge <= 0. {
                return Err("Lichte Höhe bzw. Ersatzlänge in m ergänzen".into());
            }
            check(
                self.ausgesteift,
                "Aussteifung und Anwendungsbereich nachweisen",
            );
            if t == Stuetze {
                check(self.laenge <= 3., "Ersatzlänge über 3 m")
            } else {
                check(
                    self.laenge * 1000. <= 40. * self.b,
                    "Lichte Höhe über 40 Wanddicken",
                )
            }
        }
        if t.druck() {
            if fi <= 0. || self.nrd <= 0. {
                return Err("Druckkraft und NRd bei gleicher Ausmitte einschließlich II. Ordnung erforderlich".into());
            }
            mu = fi / self.nrd;
            check(mu <= 0.7, "μfi über 0,7");
            let ex = 1000. * mz.abs() / fi;
            let ey = 1000. * my.abs() / fi;
            details["eccentricityMm"] = json!([ex, ey]);
            if t == Stuetze {
                check(
                    de || ex / self.b + ey / self.h <= e.emax,
                    "Ausmitte außerhalb des gewählten Bereichs",
                );
                let rho = st.as_mm2 / (self.b * self.h);
                details["rho"] = json!(rho);
                check(rho < 0.04, "As muss unter 4 % Ac bleiben");
                check(
                    self.gleich,
                    "Überwiegender Druck, Eckstäbe und Verteilung am Umfang prüfen",
                );
            }
        } else if t != Trennwand {
            if ed * fi <= 0.
                || self.referenz.trim().is_empty()
                || self.as_kalt <= 0.
                || !(1.0..=2.).contains(&self.gamma_s)
            {
                return Err(
                    "Gleichgerichtete Feldmomente ungleich null, Kaltfall, As,erf und γs belegen"
                        .into(),
                );
            }
            let eta = fi / ed;
            let stress = eta * self.as_kalt / st.as_mm2 / self.gamma_s;
            details["etaFi"] = json!(eta);
            details["sigmaFiOverFyk"] = json!(stress);
            check(eta <= e.eta, "Lastverhältnis über Tabellenbasis");
            check(stress <= 0.6, "Stahlspannung über 0,6 fyk");
            check(
                self.as_kalt <= st.as_mm2,
                "Erforderliche Zugbewehrung fehlt",
            );
            if t == Platte && self.vier && (self.lx <= 0. || self.ly < self.lx) {
                return Err("Spannweiten ly ≥ lx > 0 eingeben".into());
            }
        }
        let z = self.soll(e, i, mu, st.anzahl)?;
        if t.rippe() {
            check(
                self.gleichlast && self.vier && !self.flanschbeleg.trim().is_empty(),
                "Zweiachsige gleichmäßig belastete Rippendecke und Flanschnachweis belegen",
            );
            check(
                self.flansch >= z.flansch as f64
                    && self.flansch < self.h
                    && self.flansch_a >= z.flansch_a as f64
                    && self.flansch_a < self.flansch / 2.
                    && self.flansch_a > self.deckung,
                "Plattendicke oder Achsabstand im Flansch unzulässig",
            );
            check(
                self.stahl
                    .iter()
                    .all(|r| r.y + r.d / 2. < self.h - self.flansch),
                "Zugstäbe müssen innerhalb der Rippe liegen",
            );
        }
        let breite = if t == Stuetze {
            self.b.min(self.h)
        } else {
            self.b
        };
        check(
            breite >= z.minimum.max(z.paar) as f64,
            "Querschnitt unter Mindestmaß",
        );
        if t.balken() && self.seiten == 4 {
            let w = z.paar as f64;
            check(
                self.h >= w && self.b * self.h >= 2. * w * w,
                "Vierseitig sind h ≥ bmin und Ac ≥ 2 bmin² erforderlich",
            )
        }
        if t != Trennwand {
            let mittel = st.mehrlagig && (t.balken() || t == Platte && !self.vier);
            let einzel = if mittel {
                (self.soll(e, 0, mu, st.anzahl)?.achse as f64).max(st.a_mittel / 2.)
            } else {
                z.achse as f64
            };
            details["individualMinMm"] = json!(einzel);
            check(
                st.anzahl >= z.staebe as usize,
                "Mindeststabzahl unterschritten",
            );
            check(
                st.a_min >= einzel && st.a_mittel + 1e-9 >= z.achse as f64,
                "Achsabstand einzeln oder im Mittel unterschritten",
            );
            if t.balken() && (!mittel || t.rippe()) {
                check(
                    st.seite >= z.rand as f64,
                    "Seitlicher Eckachsabstand unterschritten",
                )
            }
            check(
                st.a_max < 70.
                    || self.netz_d >= 4. && self.netz_s > 0. && self.netz_s <= 100.
                    || !self.versuch.trim().is_empty(),
                "Ab 70 mm Oberflächenbewehrung oder Versuchsbeleg nachweisen",
            );
        }

        if t.durch() || t == Flachdecke {
            let u = self
                .umlagerung
                .filter(|u| (0.0..=100.).contains(u))
                .ok_or("Momentenumlagerung in Prozent angeben")?;
            check(
                self.stuetzdetail,
                "Stützdetails aller betroffenen Felder fehlen",
            );
            if t.durch() {
                check(
                    u <= 15.,
                    "Über 15 % Umlagerung jedes Feld als Einfeldsystem neu nachweisen",
                );
                if t == Durchlaufbalken && i >= 3 && !self.endmoment {
                    let v = self
                        .ved
                        .filter(|x| *x >= 0.)
                        .ok_or("Querkraftbetrag an erster Innenstütze fehlt")?;
                    check(
                        self.vrd > 0. && v <= self.vrd,
                        "Druckstrebe an erster Innenstütze prüfen",
                    );
                }
                if i >= 2 || matches!(t, Durchlaufplatte | RippeFest) {
                    if self.oben <= 0. || self.ly <= 0. {
                        return Err("Stützstahl und größere wirksame Spannweite ergänzen".into());
                    }
                    let min_as =
                        if t == Durchlaufplatte && self.kaltstahl && self.zwei && !self.quer {
                            self.oben.max(5. * self.b)
                        } else {
                            self.oben
                        };
                    details["topMinMm2"] = json!(min_as);
                    check(self.vorhanden >= min_as, "Stützbewehrung zu klein");
                    let mut grenzen = [0.; 2];
                    for (j, g) in grenzen.iter_mut().enumerate() {
                        if t == Durchlaufplatte {
                            let k = e
                                .zuschlag
                                .filter(|v| (0.0..=1.).contains(v) && (!de || *v == 0.15))
                                .ok_or("Nationale Zusatzlänge nach 5.7.3(2) belegen")?;
                            check(self.kalt_laenge[j] > 0., "Länge aus Zugkraftdeckung fehlt");
                            *g = self.kalt_laenge[j] + k * self.ly;
                        }
                        if i >= 2 || t == RippeFest {
                            *g = g.max(0.3 * self.ly)
                        }
                        check(self.weiter[j]>=*g&&self.weiter[j]<=self.ly,"Volle erforderliche Stützbewehrung beidseitig ausreichend weiterführen");
                    }
                    details["fullTopLengthMinM"] = json!(grenzen);
                }
            } else if i >= 2 {
                check(
                    self.oben > 0.
                        && self.vorhanden > 0.
                        && self.durch_as[0] >= 0.2 * self.oben
                        && self.durch_as[1] >= 0.2 * self.vorhanden,
                    "Stützstreifen in beiden Richtungen mit mindestens 20 % durchgehend belegen",
                )
            }
        }
        let aktuell = self.stand == self.key(e, run);
        let klasse = if t == Trennwand {
            "EI"
        } else if self.ei {
            "REI"
        } else {
            "R"
        };
        Ok(
            json!({"requiredMinutes":self.zeit,"tableClass":format!("{} {}{}",klasse,ZEIT[i],if self.stoss{"-M"}else{""}),"requirements":z,"barCheck":st,"load":quelle,"fireEffect":fi,"ambientEffect":if t.druck()||t==Trennwand{None}else{Some(ed)},"muFi":t.druck().then_some(mu),"details":details,"issues":fehler,"reviewCurrent":aktuell,"criteriaMet":aktuell&&fehler.is_empty(),"fireResistanceCertified":false}),
        )
    }
}
pub fn ausgabe(e: &Eingabe, s: &System, run: &str, m: &Netz, l: &Lauf) -> Value {
    let checks: Vec<_> = e
        .teile
        .iter()
        .map(|n| {
            let mut v = n
                .rechnung(e, s, run, Some((m, l)))
                .unwrap_or_else(|x| json!({"blocked":x,"criteriaMet":false}));
            v["id"] = json!(n.id);
            v["object"] = json!(n.objekt);
            v
        })
        .collect();
    json!({"schema":"kionov.concrete-fire/1","run":run,"input":e,"checks":checks,"designApproved":false,"generation":1,"units":"mm, mm², kN, kNm; Wand/Platte pro m. Längen und Spannweiten in m. Druck positiv.","scope":"EN 1992-1-2 Abschnitt 5, einzelne bestätigte Schnitte und Lastfälle, ETK. Tabellenklasse ist Anforderung. Kein Feuerwiderstandszeugnis. Bei Durchlauf volle erforderliche obere Bewehrung bis zur angegebenen Grenze."})
}
