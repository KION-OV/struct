//! EC5 der ersten Generation für ungeschwächte Rechteckstäbe aus Nadelholz.
//! Die Einwirkungen gehören immer zu einem vollständigen, linearen Gesamtmodell.
//! Stabannahmen sind getrennt am bestätigten FEM-Lauf versioniert.
use crate::{
    bilanz::Rolle,
    fem::{norm, Lauf, Netz},
    norm::{Aktion, Ansatz, Art, Fall},
    stabschnitt,
    system::{hash, minus, Körper, System, R},
};
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use std::collections::{BTreeMap, BTreeSet};
use std::f64::consts::PI;
mod ansicht;
#[path = "holzdecke/basis.rs"]
pub(crate) mod decke;
#[path = "holzdetails/basis.rs"]
pub(crate) mod detail;
pub(crate) mod feld;
mod tragfaehigkeit;
mod verformung;
pub use ansicht::Sicht;
use feld::{Pol, Segment};
use tragfaehigkeit::{Gzt, Profil};
pub(crate) use verformung::korrespondierend;
use verformung::Gzg;
#[cfg(test)]
mod pruefung;

pub type Liste = BTreeMap<String, Eingabe>;
const DE: &str = "DIN EN 1995-1-1:2010-12 + A2:2014-07 + DIN EN 1995-1-1/NA:2013-08";
const AT: &str = "ÖNORM EN 1995-1-1:2019-06-01 + ÖNORM B 1995-1-1:2023-08-15";

#[derive(Clone, Copy, Debug, PartialEq, Default, Serialize, Deserialize)]
enum Bauart {
    #[default]
    Offen,
    Vollholz,
    Brettschichtholz,
}

#[derive(Clone, Default, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct Stoff {
    art: Bauart,
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    keilgezinkt: bool,
    klasse: String,
    beleg: String,
    /// fm,y,k und fm,z,k mit Achsbezug am Stab. Keine Erhöhung durch kh oder ksys.
    fm: [f64; 2],
    ft: f64,
    fc: f64,
    quer: f64,
    fv: f64,
    e: f64,
    e05: f64,
    g: f64,
    g05: f64,
}
impl Stoff {
    fn c24() -> Self {
        Self {
            art: Bauart::Vollholz,
            keilgezinkt: false,
            klasse: "C24".into(),
            beleg: "EN 338:2016 · C24, G05 nach DIN EN 1995-1-1/NA:2013-08 zu 3.2".into(),
            fm: [24.; 2],
            ft: 14.5,
            fc: 21.,
            quer: 2.5,
            fv: 4.,
            e: 11000.,
            e05: 7400.,
            g: 690.,
            g05: 460.,
        }
    }
    fn gl24h() -> Self {
        Self {
            art: Bauart::Brettschichtholz,
            keilgezinkt: false,
            klasse: "GL24h".into(),
            beleg: "EN 14080:2013 · GL24h, homogenes Brettschichtholz aus Nadelholz".into(),
            fm: [24.; 2],
            ft: 19.2,
            fc: 24.,
            quer: 2.5,
            fv: 3.5,
            e: 11500.,
            e05: 9600.,
            g: 650.,
            g05: 540.,
        }
    }
    fn pruefen(&self, t: &Körper) -> R<()> {
        if self.art == Bauart::Offen || self.klasse.trim().is_empty() || !beleg(&self.beleg) {
            return Err("Holzart, Festigkeitsklasse und Quelle mit Ausgabestand angeben.".into());
        }
        if !self
            .fm
            .into_iter()
            .chain([self.ft, self.fc, self.quer, self.fv])
            .all(|x| (0.1..=200.).contains(&x))
            || !(1000.0..=50000.).contains(&self.e)
            || !(500.0..=self.e).contains(&self.e05)
            || !(50.0..=self.e).contains(&self.g)
            || !(20.0..=self.g).contains(&self.g05)
        {
            return Err("Festigkeiten und Steifigkeiten in N/mm² prüfen. 5-%-Quantile dürfen die Mittelwerte nicht übersteigen.".into());
        }
        if !t.e_gpa.is_finite()
            || (self.e - t.e_gpa * 1000.).abs() > 1e-5
            || t.g_gpa
                .is_none_or(|x| !x.is_finite() || (self.g - x * 1000.).abs() > 1e-5)
        {
            return Err(format!("Im Tragwerk dieses Bauteils E = {} GPa und G = {} GPa hinterlegen und neu rechnen. Die Mittelwerte müssen zum Holz passen.",self.e*0.001,self.g*0.001));
        }
        Ok(())
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
enum Kled {
    #[default]
    Offen,
    Staendig,
    Lang,
    Mittel,
    Kurz,
    Wind,
    SehrKurz,
}
impl Kled {
    fn text(self) -> &'static str {
        match self {
            Self::Offen => "Offen",
            Self::Staendig => "Ständig",
            Self::Lang => "Lang",
            Self::Mittel => "Mittel",
            Self::Kurz => "Kurz",
            Self::Wind => "Wind",
            Self::SehrKurz => "Sehr kurz",
        }
    }
    fn kmod(self, k: [f64; 5], wind: f64) -> f64 {
        match self {
            Self::Offen => 0.,
            Self::Staendig => k[0],
            Self::Lang => k[1],
            Self::Mittel => k[2],
            Self::Kurz => k[3],
            Self::SehrKurz => k[4],
            Self::Wind => wind,
        }
    }
}

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct Dauer {
    kled: Kled,
    quelle: String,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Serialize, Deserialize)]
enum Schubregel {
    #[default]
    Offen,
    /// Summe der beiden quadrierten Querkraftanteile und des linearen Torsionsanteils.
    TorsionLinear,
    AlleLinear,
    AlleQuadratisch,
}
#[derive(Clone, Copy, Debug, Default, PartialEq, Serialize, Deserialize)]
enum Zweiachsig {
    #[default]
    Offen,
    NurGehalten,
    Linear,
    Doppelt,
}
#[derive(Clone, Copy, Debug, Default, PartialEq, Serialize, Deserialize)]
enum Netto {
    #[default]
    Offen,
    Quasi,
    Charakteristisch,
}
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct Parameter {
    gamma: f64,
    kmod: [f64; 5],
    wind: f64,
    kdef: f64,
    kcr: [f64; 3],
    schub: Schubregel,
    zweiachsig: Zweiachsig,
    netto: Netto,
    kriechen_stabilitaet: bool,
    materialbeleg: String,
    schubbeleg: String,
    stabilitaetsbeleg: String,
    verformungsbeleg: String,
}

fn en_kriechen(nk: u8, nass: bool) -> ([f64; 5], f64) {
    let k = if nk == 3 {
        [0.5, 0.55, 0.65, 0.7, 0.9]
    } else {
        [0.6, 0.7, 0.8, 0.9, 1.1]
    };
    (
        k,
        match nk {
            1 => 0.6,
            2 => 0.8,
            3 => 2.,
            _ => 0.,
        } + if nass { 1. } else { 0. },
    )
}
#[derive(Clone, Copy, Debug, Default, PartialEq, Serialize, Deserialize)]
enum Risse {
    #[default]
    Beide,
    Vy,
    Vz,
}
#[derive(Clone, Copy, Debug, Default, PartialEq, Serialize, Deserialize)]
enum Kippform {
    #[default]
    Offen,
    Gehalten,
    Laenge,
}
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct Stabil {
    knicklaenge_m: [f64; 2],
    kippen: Kippform,
    kipp_laenge_m: f64,
    beleg: String,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Serialize, Deserialize)]
enum Achse {
    #[default]
    PlusZ,
    MinusZ,
    PlusY,
    MinusY,
}
impl Achse {
    fn index(self) -> usize {
        if matches!(self, Self::PlusY | Self::MinusY) {
            1
        } else {
            2
        }
    }
    fn vorzeichen(self) -> f64 {
        if matches!(self, Self::MinusY | Self::MinusZ) {
            -1.
        } else {
            1.
        }
    }
    fn text(self) -> &'static str {
        match self {
            Self::PlusZ => "+z",
            Self::MinusZ => "−z",
            Self::PlusY => "+y",
            Self::MinusY => "−y",
        }
    }
}
#[derive(Clone, Copy, Debug, Default, PartialEq, Serialize, Deserialize)]
enum Lagerart {
    #[default]
    Offen,
    Direkt,
    Sprung,
}
#[derive(Clone, Copy, Debug, Default, PartialEq, Serialize, Deserialize)]
enum Kc90 {
    #[default]
    Grundwert,
    Schwelle,
    Einzellager,
}
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct Kontakt {
    name: String,
    station_m: f64,
    kraft: Lagerart,
    richtung: Achse,
    breite_mm: f64,
    laenge_mm: f64,
    /// Verfügbare Ausbreitung bis zum Holzende bzw. zur halben lichten Distanz.
    rand_mm: [f64; 2],
    /// Lichtes Maß bis zur nächsten relevanten Last bzw. Kontaktstelle.
    l1_mm: f64,
    fall_de: Kc90,
    kc_at: f64,
    beleg: String,
}
#[derive(Clone, Copy, Debug, PartialEq, Default, Serialize, Deserialize)]
enum Systemart {
    #[default]
    Sehne,
    KragarmA,
    KragarmB,
}
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct Feld {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    quer: Option<[Option<crate::querweg::Ziel>; 3]>,
    anfang_m: f64,
    ende_m: f64,
    system: Systemart,
    ueberhoehung_mm: [f64; 2],
    /// Nenner der Grenzdurchbiegung L/n für Anfang, Ende und Netto.
    grenzen: [[f64; 3]; 2],
}
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Eingabe {
    land: String,
    region: String,
    regelwerk: String,
    geltung: String,
    holz: Stoff,
    nk: u8,
    nass: bool,
    risse: Risse,
    quelle_risse: String,
    oesterreich: Option<Parameter>,
    dauer: BTreeMap<String, Dauer>,
    stabil: Stabil,
    kontakte: Vec<Kontakt>,
    auflagerbeleg: String,
    felder: Vec<Feld>,
    gleiches_kriechen: bool,
    feldbeleg: String,
    voraussetzungen: bool,
    bestaetigt: String,
}

fn beleg(x: &str) -> bool {
    (4..=1600).contains(&x.trim().len())
}
fn laenge(t: &Körper) -> f64 {
    t.punkte.map_or(0., |[a, b]| norm(minus(b, a)))
}

impl Eingabe {
    fn neu(s: &System, t: &Körper) -> Self {
        let mut v = Self::default();
        if let Some(b) = &s.norm {
            v.land = b.country.clone();
            v.region = b.region.clone();
            v.regelwerk = if v.land == "DE" { DE } else { AT }.into();
            if v.land == "AT" {
                v.oesterreich = Some(Parameter::default())
            }
            v.zuteilen(&b.aktionen);
        }
        v.felder.push(Feld {
            ende_m: laenge(t),
            ..Default::default()
        });
        v
    }
    pub(crate) fn entwurfskopie(&self) -> Self {
        let mut v = self.clone();
        v.bestaetigt.clear();
        v.voraussetzungen = false;
        v.kontakte.clear();
        v.auflagerbeleg.clear();
        v.feldbeleg.clear();
        v
    }
    fn zuteilen(&mut self, aktionen: &BTreeMap<String, Aktion>) {
        self.dauer.retain(|k, _| {
            aktionen
                .get(k)
                .is_some_and(|a| matches!(a.art, Art::G | Art::Q))
        });
        for (k, a) in aktionen {
            if a.art == Art::G {
                self.dauer.insert(
                    k.clone(),
                    Dauer {
                        kled: Kled::Staendig,
                        quelle: format!("G aus Einwirkungen · {}", a.kategorie),
                    },
                );
            } else if a.art == Art::Q {
                let d = self.dauer.entry(k.clone()).or_default();
                if d.kled == Kled::Staendig {
                    *d = Dauer::default()
                }
            }
        }
    }
    fn schluessel(&self, run: &str, id: &str) -> String {
        let mut e = self.clone();
        e.bestaetigt.clear();
        hash(&("ec5-rechteck-1", run, id, e))
    }
    fn parameter(&self) -> R<Parameter> {
        if !(1..=3).contains(&self.nk)
            || (self.nass || self.holz.keilgezinkt) && self.holz.art != Bauart::Vollholz
        {
            return Err("Nutzungsklasse 1 bis 3 festlegen. Feuchteeinbau mit Trocknung unter Last ist hier nur für Vollholz vorgesehen.".into());
        }
        let (kmod, kdef) = en_kriechen(self.nk, self.nass);
        if self.land == "DE" {
            if self.oesterreich.is_some() || self.regelwerk != DE {
                return Err("Deutsches Regelwerk mit A2 und nationalem Anhang wählen.".into());
            }
            if self.holz.keilgezinkt && self.nk == 3 {
                return Err("DIN-NA zu 3.2 · Keilgezinktes Vollholz ist in Nutzungsklasse 3 ausgeschlossen.".into());
            }
            let g05_max = self.holz.g
                * if self.holz.art == Bauart::Vollholz {
                    2. / 3.
                } else {
                    5. / 6.
                };
            if self.holz.g05 > g05_max + 1e-6 {
                return Err(format!("G05 überschreitet den Ansatz nach DIN-NA (NA.3 bzw. NA.4) von {g05_max:.3} N/mm²."));
            }
            if self.risse != Risse::Beide && !beleg(&self.quelle_risse) {
                return Err(
                    "Die Orientierung der möglichen Rissebenen für die Schubprüfung belegen."
                        .into(),
                );
            }
            let kcr = ((if self.holz.art == Bauart::Vollholz {
                2.
            } else {
                2.5
            }) / self.holz.fv)
                .min(1.);
            Ok(Parameter {
                gamma: 1.3,
                kmod,
                wind: 0.5 * (kmod[3] + kmod[4]),
                kdef,
                kcr: [
                    if self.risse == Risse::Vz { 1. } else { kcr },
                    if self.risse == Risse::Vy { 1. } else { kcr },
                    1.,
                ],
                schub: Schubregel::TorsionLinear,
                zweiachsig: Zweiachsig::Doppelt,
                netto: Netto::Quasi,
                kriechen_stabilitaet: self.nk != 1,
                materialbeleg: "EC5 Tabellen 3.1 und 3.2, 3.2(4), DIN-NA Tabellen NA.1 und NA.2"
                    .into(),
                schubbeleg: "A2 zu 6.1.8, DIN-NA zu 6.1.7 und 6.1.8 sowie NA.6.1.9".into(),
                stabilitaetsbeleg: "EC5 6.3, DIN-NA NA.5.9 und zu 6.3.3, (NA.60) und (NA.61)"
                    .into(),
                verformungsbeleg: "EC5 A2 zu 2.2.3 und DIN-NA (NA.1)".into(),
            })
        } else if self.land == "AT" {
            if self.regelwerk != AT {
                return Err("Österreichische Grundnorm und nationalen Anhang der ersten Generation gemeinsam auswählen.".into());
            }
            let p = self
                .oesterreich
                .as_ref()
                .ok_or("Österreichische Projektwerte mit Quelle eingeben.")?;
            if !beleg(&p.materialbeleg)
                || !beleg(&p.schubbeleg)
                || !beleg(&p.stabilitaetsbeleg)
                || !beleg(&p.verformungsbeleg)
            {
                return Err("Für Österreich die Fundstellen zu Materialwerten, Schub, Stabilität und Verformung getrennt belegen.".into());
            }
            if !(1.0..=3.).contains(&p.gamma)
                || !(0.1..=6.).contains(&p.kdef)
                || !p.kmod.iter().all(|v| (0.1..=1.5).contains(v))
                || p.kmod.windows(2).any(|p| p[1] < p[0])
                || (self.dauer.values().any(|d| d.kled == Kled::Wind)
                    && !(p.kmod[3]..=p.kmod[4]).contains(&p.wind))
                || !p.kcr.iter().all(|v| (0.05..=1.).contains(v))
                || p.schub == Schubregel::Offen
                || p.zweiachsig == Zweiachsig::Offen
                || p.netto == Netto::Offen
            {
                return Err("Österreichische Werte für γM, kmod, kdef, kcr und die Interaktions- und Verformungsregeln prüfen.".into());
            }
            Ok(p.clone())
        } else {
            Err("DE oder AT in den Einwirkungskombinationen wählen.".into())
        }
    }

    fn pruefen(&self, t: &Körper, s: &System) -> R<(Profil, Parameter)> {
        if t.rolle != Rolle::Tragend
            || t.flaeche
            || t.bogen.is_some()
            || t.verhalten.is_some()
            || t.stahlprofil.is_some()
            || t.kaltprofil.is_some()
            || t.beton_gurt.is_some()
            || !t.loecher.is_empty()
            || !t.aussparungen.is_empty()
            || !(0.01..=5.).contains(&t.b)
            || !(0.01..=5.).contains(&t.h)
            || !(0.05..=200.).contains(&laenge(t))
        {
            return Err("Für die Holzrechnung ist ein gerader, tragender und ungeschwächter Rechteckstab mit konstantem Querschnitt erforderlich.".into());
        }
        let norm = s
            .norm
            .as_ref()
            .ok_or("Zuerst die Einwirkungen des Tragwerks nach EN 1990 klassifizieren.")?;
        if norm.country != self.land
            || norm.region != self.region
            || norm.generation != 1
            || !beleg(&self.geltung)
        {
            return Err("Land, Bundesland, Generation 1 und projektbezogene Geltung des EC5 mit dem Einwirkungsstand abgleichen.".into());
        }
        if s.iteration.is_some() {
            return Err("Knick- und Kippbeiwerte sowie die Überlagerung für das Kriechen erfordern einen linearen Lauf erster Ordnung.".into());
        }
        self.holz.pruefen(t)?;
        let p = self.parameter()?;
        let mut gruppen = BTreeMap::new();
        for (k, a) in &norm.aktionen {
            if a.art == Art::Ad {
                continue;
            }
            let d = self
                .dauer
                .get(k)
                .ok_or_else(|| format!("{k} · Dauer der Einwirkung zuordnen."))?;
            if !beleg(&d.quelle)
                || d.kled == Kled::Offen
                || (a.art == Art::G) != (d.kled == Kled::Staendig)
            {
                return Err(format!(
                    "{k} · Klasse der Lasteinwirkungsdauer und Fundstelle prüfen."
                ));
            }
            if !a.gruppe.trim().is_empty()
                && gruppen
                    .insert(a.gruppe.trim(), d.kled)
                    .is_some_and(|k| k != d.kled)
            {
                return Err(format!(
                    "Die Einwirkung {} enthält unterschiedliche Dauerklassen.",
                    a.gruppe
                ));
            }
        }
        if self.dauer.keys().any(|k| {
            norm.aktionen
                .get(k)
                .is_none_or(|a| !matches!(a.art, Art::G | Art::Q))
        }) {
            return Err(
                "Die Zuordnung der Dauerklassen auf die aktuellen Grundlasten aktualisieren."
                    .into(),
            );
        }
        if !self
            .stabil
            .knicklaenge_m
            .iter()
            .all(|v| (0.01..=500.).contains(v))
            || self.stabil.kippen == Kippform::Offen
            || self.stabil.kippen == Kippform::Laenge
                && !(0.01..=500.).contains(&self.stabil.kipp_laenge_m)
            || !beleg(&self.stabil.beleg)
        {
            return Err("Knicklängen um y und z, Kipphalterung oder wirksame Länge und deren Herleitung angeben.".into());
        }
        if self.kontakte.len() > 256 || !beleg(&self.auflagerbeleg) {
            return Err("Die Lagerung und gegebenenfalls den Verzicht auf örtlichen Querdruck mit einem Beleg erläutern.".into());
        }
        let profil = Profil::neu(t);
        let mut namen = BTreeSet::new();
        for (i, a) in self.kontakte.iter().enumerate() {
            if !namen.insert(a.name.trim()) {
                return Err("Die Bezeichnungen der Kontakte müssen eindeutig sein.".into());
            }
            if self.kontakte[..i]
                .iter()
                .any(|k| k.richtung == a.richtung && (k.station_m - a.station_m).abs() < 1e-8)
            {
                return Err(
                    "Pro Station und Druckrichtung nur eine eindeutige Kontaktfläche eingeben."
                        .into(),
                );
            }
            a.geometrie(&profil, self.holz.art, self.land == "DE")?;
        }
        if !self.gleiches_kriechen || !beleg(&self.feldbeleg) {
            return Err("Das gleiche Kriechverhalten des wirksamen Systems bestätigen und die Verformungsgrenzen belegen. Bei unterschiedlichen Kriecheigenschaften ist eine eigene Langzeitrechnung erforderlich.".into());
        }
        verformung::pruefen(&self.felder, profil.laenge_m)?;
        let [frei_a, frei_b] = t.gelenke.unwrap_or([false; 2]);
        if self.felder.iter().any(|f| {
            f.system == Systemart::KragarmA && f.anfang_m.abs() < 1e-8 && frei_a
                || f.system == Systemart::KragarmB
                    && (f.ende_m - profil.laenge_m).abs() < 1e-8
                    && frei_b
        }) {
            return Err(
                "Die angenommene Einspannung des Kragarms ist im Tragwerk gelenkig.".into(),
            );
        }
        if !self.voraussetzungen {
            return Err(
                "Anwendungsbereich des Ersatzstabverfahrens und Bemessungssituation bestätigen."
                    .into(),
            );
        }
        Ok((profil, p))
    }
}
#[derive(Serialize)]
struct Ergebnis {
    stand: String,
    querschnitt: Profil,
    werte: Parameter,
    gzt: Vec<Gzt>,
    gzg: Vec<Gzg>,
    offen: Vec<String>,
    ueberschritten: Vec<String>,
}
fn rechnen(v: &Eingabe, t: &Körper, run: &str, s: &System, m: &Netz, l: &Lauf) -> R<Ergebnis> {
    let (geo, p) = v.pruefen(t, s)?;
    let stand = v.schluessel(run, &t.id);
    if stand != v.bestaetigt || s.bestaetigt != run || run.is_empty() {
        return Err("Systemstand oder Holzannahmen geändert. Eingaben prüfen, bestätigen und gegebenenfalls neu rechnen.".into());
    }
    let basis = s.norm.as_ref().ok_or("Einwirkungsgrundlage fehlt.")?;
    if m.design.is_empty()
        || m.faelle.len() != l.faelle.len()
        || m.iteration.is_some()
        || l.faelle.iter().any(|x| !x.schritte.is_empty())
    {
        return Err("Für die Holzbemessung wird ein linearer FEM-Lauf mit klassifizierten Kombinationen benötigt.".into());
    }
    let ia = m
        .staebe
        .iter()
        .enumerate()
        .filter_map(|(i, a)| (a.4 == t.id).then_some(i))
        .collect::<Vec<_>>();
    let verteilung = stabschnitt::auswerten(t, m, l, &ia)?;
    let mut last = BTreeMap::new();
    for f in &verteilung.cases {
        if last.insert(f.case.as_str(), Segment::aus_fem(f)?).is_some() {
            return Err("Mehrdeutige Schnittgrößenbezeichnung.".into());
        }
    }
    let mut offen = BTreeSet::new();
    let mut ueberschritten = Vec::new();
    let mut gzt = Vec::new();
    let mut gzg = Vec::new();
    if basis.probe {
        offen.insert("Synthetische Einwirkungen. Keine Projektgeltung.".into());
    }
    if v.land == "AT" {
        offen.insert("Österreichische Eingabewerte und Ergänzungen anhand des projektspezifischen Normenstands fachlich prüfen.".into());
    }
    if v.kontakte.is_empty() {
        offen.insert("Kein örtlicher Querdruck ausgewertet. Lagerungsbeleg prüfen.".into());
    }
    if !s.kombinationen.is_empty() {
        offen.insert(
            "Freie Kombinationen außerhalb der klassifizierten EN-1990-Fälle gesondert beurteilen."
                .into(),
        );
    }
    for f in &m.design {
        let seg = last
            .get(f.case.as_str())
            .ok_or_else(|| format!("{} · Schnittgrößen fehlen.", f.case))?;
        match f.kind {
            "ULS_STR" => {
                let i = m
                    .faelle
                    .iter()
                    .position(|k| k == &f.case)
                    .ok_or("Zuordnung zum FEM-Lastfall fehlt.")?;
                let fall = tragfaehigkeit::bemessen(
                    v,
                    &geo,
                    &p,
                    f,
                    seg,
                    m,
                    &l.faelle[i].lager,
                    &mut offen,
                )?;
                if fall.maximal > 1. {
                    ueberschritten.push(format!(
                        "{} · {} · {:.4}",
                        f.case, fall.massgebend, fall.maximal
                    ))
                }
                gzt.push(fall)
            }
            "SLS_CHAR" => {
                let qp = verformung::korrespondierend(f, basis, &m.design)?;
                let q = qp
                    .map(|w| {
                        last.get(w.case.as_str())
                            .map(Vec::as_slice)
                            .ok_or("Quasi-ständiger Fall fehlt.")
                    })
                    .transpose()?;
                for feld in &v.felder {
                    let fall =
                        verformung::bemessen(v, &geo, &p, f, seg, qp, q, feld, Some((m, l)))?;
                    if fall.maximal > 1. {
                        ueberschritten.push(format!(
                            "{} · {} · {:.4}",
                            f.case, fall.massgebend, fall.maximal
                        ))
                    }
                    gzg.push(fall)
                }
            }
            "SLS_QP" | "SLS_FREQ" => (),
            _ => {
                offen.insert(format!("{} ist hier kein regulärer Holz-STR-Nachweis und erfordert eine eigene Prüfung.", f.kind));
            }
        }
    }
    if gzt.is_empty() || gzg.is_empty() {
        return Err("STR- oder charakteristische GZG-Kombinationen fehlen.".into());
    }
    Ok(Ergebnis {
        stand,
        querschnitt: geo,
        werte: p,
        gzt,
        gzg,
        offen: offen.into_iter().collect(),
        ueberschritten,
    })
}
const UMFANG:&str="Voll- und Brettschichtholz aus Nadelholz ohne Querschnittsschwächung. Linearer Gebäudelauf, EC5 Generation 1. Anschlüsse, Brandschutz, Schwingungen, Gesamtstabilität, Verformungen durch Schlupf und Sonderfälle gesondert prüfen.";
pub fn ausgabe(liste: &Liste, s: &System, run: &str, m: &Netz, l: &Lauf) -> Value {
    let members = liste
        .iter()
        .map(|(id, v)| {
            match s
                .teile
                .iter()
                .find(|t| t.id == *id)
                .ok_or_else(|| "Stab fehlt".to_owned())
                .and_then(|t| rechnen(v, t, run, s, m, l))
            {
                Ok(result) => json!({"memberId":id,"input":v,"result":result}),
                Err(err) => json!({"memberId":id,"input":v,"blocked":err}),
            }
        })
        .collect::<Vec<_>>();
    json!({"schema":"kionov.timber-design/1","run":run,"designApproved":false,"members":members,
        "scope":UMFANG,"units":{"length":"m","section":"mm","deflections":"mm","stress":"N/mm²","actions":"N, Vy, Vz [kN], Mt, My, Mz [kNm]","positive":"Schnittufer +x, N Zug positiv, lokale y- und z-Achse"}})
}
