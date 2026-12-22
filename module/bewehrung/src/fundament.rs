//! Starre rechteckige Einzelfundamente aus Normalbeton. EC2 Generation 1.
//! Keine geotechnische Tragfähigkeitsbewertung und keine Freigabe.
use crate::{
    betondeckung, deckung,
    plan::{Bezug, Plan},
};
use eframe::egui;
use serde::{Deserialize, Serialize};
use std::{
    collections::{BTreeMap, BTreeSet},
    f64::consts::PI,
    path::Path,
};
type R<T> = Result<T, String>;
type P = [f64; 2];
type Ort = [f64; 3];

mod ausgabe;
mod eingang;
mod kontakt;
mod regeln;
mod schnitte;
mod sicht;
mod stahl;
mod stanzen;
pub use ausgabe::ausgeben;
pub use sicht::Sicht;

const VERSION: &str = "kionov.rebar-footing/1";
const DIN: &str = "DIN EN 1992-1-1:2011-01 mit A1:2015-03 und NA:2013-04 mit NA/A1:2015-12";
const OEN: &str = "ÖNORM EN 1992-1-1 und ÖNORM B 1992-1-1:2018-01-01";
const QUELLEN:&[(&str,&str)]=&[
    ("EN 1992-1-1 · Abschnitte 3, 6, 7, 8, 9.8.2 und Bild 9.13","https://www.niedersachsen.de/download/80807/Nds._MBl._Nr._37_2012_vom_30.10.2012_Anlagenband_37g.pdf"),
    ("DIN EN 1992-1-1/NA mit Änderungen · 6.4.4 und 6.4.5, 8.4.4, 9.4.3 und 9.8.2","https://www.niedersachsen.de/download/140002/Nds._MBl._Nr._3_2019_vom_24.01.2019_Anlagenband_1-Teil_1.pdf"),
    ("ÖNORM B 1992-1-1 · Ausgabennachweis, nationale Rechenwerte projektbezogen","https://www.austrian-standards.at/de/shop/onorm-b-1992-1-1-2018-01-01~p2354378"),
];
const ART: [&str; 4] = ["ULS_STR", "SLS_CHAR", "SLS_FREQ", "SLS_QP"];
const LAGEN: [&str; 4] = ["Unten x", "Unten y", "Oben x", "Oben y"];
const SEITEN: [&str; 6] = ["Unten", "Oben", "−x", "+x", "−y", "+y"];
const KANTEN: [&str; 4] = ["−x", "+x", "−y", "+y"];

macro_rules! daten {($name:ident{$($feld:ident:$art:ty),*$(,)?})=>{
#[derive(Clone,Debug,Default,PartialEq,Serialize,Deserialize)]
#[serde(deny_unknown_fields)]
struct $name{$($feld:$art,)*}
}}

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Eingabe {
    plan: Option<Bezug>,
    modell: Option<String>,
    fundamente: Vec<Fundament>,
}

daten!(Fundament{
    id:String,land:String,region:String,norm:String,normbeleg:String,verfahren:String,
    herkunft:Option<Import>,vorlage:Option<Import>,stand:String,pruefer:String,
    // Fundamentabmessungen und Stützenlage in mm. Ursprung ist der Sohlenmittelpunkt in m.
    ort:Ort,winkel:f64,b:P,h:f64,c:P,mitte:P,
    // Gewichte aus Wichten in kN/m³ und Höhen in mm.
    beton:f64,erde:f64,satt:f64,wasser:f64,tiefe:f64,
    lasten:Vec<Last>,
    fck:f64,fyk:f64,dg:f64,dichte:f64,
    // untere und obere Lage unabhängig. Einheit mm
    deck:[f64;6],lagen:[Lage;4],y_aussen:[bool;2],
    beleg_verankerung:String,querzug:bool,
    risse:String,wlim:f64,kriechen:f64,zwang:[f64;4],
    deckung:Option<deckung::Eingabe>,
    at:Option<National>,
    ringe:Vec<Reihe>,buegelnachweis:String,
    boden:String,horizontal:String,ohne_gewicht:bool,
});
daten!(Lage {
    phi: f64,
    teilung: f64
});
daten!(Reihe {
    a_d: f64,
    phi: f64,
    zahl: usize,
    buegelbreite: f64,
    dorn: f64,
    auslauf: f64
});
daten!(Import{bericht:String,lauf:String,modell:String,snapshot:String,regel:String,synthetisch:bool,bezug:String,pruefung:Vec<String>});
daten!(Last{
    name:String,art:String,beleg:String,
    // Sohlenmittelpunkt, lokale rechtshändige Achsen. Fx,Fy,Fz,Mx,My,Mz. +z nach oben.
    aktion:[f64;6],wasser_mm:f64,faktoren:[f64;3],
    // Bei Import zur unabhängigen Kontrolle des gesamten Übertragungswegs.
    kombination:String,gewichte:Option<[f64;3]>,druck:Option<f64>,ecken:Option<[f64;4]>,
    // Ggf. stärkerer β aus besonderen Umlagerungsbedingungen.
    beta:Option<f64>,
});
daten!(National {
    gamma_c: f64,
    gamma_s: f64,
    acc: f64,
    act_b: f64,
    verbund_unten: f64,
    mindestdicke: f64,
    phi_min: f64,
    abstand: f64,
    k1: f64,
    k2: f64,
    as_min: f64,
    as_fct: f64,
    as_max: f64,
    quer_min: f64,
    xi: f64,
    c_schub: f64,
    c_stanz: f64,
    v600: f64,
    v800: f64,
    rho_max: f64,
    beta_min: f64,
    k_stanz: P,
    vmax: f64,
    vmax_rand: f64,
    entlastung: f64,
    fyd_eff: f64,
    phi_d: f64,
    out: f64,
    erste: f64,
    zweite: f64,
    weitere: f64,
    anteil_weitere: f64,
    asw_min: f64,
    tangential: f64,
    riss_k3: f64,
    riss_k14: f64,
    kt: f64,
    char_c: f64,
    char_s: f64,
    qp_c: f64,
    lb_min_phi: f64,
    lb_min_mm: f64,
    lb_min_faktor: f64,
    anker_min_fyd: bool,
    faktor_querzug: f64,
    // Nachweis für die projektbezogen gewählte Regel der ersten zwei Reihen.
    zwei_reihen: bool,
    beleg: String,
});
#[derive(Serialize, Clone, Debug)]
struct Ergebnis {
    stand: String,
    offen: Vec<String>,
    fehler: Vec<String>,
    bewehrung: stahl::Planung,
    faelle: Vec<Fall>,
    deckung: Option<deckung::Ergebnis>,
    regeln: National,
}
#[derive(Serialize, Clone, Debug)]
struct Fall {
    name: String,
    art: String,
    kombination: String,
    kontakt: kontakt::Sohle,
    schnitte: Vec<schnitte::Schnitt>,
    stanzen: Option<stanzen::Nachweis>,
}
fn hash(x: &impl Serialize) -> String {
    use sha2::{Digest, Sha256};
    format!(
        "sha256:{:x}",
        Sha256::digest(serde_json::to_vec(x).unwrap_or_default())
    )
}
fn beleg(s: &str) -> bool {
    !s.trim().is_empty()
        && s.len() <= 4096
        && !s.chars().any(|c| c.is_control() && !c.is_whitespace())
}
fn pruefe(ok: bool, msg: impl Into<String>) -> R<()> {
    if ok {
        Ok(())
    } else {
        Err(msg.into())
    }
}
fn bereich(x: f64, min: f64, max: f64) -> bool {
    (min..=max).contains(&x)
}
fn nah(a: f64, b: f64) -> bool {
    a.is_finite() && b.is_finite() && (a - b).abs() <= 1e-7 * a.abs().max(b.abs()).max(1.0)
}
fn flaeche(phi: f64) -> f64 {
    phi * phi * PI / 4.0
}
fn z(x: f64) -> String {
    let s = format!("{x:.4}");
    s.trim_end_matches('0')
        .trim_end_matches('.')
        .replace('.', ",")
}
fn kennung(i: usize) -> f64 {
    if i % 2 == 0 {
        -1.0
    } else {
        1.0
    }
}
fn anmerkung(l: &mut Vec<String>, s: impl Into<String>) {
    let t = s.into();
    if !l.contains(&t) {
        l.push(t)
    }
}

impl Fundament {
    fn de(&self) -> bool {
        self.land == "DE"
    }
    fn trennen(&mut self) {
        let Some(q) = self.herkunft.take() else {
            return;
        };
        self.vorlage = Some(q);
        self.stand.clear();
        self.pruefer.clear();
        self.ohne_gewicht = false;
        for l in &mut self.lasten {
            l.gewichte = None;
            l.ecken = None;
            l.druck = None;
            l.kombination.clear();
            l.beleg.clear();
        }
    }
    fn signatur(&self, p: &Plan) -> String {
        let mut f = self.clone();
        f.stand.clear();
        hash(&(VERSION, &p.bezug, &p.modell, f))
    }
    fn quellstand(&self) -> String {
        let f = self
            .lasten
            .iter()
            .map(|l| {
                (
                    &l.name,
                    &l.art,
                    &l.beleg,
                    l.aktion,
                    l.wasser_mm,
                    l.faktoren,
                    &l.kombination,
                    l.gewichte,
                    l.druck,
                    l.ecken,
                )
            })
            .collect::<Vec<_>>();
        hash(&(
            (
                &self.id,
                &self.land,
                &self.region,
                self.ort,
                self.winkel,
                self.b,
                self.h,
                self.tiefe,
                self.beton,
                self.erde,
                self.satt,
                self.wasser,
            ),
            f,
        ))
    }
    fn arm(&self, i: usize) -> f64 {
        let a = i / 2;
        (self.b[a] - self.c[a]) * 0.5 - kennung(i) * self.mitte[a]
    }
    fn fctm(&self) -> f64 {
        0.3 * self.fck.powf(2.0 / 3.0)
    }
    fn ec(&self) -> f64 {
        22000.0 * ((self.fck + 8.0) / 10.0).powf(0.3)
    }
}
#[cfg(test)]
mod tests;

impl Eingabe {
    fn neu(p: &Plan) -> Self {
        Self {
            plan: Some(p.bezug.clone()),
            modell: p.modell.clone(),
            fundamente: Vec::new(),
        }
    }
    pub(crate) fn passt(&self, p: &Plan) -> bool {
        self.plan.as_ref() == Some(&p.bezug) && self.modell == p.modell
    }
    fn starten(&self, p: &Plan) -> R<Vec<String>> {
        pruefe(
            self.passt(p),
            "Der Fundamententwurf gehört zu einer anderen PLAN-Revision.",
        )?;
        pruefe(
            (1..=128).contains(&self.fundamente.len()),
            "Ein bis 128 Einzelfundamente anlegen.",
        )?;
        let mut ids = BTreeSet::new();
        let mut signaturen = Vec::new();
        for f in &self.fundamente {
            pruefe(
                ids.insert(f.id.trim()),
                "Eindeutige Fundamentkennungen erforderlich.",
            )?;
            pruefe(
                f.land == self.fundamente[0].land && f.region == self.fundamente[0].region,
                "Land und Bundesland müssen im Fachstand übereinstimmen.",
            )?;
            if let Some(q) = &f.herkunft {
                let b = &p.bezug;
                pruefe(
                    !p.eigen()
                        && !b.beispiel
                        && p.modell.as_ref().is_none_or(|m| *m == q.modell)
                        && q.snapshot
                            == crate::planauftrag::snapshot(
                                &b.projekt_id,
                                &q.modell,
                                &b.revision,
                                &b.digest,
                            ),
                    "STRUCT-Quelle und PLAN-Stand stimmen nicht überein.",
                )?;
            }
            f.pruefen().map_err(|m| format!("{} · {m}", f.id))?;
            signaturen.push(f.signatur(p));
        }
        Ok(signaturen)
    }
    fn rechnen(&self, signaturen: &[String]) -> R<Vec<Ergebnis>> {
        pruefe(
            self.fundamente.len() == signaturen.len(),
            "Stand der Berechnung unvollständig.",
        )?;
        self.fundamente
            .iter()
            .zip(signaturen)
            .map(|(f, s)| f.rechnen(s).map_err(|m| format!("{} · {m}", f.id)))
            .collect()
    }
}

impl Fundament {
    fn rechnen(&self, stand: &str) -> R<Ergebnis> {
        self.pruefen()?;
        let p = self.verlegen()?;
        let n = self.profil(p.d)?;
        let mut e = Ergebnis {
            stand: stand.into(),
            offen: p.offen.clone(),
            fehler: p.fehler.clone(),
            bewehrung: p,
            faelle: vec![],
            deckung: None,
            regeln: n.clone(),
        };
        if self.stand != stand || !beleg(&self.pruefer) {
            e.offen
                .push("Quellen und Zuordnung für den aktuellen Berechnungsstand bestätigen.".into())
        }
        if let Some(q) = &self.herkunft {
            if q.synthetisch {
                e.offen
                    .push("Synthetische STRUCT-Einwirkungen. Kein Projektlastnachweis.".into());
            }
            e.offen.extend(q.pruefung.clone());
        } else if self.vorlage.as_ref().is_some_and(|q| q.synthetisch) {
            e.offen.push("Synthetische STRUCT-Einwirkungen als Vorlage der manuellen Eingabe. Kein Projektlastnachweis.".into());
        }
        if let Some(v) = &self.deckung {
            let d = e.bewehrung.deckung(self)?.pruefen(
                v,
                &self.land,
                &self.region,
                &self.id,
                self.fck,
                Some(self.dg),
            )?;
            e.fehler.extend(d.fehler.clone());
            e.offen.extend(d.offen.clone());
            e.deckung = Some(d);
        } else {
            e.offen.push(
                "Deckung, Dauerhaftigkeit und Baustoffe der sechs Bauteilseiten prüfen.".into(),
            );
        }
        if !beleg(&self.beleg_verankerung) {
            e.offen.push(
                "Verbundbedingungen, Querzug und Verankerung der Hauptbewehrung belegen.".into(),
            )
        }
        if !beleg(&self.risse) {
            e.offen.push(
                "Rissgrenze und Mindeststahl für Zwang einschließlich Bauzuständen nachweisen."
                    .into(),
            )
        }
        if !self.ringe.is_empty() && !beleg(&self.buegelnachweis) {
            e.offen.push("Einbindung der Bügel in beide Netze, räumliche Schließung, Biegerollen und Druckzone nachweisen.".into());
        }
        for g in ["SLS_CHAR", "SLS_QP"] {
            if !self.lasten.iter().any(|a| a.art == g) {
                e.offen.push(format!(
                    "{g} für den Gebrauchstauglichkeitsnachweis ergänzen."
                ))
            }
        }
        for l in &self.lasten {
            let s = kontakt::Sohle::neu(self, l).map_err(|m| format!("{} · {m}", l.name))?;
            if l.aktion[0].hypot(l.aktion[1]) > 1e-6 || s.torsion_knm.abs() > 1e-6 {
                anmerkung(&mut e.offen,"Horizontaler Lastabtrag, Torsion und Anschlussbewehrung separat untersuchen. Die Streifenrechnung erfasst den vertikalen Anteil und die Sohlenmomente.");
            }
            let schnitte = schnitte::rechnen(self, &n, &s, l, &mut e)?;
            let stanzen = if l.art == "ULS_STR" {
                Some(stanzen::rechnen(self, &n, &s, l, &mut e)?)
            } else {
                None
            };
            e.faelle.push(Fall {
                name: l.name.clone(),
                art: l.art.clone(),
                kombination: l.kombination.clone(),
                kontakt: s,
                schnitte,
                stanzen,
            });
        }
        Ok(e)
    }
}

impl Eingabe {
    pub(crate) fn kennungen(&self) -> impl Iterator<Item = &str> {
        self.fundamente.iter().map(|f| f.id.as_str())
    }
    pub(crate) fn laeufe(&self) -> impl Iterator<Item = &str> {
        self.fundamente
            .iter()
            .filter_map(|x| x.herkunft.as_ref().map(|q| q.lauf.as_str()))
    }
}

impl Eingabe {
    pub(crate) fn bild(&self, b: &mut crate::bild::Bild) {
        use crate::{bild::Lage, Bereich};
        for f in &self.fundamente {
            match f.verlegen() {
                Ok(q) => {
                    for r in &q.staebe {
                        let Some(p) = q.positionen.iter().find(|p| p.pos == r.pos) else {
                            b.problem(&f.id, "Geometrie ohne zugehörige Position.");
                            continue;
                        };
                        b.stab(
                            &f.id,
                            Bereich::Fundamente,
                            format!("{} · {} · {}", p.pos, p.text, r.nummer),
                            match r.pos {
                                1 => Lage::MinusX,
                                2 => Lage::MinusY,
                                3 => Lage::PlusX,
                                4 => Lage::PlusY,
                                _ => Lage::Rand,
                            },
                            p.phi,
                            r.modell_m.clone(),
                        );
                    }
                    for m in q.fehler.iter().take(2) {
                        b.problem(&f.id, m)
                    }
                }
                Err(e) => b.problem(&f.id, e),
            }
        }
    }
}
