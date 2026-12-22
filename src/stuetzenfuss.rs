//! Stahlstützenfüße. Alle Reaktionskomponenten stammen aus demselben Lager und Fall.
//! Die Berechnung verwendet kN, mm und MPa. Vorzeichen und Bezugsebenen siehe modell.rs.
mod beton;
mod kontakt;
mod modell;
mod platte;
mod produkt;
mod sicht;
#[cfg(test)]
mod tests;

use crate::{
    fem::{Lauf, Netz},
    stahlbau::Brandprofil,
    system::{hash, Körper, System, R},
};
use kontakt::Kontakt;
use modell::{Bezug, Wirkung};
use produkt::{Anker, Produkt};
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
pub use sicht::Sicht;
use std::collections::{BTreeMap, BTreeSet};

const NORM: &str =
    "EN 1993-1-8 §§ 3, 4 und 6 · EN 1992-1-1 § 6.7 · EN 1992-4 §§ 4, 6 und 7 · Generation 1";
const GRENZEN:&str="Senkrechte I/H-Einzelstütze, zentrisch auf ungesteifter Rechteckplatte, vier gleiche Anker in zwei äußeren Reihen. Biegung um beide Achsen. Ständige und vorübergehende STR-Fälle im Hochbau, gerissener bewehrter Normalbeton. Fachprüfung offen.";
const KONVENTION:&str="R = Lager auf Tragwerk, global [X,Y,Z,MX,MY,MZ] in kN und kNm. Fußlast = −R. u × v = +Z, u parallel zum Flansch, v zur Profilhöhe. Lokal [N,Vᵤ,Vᵥ,Mᵤ,Mᵥ,Mz], N positiv bei Druck. FEM-Knoten an OK Stahlplatte. Kontakt an UK Stahlplatte.";
const SCHEMA: &str = "kionov.column-base/1";
const TOL: f64 = 1e-8;
const ES: f64 = 210_000.;
type Ort = [f64; 2];

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct Eingabe {
    pub stuetzen: BTreeMap<String, Fuss>,
}
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct Fuss {
    land: String,
    gelten: String,
    werte: Parameter,
    // Sowohl das Profil als auch die Platte sind explizite Werkstoffdatensätze.
    profil: Stahl,
    platte: Stahl,
    b_mm: f64,
    l_mm: f64,
    t_mm: f64,
    a_gurt_mm: f64,
    a_steg_mm: f64,
    // Abstand der Reihen und der Anker pro Reihe.
    raster_mm: Ort,
    loch_mm: f64,
    produkt: Produkt,
    beton: Beton,
    bestandsplan: String,
    steifigkeit: String,
    montage: String,
    // Nachweis der starren Platte nach EN 1992-4, 6.2.1, samt Abstützeffekten.
    steif_bestaetigt: bool,
    randbedingungen: bool,
    bestaetigt: String,
}
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
struct Parameter {
    gamma_m0: f64,
    gamma_m2: f64,
    beta_w: f64,
    min_a_mm: f64,
    alpha_cc: f64,
    gamma_c: f64,
    gamma_s: f64,
    gamma_c_anker: f64,
    gamma_ms_n: f64,
    gamma_ms_v: f64,
    ec2: String,
    ec3: String,
    verankerung: String,
}
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
struct Stahl {
    sorte: String,
    fy_mpa: f64,
    fu_mpa: f64,
    bis_mm: f64,
    zeugnis: String,
}
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
struct Beton {
    // Abstände des Plattenmittelpunkts nach −u,+u,−v,+v. Der Sockel darf exzentrisch liegen.
    seiten_mm: [f64; 4],
    h_mm: f64,
    fck_mpa: f64,
    c_nom_mm: f64,
    t_moertel_mm: f64,
    f_moertel_mpa: f64,
    rau: bool,
    ec_mpa: f64,
    tiefe_bettung_mm: f64,
    fyk_bewehrung_mpa: f64,
    spalt_mm2: [f64; 2],
    spalt_beleg: String,
    rissbreite_mm: f64,
    beleg: String,
}
fn bereich(x: f64, min: f64, max: f64) -> bool {
    x.is_finite() && (min..=max).contains(&x)
}
fn belegt(s: &str) -> bool {
    s.trim().chars().count() >= 8
}
fn ort(p: Ort) -> f64 {
    p[0].hypot(p[1])
}

#[derive(Clone, Debug, Serialize)]
struct Pruefung {
    teil: String,
    abschnitt: &'static str,
    einheit: &'static str,
    ed: f64,
    rd: f64,
    eta: f64,
}
#[derive(Default)]
struct Pruefer {
    anker_unvollstaendig: bool,
    werte: Vec<Pruefung>,
    offen: BTreeSet<String>,
}
impl Pruefer {
    fn wert(
        &mut self,
        teil: impl Into<String>,
        abschnitt: &'static str,
        einheit: &'static str,
        ed: f64,
        rd: f64,
    ) -> f64 {
        let eta = ed / rd;
        self.werte.push(Pruefung {
            teil: teil.into(),
            abschnitt,
            einheit,
            ed,
            rd,
            eta,
        });
        eta
    }
    fn offen(&mut self, hinweis: impl Into<String>) {
        self.offen.insert(hinweis.into());
    }
    fn anker_offen(&mut self, hinweis: impl Into<String>) {
        self.anker_unvollstaendig = true;
        self.offen(hinweis)
    }
    fn maximum(&self) -> R<&Pruefung> {
        if self.werte.iter().any(|w| {
            !w.ed.is_finite() || w.ed < 0. || !w.rd.is_finite() || w.rd <= 0. || !w.eta.is_finite()
        }) {
            return Err("Es liegt kein endlicher positiver Bemessungswiderstand vor. Eingaben oder Versagenszustand prüfen.".into());
        }
        self.werte
            .iter()
            .max_by(|a, b| a.eta.total_cmp(&b.eta))
            .ok_or_else(|| "Keine auswertbaren Nachweise.".into())
    }
}
#[derive(Debug, Serialize)]
struct Nachweis {
    wirkung: Wirkung,
    kontakt: Kontakt,
    stahl: platte::Stahlseite,
    verankerung: beton::Betonseite,
    pruefungen: Vec<Pruefung>,
    ausnutzung: f64,
    massgebend: String,
    offen: BTreeSet<String>,
}
#[derive(Debug, Serialize)]
struct Ergebnis {
    bezug: Bezug,
    anker: Anker,
    aufbau: platte::Aufbau,
    faelle: Vec<Nachweis>,
    index: usize,
    ausnutzung: f64,
    offen: BTreeSet<String>,
}
impl Fuss {
    fn stand(&self, b: &Bezug) -> String {
        let mut v = self.clone();
        v.bestaetigt.clear();
        hash(&(SCHEMA, b, v))
    }
    fn ankerorte(&self) -> [Ort; 4] {
        let [u, v] = self.raster_mm.map(|x| x * 0.5);
        [[-u, -v], [u, -v], [-u, v], [u, v]]
    }
    fn kanten(&self) -> [f64; 4] {
        std::array::from_fn(|i| self.beton.seiten_mm[i] - self.raster_mm[i / 2] * 0.5)
    }
}
fn rechnen(v: &Fuss, s: &System, t: &Körper, run: &str, m: &Netz, l: &Lauf) -> R<Ergebnis> {
    let b = modell::uebernehmen(t, s, run, m, l)?;
    if v.bestaetigt.is_empty() || v.bestaetigt != v.stand(&b) {
        return Err("Stützenfuß, Lagerreaktionen oder Projektstand geändert. Zuordnung, Geltung und Daten erneut prüfen und bestätigen.".into());
    }
    let (a, p) = modell::pruefen(v, &b)?;
    let mut offen = BTreeSet::new();
    if b.probe {
        offen.insert("Synthetische Rechenkontrolle. Projektgeltung, Landeswerte und Ausführungsdetails sind nicht belegt.".into());
    }
    offen.insert("Anschlusssteifigkeit und Rotation mit dem Gebäudemodell abgleichen. Verformungen im Gebrauchszustand, Lastweiterleitung, Teilflächenquerzug, Bewehrungsführung und Gründung getrennt nachweisen.".into());
    offen.insert("Bemessung gilt für die ausgewiesenen STR-Fälle. Montagezustand, Toleranzen, Korrosionsschutz, Dauerhaftigkeit, Ermüdung, Brand und Erdbeben je nach Projekt ergänzen.".into());
    let mut faelle = vec![];
    for w in &b.wirkungen {
        let mut z = Pruefer::default();
        let k = kontakt::loesen(v, &a, &p, w).map_err(|e| format!("{} · {e}", w.fall))?;
        let stahl = platte::rechnen(v, &b.profil, &p, &k, w, &mut z)?;
        let verankerung = beton::rechnen(v, &a, &k, w, &mut z)?;
        let max = z.maximum()?;
        let (ausnutzung, massgebend) = (max.eta, max.teil.clone());
        offen.extend(z.offen.iter().cloned());
        faelle.push(Nachweis {
            wirkung: w.clone(),
            kontakt: k,
            stahl,
            verankerung,
            pruefungen: z.werte,
            ausnutzung,
            massgebend,
            offen: z.offen,
        });
    }
    let index = (0..faelle.len())
        .max_by(|&i, &j| faelle[i].ausnutzung.total_cmp(&faelle[j].ausnutzung))
        .ok_or("Keine STR-Kombination.")?;
    Ok(Ergebnis {
        bezug: b,
        anker: a,
        aufbau: p,
        ausnutzung: faelle[index].ausnutzung,
        faelle,
        index,
        offen,
    })
}

pub fn ausgabe(v: &Eingabe, s: &System, run: &str, m: &Netz, l: &Lauf) -> Value {
    let rows:Vec<_>=v.stuetzen.iter().map(|(id,f)|{
        let r=s.teile.iter().find(|t|t.id==*id).ok_or_else(||"Stütze fehlt im aktuellen System.".to_string())
            .and_then(|t|rechnen(f,s,t,run,m,l));
        let mut x=json!({"memberId":id,"jointId":format!("{id}/Fuss"),"input":f,"designApproved":false});
        match r {
            Ok(b)=>{
                let teil=b.faelle.iter().any(|k|!k.offen.is_empty());
                x["partial"]=json!(teil);
                x["governingCase"]=json!(b.faelle[b.index].wirkung.fall);
                x["peakCalculatedCheck"]=json!(b.ausnutzung);
                if !teil{x["utilization"]=json!(b.ausnutzung)}
                x["result"]=json!(b);
            }
            Err(e)=>x["blocked"]=json!(e),
        };
        x
    }).collect();
    let blocked = rows.iter().filter(|x| x.get("blocked").is_some()).count();
    let exceed = rows
        .iter()
        .filter(|x| {
            x["peakCalculatedCheck"]
                .as_f64()
                .is_some_and(|eta| eta > 1.)
        })
        .count();
    json!({"schema":SCHEMA,"method":NORM,"scope":GRENZEN,"axes":KONVENTION,"run":run,
        "review":"Offen","designApproved":false,"coverage":{"assigned":rows.len(),"calculated":rows.len()-blocked,"blockedCount":blocked,"partialCount":rows.iter().filter(|x|x["partial"]==true).count(),"exceededCount":exceed},
        "sources":produkt::quellen(s),"members":rows})
}

impl Fuss {
    pub(crate) fn detail3d(&self, t: &Körper) -> R<crate::raum::metall::Bauteile> {
        use crate::raum::metall::{Bauteile, Platte, Rahmen};
        let [a, b] = t.punkte.ok_or("Stützenachse festlegen")?;
        if (a[0] - b[0]).hypot(a[1] - b[1]) > 1e-6 || t.versatz.unwrap_or_default() != [0.; 3] {
            return Err("Fußplatte benötigt eine senkrechte Achse ohne Versatz".into());
        }
        let unten = a[2] > b[2];
        let r = Rahmen::stab(t, unten)?;
        let ort = Rahmen {
            o: r.o,
            u: if unten { r.v.map(|x| -x) } else { r.v },
            v: r.n,
            n: [0., 0., 1.],
        };
        let mut bild = Bauteile::default();
        bild.platten.push(Platte {
            name: "Fußplatte".into(),
            rahmen: ort.ab([0., 0., -self.t_mm * 0.5]),
            mass: [self.b_mm, self.l_mm, self.t_mm],
            bohrungen: self
                .ankerorte()
                .into_iter()
                .map(|[u, v]| [u, v, self.loch_mm])
                .collect(),
            farbe: [88, 132, 167],
        });
        let sohle = -self.t_mm - self.beton.t_moertel_mm;
        let [a, b, c, d] = self.beton.seiten_mm;
        let h = self.beton.h_mm;
        if [a, b, c, d, h].iter().all(|v| *v > 0.) {
            bild.platten.push(Platte {
                name: "Betonsockel".into(),
                rahmen: ort.ab([(b - a) / 2., (d - c) / 2., sohle - h * 0.5]),
                mass: [a + b, c + d, h],
                bohrungen: Vec::new(),
                farbe: [174, 189, 201],
            });
        }
        if self.beton.t_moertel_mm > 0. {
            bild.platten.push(Platte {
                name: "Verguss unter der Fußplatte".into(),
                rahmen: ort.ab([0., 0., sohle + self.beton.t_moertel_mm / 2.]),
                mass: [self.b_mm, self.l_mm, self.beton.t_moertel_mm],
                bohrungen: Vec::new(),
                farbe: [203, 189, 147],
            });
        }
        match Anker::aus(self) {
            Ok(anker) => {
                for (i, [u, v]) in self.ankerorte().into_iter().enumerate() {
                    bild.stifte.push((
                        format!(
                            "Anker {} · {} · hnom {:.1} mm",
                            i + 1,
                            anker.name,
                            anker.hnom_mm
                        ),
                        ort.ort([u, v, sohle - anker.hnom_mm]),
                        ort.ort([u, v, sohle + anker.ueberstand_mm]),
                        anker.d_mm,
                    ));
                }
            }
            Err(e) => bild.hinweise.push(e),
        }
        Ok(bild)
    }
}
