//! EC3 der ersten Generation. Profil und FEM bleiben identisch. Jede Prüfung
//! ist an Stab, Modelllauf, Ländereingabe und bestätigte Annahmen gebunden.
mod eingabe;
mod gebrauch;
mod profil;
mod querschnitt;
mod stabilitaet;
#[cfg(test)]
pub(crate) mod tests;

use crate::{
    bilanz::Rolle,
    fem::{norm, Lauf, Netz},
    stabschnitt,
    system::{hash, minus, Körper, System, R},
};
pub use eingabe::{profil_ui, Sicht};
use gebrauch::{Gebrauch, Grenze};
pub use profil::Profil;
pub(crate) use profil::Umriss;
use profil::{Form, Werte};
pub use querschnitt::Brandprofil;
use querschnitt::{Druckteile, Schnitt};
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use stabilitaet::{Kippen, Tragstab};
use std::collections::{BTreeMap, BTreeSet};

pub type Liste = BTreeMap<String, Eingabe>;
const E: f64 = 210_000.;
const KRAFT_EPS: f64 = 1e-7;
const GZG: [&str; 3] = ["SLS_CHAR", "SLS_FREQ", "SLS_QP"];

fn gueltig(x: f64, min: f64, max: f64) -> bool {
    x.is_finite() && (min..=max).contains(&x)
}
fn belegt(text: &str) -> bool {
    let v = text.trim();
    v.chars().count() >= 5 && v.len() <= 4096 && v.chars().any(|c| c.is_alphabetic())
}

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Eingabe {
    land: String,
    region: String,
    norm: String,
    anwendung: String,
    quelle: String,
    national: NationaleWerte,
    stahl: Stahl,
    knicklaenge_m: [f64; 3],
    stabilitaet: String,
    kippen: Kippen,
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    je_fall: BTreeMap<String, Kippen>,
    gzg: [Grenze; 3],
    gzg_beleg: String,
    ungeschwaecht: bool,
    ausgesteift: bool,
    regeln: bool,
    manuell: bool,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    schnitte: Vec<Handwert>,
    bestaetigt: String,
}
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct NationaleWerte {
    de_2015: bool,
    gamma_m0: f64,
    gamma_m1: f64,
    // Die Programmeingabe ist auf ungeschwächte Querschnitte begrenzt.
    // Eine Nettoquerschnittsprüfung nach 6.2.3(2)b ist nicht eingeschlossen.
    eta_schub: f64,
}
impl NationaleWerte {
    fn din() -> Self {
        Self {
            de_2015: true,
            gamma_m0: 1.,
            gamma_m1: 1.1,
            eta_schub: 1.2,
        }
    }
}
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct Stahl {
    sorte: String,
    nenn: u16,
    fy_mpa: f64,
    fu_mpa: f64,
    abgedeckt_bis_mm: f64,
    produkt: String,
}
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct Handwert {
    fall: String,
    station_m: f64,
    werte: [f64; 6],
}

#[derive(Serialize)]
struct Ergebnis {
    stand: String,
    geometrie: Werte,
    brandprofil: Brandprofil,
    g_mpa: f64,
    druckteile: Druckteile,
    tragfaehigkeit: Vec<Tragfaehigkeit>,
    gebrauch: Vec<Gebrauch>,
    offen: Vec<String>,
    bewertung: String,
}
#[derive(Serialize)]
struct Tragfaehigkeit {
    fall: String,
    schnitt: Schnitt,
    stab: Option<Tragstab>,
    ausnutzung: f64,
    offen: Vec<String>,
}
struct Modell<'a> {
    profil: &'a Profil,
    q: Werte,
    laenge: f64,
    g: f64,
    druckteile: Druckteile,
}

impl Eingabe {
    pub(crate) fn entwurfskopie(&self) -> Option<Self> {
        if self.manuell {
            return None;
        }
        let mut v = self.clone();
        v.bestaetigt.clear();
        v.stabilitaet.clear();
        v.je_fall.clear();
        v.schnitte.clear();
        v.ungeschwaecht = false;
        v.ausgesteift = false;
        v.regeln = false;
        Some(v)
    }
    /// Übernimmt Werkstoff und Geometrie aus der bestätigten Stabbemessung.
    pub(crate) fn blechwerte(
        &self,
        s: &System,
        t: &Körper,
        run: &str,
    ) -> R<crate::blech::Grundlagen> {
        let m = self.modell(s, t)?;
        if self.manuell || self.bestaetigt != self.schluessel(run, &t.id) {
            return Err("Für den Blechträger den Stahlstab mit den tatsächlichen STR-Kombinationen bestätigen.".into());
        }
        if !m.profil.form.i() {
            return Err(
                "Für den Blechträger ein gewalztes oder geschweißtes I/H-Profil wählen.".into(),
            );
        }
        Ok(crate::blech::Grundlagen {
            land: self.land.clone(),
            region: self.region.clone(),
            norm: self.norm.clone(),
            stand: self.bestaetigt.clone(),
            stahl: self.stahl.sorte.clone(),
            nenn: self.stahl.nenn,
            fy: self.stahl.fy_mpa,
            fu: self.stahl.fu_mpa,
            bis_mm: self.stahl.abgedeckt_bis_mm,
            gamma0: self.national.gamma_m0,
            gamma1: self.national.gamma_m1,
            eta: self.national.eta_schub,
            laenge_m: m.laenge,
            geschweisst: m.profil.form == Form::Geschweisst,
            profil: m.profil.brandwerte(t.b, t.h, self.stahl.fy_mpa)?,
        })
    }
    fn schluessel(&self, run: &str, stab: &str) -> String {
        let mut v = self.clone();
        v.bestaetigt.clear();
        hash(&("EC3/Stab/1", run, stab, v))
    }
    fn modell<'a>(&self, s: &System, t: &'a Körper) -> R<Modell<'a>> {
        if t.rolle != Rolle::Tragend || t.flaeche || t.bogen.is_some() || t.verhalten.is_some() {
            return Err("Für die Stabbemessung eine gerade, tragende Achse mit konstantem Querschnitt und linearer Wirkung wählen.".into());
        }
        let [a, b] = t.punkte.ok_or("Stabachse fehlt.")?;
        let laenge = norm(minus(b, a));
        if !gueltig(laenge, 0.01, 1000.) {
            return Err("Stablänge prüfen.".into());
        }
        let profil = t.stahlprofil.as_ref().ok_or(
            "Unter Bauteile ein Stahlprofil mit der tatsächlichen Querschnittsform wählen.",
        )?;
        let q = profil.werte(t.b, t.h)?;
        if q.iy_mm4 + 1e-6 < q.iz_mm4 {
            return Err("Die starke Achse muss y sein. Breite und Höhe sowie die tatsächliche Lastebene prüfen.".into());
        }
        let [_, _, _, _, g_kn_m2] = t.stabwerte()?;
        let g = g_kn_m2 * 1e-3;
        if !gueltig(t.e_gpa, 209.999, 210.001)
            || !gueltig(t.nu.unwrap_or_default(), 0.29999, 0.30001)
            || !gueltig(g, 80760., 81010.)
        {
            return Err("Für diesen Ansatz in Bauteile E = 210 GPa, ν = 0,3 und G aus E und ν oder 81 GPa ansetzen.".into());
        }
        if !matches!(self.land.as_str(), "DE" | "AT")
            || self.region.trim().chars().count() < 3
            || self.region.len() > 200
            || !belegt(&self.norm)
            || !belegt(&self.anwendung)
            || !belegt(&self.quelle)
        {
            return Err("Land, Bundesland, geltende EC3-Ausgaben, Anwendung und Quelle der nationalen Parameter ergänzen.".into());
        }
        if let Some(b) = &s.norm {
            if b.country != self.land || b.region.trim() != self.region.trim() || b.generation != 1
            {
                return Err(
                    "Land, Bundesland oder Normgeneration weichen vom Einwirkungsmodell ab.".into(),
                );
            }
        }
        let n = &self.national;
        let edition = self
            .norm
            .to_uppercase()
            .replace(char::is_whitespace, "")
            .replace(['‑', '–'], "-");
        let basis_ok = if self.land == "DE" {
            edition.contains("DINEN1993-1-1:2010-12")
                && edition.contains("A1:2014-07")
                && ["NA:2015-08", "NA:2018-12", "NA:2022-10"]
                    .iter()
                    .any(|na| edition.contains(na))
                && !edition.contains("ÖNORM")
                && (!n.de_2015 || edition.contains("NA:2015-08"))
        } else {
            edition.contains("ÖNORMEN1993-1-1:2014-10-15")
                && edition.contains("ÖNORMB1993-1-1:2017-11-01")
                && !edition.contains("DIN")
        };
        if !basis_ok
            || ["1993-1-1:2022", "1993-1-1:2025", "1993-1-1:2026", "NA:2026"]
                .iter()
                .any(|x| edition.contains(x))
        {
            return Err("Für diesen Rechenweg die nationalen Ausgaben der ersten Generation angeben. Die Ausgabenwahl unter Grundlagen enthält passende Bezeichnungen.".into());
        }
        if n.de_2015 && (self.land != "DE" || *n != NationaleWerte::din()) {
            return Err(
                "Das deutsche Hochbauprofil von 2015 stimmt mit Land oder Werten nicht überein."
                    .into(),
            );
        }
        if !gueltig(n.gamma_m0, 1., 2.)
            || !gueltig(n.gamma_m1, 1., 2.)
            || !gueltig(n.eta_schub, 1., 1.2)
        {
            return Err("Teilsicherheitsbeiwerte und η für das Schubbeulkriterium prüfen.".into());
        }
        if !self.regeln {
            return Err("Die nationale Anwendbarkeit der Knicklinien, des allgemeinen Kippnachweises und von Anhang B prüfen.".into());
        }
        let v = &self.stahl;
        let f = v.fy_mpa;
        if !matches!(v.nenn, 235 | 275 | 355 | 420 | 460)
            || !gueltig(f, 0.65 * v.nenn as f64, v.nenn as f64)
            || !gueltig(v.fu_mpa, 1.1 * f, 1000.)
            || !gueltig(v.abgedeckt_bis_mm, q.dicke_mm, 1000.)
            || v.sorte.trim().len() < 3
            || !belegt(&v.produkt)
        {
            return Err(format!("Stahlsorte, Produktbeleg, Nennklasse, fᵧ und fᵤ einschließlich der maßgebenden Dicke von {:.2} mm prüfen.",q.dicke_mm));
        }
        if !self.ungeschwaecht || !self.ausgesteift || !belegt(&self.stabilitaet) {
            return Err("Ungeschwächten Querschnitt, Aussteifung, globalen Stabilitätsansatz und Lagerung prüfen.".into());
        }
        if self.je_fall.len() > 1024 || self.schnitte.len() > 512 {
            return Err("Zu viele manuelle Zuordnungen oder Schnittsätze.".into());
        }
        if self.manuell
            && (self.schnitte.is_empty()
                || self.schnitte.iter().any(|r| {
                    r.fall.trim().is_empty()
                        || r.fall.len() > 240
                        || !gueltig(r.station_m, 0., laenge + 1e-8)
                        || !r.werte.iter().all(|&x| gueltig(x, -1e9, 1e9))
                }))
        {
            return Err("Manuelle STR-Schnitte jeweils mit Fall, gültiger Station und sechs gleichzeitigen Bemessungsschnittgrößen eingeben.".into());
        }
        if !self.manuell && (s.norm.is_none() || s.iteration.is_some()) {
            return Err("Die automatische Bemessung erfordert lineare, nach EN 1990 klassifizierte Kombinationen im Gesamtmodell.".into());
        }
        if !self.manuell {
            for (i, d) in self.gzg.iter().enumerate() {
                if d.aktiv {
                    d.pruefen().map_err(|e| format!("{} · {e}", GZG[i]))?;
                }
            }
            if self.gzg.iter().any(|d| d.aktiv) && !belegt(&self.gzg_beleg) {
                return Err("Quelle der projektspezifischen Verformungsgrenzen ergänzen.".into());
            }
        }
        let druckteile = Druckteile::ermitteln(profil, &q, self);
        Ok(Modell {
            profil,
            q,
            laenge,
            g,
            druckteile,
        })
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
    let stab = v.modell(s, t)?;
    if v.bestaetigt != stand {
        return Err("Eingaben für diesen Modellstand bestätigen.".into());
    }
    let mut offen = Vec::new();
    if s.norm.as_ref().is_some_and(|a| a.probe) {
        offen.push("Synthetische Eingaben. Nur für den Softwarevergleich.".into());
    }
    if stab.druckteile.klasse4_berechnet && stab.druckteile.rho_steg <= 0.5 {
        offen.push("Für den schlanken Steg den Einfluss des Plattenbeulens auf die globale Steifigkeit nach EN 1993-1-5, 2.2 untersuchen.".into());
    }
    let mut tragfaehigkeit = Vec::new();
    let mut gebrauch = Vec::new();
    let mut gzg_vorhanden = [false; 3];
    if v.manuell {
        // Ein Fall kann mehrere untrennbare Stationen enthalten. Die Stabhülle
        // wird nur über die Stationen derselben Bemessungskombination gebildet.
        let mut faelle = BTreeMap::<String, Vec<stabschnitt::Probe>>::new();
        for r in &v.schnitte {
            faelle
                .entry(r.fall.trim().to_owned())
                .or_default()
                .push(stabschnitt::Probe {
                    x_m: r.station_m,
                    element_index: 0,
                    side: "manuell",
                    values: r.werte,
                });
        }
        for (name, zeilen) in faelle {
            tragfaehigkeit.push(Tragfaehigkeit::pruefen(&stab, v, &name, &zeilen)?);
        }
        offen.push("Manuelle STR-Schnitte decken nur die eingegebenen Stationen ab. Vollständigkeit des Stabverlaufs und Gebrauchstauglichkeit gesondert prüfen.".into());
    } else {
        let (m, l) = fem.ok_or("Unter Netz und Lauf das gesamte Gebäude berechnen.")?;
        if m.iteration.is_some() || !l.faelle.iter().all(|f| f.schritte.is_empty()) {
            return Err(
                "Stabnachweis und System nach Theorie II. Ordnung getrennt behandeln.".into(),
            );
        }
        let erwartet = t.stabwerte()?;
        if m.querschnitte.get(&t.id) != Some(&erwartet)
            || m.material.get(&t.id) != Some(&[t.e_gpa * 1e6, t.nu.unwrap()])
        {
            return Err("Die Steifigkeitswerte im Rechenlauf passen nicht zum Stahlprofil.".into());
        }
        let indices = m
            .staebe
            .iter()
            .enumerate()
            .filter_map(|(i, x)| (x.4 == t.id).then_some(i))
            .collect::<Vec<_>>();
        let schnitte = stabschnitt::auswerten(t, m, l, &indices)?;
        for (i, c) in schnitte.cases.iter().enumerate() {
            let familie = m.familie(i);
            if familie == "ULS_STR" {
                tragfaehigkeit.push(Tragfaehigkeit::pruefen(&stab, v, &c.case, &c.samples)?);
            } else if let Some(j) = GZG.iter().position(|&a| a == familie) {
                gzg_vorhanden[j] = true;
                let wert = Gebrauch::pruefen(&stab, t, m, &l.faelle[i], c, familie, &v.gzg[j])?;
                gebrauch.push(wert);
            }
        }
        if tragfaehigkeit.is_empty() {
            return Err("Für diesen Stab liegt keine klassifizierte STR-Kombination vor.".into());
        }
        for (i, x) in v.gzg.iter().enumerate() {
            if !gzg_vorhanden[i] {
                offen.push(format!("{} · Kombination fehlt.", GZG[i]));
            } else if !x.aktiv {
                offen.push(format!(
                    "{} · Durchbiegung ermittelt, Grenzwerte fehlen.",
                    GZG[i]
                ));
            }
        }
    }
    let namen = tragfaehigkeit
        .iter()
        .map(|z| z.fall.as_str())
        .collect::<BTreeSet<_>>();
    if v.je_fall.keys().any(|k| !namen.contains(k.as_str())) {
        offen.push("Kippdaten für nicht mehr vorhandene Lastfälle prüfen.".into());
    }
    let fehler = tragfaehigkeit.iter().any(|z| z.ausnutzung > 1.)
        || gebrauch
            .iter()
            .any(|z| z.ausnutzung.is_some_and(|a| a > 1.));
    let unvollstaendig = !offen.is_empty() || tragfaehigkeit.iter().any(|z| !z.offen.is_empty());
    let bewertung = if fehler {
        "Mindestens ein Grenzwert ist überschritten"
    } else if unvollstaendig {
        "Auswertung enthält offene Punkte"
    } else {
        "Berechnete Grenzwerte eingehalten"
    }
    .to_owned();
    Ok(Ergebnis {
        stand,
        brandprofil: stab.profil.brandwerte(t.b, t.h, v.stahl.fy_mpa)?,
        geometrie: stab.q,
        g_mpa: stab.g,
        druckteile: stab.druckteile,
        tragfaehigkeit,
        gebrauch,
        offen,
        bewertung,
    })
}

impl Tragfaehigkeit {
    fn pruefen(m: &Modell, v: &Eingabe, name: &str, zeilen: &[stabschnitt::Probe]) -> R<Self> {
        let mut offen = Vec::new();
        let schnitt = Schnitt::pruefen(m, v, zeilen, &mut offen)?;
        let stab = match Tragstab::pruefen(m, v, name, &schnitt, &mut offen) {
            Ok(x) => Some(x),
            Err(e) => {
                offen.push(e);
                None
            }
        };
        let ausnutzung = schnitt
            .obere_grenze
            .max(stab.as_ref().map_or(0., |x| x.ausnutzung));
        if !ausnutzung.is_finite() {
            return Err(format!("{name} · Ergebnis außerhalb des Rechenbereichs."));
        }
        Ok(Self {
            fall: name.into(),
            schnitt,
            stab,
            ausnutzung,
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
    separat: &BTreeSet<&str>,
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
                && (!separat.contains(t.id.as_str()) || liste.contains_key(&t.id))
        })
        .map(|t| t.id.as_str())
        .collect::<BTreeSet<_>>();
    for &id in &ids {
        if !liste.contains_key(id) {
            members.push(json!({"memberId":id,"blocked":"Stahlprofil ist angesetzt, die Bemessungseingaben fehlen."}));
        }
    }
    let blocked = members
        .iter()
        .filter(|z| z.get("blocked").is_some())
        .count();
    json!({
        "schema":"kionov.steel-design/1", "run":run, "members":members, "designApproved":false,
        "coverage":{"profileCount":ids.len(),"entryCount":members.len(),"blockedCount":blocked},
        "method":"EN 1993-1-1 Generation 1 · 5.5, 6.2, 6.3, Anhang B und 7 · elastische Querschnittsspannungen und klassenabhängiger Stabilitätsnachweis · Hochbau",
        "scope":"Doppelt symmetrische, ungeschwächte Stäbe bei Normaltemperatur. Anschlüsse, Krafteinleitungen, Ermüdung, Brand und außergewöhnliche Situationen gesondert untersuchen.",
        "units":{"actions":"N Vy Vz in kN, Mt My Mz in kNm · lokal, Zug positiv","length":"Stationen in m, Verformungen in mm","stress":"MPa"}
    })
}
