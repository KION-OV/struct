//! Stahlbauteile im Brandfall, erste Eurocode-Generation.
//! Der Rechenweg bleibt an das bestätigte Profil und die Brandereignisse
//! im jeweiligen Modellstand gebunden.
mod eingabe;
mod schnitt;
mod temperatur;
#[cfg(test)]
mod tests;
mod tragfaehigkeit;

use crate::{
    bilanz::Rolle,
    fem::{norm, Lauf, Netz},
    stahlbau::Brandprofil,
    system::{hash, minus, Körper, System, R},
};
pub use eingabe::Sicht;
use schnitt::Kombination;
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use std::collections::{BTreeMap, BTreeSet};
use temperatur::{Verlauf, Waerme};
use tragfaehigkeit::{Lagerung, Nachweis};

pub type Liste = BTreeMap<String, Eingabe>;
const DIN:&str="DIN EN 1991-1-2:2010-12 + DIN EN 1991-1-2/NA:2015-09 · DIN EN 1993-1-2:2010-12 + DIN EN 1993-1-2/NA:2010-12";
const OENORM:&str="ÖNORM EN 1991-1-2:2013-01-15 + ÖNORM B 1991-1-2:2003-12-01 · ÖNORM EN 1993-1-2:2012-03-01 + ÖNORM B 1993-1-2:2022-07-01";
const DIN_GAMMA:&str="DIN EN 1993-1-2/NA:2010-12 zu 2.3 und 4.2.3.6(1), mechanische und thermische Materialeigenschaften sowie Klasse 4";
const DIN_PSI:&str="DIN EN 1991-1-2/NA:2015-09 zu 4.3.1(2), in der Regel ψ₂, bei Wind als Leiteinwirkung für Wind ψ₁";

fn im_bereich(x: f64, min: f64, max: f64) -> bool {
    x.is_finite() && (min..=max).contains(&x)
}
fn belegt(text: &str) -> bool {
    let t = text.trim();
    t.chars().count() >= 5 && t.len() <= 4096 && t.chars().any(|c| c.is_alphabetic())
}

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Eingabe {
    land: String,
    region: String,
    norm: String,
    geltung: String,
    parameter_beleg: String,
    begleit_beleg: String,
    gamma_mech: f64,
    gamma_therm: f64,
    theta4_c: f64,
    stahl: String,
    klasse: u16,
    fy_mpa: f64,
    bis_mm: f64,
    materialbeleg: String,
    kaltbeleg: String,
    grenzen: bool,
    national: bool,
    szenarien: Vec<Szenario>,
    bestaetigt: String,
}
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct Szenario {
    kombination: Kombination,
    waerme: Waerme,
    heizrate_beleg: String,
    lagerung: Lagerung,
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    je_fall: BTreeMap<String, Lagerung>,
}

struct Modell {
    q: Brandprofil,
    laenge: f64,
    g: f64,
}
#[derive(Serialize)]
struct Ergebnis {
    stand: String,
    profil: Brandprofil,
    laenge_m: f64,
    g_mpa: f64,
    ereignisse: Vec<Ereignis>,
    offen: Vec<String>,
    bewertung: &'static str,
}
#[derive(Serialize)]
struct Ereignis {
    ad: String,
    temperatur: Verlauf,
    faelle: Vec<Nachweis>,
    offen: Vec<String>,
}

impl Eingabe {
    fn schluessel(&self, run: &str, id: &str) -> String {
        let mut v = self.clone();
        v.bestaetigt.clear();
        hash(&("EC3/Brand/1", run, id, v))
    }
    fn land_setzen(&mut self, code: &str) {
        self.land = code.into();
        self.region.clear();
        self.geltung.clear();
        self.national = false;
        self.bestaetigt.clear();
        if code == "DE" {
            self.norm = DIN.into();
            self.gamma_mech = 1.;
            self.gamma_therm = 1.;
            self.theta4_c = 350.;
            self.parameter_beleg = DIN_GAMMA.into();
            self.begleit_beleg = DIN_PSI.into();
        } else {
            self.norm = OENORM.into();
            self.gamma_mech = 0.;
            self.gamma_therm = 0.;
            self.theta4_c = 0.;
            self.parameter_beleg.clear();
            self.begleit_beleg.clear();
        }
        for z in &mut self.szenarien {
            z.kombination.brand = false;
            z.kombination.haeufig = None;
            z.kombination.wind_fuehrt = None;
            z.kombination.windkennung.clear();
            z.waerme.schutz.geprueft = false;
        }
    }
    fn modell(&self, s: &System, t: &Körper) -> R<Modell> {
        if t.rolle != Rolle::Tragend || t.flaeche || t.bogen.is_some() || t.verhalten.is_some() {
            return Err("Für das vereinfachte Brandverfahren einen geraden, tragenden Stab mit konstanter Querschnittsform wählen.".into());
        }
        let [a, b] = t.punkte.ok_or("Stabachse fehlt.")?;
        let laenge = norm(minus(b, a));
        if !im_bereich(laenge, 0.01, 1000.) {
            return Err("Stablänge prüfen.".into());
        }
        let de = self.land == "DE";
        if (!de && self.land != "AT")
            || self.norm != if de { DIN } else { OENORM }
            || self.region.trim().chars().count() < 3
            || self.region.len() > 200
            || !belegt(&self.geltung)
            || !self.national
        {
            return Err("Geltende erste Eurocode-Generation für Deutschland oder Österreich, Bundesland und projektspezifische baurechtliche Grundlage bestätigen.".into());
        }
        if s.norm.as_ref().is_some_and(|b| {
            b.country != self.land || b.region.trim() != self.region.trim() || b.generation != 1
        }) {
            return Err(
                "Land, Region oder Normgeneration stimmen nicht mit dem Einwirkungsmodell überein."
                    .into(),
            );
        }
        if !belegt(&self.parameter_beleg)
            || !belegt(&self.begleit_beleg)
            || !im_bereich(self.gamma_mech, 1., 2.)
            || self.gamma_therm != 1.
            || (self.theta4_c != 0. && !im_bereich(self.theta4_c, 20.01, 700.))
            || (de && (self.gamma_mech != 1. || self.theta4_c != 350.))
        {
            return Err("Nationale Parameter, Kombinationsregel und Fundstellen prüfen. Das Wärmemodell erfordert γM,fi,therm = 1. Für Deutschland sind die Werte des NA 2010 gebunden.".into());
        }
        if !matches!(self.klasse, 235 | 275 | 355 | 420 | 460)
            || !im_bereich(self.fy_mpa, self.klasse as f64 * 0.65, self.klasse as f64)
            || self.stahl.trim().len() < 3
            || !belegt(&self.materialbeleg)
        {
            return Err("Baustahl S235, S275, S355, S420 oder S460, genaue Bezeichnung, Streckgrenze bei 20 °C und Materialbeleg eingeben.".into());
        }
        let q = t
            .stahlprofil
            .as_ref()
            .ok_or("Unter Bauteile das tatsächliche Stahlprofil einstellen.")?
            .brandwerte(t.b, t.h, self.fy_mpa)?;
        let g = t.stabwerte()?[4] * 1e-3;
        if !im_bereich(t.e_gpa, 209.999, 210.001)
            || !im_bereich(t.nu.unwrap_or_default(), 0.29999, 0.30001)
            || !im_bereich(g, 80760., 81010.)
            || q.iy_mm4 + 1e-6 < q.iz_mm4
            || !im_bereich(self.bis_mm, q.dicke_mm, 1000.)
        {
            return Err(format!("Profil prüfen. Starke Achse y, E = 210 GPa, ν = 0,3, G aus E und ν oder 81 GPa. Die Streckgrenze muss für {:.2} mm gelten.",q.dicke_mm));
        }
        if !self.grenzen || !belegt(&self.kaltbeleg) {
            return Err("Kaltbemessung, ungeschwächten Querschnitt, Baustahl nach Tabelle 3.1, Aussteifung und Anwendbarkeit des Bauteilverfahrens dokumentieren.".into());
        }
        if !(1..=16).contains(&self.szenarien.len()) {
            return Err("Je Stab 1 bis 16 eindeutige Brandereignisse eingeben.".into());
        }
        Ok(Modell { q, laenge, g })
    }
}

fn rechnen(
    v: &Eingabe,
    t: &Körper,
    run: &str,
    s: &System,
    fem: Option<(&Netz, &Lauf)>,
) -> R<Ergebnis> {
    let stand = v.schluessel(run, &t.id);
    let m = v.modell(s, t)?;
    if run.is_empty() || v.bestaetigt != stand {
        return Err("Stahlbrand-Eingaben für diesen Modellstand bestätigen.".into());
    }
    let mut namen = BTreeSet::new();
    let mut offen = Vec::new();
    let mut ereignisse = Vec::new();
    if s.norm.as_ref().is_some_and(|b| b.probe) {
        offen.push(
            "Synthetischer Modelllauf. Ergebnisse ausschließlich zum Softwarevergleich.".into(),
        );
    }
    let zuordnungen = if v.szenarien.iter().all(|z| z.kombination.manuell) {
        Ok(Vec::new())
    } else {
        schnitt::aus_modell(t, s, fem)
    };
    for (i, z) in v.szenarien.iter().enumerate() {
        let id = z.kombination.ad.trim();
        if !namen.insert(id) {
            return Err(format!(
                "Ereignis {id} doppelt. Je Brand eine eindeutige Ad-Kennung wählen."
            ));
        }
        let ereignis = z
            .rechnen(v, &m, s, &zuordnungen)
            .map_err(|e| format!("Brand {} · {id} · {e}", i + 1))?;
        ereignisse.push(ereignis);
    }
    let grenze = ereignisse
        .iter()
        .any(|e| e.faelle.iter().any(|f| f.erste_grenze.is_some()));
    let unvollstaendig = !offen.is_empty()
        || ereignisse
            .iter()
            .any(|e| !e.offen.is_empty() || e.faelle.iter().any(|f| !f.offen.is_empty()));
    let bewertung = if grenze {
        "Ein Rechenkriterium ist verletzt"
    } else if unvollstaendig {
        "Auswertung enthält offene Punkte"
    } else {
        "Berechnete Kriterien für die eingegebenen Brandfälle eingehalten"
    };
    Ok(Ergebnis {
        stand,
        profil: m.q,
        laenge_m: m.laenge,
        g_mpa: m.g,
        ereignisse,
        offen,
        bewertung,
    })
}
impl Szenario {
    fn rechnen(
        &self,
        v: &Eingabe,
        m: &Modell,
        s: &System,
        zuordnungen: &R<Vec<schnitt::Zuordnung>>,
    ) -> R<Ereignis> {
        let mut offen = Vec::new();
        if v.land == "DE" && self.kombination.wind_fuehrt.is_none() {
            return Err(
                "Für den deutschen Brandfall ausdrücklich angeben, ob Wind die Leiteinwirkung ist."
                    .into(),
            );
        }
        if v.land != "DE" && self.kombination.wind_fuehrt.is_some() {
            return Err(
                "Die deutsche Wind-Sonderregel kann nicht auf Österreich übertragen werden.".into(),
            );
        }
        let schnitte = self.kombination.bestimmen(&m.q, s, m.laenge, zuordnungen)?;
        if self.kombination.manuell {
            offen.push("Manuelle ULS_ACC-Schnitte decken nur die eingegebenen Stationen ab. Vollständigkeit des Stabverlaufs und aller zugehörigen Kombinationen gesondert prüfen.".into());
        }
        if self
            .je_fall
            .keys()
            .any(|k| !schnitte.iter().any(|x| &x.fall == k))
        {
            return Err("Für nicht mehr vorhandene Kombinationen liegen gesonderte Lagerungsdaten vor. Diese Zuordnung prüfen.".into());
        }
        let mut temperatur = self.waerme.rechnen(&m.q, v.land == "DE")?;
        if let Some(zeit) = temperatur.erste_ueberschreitung_s {
            offen.push(format!("Ab {zeit} s ist die zulässige Stahltemperatur der Bekleidung überschritten. Der weitere Verlauf ist nicht anwendbar. Die geforderte Branddauer ist damit nicht nachgewiesen."));
        }
        if let Some([min, max]) = temperatur.spanne_k_min {
            if min < 2. || max > 50. {
                offen.push(format!("Erwärmung in gleitenden Minuten von {min:.2} bis {max:.2} K/min. Die Annahme aus EN 1993-1-2, 3.2.1 von 2 bis 50 K/min ist gesondert zu beurteilen. {}",if belegt(&self.heizrate_beleg) {"Eine projektseitige Beurteilung ist hinterlegt."}else{"Der Beleg fehlt."}));
            }
        }
        let faelle = schnitte
            .into_iter()
            .map(|schnitt| {
                let name = schnitt.fall.clone();
                Nachweis::bestimmen(v, m, self, &temperatur, schnitt)
                    .map_err(|e| format!("{name} · {e}"))
            })
            .collect::<R<Vec<_>>>()?;
        temperatur.sekunden = Vec::new();
        Ok(Ereignis {
            ad: self.kombination.ad.trim().into(),
            temperatur,
            faelle,
            offen,
        })
    }
}

#[cfg(test)]
pub fn ausgabe(liste: &Liste, s: &System, run: &str, m: &Netz, l: &Lauf) -> Value {
    fuer_stahl(liste, s, run, m, l, &BTreeSet::new())
}
pub fn fuer_stahl(
    liste: &Liste,
    s: &System,
    run: &str,
    m: &Netz,
    l: &Lauf,
    alu: &BTreeSet<&str>,
) -> Value {
    let mut members = liste
        .iter()
        .map(|(id, v)| {
            let r = s
                .teile
                .iter()
                .find(|t| t.id == *id)
                .ok_or_else(|| "Stab fehlt".to_string())
                .and_then(|t| rechnen(v, t, run, s, Some((m, l))));
            match r {
                Ok(result) => json!({"memberId":id,"input":v,"result":result}),
                Err(err) => json!({"memberId":id,"input":v,"blocked":err}),
            }
        })
        .collect::<Vec<_>>();
    let ids = s
        .teile
        .iter()
        .filter(|t| {
            t.rolle == Rolle::Tragend
                && !t.flaeche
                && t.stahlprofil.is_some()
                && !alu.contains(t.id.as_str())
        })
        .map(|t| t.id.as_str())
        .collect::<BTreeSet<_>>();
    for &id in &ids {
        if !liste.contains_key(id) {
            members.push(json!({"memberId":id,"blocked":"Stahlprofil vorhanden. Für diesen Stab liegt keine Brandbemessung vor."}));
        }
    }
    let blocked = members
        .iter()
        .filter(|z| z.get("blocked").is_some())
        .count();
    json!({
        "schema":"kionov.steel-fire-design/1","run":run,"members":members,"designApproved":false,
        "coverage":{"profileCount":ids.len(),"entryCount":members.len(),"blockedCount":blocked},
        "method":"EN 1991-1-2, 3.1, 3.2, 4.3.1 und EN 1993-1-2, 2.3, 3.2, 3.4, 4.2.2, 4.2.3, 4.2.5 · erste Generation",
        "scope":"Einzelstäbe in Innenräumen, einheitliche Temperatur und konstante Brand-Schnittgrößen je Kombination. Keine automatische Ermittlung thermischer Zwangskräfte, Anschlüsse oder Gesamttragwerkswirkung im Brand.",
        "units":{"actions":"N, Vy, Vz in kN, Mt, My, Mz in kNm · lokal, Zug positiv","length":"Stationen in m, Profilabmessungen in mm","temperature":"°C","time":"s","stress":"MPa","stabilityArrays":"y, z, LT"},
        "data":"Spannungen an gleichzeitigen Schnitten. Stabstabilität mit einer Hülle innerhalb derselben Kombination. Bei Klasse 4 gilt die strenge Temperaturgrenze."
    })
}
