//! Anschlüsse eines geraden Holzstabs an einem seiner Enden.
//! EC5, erste Generation. Die Kräfte bleiben an den gemeinsamen Lauf
//! gebunden, die Bemessung ändert die Steifigkeit der FEM nicht.
use crate::{
    bilanz::Rolle,
    fem::{norm, Lauf, Netz},
    norm::{Aktion, Art},
    stabschnitt,
    system::{hash, minus, Körper, System, R},
};
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use std::collections::{BTreeMap, BTreeSet};
use std::f64::consts::PI;
mod ansicht;
mod gruppe;
mod kraft;
mod nachweis;
#[cfg(test)]
mod pruefung;
mod stifte;
mod zeichnung;
pub use ansicht::Sicht;
use gruppe::{Bild, Seite};
use kraft::Last;
use nachweis::{rechnen, Auswertung};
use stifte::Stift;
pub type Liste = BTreeMap<String, Eingabe>;

const DE: &str = "DIN EN 1995-1-1:2010-12 + A2:2014-07 + DIN EN 1995-1-1/NA:2013-08";
const AT: &str = "ÖNORM EN 1995-1-1:2019-06-01 + ÖNORM B 1995-1-1:2023-08-15";
const UMFANG:&str="EC5 8 · Eine Gruppe gleicher Verbindungsmittel mit gleich steifen Scherfugen, rechtwinklig zur Holzoberfläche. Nadelholz ohne Verstärkung. Der Anschluss verändert weder Gelenke noch Steifigkeit des FEM-Modells. Stahlblech, Schlupf, Spannungsinteraktion im Nettoquerschnitt und Sonderfälle gesondert nachweisen.";
const EPS: f64 = 1e-7;
fn quelle(s: &str) -> bool {
    (4..=1600).contains(&s.trim().len())
}
fn gueltig(x: f64, min: f64, max: f64) -> bool {
    (min..=max).contains(&x)
}

#[derive(Default, Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
enum Ende {
    #[default]
    A,
    B,
}
#[derive(Default, Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
enum Ebene {
    #[default]
    XZ,
    XY,
}
#[derive(Default, Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
enum Aufbau {
    #[default]
    Offen,
    HolzEin,
    HolzZwei,
    BlechEin,
    BlechAussen,
    BlechInnen,
}
impl Aufbau {
    fn fugen(self) -> usize {
        match self {
            Self::HolzZwei | Self::BlechAussen | Self::BlechInnen => 2,
            _ => 1,
        }
    }
    fn holz(self) -> bool {
        matches!(self, Self::HolzEin | Self::HolzZwei)
    }
    fn text(self) -> &'static str {
        match self {
            Self::Offen => "Offen",
            Self::HolzEin => "Holz und Holz",
            Self::HolzZwei => "Zwei gleiche Holzlaschen",
            Self::BlechEin => "Ein äußeres Stahlblech",
            Self::BlechAussen => "Zwei äußere Stahlbleche",
            Self::BlechInnen => "Eingeschlitztes Mittelblech",
        }
    }
}
#[derive(Default, Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
enum Mittel {
    #[default]
    Offen,
    Bolzen,
    Passbolzen,
    Stabduebel,
    Schraube,
}
impl Mittel {
    fn passung(self) -> bool {
        matches!(self, Self::Stabduebel | Self::Passbolzen)
    }
    fn scheibe(self) -> bool {
        matches!(self, Self::Bolzen | Self::Passbolzen)
    }
    fn text(self) -> &'static str {
        match self {
            Self::Offen => "Offen",
            Self::Bolzen => "Bolzen",
            Self::Passbolzen => "Passbolzen",
            Self::Stabduebel => "Stabdübel",
            Self::Schraube => "Holzschraube",
        }
    }
}
#[derive(Default, Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
enum Zeit {
    #[default]
    Offen,
    Staendig,
    Lang,
    Mittel,
    Kurz,
    Wind,
    SehrKurz,
}
impl Zeit {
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
    fn wert(self, v: [f64; 6]) -> f64 {
        match self {
            Self::Offen => 0.,
            Self::Staendig => v[0],
            Self::Lang => v[1],
            Self::Mittel => v[2],
            Self::Kurz => v[3],
            Self::Wind => v[4],
            Self::SehrKurz => v[5],
        }
    }
}
#[derive(Default, Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct Dauer {
    kled: Zeit,
    quelle: String,
}

#[derive(Default, Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct Holz {
    klasse: String,
    beleg: String,
    rho: f64,
    ft0: f64,
    ft90: f64,
    fc90: f64,
    fv: f64,
    nk: u8,
    /// Projektwerte sind nur bei AT wirksam.
    kmod_at: [f64; 6],
    /// Zusätzlich nachgewiesene größere Querkraft an einer Schnittseite.
    seitenkraft_kn: f64,
    /// Größere Distanz zwischen Gruppen ab 2h wird vorausgesetzt, wenn
    /// kein Abstand eingetragen und die Einzelgruppe bestätigt ist.
    nachbar_mm: Option<f64>,
    mehrere_nachbarn: bool,
    quer_at_kn: Option<f64>,
    querbeleg: String,
}
impl Holz {
    fn beladen(&mut self, gl: bool) {
        (
            self.klasse,
            self.beleg,
            self.rho,
            self.ft0,
            self.ft90,
            self.fc90,
            self.fv,
        ) = if gl {
            (
                "GL24h".into(),
                "EN 14080:2013 · GL24h".into(),
                385.,
                19.2,
                0.5,
                2.5,
                3.5,
            )
        } else {
            (
                "C24".into(),
                "EN 338:2016 · C24".into(),
                350.,
                14.5,
                0.4,
                2.5,
                4.,
            )
        }
    }
    fn pruefen(&self, de: bool) -> R<()> {
        if self.klasse.trim().is_empty()
            || !quelle(&self.beleg)
            || !gueltig(self.rho, 100., 1000.)
            || !gueltig(self.ft0, 1., 110.)
            || !gueltig(self.ft90, 0.01, 10.)
            || !gueltig(self.fc90, 0.1, 50.)
            || !gueltig(self.fv, 0.1, 50.)
            || !(1..=3).contains(&self.nk)
        {
            return Err(
                "Holzklasse, Kennwerte, Nutzungsklasse und Produktbeleg vervollständigen.".into(),
            );
        }
        if !gueltig(self.seitenkraft_kn, 0., 1e8)
            || !quelle(&self.querbeleg)
            || self.nachbar_mm.is_some_and(|x| !gueltig(x, 0., 1e6))
        {
            return Err(
                "Querkräfte an beiden Schnittseiten, Nachbarabstand und Einleitungsbeleg prüfen."
                    .into(),
            );
        }
        if !de
            && (!self.kmod_at.iter().all(|&x| gueltig(x, 0.1, 1.5))
                || self.kmod_at.windows(2).any(|p| p[0] > p[1])
                || self.quer_at_kn.is_some_and(|x| !gueltig(x, 0.001, 1e8)))
        {
            return Err("Österreichische kmod-Werte und gegebenenfalls den belegten Querzugwiderstand des Holzteils ergänzen.".into());
        }
        Ok(())
    }
    fn kmod(&self, d: Zeit, de: bool) -> f64 {
        d.wert(if !de {
            self.kmod_at
        } else if self.nk == 3 {
            [0.5, 0.55, 0.65, 0.7, 0.8, 0.9]
        } else {
            [0.6, 0.7, 0.8, 0.9, 1., 1.1]
        })
    }
}
#[derive(Default, Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct National {
    gamma_v: f64,
    gamma_h: f64,
    max_seil: f64,
    min_stifte: usize,
    min_fugen: usize,
    reihenfaktor: f64,
    /// Absolute Zusatzanforderungen in mm in der Reihenfolge
    /// a1, a2, a3,t, a3,c, a4,t, a4,c.
    abstand_mm: [f64; 6],
    beleg: String,
    abstandsbeleg: String,
    nachweisverfahren: String,
}
#[derive(Default, Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct StiftDaten {
    art: Mittel,
    quelle: String,
    d: f64,
    fu: f64,
    loch_holz_mm: f64,
    loch_stahl_mm: f64,
    scheibe_mm: f64,
    scheibenloch_mm: f64,
    scheibendicke_mm: f64,
    /// Charakteristischer Zugwiderstand eines Verbindungsmittels.
    zug_rk_kn: f64,
    seil: bool,
    bolzen_geeignet: bool,
    schraube: Schraube,
}
#[derive(Default, Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct Schraube {
    kern_mm: f64,
    /// Eindringtiefe und wirksames Gewinde im Hauptholz.
    eindringung_mm: f64,
    gewinde_mm: f64,
    glatter_anteil_mm: f64,
    gleich_d: bool,
    vorgebohrt: bool,
    fuehrung_mm: f64,
    bohrbeleg: String,
    quer_blech_rd_kn: Option<f64>,
    block_axial_rd_kn: Option<f64>,
    blockbeleg: String,
    selbstbohrend: bool,
    my_rk_nmm: f64,
    kopf_mm: f64,
    fhead: f64,
    rho_a: f64,
    kopfabriss_rk_kn: f64,
    /// Zug-Tragfähigkeit des Schafts bzw. Kopfes auf Bemessungsniveau.
    stahl_rd_kn: f64,
    zug: bool,
}
#[derive(Default, Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct Lasche {
    t_mm: f64,
    /// Abstände des projizierten Gruppenumschlags zum Rand der Holzlasche.
    rand_mm: [f64; 4],
    winkel_grad: f64,
    /// Ende der Lasche, zu dem sich der tragende Querschnitt fortsetzt.
    ableitung: Ende,
    holz: Holz,
    schlitz_mm: f64,
    beleg: String,
}
#[derive(Default, Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct Reihe {
    u_mm: f64,
    v_mm: f64,
    anzahl: usize,
    a1_mm: f64,
}
#[derive(Default, Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct Hand {
    name: String,
    beleg: String,
    kled: Zeit,
    /// Bereits auf den Schwerpunkt bezogene Bemessungswerte.
    fu_kn: f64,
    fv_kn: f64,
    m_knm: f64,
    zug_kn: f64,
}
#[derive(Default, Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Eingabe {
    bauteil: String,
    ende: Ende,
    ebene: Ebene,
    ueberstand_mm: f64,
    land: String,
    region: String,
    regelwerk: String,
    geltung: String,
    at: Option<National>,
    aufbau: Aufbau,
    haupt: Holz,
    lasche: Lasche,
    stift: StiftDaten,
    reihen: Vec<Reihe>,
    manuell: bool,
    dauer: BTreeMap<String, Dauer>,
    saetze: Vec<Hand>,
    randbedingungen: bool,
    lastpfad: String,
    bestaetigt: String,
}

impl Eingabe {
    fn neu(s: &System, id: &str) -> Self {
        let mut v = Self {
            bauteil: id.into(),
            ..Default::default()
        };
        if let Some(n) = &s.norm {
            v.setze_land(&n.country, &n.region);
            v.abgleichen(&n.aktionen)
        }
        v
    }
    fn setze_land(&mut self, land: &str, region: &str) {
        self.land = land.into();
        self.region = region.into();
        self.regelwerk = if land == "DE" { DE } else { AT }.into();
        self.at = (land == "AT").then(National::default);
        self.geltung.clear();
        self.dauer.clear();
        for satz in &mut self.saetze {
            satz.kled = Zeit::Offen;
            satz.beleg.clear();
        }
        self.haupt.kmod_at = [0.; 6];
        self.lasche.holz.kmod_at = [0.; 6];
        self.haupt.quer_at_kn = None;
        self.lasche.holz.quer_at_kn = None;
        self.stift.schraube.quer_blech_rd_kn = None;
        self.stift.schraube.block_axial_rd_kn = None;
        self.stift.schraube.blockbeleg.clear();
        self.randbedingungen = false;
        self.bestaetigt.clear();
    }
    fn abgleichen(&mut self, a: &BTreeMap<String, Aktion>) {
        self.dauer
            .retain(|k, _| a.get(k).is_some_and(|x| matches!(x.art, Art::G | Art::Q)));
        for (k, x) in a {
            if x.art == Art::G {
                self.dauer.insert(
                    k.clone(),
                    Dauer {
                        kled: Zeit::Staendig,
                        quelle: format!("G · {}", x.kategorie),
                    },
                );
            } else if x.art == Art::Q {
                let d = self.dauer.entry(k.clone()).or_default();
                if d.kled == Zeit::Staendig {
                    *d = Dauer::default()
                }
            }
        }
    }
    fn schluessel(&self, run: &str, id: &str) -> String {
        let mut v = self.clone();
        v.bestaetigt.clear();
        hash(&("ec5-anschluss-1", run, id, v))
    }
    fn de(&self) -> bool {
        self.land == "DE"
    }
    fn gamma_h(&self) -> f64 {
        self.at.as_ref().map_or(1.3, |p| p.gamma_h)
    }
    fn gamma_v(&self) -> f64 {
        self.at.as_ref().map_or(1.3, |p| p.gamma_v)
    }
    fn kmod(&self, d: Zeit) -> f64 {
        let haupt = self.haupt.kmod(d, self.de());
        if self.aufbau.holz() {
            (haupt * self.lasche.holz.kmod(d, self.de())).sqrt()
        } else {
            haupt
        }
    }
    fn pruefen(&self, t: &Körper, s: &System) -> R<(Bild, Stift)> {
        if t.id != self.bauteil
            || t.rolle != Rolle::Tragend
            || t.flaeche
            || t.bogen.is_some()
            || t.stahlprofil.is_some()
            || t.kaltprofil.is_some()
            || t.beton_gurt.is_some()
            || t.verhalten.is_some()
            || !t.loecher.is_empty()
            || !gueltig(t.b, 0.01, 5.)
            || !gueltig(t.h, 0.01, 5.)
        {
            return Err(
                "Einen geraden, tragenden Holzstab mit vollem Rechteckquerschnitt wählen.".into(),
            );
        }
        if !matches!(self.land.as_str(), "AT" | "DE")
            || self.regelwerk != if self.de() { DE } else { AT }
            || !quelle(&self.region)
            || !quelle(&self.geltung)
        {
            return Err("Land, Bundesland und projektbezogene Geltung des EC5 der ersten Generation angeben.".into());
        }
        if let Some(n) = &s.norm {
            if n.generation != 1 || n.country != self.land || n.region != self.region {
                return Err(
                    "Region oder Generation stimmen nicht mit den Einwirkungen überein.".into(),
                );
            }
        }
        if self.de() {
            if self.at.is_some() {
                return Err("Die Regeln beider Länder dürfen nicht kombiniert werden.".into());
            }
        } else {
            let p = self
                .at
                .as_ref()
                .ok_or("Österreichische Projektwerte angeben.")?;
            if !quelle(&p.beleg)
                || !quelle(&p.abstandsbeleg)
                || !quelle(&p.nachweisverfahren)
                || !gueltig(p.gamma_h, 1., 3.)
                || !gueltig(p.gamma_v, 1., 3.)
                || !gueltig(p.max_seil, 0., 1.)
                || !gueltig(p.reihenfaktor, 0.05, 1.)
                || !(1..=256).contains(&p.min_stifte)
                || !(1..=512).contains(&p.min_fugen)
                || !p.abstand_mm.iter().all(|&x| gueltig(x, 0., 10000.))
            {
                return Err("Österreichische Beiwerte, Anzahl, Abstände und Verfahren mit Fundstellen prüfen.".into());
            }
        }
        if self.aufbau == Aufbau::Offen
            || !quelle(&self.lasche.beleg)
            || !gueltig(self.lasche.t_mm, 0.1, 5000.)
        {
            return Err(
                "Verbindungstyp, Dicke und Beleg für die Lasche oder das Stahlblech angeben."
                    .into(),
            );
        }
        self.haupt.pruefen(self.de())?;
        if self.aufbau.holz() {
            self.lasche.holz.pruefen(self.de())?;
        }
        let bild = Bild::aus(self, t)?;
        let stift = Stift::aus(self, &bild)?;
        if self.manuell {
            if !(1..=512).contains(&self.saetze.len()) {
                return Err(
                    "Mindestens einen und höchstens 512 gleichzeitige Bemessungssätze eingeben."
                        .into(),
                );
            }
            let mut ids = BTreeSet::new();
            for f in &self.saetze {
                if f.name.trim().is_empty()
                    || !ids.insert(f.name.trim())
                    || !quelle(&f.beleg)
                    || f.kled == Zeit::Offen
                    || ![f.fu_kn, f.fv_kn, f.m_knm]
                        .iter()
                        .all(|x| gueltig(*x, -1e8, 1e8))
                    || !gueltig(f.zug_kn, 0., 1e8)
                {
                    return Err("Jeder manuelle STR-Satz braucht eindeutige Bezeichnung, Herkunft, Dauerklasse und gültige Werte.".into());
                }
                if f.zug_kn > 0. && (!self.stift.schraube.zug || self.stift.art != Mittel::Schraube)
                {
                    return Err(
                        "Axialzug nur bei einer auf Zug nachgewiesenen Schraubengruppe ansetzen."
                            .into(),
                    );
                }
            }
        } else {
            let n = s
                .norm
                .as_ref()
                .ok_or("Unter Lasten die Einwirkungskombinationen nach EN 1990 einrichten.")?;
            if s.iteration.is_some() {
                return Err(
                    "Für den automatischen Anschlussnachweis einen linearen FEM-Lauf wählen."
                        .into(),
                );
            }
            let mut gruppen = BTreeMap::new();
            for (name, a) in &n.aktionen {
                if a.art == Art::Ad {
                    continue;
                }
                let d = self
                    .dauer
                    .get(name)
                    .ok_or_else(|| format!("{name} · Dauerklasse fehlt."))?;
                if !quelle(&d.quelle)
                    || d.kled == Zeit::Offen
                    || (d.kled == Zeit::Staendig) != (a.art == Art::G)
                {
                    return Err(format!("{name} · Dauerklasse und Herleitung prüfen."));
                }
                if !a.gruppe.trim().is_empty()
                    && gruppen
                        .insert(a.gruppe.trim(), d.kled)
                        .is_some_and(|alt| alt != d.kled)
                {
                    return Err(format!(
                        "Dauer der Einwirkungsgruppe {} vereinheitlichen.",
                        a.gruppe
                    ));
                }
            }
            if self.dauer.keys().any(|k| {
                n.aktionen
                    .get(k)
                    .is_none_or(|a| !matches!(a.art, Art::G | Art::Q))
            }) {
                return Err("Dauerklassen mit den aktuellen Grundlasten abgleichen.".into());
            }
        }
        if !quelle(&self.lastpfad) || !self.randbedingungen {
            return Err(
                "Lastpfad, Achsen, Montage und Anwendbarkeit des Gruppenmodells bestätigen.".into(),
            );
        }
        Ok((bild, stift))
    }
}
pub fn ausgabe(liste: &Liste, s: &System, run: &str, m: &Netz, l: &Lauf) -> Value {
    let mut zuordnung = BTreeMap::new();
    for v in liste.values() {
        *zuordnung
            .entry((&v.bauteil, v.ende == Ende::A))
            .or_insert(0_u32) += 1;
    }
    let joints = liste
        .iter()
        .map(|(id, v)| {
            let r = s
                .teile
                .iter()
                .find(|t| t.id == v.bauteil)
                .ok_or_else(|| "Holzstab fehlt.".to_string())
                .and_then(|t| rechnen(id, v, t, run, s, Some((m, l))));
            match r {
                Ok(mut result) => {
                    if zuordnung[&(&v.bauteil,v.ende==Ende::A)]>1{
                        result.offen.insert("Mehrere Anschlüsse am selben Stabende. Automatisch wird die volle Endlast je Anschluss angesetzt. Aufteilung und Gruppenabstände klären.".into());
                    }
                    json!({"jointId":id,"memberId":v.bauteil,"input":v,"result":result})
                },
                Err(err) => json!({"jointId":id,"memberId":v.bauteil,"input":v,"blocked":err}),
            }
        })
        .collect::<Vec<_>>();
    json!({"schema":"kionov.timber-joint-design/1","run":run,"designApproved":false,"joints":joints,"scope":UMFANG,
        "units":{"geometry":"mm","strength":"N/mm²","force":"kN","moment":"kNm","yieldMoment":"Nmm","density":"kg/m³"},
        "axes":"u vom Hirnholzende ins Bauteil, v entlang der positiven Querachse, w = u × v. Last wirkt auf das Hauptholz."})
}

impl Eingabe {
    pub(crate) fn stabkennung(&self) -> &str {
        &self.bauteil
    }

    pub(crate) fn detail3d(&self, t: &Körper) -> R<crate::raum::metall::Bauteile> {
        use crate::raum::metall::{Bauteile, Platte, Rahmen};
        let ende = self.ende == Ende::B;
        let r = Rahmen::stab(t, ende)?;
        let b = gruppe::Bild::aus(self, t)?;
        let u = if ende { r.u.map(|v| -v) } else { r.u };
        let v = if self.ebene == Ebene::XY { r.v } else { r.n };
        let ort = Rahmen {
            o: r.o,
            u,
            v,
            n: crate::system::kreuz(u, v),
        }
        .ab([-b.achse_mm[0], -b.achse_mm[1], 0.]);
        let mut bild = Bauteile::default();
        if self.stift.d <= 0. || self.aufbau == Aufbau::Offen {
            return Err("Verbindungsmittel und Aufbau wählen".into());
        }
        let h = b.breite_mm * 0.5;
        let d = if self.aufbau == Aufbau::BlechInnen {
            0.
        } else {
            self.lasche.t_mm
        };
        let a = if self.aufbau.fugen() == 2 { -h - d } else { -h };
        if self.aufbau.fugen() == 1 {
            bild.hinweise.push("Einseitige Lasche in Richtung +w dargestellt. Einbaurichtung in der Werkplanung festlegen.".into())
        }
        for (i, &[x, y]) in b.haupt.punkte_mm.iter().enumerate() {
            bild.stifte.push((
                format!(
                    "{} {} · {} · Achse im Anschluss",
                    self.stift.art.text(),
                    i + 1,
                    self.aufbau.text()
                ),
                ort.ort([x, y, a]),
                ort.ort([x, y, h + d]),
                self.stift.d,
            ));
        }
        if let Some(q) = b.lasche {
            // Inverse der Projektion in gruppe::Bild. Die erste gemeinsame Achse
            // reicht für den Rückschluss auf die Lage der Lasche.
            let (s, c) = q.grad.to_radians().sin_cos();
            let [x, y] = b.haupt.punkte_mm[0];
            let u = std::array::from_fn(|i| c * ort.u[i] + s * ort.v[i]);
            let v = std::array::from_fn(|i| c * ort.v[i] - s * ort.u[i]);
            let r = Rahmen {
                o: ort.ort([x, y, 0.]),
                u,
                v,
                n: ort.n,
            };
            for seite in 0..b.fugen {
                let z = (h + d / 2.) * if seite == 0 { 1. } else { -1. };
                let [a, b] = q.punkte_mm[0];
                let rahmen = r.ab([q.l_mm * 0.5 - a, q.h_mm * 0.5 - b, z]);
                let bohrungen = if self.stift.loch_holz_mm > 0. {
                    q.punkte_mm
                        .iter()
                        .map(|&[u, v]| [u - q.l_mm / 2., v - q.h_mm / 2., self.stift.loch_holz_mm])
                        .collect()
                } else {
                    Vec::new()
                };
                bild.platten.push(Platte {
                    name: "Holzlasche".into(),
                    rahmen,
                    mass: [q.l_mm, q.h_mm, d],
                    bohrungen,
                    farbe: [219, 169, 102],
                });
            }
        }
        Ok(bild)
    }
}
