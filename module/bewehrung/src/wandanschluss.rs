//! Maßstäbliche Wandanschlüsse für die reale Belegung der Schale.
//! Längen in mm, Spannungen in MPa, Kräfte in kN, Weltkoordinaten in m.
use crate::flaechen::randstahl::Stab;
use crate::flaechenstahl::Eingabe as Stahl;
use crate::plan::Plan;
use crate::wandabgleich::Grundstab;
use eframe::egui;
use serde::{Deserialize, Serialize};
use std::collections::BTreeSet;
use std::f64::consts::{FRAC_PI_2, PI};
type P = [f64; 2];
type Ort = [f64; 3];
type R<T> = Result<T, String>;
const EPS: f64 = 1e-6;
const STICH: f64 = 0.02;
const LAGEN: [&str; 4] = [
    "−n horizontal",
    "−n vertikal",
    "+n horizontal",
    "+n vertikal",
];
const DE: &str = "DIN EN 1992-1-1/NA:2013-04";
const AT: &str = "ÖNORM B 1992-1-1:2018-01-01";
mod bericht;
mod lage;
mod nachweis;
mod raum;
mod sicht;
mod verbund;
pub(crate) use bericht::bericht;
pub(crate) use sicht::{anzeigen, zeigen};
#[cfg(test)]
pub(crate) mod tests;
use raum::*;
macro_rules! daten{($t:ident{$($n:ident:$v:ty),*$(,)?})=>{
#[derive(Clone,Debug,Default,PartialEq,Serialize,Deserialize)]
#[serde(deny_unknown_fields)]
struct $t{$($n:$v,)*}
}}
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct Eingabe {
    norm: String,
    land: String,
    region: String,
    beleg: String,
    werkstoff: String,
    verlegeplan: String,
    betonage: String,
    kraftquelle: String,
    national: Option<National>,
    deckung_mm: [f64; 3],
    zug_quer: bool,
    profile: [Profil; 2],
    quer: Verbindung,
    ecke: Option<Diagonal>,
    raender: Vec<Rand>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    d_bereiche: Option<Anlage>,
}
daten!(National {
    beleg: String,
    alpha_ct: f64,
    verbund: f64,
    eta: [f64; 2],
    alpha6: f64,
    alpha5: f64,
    rolle: f64,
    ende_faktor: f64,
    ende_min: f64,
    querbedarf: f64
});
daten!(Profil {
    spannung_zug: f64,
    spannung_druck: f64,
    schnitt_mm: f64,
    versatz_mm: f64,
    u_mm: f64,
    rolle_mm: f64,
    achse_mm: f64,
    stirn_mm: f64,
    schenkel_mm: f64,
    kraft_kn: f64,
    suchraum_mm: f64,
    referenz_mm: f64
});
daten!(Verbindung {
    rolle_mm: f64,
    ende_mm: f64,
    kraft_kn: f64,
    verschieben_mm: f64,
    beleg: String
});
daten!(Diagonal {
    d_mm: f64,
    laenge_mm: f64,
    stirn_mm: f64,
    z_mm: f64,
    kraft_kn: f64,
    beleg: String
});
daten!(Rand {
    ring: usize,
    nr: usize,
    art: String,
    beleg: String,
    teilung_mm: f64,
    as_mm2: f64,
    laengs_mm: f64,
    laengs_abstand_mm: f64
});
daten!(Anlage{nachweis:crate::zugband::Eingabe,bindung:String,modelle:Vec<String>});
pub(crate) struct Bezug<'a> {
    pub name: &'a str,
    pub id: &'a str,
    pub lauf: &'a str,
    pub bericht: &'a str,
    pub snapshot: &'a str,
    pub land: &'a str,
    pub region: &'a str,
    pub probe: bool,
    pub dicke: f64,
    pub achsen: [Ort; 3],
    pub ursprung: Ort,
    pub kontur: &'a [Vec<P>],
    pub faelle: BTreeSet<String>,
    pub fck: f64,
    pub fyk: f64,
}
pub(crate) struct Kontext<'a> {
    pub b: Bezug<'a>,
    pub stahl: &'a Stahl,
    pub lagen: [[f64; 3]; 4],
    pub grund: Vec<Grundstab>,
    pub zusatz: &'a [Stab],
    pub haken: (f64, Vec<P>),
    pub dichte: f64,
    pub lager: Option<f64>,
    pub spannung: &'a [Spitze; 4],
    pub vollstaendig: bool,
    pub zusatz_sigma: f64,
}
#[derive(Clone, Default, Debug, Serialize)]
pub(crate) struct Spitze {
    pub zug: f64,
    pub druck: f64,
    pub zugfall: String,
    pub druckfall: String,
}
impl Spitze {
    pub(crate) fn satz(&mut self, fall: &str, element: usize, zug: f64, druck: f64) {
        if zug > self.zug {
            self.zug = zug;
            self.zugfall = format!("{fall} · E{element}");
        }
        if druck > self.druck {
            self.druck = druck;
            self.druckfall = format!("{fall} · E{element}");
        }
    }
}
#[derive(Default, Debug, Serialize)]
pub(crate) struct Ergebnis {
    pub offen: Vec<String>,
    pub fehler: Vec<String>,
    pub enden_geprueft: [bool; 4],
    pub haken_geprueft: bool,
    pub haken_orte: Vec<P>,
    #[serde(skip)]
    pub staebe: Vec<Stab>,
    pub positionen: Vec<Position>,
    pub enden: Vec<Ende>,
    pub stoss: Vec<Uebergreifung>,
    pub quer: Vec<Anschluss>,
    pub raender: Vec<Kontrolle>,
    pub zusaetze: Vec<Verankerung>,
    pub horizontal: Vec<Horizontal>,
    pub kg: f64,
    pub geltung: String,
    pub d_modelle: Vec<String>,
    pub lageplan: String,
    pub spannung: [Spitze; 4],
    pub verbund: verbund::Regeln,
    pub belege: Vec<String>,
    pub haken_kraft_kn: f64,
    pub deckung_mm: [f64; 3],
    pub abstaende: Abstand,
}
#[derive(Debug, Serialize)]
pub(crate) struct Position {
    pub pos: usize,
    pub bezug: String,
    pub form: String,
    pub anzahl: usize,
    pub d_mm: f64,
    pub laenge_mm: f64,
    pub kg: f64,
    pub gerade_mm: Vec<f64>,
    pub rolle_mm: Option<f64>,
    pub winkel_grad: Vec<f64>,
    pub bogen_mm: f64,
}
#[derive(Debug, Serialize)]
pub(crate) struct Ende {
    stab: usize,
    pos: usize,
    lage: usize,
    ring: usize,
    kante: usize,
    anfang: bool,
    ort: Ort,
    abstand_mm: f64,
    schnitt_mm: f64,
    versatz_mm: f64,
    nutzbar_mm: f64,
    zug: verbund::Anker,
    druck: verbund::Anker,
    erfuellt: bool,
}
#[derive(Debug, Serialize)]
pub(crate) struct Verankerung {
    pos: usize,
    ring: usize,
    kante: usize,
    form: String,
    anker: verbund::Anker,
    vorhanden_mm: P,
    erfuellt: bool,
}
#[derive(Debug, Serialize)]
pub(crate) struct Uebergreifung {
    pos: usize,
    ring: usize,
    kante: usize,
    achse_mm: f64,
    seite: usize,
    grund_pos: usize,
    grund_nr: usize,
    licht_mm: f64,
    nachbar_mm: Option<f64>,
    faktor_quer: f64,
    sigma_grund_mpa: f64,
    querstaebe: usize,
    anteil: f64,
    alpha6: f64,
    delta_mm: f64,
    erforderlich_mm: f64,
    vorhanden_mm: f64,
    kraft_kn: f64,
    grund: verbund::Anker,
    schenkel: verbund::Anker,
    erfuellt: bool,
}
#[derive(Debug, Serialize)]
pub(crate) struct Anschluss {
    nr: usize,
    pos: usize,
    plan_mm: P,
    ist_mm: P,
    versatz_mm: f64,
    umfasst: [usize; 2],
    kontakt_mm: P,
    #[serde(skip)]
    tragstaebe: [(Ort, f64); 2],
    ab_mm: f64,
    rolle_min_mm: f64,
    tragkraft_kn: f64,
    erfuellt: bool,
}
#[derive(Debug, Serialize)]
pub(crate) struct Kontrolle {
    pub ring: usize,
    pub kante: usize,
    pub art: String,
    pub beleg: String,
    pub teilung_mm: f64,
    pub as_mm2: f64,
    pub max_ist_mm: f64,
    pub laenge_mm: f64,
    pub mindestflaeche_mm2: P,
    pub buegel: usize,
    pub ecklagen: [Vec<usize>; 2],
    pub ab_mm: f64,
    pub rolle_min_mm: f64,
    pub tragkraft_kn: f64,
}
#[derive(Debug, Serialize)]
pub(crate) struct Horizontal {
    pub name: String,
    pub seite: usize,
    pub rho_v: f64,
    pub erforderlich: f64,
    pub vorhanden: f64,
    pub grenze_d: f64,
    pub d: f64,
    pub erfuellt: bool,
}
fn z(x: f64) -> String {
    format!("{x:.4}")
        .trim_end_matches('0')
        .trim_end_matches('.')
        .replace('.', ",")
}
fn belegt(t: &str) -> bool {
    (5..=4096).contains(&t.trim().len()) && !t.chars().any(|c| c.is_control() && !c.is_whitespace())
}
fn gilt(q: bool, m: impl Into<String>) -> R<()> {
    q.then_some(()).ok_or_else(|| m.into())
}
fn pruefwert(x: &impl Serialize) -> String {
    use sha2::{Digest, Sha256};
    format!(
        "sha256:{:x}",
        Sha256::digest(serde_json::to_vec(x).unwrap_or_default())
    )
}
fn as_mm2(d: f64) -> f64 {
    d * d * PI / 4.
}
fn text(r: usize, k: usize) -> String {
    if r == 0 {
        format!("Außen · K{}", k.saturating_add(1))
    } else {
        format!("Öffnung {r} · K{}", k.saturating_add(1))
    }
}
fn pruefe_wert(w: f64, min: f64, max: f64) -> bool {
    (min..=max).contains(&w)
}
impl Bezug<'_> {
    fn schluessel(&self) -> String {
        pruefwert(&(
            "Wandanschluss-1",
            self.id,
            self.name,
            self.lauf,
            self.bericht,
            self.snapshot,
            self.land,
            self.region,
            self.probe,
            self.dicke,
            self.achsen,
            self.ursprung,
            self.kontur,
            &self.faelle,
            self.fck,
            self.fyk,
        ))
    }
    fn welt(&self, p: Ort) -> Ort {
        std::array::from_fn(|j| {
            self.ursprung[j] + (0..3).map(|i| self.achsen[i][j] * p[i]).sum::<f64>() * 1e-3
        })
    }
}
impl Eingabe {
    fn neu(b: &Bezug<'_>) -> Self {
        let mut v = Self {
            land: b.land.into(),
            region: b.region.into(),
            norm: if b.land == "DE" { DE } else { AT }.into(),
            national: (b.land == "AT").then(National::default),
            ..Default::default()
        };
        for (ring, r) in b.kontur.iter().enumerate() {
            for nr in 0..r.len() {
                v.raender.push(Rand {
                    ring,
                    nr,
                    ..Default::default()
                });
            }
        }
        v
    }
    pub(crate) fn bindung(&self, p: &Plan, b: &Bezug<'_>) -> R<()> {
        if let Some(q) = &self.d_bereiche {
            gilt(
                q.bindung == b.schluessel()
                    && !b.probe
                    && q.modelle == q.nachweis.wandmodelle(p, b)?,
                "Zugbandbezug, Wandgeometrie oder Lauf geändert. D-Bereiche neu einlesen.",
            )?;
        }
        Ok(())
    }
}
impl Ergebnis {
    pub(crate) fn fehler(&mut self, t: impl Into<String>) {
        let t = t.into();
        if !self.fehler.contains(&t) && self.fehler.len() < 250 {
            self.fehler.push(t);
        }
    }
    pub(crate) fn offen(&mut self, t: impl Into<String>) {
        let t = t.into();
        if !self.offen.contains(&t) {
            self.offen.push(t);
        }
    }
    pub(crate) fn horizontal(
        &mut self,
        name: &str,
        seite: usize,
        rho_v: f64,
        erforderlich: f64,
        vorhanden: f64,
        grenze_d: f64,
        d: f64,
        gueltig: bool,
    ) {
        let erfuellt = gueltig && vorhanden + EPS >= erforderlich && d + EPS >= grenze_d;
        if !erfuellt {
            self.offen(format!("{name} · {} · Zusatzstäbe erfordern {} mm²/m horizontal bei Ø ≥ {} mm. Verteiltes Raster {} mm²/m bei Ø {} mm. Ortsbezogenen Queranschluss ergänzen.",LAGEN[2*seite],z(erforderlich),z(grenze_d),z(vorhanden),z(d)));
        }
        self.horizontal.push(Horizontal {
            name: name.into(),
            seite,
            rho_v,
            erforderlich,
            vorhanden,
            grenze_d,
            d,
            erfuellt,
        });
    }
}
impl Kontext<'_> {
    fn achse(&self, i: usize) -> f64 {
        (if i < 2 { -1. } else { 1. }) * (self.b.dicke / 2. - self.lagen[i][2])
    }
    fn null(&self) -> P {
        std::array::from_fn(|j| {
            self.b.kontur[0]
                .iter()
                .map(|p| p[j])
                .fold(f64::INFINITY, f64::min)
        })
    }
}
pub(crate) fn rechnen(v: &Eingabe, k: &Kontext<'_>) -> R<Ergebnis> {
    gilt(
        matches!(v.land.as_str(), "DE" | "AT")
            && k.b.land == v.land
            && k.b.region == v.region
            && v.norm == if v.land == "DE" { DE } else { AT },
        "Land, Region oder Normstand der Anschlüsse abweichend.",
    )?;
    gilt(
        [
            &v.beleg,
            &v.werkstoff,
            &v.verlegeplan,
            &v.betonage,
            &v.kraftquelle,
        ]
        .into_iter()
        .all(|q| belegt(q)),
        "Anwendung, Stahl, Montage, Betonierfolge und Kraftannahmen belegen.",
    )?;
    gilt(
        v.deckung_mm.into_iter().all(|d| pruefe_wert(d, 10., 150.))
            && v.deckung_mm[2] <= k.stahl.rand_mm + EPS
            && v.deckung_mm[..2]
                .iter()
                .zip(k.stahl.deckung_mm)
                .all(|(c, ist)| *c <= ist + EPS),
        "Geforderte Deckung der äußersten Anschlusseisen und Versatz der Grundstäbe prüfen.",
    )?;
    let regeln = verbund::Regeln::neu(v, k)?;
    let mut e = Ergebnis {
        geltung: format!("{} · {} · {}", v.norm, v.region, v.beleg),
        lageplan: v.verlegeplan.clone(),
        spannung: k.spannung.clone(),
        verbund: regeln,
        ..Default::default()
    };
    e.belege = vec![
        v.werkstoff.clone(),
        v.betonage.clone(),
        v.kraftquelle.clone(),
        v.quer.beleg.clone(),
    ];
    if let Some(q) = &v.ecke {
        e.belege.push(q.beleg.clone());
    }
    e.haken_kraft_kn = v.quer.kraft_kn;
    e.deckung_mm = v.deckung_mm;
    gilt(
        !k.grund.is_empty() && !k.b.kontur.is_empty() && k.b.kontur[0].len() >= 3,
        "Grundverlegung oder Kontur fehlt.",
    )?;
    let kanten = k.b.kontur.iter().map(Vec::len).sum::<usize>();
    gilt(
        kanten == v.raender.len() && kanten <= 300 && k.grund.len() <= 15000,
        "Anschluss für jede Kante anlegen. Maximal 300 Kanten und 15 000 Grundstäbe.",
    )?;
    let mut seen = BTreeSet::new();
    for a in &v.raender {
        gilt(
            seen.insert((a.ring, a.nr))
                && matches!(a.art.as_str(), "Frei" | "Gestützt" | "Separates Detail")
                && belegt(&a.beleg),
            format!(
                "{} · Eindeutige Randbedingung und Beleg angeben.",
                text(a.ring, a.nr)
            ),
        )?;
        Kante::neu(&k.b, a.ring, a.nr)?;
    }
    if let Some(q) = &v.d_bereiche {
        gilt(
            !k.b.probe && q.bindung == k.b.schluessel() && !q.modelle.is_empty(),
            "Kein aktueller D-Bereichsbezug für die Wand.",
        )?;
        e.d_modelle = q.modelle.clone();
        e.offen("Zugeordnete Zugbandmodelle liegen vor. Stabidentitäten, Lastumlagerung und gemeinsame räumliche Verlegung im D-Bereich nachführen.");
    } else if k.b.kontur.len() > 1 {
        e.offen("Öffnungsränder · Kein aktuell geprüfter Stabwerkbezug. Lokale Kraftumlenkung, Eckzug und Schub nachweisen.");
    }
    if !k.vollstaendig {
        e.offen("Nicht alle GZT-Stahlspannungen der Grundlagen sind bestätigt. Verankerung unter den angegebenen Projektkräften bleibt vorläufig.");
    }
    if k.b.probe {
        e.offen("Synthetische Eingabe. Kein Nachweis am Bauwerk.");
    }
    if k.lager.is_none() {
        e.offen("Lieferlänge der Anschlusspositionen nicht festgelegt.");
    }
    let mut raum = Raum::neu(k, v)?;
    nachweis::enden(&mut e, v, k)?;
    nachweis::ersatz(&mut e, k)?;
    lage::laengs(&mut e, v, k, &mut raum)?;
    lage::diagonalen(&mut e, v, k, &mut raum)?;
    lage::steckbuegel(&mut e, v, k, &mut raum)?;
    lage::quer(&mut e, v, k, &mut raum)?;
    e.abstaende = raum.abstand;
    Ok(e)
}
