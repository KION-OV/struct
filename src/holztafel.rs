//! Aussteifende Holztafelwände mit gesonderter Kraftrückführung aus dem
//! bestätigten Membranmodell und diskretem Lastpfad der Einzeltafeln.
use crate::{
    betonwand::netz::Geometrie,
    bilanz::Rolle,
    fem::{Lauf, Netz},
    norm::{Art, Fall},
    polygon::dot,
    system::{hash, Körper, System, R},
};
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use std::collections::{BTreeMap, BTreeSet};
use std::f64::consts::PI;
mod befestigung;
mod bild;
mod lauf;
mod modell;
mod netz;
#[cfg(test)]
mod pruefung;
mod sicht;
mod widerstand;
pub use sicht::Sicht;
type Fem<'a> = Option<(&'a Netz, &'a Lauf)>;
const DE: &str = "DIN EN 1995-1-1:2010-12 + A2:2014-07 + DIN EN 1995-1-1/NA:2013-08";
const AT: &str = "ÖNORM EN 1995-1-1:2019-06-01 + ÖNORM B 1995-1-1:2023-08-15";
const SCOPE:&str="EC5 9.2.4.2 · Verfahren A, lotrechte Holzrahmenwände mit unmittelbar verankerten, öffnungsfreien Vollhöhenfeldern. Oben steifer Sammler, unten steifer Lastabtrag. Horizontale Kopflast in der Wandebene. Aus der Ebene, Brand, Erdbeben, Ausfall und Ermüdung gesondert beurteilen.";
const IHBV:&str="IHBV · Aussteifungssysteme, III.2.1–8 · Nachgiebigkeiten von Verbindung, Beplankung, Rippen, Zuganker, Schubwinkeln und Schwelle.";
const EPS: f64 = 1e-7;
fn pos(x: f64) -> bool {
    x.is_finite() && x > 0.
}
fn ok(x: f64, min: f64, max: f64) -> bool {
    (min..=max).contains(&x)
}
fn beleg(s: &str) -> bool {
    (5..=2400).contains(&s.trim().len())
}
fn nah(a: f64, b: f64) -> bool {
    (a - b).abs() <= EPS * (1. + a.abs().max(b.abs()))
}

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Eingabe {
    land: String,
    region: String,
    norm: String,
    geltung: String,
    probe: bool,
    dauer: BTreeMap<String, Einwirkung>,
    waende: Vec<Wand>,
}
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
enum Dauer {
    #[default]
    Offen,
    Staendig,
    Lang,
    Mittel,
    Kurz,
    Wind,
    SehrKurz,
}
impl Dauer {
    fn wert(self, v: [f64; 5]) -> f64 {
        match self {
            Self::Offen => 0.,
            Self::Staendig => v[0],
            Self::Lang => v[1],
            Self::Mittel => v[2],
            Self::Kurz => v[3],
            Self::Wind => (v[3] + v[4]) * 0.5,
            Self::SehrKurz => v[4],
        }
    }
}
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct Einwirkung {
    klasse: Dauer,
    beleg: String,
}
#[derive(Clone, Copy, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct Feuchte {
    kmod: [f64; 5],
    kdef: f64,
}
impl Feuchte {
    fn pruefen(self) -> R<()> {
        if self.kmod.iter().any(|&a| !ok(a, 0.01, 2.))
            || self.kmod.windows(2).any(|p| p[0] > p[1])
            || !ok(self.kdef, 0., 10.)
        {
            return Err("kmod in der Reihenfolge ständig bis sehr kurz und kdef des ausgewählten Baustoffs prüfen.".into());
        }
        Ok(())
    }
}
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct National {
    quelle: String,
    verfahren_a: bool,
    holz: Feuchte,
    gamma_h: f64,
    gamma_p: f64,
    gamma_v: f64,
    kcr: f64,
    schiefstellung_n: f64,
    grenze_n: f64,
    scherfaktor: [f64; 2],
    beulgrenze: f64,
}
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct Holz {
    klasse: String,
    bsh: bool,
    douglasie: bool,
    rho_k: f64,
    rho_m: f64,
    e: f64,
    e05: f64,
    e90: f64,
    g: f64,
    fm: f64,
    ft: f64,
    fc: f64,
    fc90: f64,
    fv: f64,
    quelle: String,
}
impl Holz {
    fn c24() -> Self {
        Self {
            klasse: "C24".into(),
            bsh: false,
            douglasie: false,
            rho_k: 350.,
            rho_m: 420.,
            e: 11000.,
            e05: 7400.,
            e90: 370.,
            g: 690.,
            fm: 24.,
            ft: 14.5,
            fc: 21.,
            fc90: 2.5,
            fv: 4.,
            quelle: "EN 338:2016 · Nadelvollholz C24".into(),
        }
    }
}
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct Wand {
    id: String,
    name: String,
    nk: u8,
    at: Option<National>,
    holz: Holz,
    tiefe_mm: f64,
    rahmen_mm: [f64; 2], // Rähm, Schwelle
    netto_rahmen: f64,
    halt_rahmen_mm: [f64; 2],
    boden_rd_mpa: f64,
    kontakt_kopf_mm: f64,
    sammler_rd_kn: f64,
    kopf_rd_kn: f64,
    verformung_n: f64,
    endwert_n: f64,
    lot_n: f64,
    toleranz_prozent: f64,
    lastpfad: String,
    ersatz: String,
    anschluss: String,
    ausfuehrung: String,
    steifer_kopf: bool,
    steifer_fuss: bool,
    gehalten: bool,
    ohne_auftriebsgutschrift: bool,
    tafeln: Vec<Tafel>,
    // Rechtecke der zusätzlichen Aussparungen, in lokalen Wandkoordinaten.
    aussparungen: Vec<[f64; 4]>,
    stand: String,
}
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct Tafel {
    name: String,
    von_m: f64,
    bis_m: f64,
    rand_mm: f64,
    innen_mm: f64,
    mitte_mm: Vec<f64>,
    netto_pfosten: f64,
    /// Einzelzugwiderstand der gesonderten Verankerung jedes Zwischenständers.
    innen_zug_rd_kn: Option<f64>,
    knick_rand_mm: [f64; 2],
    knick_innen_mm: [f64; 2],
    seiten: [Option<Seite>; 2],
    aehnlich: bool,
    durchgehend: bool,
    beleg: String,
    enden: [Ende; 2],
    winkel: Winkel,
    kopf_rd_kn: f64,
}
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct Ende {
    direkt: bool,
    zug_rd_kn: f64,
    druck_rd_kn: f64,
    k_kn_mm: f64,
    kdef: f64,
    beleg: String,
}
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct Winkel {
    anzahl: usize,
    rd_kn: [f64; 2],
    k_kn_mm: f64,
    kdef: f64,
    beleg: String,
}
#[derive(Clone, Copy, Debug, Default, PartialEq, Serialize, Deserialize)]
enum Platte {
    #[default]
    Offen,
    Osb2,
    Osb3,
    Osb4,
    Sperrholz,
}
#[derive(Clone, Copy, Debug, Default, PartialEq, Serialize, Deserialize)]
enum ArtV {
    #[default]
    Offen,
    Drahtnagel,
    Profilnagel,
    Schraube,
}
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct Seite {
    art: Platte,
    bezeichnung: String,
    dicke_mm: f64,
    rho_k: f64,
    rho_m: f64,
    g: f64,
    fv: f64,
    ft_min: f64,
    at: Option<Feuchte>,
    quelle: String,
    vbm: ArtV,
    produkt: String,
    d: f64,
    kopf: f64,
    laenge: f64,
    fu: f64,
    my_rk: f64,
    vorbohren: bool,
    bohrer_mm: f64,
    buendig: bool,
    // Produktmodell für Schrauben oder gesonderten Grenzwert eines Nagels.
    f_rk_kn: f64,
    kser_n_mm: f64,
    s_mm: f64,
    s_mitte_mm: f64,
    kante_mm: f64,
    zusatz: [f64; 4], // zusätzliche Produktgrenzen für s_min, a3,c, a4,c, a_Platte
    v_beleg: String,
}
impl Eingabe {
    fn neu(s: &System) -> Self {
        let mut v = Self::default();
        if let Some(n) = &s.norm {
            v.land = n.country.clone();
            v.region = n.region.clone();
            v.probe = n.probe;
            v.norm = if v.land == "DE" { DE } else { AT }.into();
            for (k, a) in &n.aktionen {
                if a.art != Art::Ad {
                    v.dauer.insert(
                        k.clone(),
                        if a.art == Art::G {
                            Einwirkung {
                                klasse: Dauer::Staendig,
                                beleg: a.quelle.clone(),
                            }
                        } else {
                            Einwirkung::default()
                        },
                    );
                }
            }
        }
        v
    }
    fn pruefen<'a>(&self, s: &'a System, run: &str) -> R<&'a crate::norm::Ansatz> {
        let n = s
            .norm
            .as_ref()
            .ok_or("Zuerst die Einwirkungen klassifizieren.")?;
        if run.is_empty()
            || run != s.bestaetigt
            || s.iteration.is_some()
            || n.generation != 1
            || n.country != self.land
            || n.region != self.region
            || n.probe && !self.probe
            || !matches!(self.land.as_str(), "AT" | "DE")
            || self.norm != if self.land == "DE" { DE } else { AT }
        {
            return Err("Land, Region, erste EC5-Generation, Prüfstatus und bestätigten linearen Rechenstand abgleichen.".into());
        }
        if !beleg(&self.geltung) {
            return Err(
                "Bauaufsichtliche Geltung und maßgebende Ausgabe im Projekt belegen.".into(),
            );
        }
        for (k, a) in n.aktionen.iter().filter(|(_, a)| a.art != Art::Ad) {
            let t = self
                .dauer
                .get(k)
                .ok_or_else(|| format!("{k} · Angabe zur Einwirkungsdauer fehlt."))?;
            if !beleg(&t.beleg)
                || t.klasse == Dauer::Offen
                || (a.art == Art::G) != (t.klasse == Dauer::Staendig)
                || self.land == "AT" && t.klasse == Dauer::Wind
            {
                return Err(format!("{k} · Lasteinwirkungsdauer mit länderspezifischer Quelle eintragen. Das Mittel für Wind steht nur in Deutschland zur Verfügung."));
            }
        }
        if self
            .dauer
            .keys()
            .any(|k| n.aktionen.get(k).is_none_or(|a| a.art == Art::Ad))
        {
            return Err("Veraltete Dauerklassen entfernen.".into());
        }
        Ok(n)
    }
    fn kled(&self, d: &Fall) -> R<Dauer> {
        d.factors
            .iter()
            .filter(|(_, a)| a.abs() > 1e-12)
            .map(|(k, _)| {
                self.dauer
                    .get(k)
                    .map(|p| p.klasse)
                    .ok_or_else(|| format!("{k} · Fehlende Dauer."))
            })
            .try_fold(Dauer::Staendig, |x, y| y.map(|z| x.max(z)))
    }
}
impl Wand {
    fn neu(id: &str, e: &Eingabe) -> Self {
        Self {
            id: id.into(),
            name: id.into(),
            at: (e.land == "AT").then(National::default),
            ohne_auftriebsgutschrift: true,
            ..Default::default()
        }
    }
    fn key(&self, e: &Eingabe, run: &str) -> String {
        let mut w = self.clone();
        w.stand.clear();
        hash(&(
            "EC5-timber-wall-1",
            run,
            &e.land,
            &e.region,
            &e.norm,
            &e.geltung,
            e.probe,
            &e.dauer,
            w,
        ))
    }
    fn national(&self, de: bool) -> R<National> {
        if ![1, 2].contains(&self.nk) {
            return Err(
                "Für trockene, nicht nass eingebaute Holztafeln Nutzungsklasse 1 oder 2 wählen."
                    .into(),
            );
        }
        if de {
            if self.at.is_some() {
                return Err("AT-Parameter passen nicht zum deutschen Modell.".into());
            }
            return Ok(National{
                quelle:"DIN EN 1995-1-1/NA:2013-08 · Tabellen NA.1, NA.2, 6.1.7 und NCI 9.2.4.2 (NA.16–17)".into(),
                verfahren_a:true,holz:Feuchte{kmod:[0.6,0.7,0.8,0.9,1.1],kdef:if self.nk==1{0.6}else{0.8}},
                gamma_h:1.3,gamma_p:1.3,gamma_v:1.3,
                kcr:((if self.holz.bsh{2.5}else{2.})/self.holz.fv).min(1.),
                schiefstellung_n:70.,grenze_n:100.,scherfaktor:[0.33,0.5],beulgrenze:35.,
            });
        }
        let a = self
            .at
            .as_ref()
            .ok_or("Österreichische Projektwerte fehlen.")?;
        if !a.verfahren_a
            || !a.quelle.contains("ÖNORM B 1995-1-1:2023-08-15")
            || !a.quelle.contains("9.2.4")
            || a.quelle.contains("DIN EN")
        {
            return Err("ÖNORM B 1995-1-1:2023-08-15 mit Abschnitten zu 9.2.4, Platten- und Verbindungsregeln belegen und Verfahren A bestätigen.".into());
        }
        a.holz.pruefen()?;
        if [a.gamma_h, a.gamma_p, a.gamma_v]
            .iter()
            .any(|&x| !ok(x, 1., 3.))
            || !ok(a.kcr, 0.05, 1.)
            || !ok(a.schiefstellung_n, 10., 5000.)
            || !ok(a.grenze_n, 10., 5000.)
            || !ok(a.beulgrenze, 1., 100.)
            || a.scherfaktor.iter().any(|&v| !ok(v, 0.01, 1.))
        {
            return Err("Österreichische Sicherheitsbeiwerte, Schubabminderung, Beulgrenze, Imperfektion und Verschiebungsgrenze prüfen.".into());
        }
        Ok(a.clone())
    }
    fn basis<'a>(&self, e: &Eingabe, s: &'a System, run: &str) -> R<&'a Körper> {
        e.pruefen(s, run)?;
        let t = s
            .teile
            .iter()
            .find(|t| t.id == self.id)
            .ok_or("Wand fehlt im aktuellen Tragwerk.")?;
        if !t.flaeche
            || t.gesperrt
            || s.schichtplatten.contains_key(&t.id)
            || t.rolle != Rolle::Tragend
            || t.bogen.is_some()
            || t.stahlprofil.is_some()
            || t.kaltprofil.is_some()
            || t.beton_gurt.is_some()
            || self.name.trim().is_empty()
            || e.waende
                .iter()
                .filter(|w| w.id == self.id || w.name.trim() == self.name.trim())
                .count()
                != 1
        {
            return Err("Eine ebene tragende Wand genau einmal mit eigenem Namen zuordnen.".into());
        }
        let h = &self.holz;
        if h.klasse.trim().is_empty()
            || !beleg(&h.quelle)
            || !ok(h.rho_k, 150., 700.)
            || !ok(h.rho_m, h.rho_k, 900.)
            || !ok(h.e, 1000., 50000.)
            || !ok(h.e05, 500., h.e)
            || !ok(h.e90, 20., h.e)
            || !ok(h.g, 20., h.e)
            || [h.ft, h.fc, h.fm, h.fc90, h.fv]
                .iter()
                .any(|&x| !ok(x, 0.1, 150.))
        {
            return Err("Nadelvollholz oder Brettschichtholz mit Festigkeiten, Rohdichten, E- und G-Modul belegen.".into());
        }
        self.national(e.land == "DE")?;
        if !ok(self.boden_rd_mpa, 0.01, 1000.) || !ok(self.kontakt_kopf_mm, 5., 10000.) {
            return Err("Druckwiderstand des Unterbaus und nachgewiesene wirksame Länge der Lastaufstandsfläche am Wandkopf eintragen.".into());
        }
        if !self.steifer_kopf
            || !self.steifer_fuss
            || !self.gehalten
            || [
                &self.lastpfad,
                &self.ersatz,
                &self.anschluss,
                &self.ausfuehrung,
            ]
            .iter()
            .any(|s| !beleg(s))
        {
            return Err("Steifen Sammler und Unterbau, seitlichen Halt der Gurte, Verbindungen und Ersatzmodell belegen.".into());
        }
        if !ok(self.tiefe_mm, 40., 1000. * t.b + EPS)
            || self.rahmen_mm.iter().any(|&x| !ok(x, 25., 1200.))
            || !ok(self.netto_rahmen, 0.1, 1.)
            || self.halt_rahmen_mm.iter().any(|&v| !ok(v, 10., 80000.))
            || [self.sammler_rd_kn, self.kopf_rd_kn]
                .iter()
                .any(|&f| !ok(f, 0.001, 1e6))
            || [self.verformung_n, self.endwert_n, self.lot_n]
                .iter()
                .any(|&n| !ok(n, 10., 10000.))
            || !ok(self.toleranz_prozent, 0.01, 100.)
        {
            return Err("Querschnitt, wirksamer Nettoanteil, Knicklängen, Lastübergänge und projektbezogene Verformungsgrenzen vollständig eintragen.".into());
        }
        Ok(t)
    }
}
impl Eingabe {
    pub(crate) fn ids(&self) -> impl Iterator<Item = &str> {
        self.waende.iter().map(|w| w.id.as_str())
    }
}
pub fn ausgabe(e: &Eingabe, s: &System, run: &str, m: &Netz, l: &Lauf) -> Value {
    let rows = e
        .waende
        .iter()
        .map(|w| {
            let mut v = w.rechnen(e, s, run, Some((m, l))).unwrap_or_else(
                |x| json!({"blocked":x,"criteriaMet":false,"designApproved":false}),
            );
            v["memberId"] = json!(w.id);
            v["section"] = json!(w.name);
            v
        })
        .collect::<Vec<_>>();
    json!({"schema":"kionov.timber-wall/1","revision":s.revision,"run":run,"input":e,"walls":rows,"designApproved":false,
       "convention":"x = global Z × Schalennormale, z = global Z. Zug positiv. H > 0 zieht am linken Rand. Beplankung in Reihenfolge −n, +n.",
       "scope":SCOPE,"method":IHBV,"units":"Wandkoordinaten in m, Querschnitte und Ständerorte in mm, kN, kNm, N/mm², kg/m³, Kser je Befestiger in N/mm, Anker und Wände in kN/mm."})
}
