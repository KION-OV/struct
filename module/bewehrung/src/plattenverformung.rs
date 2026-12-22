//! Verformungen im GZG aus Krümmungen eines Plattenstreifens.
//! Die Streifen sind Auswertungen eines bekannten Schnittgrößenfeldes.
//! Sie liefern keine Verschiebungsfläche eines zweidimensionalen Tragwerks.
use crate::flaechenstahl::Last;
use eframe::egui;
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, BTreeSet};
use std::f64::consts::PI;
type P = [f64; 2];
type Werte = [f64; 8];
type R<T> = Result<T, String>;
const EPS: f64 = 1e-6;
const ES: f64 = 200000.;
const QP: &str = "SLS_QP";
const CHAR: &str = "SLS_CHAR";
const FREQ: &str = "SLS_FREQ";
const MAX_STELLEN: usize = 160_000;
const QUELLEN:&[(&str,&str)]=&[
("EN 1992-1-1 · 3.1.2, 3.1.4, 7.4 und Anhang B","https://www.niedersachsen.de/download/80807/Nds._MBl._Nr._37_2012_vom_30.10.2012_Anlagenband_37g.pdf"),
("DIN EN 1992-1-1/NA mit Änderungen · 7.4.1 bis 7.4.3 und Anhang B","https://www.niedersachsen.de/download/140002/Nds._MBl._Nr._3_2019_vom_24.01.2019_Anlagenband_1-Teil_1.pdf"),
("ÖNORM B 1992-1-1:2018-01-01 · Ausgabennachweis, nationale Projektwerte erforderlich","https://www.austrian-standards.at/de/shop/onorm-b-1992-1-1-2018-01-01~p2354378")];
mod ausgabe;
mod geometrie;
mod linie;
mod querschnitt;
mod sicht;
mod zeit;
pub(crate) use ausgabe::{anzeigen, bericht};
pub(crate) use sicht::zeigen;

#[derive(Clone, Debug)]
pub(crate) struct Stab {
    pub lage: usize,
    pub pos: usize,
    pub d: f64,
    pub a: P,
    pub b: P,
}
/// Alle Daten im Bewehrungskoordinatensystem der aktuellen Verlegung.
pub(crate) struct Kontext<'a> {
    pub land: &'a str,
    pub region: &'a str,
    pub h: f64,
    pub eben: bool,
    pub fck: f64,
    pub fyk: f64,
    pub gzg: [f64; 4],
    pub lagen: [[f64; 3]; 4],
    pub ringe: Vec<Vec<P>>,
    pub netz: Vec<(usize, [P; 3])>,
    pub staebe: Vec<Stab>,
    pub lasten: &'a [Last],
}

macro_rules! daten {($vis:vis $name:ident{$($feld:ident:$art:ty),*$(,)?})=>{
#[derive(Clone,Debug,Default,PartialEq,Serialize,Deserialize)]
#[serde(deny_unknown_fields)]
$vis struct $name{$($feld:$art,)*}
}}
daten!(pub(crate) Eingabe{
    land:String,region:String,norm:String,nachweis:String,
    klima:zeit::Klima, vor:String, spitze:Option<String>,
    streifen:Vec<Streifen>
});
#[derive(Clone, Copy, Debug, Default, PartialEq, Serialize, Deserialize)]
enum System {
    #[default]
    Einfeld,
    Endfeld,
    Innenfeld,
    Flachdecke,
    Kragarm,
}
impl System {
    const LISTE: [Self; 5] = [
        Self::Einfeld,
        Self::Endfeld,
        Self::Innenfeld,
        Self::Flachdecke,
        Self::Kragarm,
    ];
    fn name(self) -> &'static str {
        match self {
            Self::Einfeld => "Einfeld",
            Self::Endfeld => "Durchlaufendes Endfeld",
            Self::Innenfeld => "Durchlaufendes Innenfeld",
            Self::Flachdecke => "Flachdecke",
            Self::Kragarm => "Kragarm ab Einspannung",
        }
    }
    fn k(self) -> f64 {
        match self {
            Self::Einfeld => 1.,
            Self::Endfeld => 1.3,
            Self::Innenfeld => 1.5,
            Self::Flachdecke => 1.2,
            Self::Kragarm => 0.4,
        }
    }
}
daten!(Streifen{
    name:String,a:P,b:P,breite:f64,system:System,
    randbeleg:String,einachsig:bool,ueberhoehung:f64,
    // Festgelegte Auflagerbewegungen zuerst beim Ausbau, dann am Ende.
    setzung_links:P,setzung_rechts:P,verdrehung_mrad:P,
    grenze_mm:f64,ausbau_mm:f64,nachbar_mm:Option<f64>,
    kriterium:Option<Kriterium>, konstant:bool, profil:Vec<Profil>
});
daten!(Kriterium {
    beleg: String,
    empfindlich: bool,
    trennwaende: bool,
    as_druck: f64,
    // In AT vorgegebene nationale Größen. Keine Übernahme deutscher Grenzen.
    k: f64,
    obergrenze: f64,
});
daten!(Profil{fall:String,punkte:Vec<Station>});
daten!(Station {
    x_mm: f64,
    werte: Werte
});

#[derive(Debug, Serialize)]
pub(crate) struct Ergebnis {
    pub offen: Vec<String>,
    pub fehler: Vec<String>,
    land: String,
    region: String,
    gzg: [f64; 4],
    h_mm: f64,
    fck: f64,
    fyk: f64,
    zeit: zeit::Zeit,
    streifen: Vec<Auswertung>,
    ringe_mm: Vec<Vec<P>>,
    eingabe: Eingabe,
}
#[derive(Debug, Serialize)]
struct Auswertung {
    name: String,
    laenge_mm: f64,
    breite_mm: f64,
    winkel_grad: f64,
    richtung: P,
    bereiche: Vec<geometrie::Bereich>,
    luecken: Vec<geometrie::Luecke>,
    geometrie: Option<Schlankheit>,
    faelle: Vec<linie::Fall>,
    offen: Vec<String>,
    fehler: Vec<String>,
}
#[derive(Debug, Serialize)]
struct Schlankheit {
    x_mm: f64,
    d_mm: f64,
    as_erf: f64,
    as_vorh: f64,
    rho: f64,
    rho_druck: f64,
    rho0: f64,
    system_k: f64,
    sigma_korrektur: f64,
    laengenfaktor: f64,
    national: f64,
    formel: f64,
    vorhanden: f64,
    zulaessig: f64,
    erfuellt: bool,
}
fn pruefe(q: bool, m: impl Into<String>) -> R<()> {
    if q {
        Ok(())
    } else {
        Err(m.into())
    }
}
fn belegt(s: &str) -> bool {
    s.trim().chars().count() >= 5
        && s.len() <= 4096
        && !s.chars().any(|c| c.is_control() && !c.is_whitespace())
}
fn hinweis(l: &mut Vec<String>, s: impl Into<String>) {
    let s = s.into();
    if !l.contains(&s) {
        l.push(s);
    }
}
fn zwischen(x: f64, a: f64, b: f64) -> bool {
    (a..=b).contains(&x)
}
fn norm(de: bool) -> &'static str {
    if de {
        "DIN EN 1992-1-1:2011-01 mit A1:2015-03 und NA:2013-04 mit NA/A1:2015-12"
    } else {
        "ÖNORM EN 1992-1-1 mit ÖNORM B 1992-1-1:2018-01-01"
    }
}
fn z(x: f64) -> String {
    format!("{x:.4}")
        .trim_end_matches('0')
        .trim_end_matches('.')
        .replace('.', ",")
}
impl Streifen {
    fn laenge(&self) -> f64 {
        (self.b[0] - self.a[0]).hypot(self.b[1] - self.a[1])
    }
    fn richtung(&self) -> P {
        let l = self.laenge();
        std::array::from_fn(|i| (self.b[i] - self.a[i]) / l)
    }
    fn krag(&self) -> bool {
        self.system == System::Kragarm
    }
    fn pruefen(&self, k: &Kontext<'_>) -> R<()> {
        pruefe(
            self.a
                .iter()
                .chain(&self.b)
                .all(|x| zwischen(*x, -1e8, 1e8))
                && zwischen(self.laenge(), 100., 100000.)
                && zwischen(self.breite, 20., 50000.),
            "Geometrie in mm prüfen. 0,1 bis 100 m Länge und 0,02 bis 50 m Breite sind möglich.",
        )?;
        pruefe(
            belegt(&self.randbeleg),
            "Tragsystem, Stützpunkte, wirksame Spannweite und Grenzwerte belegen.",
        )?;
        pruefe(
            zwischen(self.grenze_mm, 0.01, self.laenge() / 10.)
                && zwischen(self.ausbau_mm, 0.01, self.laenge() / 10.),
            "Zwei begründete Grenzwerte in mm eingeben.",
        )?;
        pruefe(
            zwischen(self.ueberhoehung, 0., self.laenge() / 50.)
                && self
                    .setzung_links
                    .iter()
                    .chain(&self.setzung_rechts)
                    .all(|x| zwischen(*x, -500., 500.))
                && self
                    .verdrehung_mrad
                    .iter()
                    .all(|x| zwischen(*x, -100., 100.)),
            "Überhöhung, Auflagerbewegung und Verdrehung prüfen.",
        )?;
        pruefe(
            if self.krag() {
                self.setzung_rechts == [0.; 2]
                    && self.nachbar_mm.is_none_or(|x| zwischen(x, 0., 1000.))
            } else {
                self.verdrehung_mrad == [0.; 2] && self.nachbar_mm.is_none()
            },
            "Randbedingungen passen nicht zum statischen System.",
        )?;
        if !k.netz.is_empty() {
            pruefe(
                !self.konstant && self.profil.is_empty(),
                "STRUCT-Schnittgrößen dürfen nicht durch eigene Werte ersetzt werden.",
            )?
        } else {
            pruefe(self.konstant!=(!self.profil.is_empty()),"Bei manueller Eingabe konstante Wirkung nachweisen oder vollständige Schnittverläufe eingeben.")?
        }
        Ok(())
    }
}
type Faelle<'a> = BTreeMap<&'a str, (&'a str, BTreeMap<usize, &'a Last>)>;

fn schlankheit(
    s: &Streifen,
    k: &Kontext<'_>,
    a: &mut Auswertung,
    bedarf: &BTreeMap<usize, [f64; 4]>,
) -> R<Option<Schlankheit>> {
    let Some(c) = &s.kriterium else {
        return Ok(None);
    };
    let de = k.land == "DE";
    pruefe(
        belegt(&c.beleg) && zwischen(c.as_druck, 0., 20000.),
        "Bezugsrichtung, Druckbewehrung und Anwendung von 7.4.2 belegen.",
    )?;
    let richtung = if a.richtung[1].abs() < 1e-8 {
        0
    } else if a.richtung[0].abs() < 1e-8 {
        1
    } else {
        hinweis(
            &mut a.offen,
            "Die Biegeschlankheit ist nur entlang einer Hauptbewehrungsachse auswertbar.",
        );
        return Ok(None);
    };
    let elemente: BTreeSet<_> = a
        .bereiche
        .iter()
        .flat_map(|b| b.anteile.iter().map(|q| q.element))
        .collect();
    if a.faelle.iter().any(|f| f.n_max > EPS)
        || k.lasten.iter().any(|l| {
            l.art == "ULS_STR" && elemente.contains(&l.element) && l.werte[richtung].abs() > EPS
        })
    {
        hinweis(
            &mut a.offen,
            "Bei Längskräften ist der vereinfachte Geometrievergleich nicht anwendbar.",
        );
        return Ok(None);
    }
    let i = richtung + if s.krag() { 2 } else { 0 };
    let d = k.h - k.lagen[i][2];
    let x = if s.krag() { 0. } else { a.laenge_mm / 2. };
    let mut as_vorh = f64::INFINITY;
    let mut as_erf = 0_f64;
    let mut druck = f64::INFINITY;
    for b in a
        .bereiche
        .iter()
        .filter(|b| b.von_mm <= x + EPS && b.bis_mm >= x - EPS)
    {
        as_vorh = as_vorh.min(b.as_mm2_m[i]);
        druck = druck.min(b.as_mm2_m[i ^ 2]);
        for q in &b.anteile {
            let Some(v) = bedarf.get(&q.element) else {
                hinweis(
                    &mut a.offen,
                    "Fehlender GZT-Stahlbedarf für den Geometrievergleich.",
                );
                return Ok(None);
            };
            as_erf = as_erf.max(v[i]);
        }
    }
    if as_erf <= EPS
        || as_vorh < as_erf - EPS
        || druck < c.as_druck - EPS
        || as_erf <= c.as_druck
        || !as_vorh.is_finite()
    {
        hinweis(&mut a.offen,"Der Stahl am Bezugsschnitt deckt den Bedarf nicht oder die Voraussetzungen des Schlankheitsmodells fehlen.");
        return Ok(None);
    }
    let rho = as_erf / (1000. * d);
    let rho_druck = c.as_druck / (1000. * d);
    let f = k.fck.sqrt();
    let rho0 = 0.001 * f;
    let system_k = if de {
        s.system.k()
    } else {
        pruefe(
            zwischen(c.k, 0.1, 3.) && zwischen(c.obergrenze, 1., 200.),
            "Österreichische K-Faktoren und anwendbare Obergrenze l/d belegen.",
        )?;
        c.k
    };
    let formel = system_k
        * if rho <= rho0 {
            11. + 1.5 * f * rho0 / rho + 3.2 * f * (rho0 / rho - 1.).powf(1.5)
        } else {
            11. + 1.5 * f * rho0 / (rho - rho_druck) + f * (rho_druck / rho0).sqrt() / 12.
        };
    let sigma_korrektur = 500. * as_vorh / (k.fyk * as_erf);
    let l = a.laenge_mm / 1000.;
    let grenze = if s.system == System::Flachdecke {
        8.5
    } else {
        7.
    };
    let laengenfaktor = if c.trennwaende {
        (grenze / l).min(1.)
    } else {
        1.
    };
    let national = if de {
        let g = 35. * system_k;
        if c.empfindlich || c.trennwaende {
            g.min(150. * system_k.powi(2) / l)
        } else {
            g
        }
    } else {
        c.obergrenze
    };
    let zulaessig = national.min(formel * sigma_korrektur * laengenfaktor);
    let vorhanden = a.laenge_mm / d;
    Ok(Some(Schlankheit {
        x_mm: x,
        d_mm: d,
        as_erf,
        as_vorh,
        rho,
        rho_druck,
        rho0,
        system_k,
        sigma_korrektur,
        laengenfaktor,
        national,
        formel,
        vorhanden,
        zulaessig,
        erfuellt: vorhanden <= zulaessig,
    }))
}

pub(crate) fn rechnen(
    v: &Eingabe,
    k: &Kontext<'_>,
    bedarf: &BTreeMap<usize, [f64; 4]>,
) -> R<Ergebnis> {
    pruefe(
        k.eben,
        "Die Streifenrechnung gilt für horizontale Platten mit lokaler +Z-Achse nach oben.",
    )?;
    pruefe(
        matches!(k.land, "DE" | "AT")
            && k.land == v.land
            && k.region == v.region
            && !k.region.trim().is_empty()
            && v.norm == norm(k.land == "DE"),
        "Land, Region und Normausgabe mit dem Flächenentwurf abgleichen.",
    )?;
    pruefe(
        belegt(&v.nachweis),
        "Lastgeschichte, Klima, Normausgabe und nationale Anwendbarkeit belegen.",
    )?;
    pruefe(
        zwischen(k.h, 40., 5000.)
            && zwischen(k.fck, 12., 50.)
            && zwischen(k.fyk, 400., 600.)
            && zwischen(k.gzg[0], 12000., 50000.)
            && zwischen(k.gzg[1], 0.1, 6.)
            && zwischen(k.gzg[2], 0.1, 6.)
            && zwischen(k.gzg[3], 0., 12.),
        "GZG-Material der horizontalen Normalbetonplatte prüfen.",
    )?;
    pruefe(
        (1..=48).contains(&v.streifen.len()),
        "Eine bis 48 Auswertungen anlegen.",
    )?;
    let zeit = zeit::ermitteln(&v.klima, k)?;
    let mut e = Ergebnis {
        offen: vec![],
        fehler: vec![],
        land: k.land.into(),
        region: k.region.into(),
        h_mm: k.h,
        fck: k.fck,
        fyk: k.fyk,
        gzg: k.gzg,
        zeit,
        streifen: vec![],
        ringe_mm: k.ringe.clone(),
        eingabe: v.clone(),
    };
    if (e.zeit.phi_ende_0 - k.gzg[3]).abs() > 1e-6 && !belegt(&v.klima.abgleich) {
        e.offen.push(format!("Die Flächenrechnung setzt φeff={} an, der Langzeitstreifen φ(t,t0)={}. Unterschied der Lastdauern und Kriechmodelle begründen.",z(k.gzg[3]),z(e.zeit.phi_ende_0)));
    }
    let mut faelle = Faelle::new();
    let ids: BTreeSet<_> = if k.netz.is_empty() {
        [0].into_iter().collect()
    } else {
        k.netz.iter().map(|t| t.0).collect()
    };
    pruefe(
        ids.len() == k.netz.len().max(1),
        "Doppelte Elementkennung im Verformungsnetz.",
    )?;
    for l in k
        .lasten
        .iter()
        .filter(|l| matches!(l.art.as_str(), QP | CHAR | FREQ))
    {
        let (art, map) = faelle
            .entry(l.fall.as_str())
            .or_insert((l.art.as_str(), BTreeMap::new()));
        pruefe(
            !l.fall.trim().is_empty()
                && *art == l.art
                && ids.contains(&l.element)
                && l.werte.iter().all(|x| zwischen(*x, -1e9, 1e9))
                && (l.feld.is_none()
                    || (!k.netz.is_empty()
                        && l.feld
                            .as_ref()
                            .is_some_and(|f| f.iter().flatten().all(|x| zwischen(*x, -1e9, 1e9)))))
                && map.insert(l.element, l).is_none(),
            "Ungültige, widersprüchliche oder doppelte GZG-Einwirkung.",
        )?;
    }
    pruefe(faelle.values().all(|(_,m)|m.len()==ids.len())&&faelle.get(v.vor.as_str()).is_some_and(|(a,_)|*a==QP),"Jede Kombination vollständig über alle Dreiecke belegen. Für den Ausbau einen vollständigen SLS_QP-Satz wählen.")?;
    if let Some(q) = &v.spitze {
        pruefe(
            faelle.get(q.as_str()).is_some_and(|(a, _)| *a == CHAR),
            "Für vorangegangene Spitzenlast eine aktuelle SLS_CHAR-Kombination auswählen.",
        )?;
    }
    let mut rest = MAX_STELLEN;
    let mut namen = BTreeSet::new();
    for s in &v.streifen {
        pruefe(
            !s.name.trim().is_empty() && s.name.len() <= 256 && namen.insert(s.name.trim()),
            "Eindeutige Streifennamen angeben.",
        )?;
        s.pruefen(k).map_err(|m| format!("{} · {m}", s.name))?;
        let mut a = geometrie::schneiden(s, k, &faelle).map_err(|m| format!("{} · {m}", s.name))?;
        if a.luecken.is_empty() {
            linie::rechnen(k, v, &e.zeit, s, &faelle, &mut a, &mut rest)
                .map_err(|m| format!("{} · {m}", s.name))?;
            a.geometrie = schlankheit(s, k, &mut a, bedarf)?;
        }
        for m in &a.offen {
            e.offen.push(format!("{} · {m}", s.name));
        }
        for m in &a.fehler {
            e.fehler.push(format!("{} · {m}", s.name));
        }
        e.streifen.push(a);
    }
    Ok(e)
}
#[cfg(test)]
pub(crate) mod tests;
