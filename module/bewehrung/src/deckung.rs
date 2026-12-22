//! Dauerhaftigkeit und Betondeckung nach EN 1992-1-1, erste Generation.
//! Der Aufrufer liefert die aktuelle Bewehrung an jeder Oberfläche.
//! Bestätigung und geometrischer Vergleich sind keine Ausführungsfreigabe.
use eframe::egui;
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use std::collections::{BTreeMap, BTreeSet};

mod bedienung;
mod beton;
mod kern;
mod mischung;
mod protokoll;

pub use bedienung::zeigen;
pub use kern::rechnen;
pub use protokoll::{anzeigen, bericht};

const DE: &str = "DIN EN 1992-1-1:2011-01 mit A1:2015-03 und NA:2013-04 mit NA/A1:2015-12";
const AT: &str = "ÖNORM EN 1992-1-1, ÖNORM B 1992-1-1:2018-01-01 und B 4710-1:2018-01-01";
const TIROL: &str = "Land Tirol, Planungsgrundlagen Brückenbau 22.04.2021, 3.2";
const OOE:&str="Land Oberösterreich, Planungshandbuch für Brücken im Zuge von Landesstraßen, 15.04.2025, 2.6.1";
const OOE_LINK:&str="https://www.land-oberoesterreich.gv.at/Mediendateien/Formulare/Dokumente%20SVD%20Abt_BauB/Planungshandbuch_Br%C3%BCcken_2025_Land%20O%C3%96.pdf";
const STAND: &str = "EC2-1-1/4 REBAR 2026.12.18-2";
const DIN_F: &str = "DIN 1045-2:2008-08, Anhang F, Tabellen F.2.1 und F.2.2";
const DIN_F_LINK: &str =
    "https://www.niedersachsen.de/download/66447/Nds._MBl._Nr._29_2009_Anlagenband_I.pdf#page=233";
const QUELLEN_DE:&[(&str,&str)]=&[
("DIN EN 1992-1-1, 4.4.1, 8.9 und 11.4","https://www.niedersachsen.de/download/80807/Nds._MBl._Nr._37_2012_vom_30.10.2012_Anlagenband_37g.pdf"),
("Deutscher Anhang mit Änderung, insbesondere 4.4.1.2 (8) und E.1DE","https://www.niedersachsen.de/download/140002/Nds._MBl._Nr._3_2019_vom_24.01.2019_Anlagenband_1-Teil_1.pdf")];
const QUELLEN_AT: &[(&str, &str)] = &[
    (
        "Austrian Standards, Ausgaben und Zuordnung der Eurocodes",
        "https://www.austrian-standards.at/de/standardisierung/standards-verstehen/eurocodes",
    ),
    (
        "ÖNORM B 1992-1-1, Ausgabennachweis",
        "https://www.austrian-standards.at/de/shop/onorm-b-1992-1-1-2018-01-01~p2354378",
    ),
    (
        "ÖNORM B 4710-1, Ausgabennachweis",
        "https://www.austrian-standards.at/de/shop/onorm-b-4710-1-2018-01-01~p2354946",
    ),
];
const TIROL_LINK:&str="https://www.tirol.gv.at/fileadmin/themen/verkehr/service/downloads/Planungsgrundlagen_Brueckenbau__Version_22.04.2021.pdf";
type R<T> = Result<T, String>;

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Seite {
    pub name: String,
    /// Planabstand zum äußersten Stahl bzw. zur Außenseite des Hüllrohres.
    pub ist_mm: f64,
    /// Einzelstäbe bzw. Leitstäbe von Bündeln. Reihenfolge ist bindend.
    pub staebe_mm: Vec<f64>,
    /// Maßgebende Achse zur Oberfläche gemäß Brandschutzvorgabe.
    pub achsabstand_mm: Option<f64>,
}
#[derive(Clone, Copy, Debug, Serialize)]
pub struct Kontext<'a> {
    pub land: &'a str,
    pub region: &'a str,
    pub name: &'a str,
    pub seiten: &'a [Seite],
}

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Eingabe {
    land: String,
    region: String,
    bauteil: String,
    jahre: u16,
    /// Charakteristische Zylinderdruckfestigkeit in MPa.
    pub fck: f64,
    pub dg_mm: f64,
    leicht: bool,
    #[serde(default)]
    at_sorte: String,
    wz: Option<f64>,
    zement: Option<f64>,
    luft: Option<f64>,
    luftporen: bool,
    langsam: bool,
    r: Option<f64>,
    xf4: Frost,
    #[serde(default)]
    din_f: bool,
    #[serde(default)]
    abzug_dg63: bool,
    #[serde(default)]
    luft_einzel: Option<f64>,
    // Festgelegte Mischung einschließlich Bindemittel, Gesteinskörnung und Nachbehandlung.
    beton: String,
    normen: String,
    pruefer: String,
    datum: String,
    bestaetigung: String,
    seiten: BTreeMap<String, Detail>,
}
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct Detail {
    x: BTreeMap<String, Anforderung>,
    staebe: Vec<Stab>,
    feuchte: String,
    rh: Option<f64>,
    eingestuft: String,
    // Lokale NDP und projektspezifische, stets additive Maßnahmen.
    dauer_plus: Option<f64>,
    lebensdauer: String,
    at_dev_b: Option<f64>,
    dev_plus: f64,
    deckung_plus: f64,
    guete: Guete,
    qualitaet: String,
    untergrund: Untergrund,
    uneben: f64,
    at_k: Option<f64>,
    rau: bool,
    rau_plus: Option<f64>,
    verschleiss: Verschleiss,
    sonderfall: String,
    at_xm: Option<f64>,
    befahren: bool,
    schutz: String,
    raster: Option<f64>,
    brand: Option<f64>,
    brandquelle: String,
    dicke: Option<f64>,
    tirol: Tirol,
    zone: Zone,
    #[serde(default)]
    ooe: Ooe,
    #[serde(default)]
    at_faktor: Option<f64>,
}
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct Anforderung {
    // AT-Projektregel oder zusätzliche Anforderungen zur deutschen Vorgabe.
    fck: Option<f64>,
    dur: Option<f64>,
    gamma: Option<f64>,
    dev: Option<f64>,
    wz_max: Option<f64>,
    zement_min: Option<f64>,
    luft_min: Option<f64>,
    quelle: String,
    abzug: bool,
    niedrigere_klasse: bool,
    #[serde(default)]
    xm2_behandlung: bool,
    #[serde(default)]
    abweichend: bool,
}
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct Stab {
    art: Stahl,
    innen: f64,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    modell: Option<f64>,
    // Die erste Abmessung kommt immer aus der tatsächlichen Seite.
    buendel: Vec<f64>,
    vier: Vier,
    zweite: Option<f64>,
    st: Option<f64>,
    at_b: Option<f64>,
    nachweis: String,
}
macro_rules! auswahl {
    ($name:ident, $erste:ident=>$text:literal $(,$var:ident=>$label:literal)* $(,)?)=>{
        #[derive(Clone,Copy,Debug,Default,PartialEq,Eq,Serialize,Deserialize)]
        enum $name {#[default] $erste, $($var,)*}
        impl $name{
            const ALLE:&[Self]=&[Self::$erste,$(Self::$var,)*];
            fn text(self)->&'static str{
                match self {Self::$erste=>$text,$(Self::$var=>$label,)*}
            }
        }
    }
}
auswahl!(Stahl,Stab=>"Betonstahl",Rostfrei=>"Nichtrostender Betonstahl",Litze=>"Litze oder profilierter Draht im Sofortverbund",Rund=>"Rundes Hüllrohr",Rechteck=>"Rechteckiges Hüllrohr");
auswahl!(Vier,Normal=>"Regelbereich",Druck=>"Vertikale Druckstäbe",Stoss=>"Übergreifungsstoß");
auswahl!(Guete,Normal=>"Regelausführung",Kontrolle=>"Besondere Qualitätskontrolle",Werk=>"Überwachtes Fertigteil mit Endmessung");
auswahl!(Untergrund,Glatt=>"Ebene Schalung",Uneben=>"Unebene Sauberkeitsschicht",Boden=>"Direkt gegen Erdreich");
auswahl!(Verschleiss,Zuschlag=>"Opferbeton",Nachweis=>"Nachgewiesener Verschleißwiderstand");
auswahl!(Tirol,Aus=>"Keine zusätzliche Vorgabe",Einlagig=>"Einlagig je Richtung",Mehrlagig=>"Mehrere Lagen gleicher Richtung");
auswahl!(Ooe,Aus=>"Keine zusätzliche Vorgabe",Vertikal=>"Widerlager oder Aufgehendes, fahrbahnseitig",Horizontal=>"Horizontal, 50 Jahre");
auswahl!(Zone,Aus=>"Keine zusätzliche Vorgabe",Fahrbahn=>"Spritzwasserzone, fahrbahnseitig (B5 oder B7)",Erde=>"Spritzwasserzone, erdberührt",Sonst=>"Spritzwasserzone, sonstige Seite");
auswahl!(Frost,Regel=>"Luftporenbeton",Erdfeucht=>"Erdfeucht",Raeumer=>"Räumerlaufbahn mit CEM III/B");

#[derive(Clone, Debug, Serialize)]
pub struct Ergebnis {
    pub offen: Vec<String>,
    pub fehler: Vec<String>,
    pub seiten: BTreeMap<String, Seitenergebnis>,
    eingabe: Eingabe,
    stand: String,
    hash: String,
}
#[derive(Clone, Debug, Serialize)]
pub struct Seitenergebnis {
    pub ist_mm: f64,
    /// Auf die äußere Bewehrungslage zurückgerechnete Anforderungen in mm.
    pub c_min_mm: f64,
    pub c_nom_mm: f64,
    /// Einschließlich optionaler Brandvorgabe, lokaler Auflagen und Planraster.
    pub cv_mm: f64,
    pub fck_min: f64,
    pub massgebend: String,
    pub brand_ist_mm: Option<f64>,
    protokoll: Vec<String>,
}

impl Eingabe {
    /// Legt alle Oberflächen an, ohne Klassen, Kennwerte oder Nachweise zu erfinden.
    pub fn fuer(k: &Kontext<'_>) -> Self {
        Self {
            land: k.land.into(),
            region: k.region.trim().into(),
            bauteil: k.name.into(),
            seiten: k
                .seiten
                .iter()
                .map(|s| {
                    (
                        s.name.clone(),
                        Detail {
                            staebe: vec![Stab::default(); s.staebe_mm.len()],
                            ..Default::default()
                        },
                    )
                })
                .collect(),
            ..Default::default()
        }
    }
    fn pruefe_lagen(&self, name: &str, innen: &[f64]) -> R<&[Stab]> {
        let d = self
            .seiten
            .get(name)
            .ok_or_else(|| format!("{name} · Bauteilseite für die Deckung fehlt."))?;
        if innen.is_empty() || d.staebe.len() != innen.len() {
            return Err(format!(
                "{name} · Zahl der Rücksprünge stimmt nicht mit der Stabliste überein."
            ));
        }
        for &wert in innen {
            grenze(wert, 0.0, 10000.0, &format!("{name} · Rücksprung in mm"))?;
        }
        if !innen.contains(&0.0) {
            return Err(format!("{name} · Einer der Rücksprünge muss 0 mm sein."));
        }
        Ok(&d.staebe)
    }

    /// Abstand zwischen den Außenkanten von Außenlage und jeweiligem Stab.
    /// Toleranz ausschließlich für Gleitkommaeffekte im Modell.
    pub fn lage(&self, name: &str, innen: &[f64]) -> Result<(), String> {
        for (i, (b, &ist)) in self
            .pruefe_lagen(name, innen)?
            .iter()
            .zip(innen)
            .enumerate()
        {
            if !b.innen.is_finite() || b.innen < 0.0 || (b.innen - ist).abs() > 1e-6 {
                return Err(format!("{name} · Stab {} hat im Modell einen Rücksprung von {} mm, in der Deckungsprüfung {} mm. Lagen übernehmen und erneut prüfen.",i+1,mm(ist),mm(b.innen)));
            }
        }
        Ok(())
    }

    /// Reihenfolge gemäß Seite.staebe_mm. Unveränderte Übernahmen sind idempotent.
    pub fn mit_lagen(&self, name: &str, innen: &[f64]) -> Result<Self, String> {
        self.pruefe_lagen(name, innen)?;
        let mut neu = self.clone();
        let d = neu
            .seiten
            .get_mut(name)
            .ok_or_else(|| format!("{name} · Bauteilseite fehlt."))?;
        for (b, &ist) in d.staebe.iter_mut().zip(innen) {
            if b.innen != ist || b.modell != Some(ist) {
                b.innen = ist;
                b.modell = Some(ist);
                neu.bestaetigung.clear();
            }
        }
        Ok(neu)
    }
    pub fn abgleich(&self, fck: f64, dg_mm: Option<f64>) -> R<()> {
        if !fck.is_finite() || !(fck > 0.0 && (self.fck - fck).abs() <= 1e-8) {
            return Err(
                "Betondeckung und Bauteilbemessung benötigen dieselbe Zylinderfestigkeit.".into(),
            );
        }
        if dg_mm.is_some_and(|d| !(d.is_finite() && d > 0.0 && (self.dg_mm - d).abs() <= 1e-8)) {
            return Err(
                "Das Größtkorn der Betondeckung stimmt nicht mit dem Bauteil überein.".into(),
            );
        }
        Ok(())
    }
    fn passt(&self, k: &Kontext<'_>) -> bool {
        self.land == k.land
            && self.region == k.region.trim()
            && self.bauteil == k.name
            && self.seiten.len() == k.seiten.len()
            && k.seiten.iter().all(|s| {
                self.seiten
                    .get(&s.name)
                    .is_some_and(|d| d.staebe.len() == s.staebe_mm.len())
            })
    }
    fn de(&self) -> bool {
        self.land == "DE"
    }
    fn norm(&self) -> &'static str {
        if self.de() {
            DE
        } else {
            AT
        }
    }
    fn hash(&self, k: &Kontext<'_>) -> R<String> {
        let mut v = self.clone();
        v.bestaetigung.clear();
        let data = serde_json::to_vec(&(STAND, &v, k))
            .map_err(|e| format!("Deckungsdaten sind nicht lesbar. {e}"))?;
        Ok(format!("{:x}", Sha256::digest(data)))
    }
}
fn belegt(text: &str) -> bool {
    let t = text.trim();
    t.chars().filter(|c| c.is_alphanumeric()).count() >= 6
        && !matches!(
            t.to_lowercase().as_str(),
            "unbekannt" | "fehlt noch" | "entwurf" | "folgt noch" | "nicht bekannt"
        )
}
fn datum_ok(s: &str) -> bool {
    if s.len() != 10 || !s.is_ascii() || &s[4..5] != "-" || &s[7..8] != "-" {
        return false;
    }
    let y = s[..4].parse::<u32>().unwrap_or_default();
    let m = s[5..7].parse::<u32>().unwrap_or_default();
    let t = s[8..].parse::<u32>().unwrap_or_default();
    let tage = match m {
        1 | 3 | 5 | 7 | 8 | 10 | 12 => 31,
        4 | 6 | 9 | 11 => 30,
        2 if y % 4 == 0 && (y % 100 != 0 || y % 400 == 0) => 29,
        2 => 28,
        _ => 0,
    };
    (1900..=9999).contains(&y) && (1..=tage).contains(&t)
}
fn mm(x: f64) -> String {
    let mut n = format!("{x:.4}");
    while n.ends_with('0') {
        n.pop();
    }
    n.trim_end_matches('.').replace('.', ",")
}
fn wert(x: Option<f64>) -> String {
    x.map_or_else(|| "–".into(), mm)
}
fn grenze(x: f64, von: f64, bis: f64, feld: &str) -> R<()> {
    if (von..=bis).contains(&x) {
        Ok(())
    } else {
        Err(format!(
            "{feld} muss zwischen {} und {} liegen.",
            mm(von),
            mm(bis)
        ))
    }
}
fn optional(x: Option<f64>, von: f64, bis: f64, feld: &str) -> R<()> {
    x.map_or(Ok(()), |v| grenze(v, von, bis, feld))
}
#[cfg(test)]
mod tests;
#[cfg(test)]
pub use tests::pruefeingabe;

#[cfg(test)]
pub fn pruefeingabe_mit_lagen(k: &Kontext<'_>, innen: &[Vec<f64>]) -> Eingabe {
    assert_eq!(
        k.seiten.len(),
        innen.len(),
        "Eine Rücksprungliste je Bauteilseite"
    );
    let mut v = pruefeingabe(k);
    for (s, r) in k.seiten.iter().zip(innen) {
        v = v.mit_lagen(&s.name, r).expect("Synthetische Modelllagen");
    }
    v.bestaetigung = v.hash(k).unwrap();
    v
}
