//! Plattenförmige Bauteile im Hochbau, EC3 erste Generation.
//! Der Blechträger folgt der bestätigten Stahlachse und dem gemeinsamen FEM-Lauf.
mod einleitung;
mod feld;
mod querschnitt;
mod sicht;
mod steife;
#[cfg(test)]
mod tests;

use crate::{
    fem::{Lauf, Netz},
    stabschnitt::{self, Probe},
    stahlbau::{Brandprofil, Liste},
    system::{hash, Körper, System, R},
};
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
pub use sicht::Sicht;
use std::collections::{BTreeMap, BTreeSet};

const E: f64 = 210_000.;
const TOL: f64 = 1e-7;
const GRENZEN:&str="Gerade, doppelt symmetrische I/H-Träger aus einem Stahl mit ungelochten ebenen Blechen, parallelen Flanschen und ohne Längssteifen. Statische Beanspruchung im Hochbau. Querkraft und örtliche Druckeinleitung in Stegebene. Räumliche Zusatzbeanspruchung, globale Stabilität, Details, Ermüdung und Brand gesondert beurteilen.";
const NORM:&str="EN 1993-1-5 · Generation 1 · Schubverzerrung, wirksame Breiten, Schubbeulen, örtliche Lasteinleitung, Interaktionen und Quersteifen";
const KRAFT:&str="Stabachse von A nach B, N bei Zug positiv. [N, Vy, Vz, Mt, My, Mz] in kN und kNm. Querlast Fz = Vz links − Vz rechts. Druckeinleitung oben bei negativem Fz, unten bei positivem Fz.";
const SCHNITT:&str="Alle STR-Kombinationen getrennt, Elementufer, Stationsraster, Beulfeldränder, Momentenextrema und Zwischenwerte. Die numerische Intervallgrenze wird getrennt von gleichzeitig wirkenden Schnittgrößen ausgewiesen.";

#[derive(Serialize)]
pub(crate) struct Grundlagen {
    pub land: String,
    pub region: String,
    pub norm: String,
    pub stand: String,
    pub stahl: String,
    pub nenn: u16,
    pub fy: f64,
    pub fu: f64,
    pub bis_mm: f64,
    pub gamma0: f64,
    pub gamma1: f64,
    pub eta: f64,
    pub laenge_m: f64,
    pub geschweisst: bool,
    #[serde(skip)]
    pub profil: Brandprofil,
}
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct Eingabe {
    pub traeger: BTreeMap<String, Traeger>,
}
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct Traeger {
    ausgabe: Ausgabe,
    geltung: String,
    national: String,
    rho_lim: f64,
    le_m: f64,
    ort: Bereich,
    lag_beleg: String,
    rand: [Rand; 2],
    innen: Vec<Quersteife>,
    lagerlaenge_mm: f64,
    kontakt: Vec<Druckplatte>,
    lage_beleg: String,
    naht: Naht,
    flanschbeitrag: bool,
    rechteckig: bool,
    gelenkig: bool,
    lastpfad: bool,
    beidseitig: bool,
    bestaetigt: String,
}
#[derive(Clone, Copy, Debug, Default, PartialEq, Serialize, Deserialize)]
enum Ausgabe {
    #[default]
    Offen,
    DE2017,
    DE2019,
    AT2020,
}
impl Ausgabe {
    fn text(self) -> &'static str {
        match self {
            Self::Offen => "Ausgabe wählen",
            Self::DE2017 => "DIN EN 1993-1-5:2017-07 + NA:2016-04",
            Self::DE2019 => "DIN EN 1993-1-5:2019-10 + Berichtigung 1:2020-07 + NA:2018-11",
            Self::AT2020 => "ÖNORM EN 1993-1-5:2020-01-15 + ÖNORM B 1993-1-5:2008-05-01",
        }
    }
}
#[derive(Clone, Copy, Debug, Default, PartialEq, Serialize, Deserialize)]
enum Bereich {
    #[default]
    Huelle,
    Feld,
    Stuetzmoment,
    Endauflager,
    Kragarm,
}
impl Bereich {
    fn text(self) -> &'static str {
        match self {
            Self::Huelle => "Ungünstigster Wert über alle Bereiche",
            Self::Feld => "Feldmoment",
            Self::Stuetzmoment => "Stützmoment",
            Self::Endauflager => "Endauflager",
            Self::Kragarm => "Kragarm",
        }
    }
}
#[derive(Clone, Copy, Debug, Default, PartialEq, Serialize, Deserialize)]
enum Art {
    #[default]
    Ohne,
    Paar,
    Doppel,
}
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
struct Rand {
    art: Art,
    ueberstand_mm: f64,
    abstand_mm: f64,
    blech: Abmessung,
}
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
struct Quersteife {
    x_m: f64,
    blech: Abmessung,
}
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
struct Abmessung {
    breite_mm: f64,
    dicke_mm: f64,
    knickfaktor: f64,
}
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
struct Druckplatte {
    x_m: f64,
    ss_mm: f64,
    folgt: bool,
}
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
struct Naht {
    de_2010: bool,
    steg_mm: f64,
    steife_mm: f64,
    beta_w: f64,
    gamma2: f64,
    minimum_mm: f64,
    beleg: String,
}

fn zwischen(x: f64, min: f64, max: f64) -> bool {
    x.is_finite() && x >= min && x <= max
}
fn belegt(text: &str) -> bool {
    text.trim().chars().count() >= 5
        && text.len() <= 4096
        && text.chars().any(|a| a.is_alphabetic())
}

impl Grundlagen {
    fn hw(&self) -> f64 {
        self.profil.h_mm - 2. * self.profil.gurt_mm
    }
    fn aw(&self) -> f64 {
        self.hw() * self.profil.steg_mm
    }
    fn eps(&self) -> f64 {
        (235. / self.fy).sqrt()
    }
    fn fyd(&self) -> f64 {
        self.fy / self.gamma0
    }
    fn c(&self) -> f64 {
        self.hw() - 2. * self.profil.radius_mm
    }
}

impl Traeger {
    fn stand(&self, g: &Grundlagen, id: &str) -> String {
        let mut v = self.clone();
        v.bestaetigt.clear();
        hash(&("EC3/Blech/1", &g.stand, id, v))
    }
    fn steifen(&self, g: &Grundlagen) -> Vec<f64> {
        let mut x = vec![0.];
        x.extend(self.innen.iter().map(|q| q.x_m));
        x.push(g.laenge_m);
        x
    }
    fn kontrollieren(&self, g: &Grundlagen) -> R<()> {
        let de = g.land == "DE";
        if self.ausgabe == Ausgabe::Offen
            || de == (self.ausgabe == Ausgabe::AT2020)
            || !belegt(&self.geltung)
            || !belegt(&self.national)
        {
            return Err("Die passende Ausgabe, ihre Geltung und die nationalen Festlegungen zum Projekt belegen.".into());
        }
        if !zwischen(self.rho_lim, 0.5, 1.) || de && (self.rho_lim != 0.5 || g.eta != 1.2) {
            return Err("ρlim und η prüfen. Für den gewählten deutschen Hochbauansatz gelten 0,5 und 1,2 bis S460.".into());
        }
        if !zwischen(self.le_m, 0.01, 1000.) || !belegt(&self.lag_beleg) {
            return Err(
                "Wirksame Länge Le und Momentenbereich für die Schubverzerrung belegen.".into(),
            );
        }
        if !self.rechteckig || !self.gelenkig || !self.lastpfad || !belegt(&self.lage_beleg) {
            return Err("Geometrie, Randlagerung, Druckkontakt und Lastpfade einschließlich der Linienlasten prüfen und belegen.".into());
        }
        if self.innen.len() > 40 || self.kontakt.len() > 120 {
            return Err(
                "Höchstens 40 innere Quersteifen und 120 abweichende Lastplatten je Träger.".into(),
            );
        }
        if !zwischen(self.lagerlaenge_mm, 0., g.hw() - TOL) {
            return Err(
                "Die Länge der starren Lasteinleitung muss kleiner als die lichte Steghöhe sein."
                    .into(),
            );
        }
        for (i, p) in self.kontakt.iter().enumerate() {
            if !zwischen(p.x_m, 0., g.laenge_m + TOL)
                || !zwischen(p.ss_mm, 0., g.hw() - TOL)
                || self.kontakt[..i]
                    .iter()
                    .any(|v| (v.x_m - p.x_m).abs() < TOL)
            {
                return Err(
                    "Lastplatten eindeutig einem Ort auf dem Träger zuordnen und Länge prüfen."
                        .into(),
                );
            }
        }
        let x = self.steifen(g);
        if x.windows(2).any(|w| !zwischen(w[1] - w[0], 0.01, 1000.)) {
            return Err("Quersteifen entlang der Trägerachse aufsteigend mit eindeutigen Abständen eingeben.".into());
        }
        steife::pruefen(self, g)?;
        Ok(())
    }
}

#[derive(Serialize)]
struct Ergebnis {
    grundlagen: Grundlagen,
    ausgabe: &'static str,
    blech: querschnitt::Blech,
    felder: Vec<feld::Feld>,
    kombinationen: Vec<Kombination>,
    massgebend: usize,
    ausnutzung: f64,
    offen: BTreeSet<String>,
}
#[derive(Serialize)]
struct Kombination {
    fall: String,
    faktoren: BTreeMap<String, f64>,
    felder: Vec<feld::Pruefung>,
    knoten: Vec<einleitung::Kraft>,
    lasten: Vec<einleitung::Nachweis>,
    steifen: Vec<steife::Nachweis>,
    ausnutzung: f64,
    massgebend: String,
    offen: BTreeSet<String>,
}

fn reihe(
    t: &Körper,
    m: &Netz,
    l: &Lauf,
    felder: &[feld::Feld],
    g: &Grundlagen,
) -> R<stabschnitt::Reihe> {
    if m.iteration.is_some()
        || !m.kontakt.is_empty()
        || !m.verhalten.is_empty()
        || l.faelle
            .iter()
            .any(|f| !f.schritte.is_empty() || !f.fehler.is_finite() || f.fehler >= 1e-5)
    {
        return Err(
            "Für den Blechträger einen linearen, im Gleichgewicht stehenden Gebäudelauf verwenden."
                .into(),
        );
    }
    if m.querschnitte.get(&t.id) != Some(&t.stabwerte()?)
        || m.material.get(&t.id) != Some(&[t.e_gpa * 1e6, t.nu.ok_or("Querdehnzahl fehlt.")?])
    {
        return Err(
            "Profil oder Material passen nicht zum Steifigkeitsansatz des Gebäudelaufs.".into(),
        );
    }
    let indices = m
        .staebe
        .iter()
        .enumerate()
        .filter_map(|(i, x)| (x.4 == t.id).then_some(i))
        .collect::<Vec<_>>();
    let mut mit_stationen = t.clone();
    let raster = mit_stationen.raster.get_or_insert_with(Default::default);
    for f in felder {
        let d = (0.4 * f.a_mm).min(0.5 * g.hw()) / 1000.;
        raster
            .stationen
            .extend([f.von_m, f.von_m + d, f.bis_m - d, f.bis_m]);
    }
    raster.stationen.sort_by(f64::total_cmp);
    raster.stationen.dedup_by(|a, b| (*a - *b).abs() < TOL);
    stabschnitt::auswerten(&mit_stationen, m, l, &indices)
}

struct Modell<'a> {
    g: &'a Grundlagen,
    v: &'a Traeger,
    q: &'a querschnitt::Blech,
    felder: &'a [feld::Feld],
    m: &'a Netz,
    s: &'a System,
    t: &'a Körper,
}
impl Modell<'_> {
    fn kombination(&self, c: &stabschnitt::Fall, k: &crate::norm::Fall) -> R<Kombination> {
        let (g, v, q) = (self.g, self.v, self.q);
        if c.samples.is_empty()
            || c.samples
                .iter()
                .any(|p| p.values.iter().any(|x| !zwischen(*x, -1e9, 1e9)))
        {
            return Err(format!(
                "{} · ungültige oder fehlende Stationswerte.",
                k.case
            ));
        }
        let mut offen = BTreeSet::new();
        let knoten = einleitung::kraefte(v, g, self.s, self.t, self.m, &c.samples, &k.factors)?;
        let mut felder = vec![];
        let mut grad = 0_f64;
        let mut massgebend = String::new();
        for (i, f) in self.felder.iter().enumerate() {
            let check = feld::Kontext { v, g, q, f }.pruefen(&c.samples)?;
            if [1, 3, 5]
                .iter()
                .any(|&j| check.maximalwerte[j].abs() > 1e-6)
            {
                offen.insert("Vy, Mt oder Mz vorhanden. Der räumliche Interaktions- und Torsionsnachweis bleibt offen. Zusatzschub wird ungünstig dem Steg zugeordnet.".into());
            }
            if check.intervallgrenze > check.massgebend.ausnutzung + 0.00011 {
                offen.insert(format!("Feld {} · Intervallgrenze {:.4} oberhalb des ausgewerteten Maximums {:.4}. Stationsraster verfeinern.",
                    i+1,check.intervallgrenze,check.massgebend.ausnutzung));
            }
            if check.intervallgrenze > grad || massgebend.is_empty() {
                grad = check.intervallgrenze;
                massgebend = format!(
                    "Beulfeld {} · Schnitt bei {:.4} m",
                    i + 1,
                    check.massgebend.x_m
                );
            }
            felder.push(check);
        }
        if q.hw_mm / q.steg_mm > q.steg_knicken_grenze
            && c.samples
                .iter()
                .any(|p| p.values[0] < -TOL || p.values[4].abs() > TOL || p.values[5].abs() > TOL)
        {
            let eta = q.hw_mm / q.steg_mm / q.steg_knicken_grenze;
            if eta > grad {
                grad = eta;
                massgebend = "Flanschinduziertes Stegblechbeulen · 8.1".into();
            }
        }
        let lasten = einleitung::rechnen(v, g, q, self.felder, &knoten, &c.samples, &mut offen)?;
        for z in &lasten {
            if z.ausnutzung > grad {
                grad = z.ausnutzung;
                massgebend = format!("Örtliche Lasteinleitung bei {:.4} m", z.von_m);
            }
        }
        let steifen = steife::rechnen(v, g, self.felder, &felder, &knoten, &mut offen);
        for z in &steifen {
            if z.ausnutzung > grad {
                grad = z.ausnutzung;
                massgebend = format!("{} bei {:.4} m", z.art, z.x_m);
            }
        }
        if !grad.is_finite()
            || lasten.iter().any(|z| !z.ausnutzung.is_finite())
            || steifen.iter().any(|z| !z.ausnutzung.is_finite())
        {
            return Err(format!(
                "{} · singulärer Widerstand oder nicht endliches Ergebnis.",
                k.case
            ));
        }
        Ok(Kombination {
            fall: k.case.clone(),
            faktoren: k.factors.clone(),
            felder,
            knoten,
            lasten,
            steifen,
            ausnutzung: grad,
            massgebend,
            offen,
        })
    }
}
fn rechnen(
    v: &Traeger,
    stahl: &Liste,
    s: &System,
    t: &Körper,
    run: &str,
    m: &Netz,
    l: &Lauf,
) -> R<Ergebnis> {
    if run.is_empty() || run != s.bestaetigt {
        return Err("Aktuellen Gebäudelauf bestätigen.".into());
    }
    let g = stahl
        .get(&t.id)
        .ok_or(
            "Im Stahlbau zuerst die Stabbemessung mit Material und nationalen Parametern anlegen.",
        )?
        .blechwerte(s, t, run)?;
    v.kontrollieren(&g)?;
    if v.bestaetigt != v.stand(&g, &t.id) {
        return Err("Blechträger für den aktuellen Modell- und Stahlstand bestätigen.".into());
    }
    let norm = s.norm.as_ref().ok_or("Einwirkungsmodell fehlt.")?;
    let design = norm.bilden(s)?;
    if m.regelstand != hash(&(norm, &design, &s.kombinationen)) || hash(&m.design) != hash(&design)
    {
        return Err(
            "Kombinationsfaktoren und Normansatz passen nicht zum aktuellen Rechenlauf.".into(),
        );
    }
    let blech = querschnitt::Blech::neu(v, &g)?;
    let felder = feld::Feld::alle(v, &g, &blech);
    let r = reihe(t, m, l, &felder, &g)?;
    let mut offen = BTreeSet::new();
    if norm.probe {
        offen.insert("Synthetische Eingaben. Nur für den Softwarevergleich.".into());
    }
    if g.land == "AT" {
        offen.insert("Weitere nationale Ergänzungen und Interaktionen anhand des österreichischen Volltexts prüfen.".into());
    }
    if blech.rho_min <= v.rho_lim {
        offen.insert("Mindestens eine wirksame Druckbreite erreicht die Grenze ρlim. Steifigkeitsabminderung im Tragwerksmodell nach 2.2 untersuchen.".into());
    }
    if blech.beta < 1. {
        offen.insert("Mittragende Breite unter Schubverzerrung reduziert. Einfluss auf Gesamtsteifigkeit und Gebrauchstauglichkeit gesondert untersuchen.".into());
    }
    if felder.iter().any(|f| f.schubbeulen) && v.rand.iter().any(|r| r.art == Art::Ohne) {
        offen.insert("Bei erforderlichem Schubbeulnachweis die Quersteifen an allen Auflagern nach 5.1(2) sicherstellen.".into());
    }
    let modell = Modell {
        g: &g,
        v,
        q: &blech,
        felder: &felder,
        m,
        s,
        t,
    };
    let mut kombinationen = vec![];
    let mut massgebend = 0;
    let mut ausnutzung = 0.;
    let mut umfang = 0;
    for k in design.iter().filter(|x| x.kind == "ULS_STR") {
        let c = r
            .cases
            .iter()
            .find(|f| f.case == k.case)
            .ok_or_else(|| format!("{} · STR-Kombination fehlt im Gebäudelauf.", k.case))?;
        let z = modell.kombination(c, k)?;
        umfang += z.lasten.len() + z.felder.len() + z.knoten.len() + z.steifen.len();
        if umfang > 100_000 {
            return Err(
                "Zu viele Einzelstellen für den Bericht. Lastmodell und Aussteifung prüfen.".into(),
            );
        }
        if z.ausnutzung > ausnutzung {
            ausnutzung = z.ausnutzung;
            massgebend = kombinationen.len();
        }
        kombinationen.push(z);
    }
    if kombinationen.is_empty() {
        return Err("Keine reguläre STR-Kombination vorhanden.".into());
    }
    for p in &v.kontakt {
        if !kombinationen
            .iter()
            .flat_map(|z| &z.knoten)
            .any(|k| !k.direkt && (p.x_m - k.x_m).abs() < TOL)
        {
            return Err(format!("Lastplatte bei {:.4} m hat keine zugehörige örtliche Druckkraft. Bei direktem Steifenkontakt die Lastplatte aus der Liste nehmen.",p.x_m));
        }
    }
    Ok(Ergebnis {
        grundlagen: g,
        ausgabe: v.ausgabe.text(),
        blech,
        felder,
        kombinationen,
        massgebend,
        ausnutzung,
        offen,
    })
}
pub fn ausgabe(v: &Eingabe, stahl: &Liste, s: &System, run: &str, m: &Netz, l: &Lauf) -> Value {
    let members = v
        .traeger
        .iter()
        .map(|(id, b)| {
            let r = s
                .teile
                .iter()
                .find(|t| t.id == *id)
                .ok_or("Träger fehlt im Modell.".to_owned())
                .and_then(|t| rechnen(b, stahl, s, t, run, m, l));
            match r {
                Ok(erg) => json!({"memberId":id,"input":b,"result":erg}),
                Err(err) => json!({"memberId":id,"input":b,"blocked":err}),
            }
        })
        .collect::<Vec<_>>();
    let blocked = members
        .iter()
        .filter(|m| m.get("blocked").is_some())
        .count();
    json!({
        "schema":"kionov.plate-girder/1","run":run,"method":NORM,
        "members":members,"coverage":{"entryCount":members.len(),"blockedCount":blocked},
        "forceConvention":KRAFT,"stations":SCHNITT,"limitations":GRENZEN,
        "references":["EN 1993-1-5 · 2.2, 3.2, 3.3, 4.3–4.6, 5–9 und A.3",
            "EN 1993-1-1 · 5.5, 6.2.1, 6.2.9 und 6.3","EN 1993-1-8 · 4.5",
            "Deutschland · EN 1993-1-5/NA, NCI zu 7, Gleichung NA.7"],
        "review":"Offen","designApproved":false
    })
}
