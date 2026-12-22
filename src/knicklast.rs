//! Lineare Verzweigungsanalyse für den gekoppelten FEM-Lauf.
//! Eigenwerte skalieren genau ein unverändertes Lastbild. Das Ergebnis
//! ist keine Traglast und ersetzt weder Imperfektionen noch Bauteilnachweise.
mod eigen;
mod geometrie;
mod sicht;
#[cfg(test)]
mod tests;

use crate::{
    fem::{norm, Fall, Lauf, Netz, Punkt},
    system::{hash, minus, System, R},
};
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
pub use sicht::Sicht;
use std::sync::atomic::{AtomicBool, Ordering};

const METHODE: &str =
    "Lineare Verzweigungsanalyse · K φ = α G φ · G = −Kσ · proportionaler Lastpfad";
const BEZUG: &str = "EN 1993-1-1 der ersten Generation · 5.2.1(3), Gleichung (5.1) · elastische Tragwerksberechnung";
const GRENZEN: &str = "Ideales elastisches System mit konservativen, richtungsfesten Lasten. Stäbe mit Biegung aus Normalkraft und Schalen mit Membrankräften. Keine Wölbkrafttorsion, kein Biegedrillknicken aus Biegemomenten, keine Folgelasten, Imperfektionen, Plastifizierung oder Traglast. Lokale Eigenformen und Netzkonvergenz gesondert beurteilen.";
const NORMIERUNG: &str = "Maximale Länge des Verschiebungsvektors an allen Knoten und 33 äquidistanten Stationen je Stab gleich 1. Größte Komponente am Maximum positiv. Rotation und Neigung je Meter. Keine realen Verschiebungen.";
const STAB: &str = "Lokale y- und z-Richtung. Kubische Hermite-Interpolation aus Knotenwegen und angegebenen Endneigungen. Zusätzlich L·cᵢ mal zweimal integriertes Pᵢ₊₂(2t−1) mit unteren Grenzen 0, t = x/L, i ab 0.";
const SCHALEN: &str = "Zug positiv. Je Schale [Nx, Ny, Nxy] in kN/m. Ein Punkt je Dreieck, am Rechteck ξ und η jeweils ±1/√3, η läuft innen. Stabnormalkraft [NA, NB] in kN. Armkraft am Ende global in kN.";

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct Eingabe {
    fall: String,
    formen: usize,
    innen: usize,
    vergleich: bool,
    norm: Ausgabe,
    geltung: String,
    grenze: f64,
    fundstelle: String,
    netzpruefung: String,
    bestaetigung: String,
}
impl Default for Eingabe {
    fn default() -> Self {
        Self {
            fall: String::new(),
            formen: 3,
            innen: 4,
            vergleich: false,
            norm: Ausgabe::Offen,
            geltung: String::new(),
            grenze: 10.,
            fundstelle: String::new(),
            netzpruefung: String::new(),
            bestaetigung: String::new(),
        }
    }
}
#[derive(Clone, Copy, Debug, Default, PartialEq, Serialize, Deserialize)]
enum Ausgabe {
    #[default]
    Offen,
    DE2015,
    DE2018,
    DE2022,
    AT2017,
}
impl Ausgabe {
    fn text(self) -> &'static str {
        match self {
            Self::Offen => "Ausgabe wählen",
            Self::DE2015 => "DIN EN 1993-1-1:2010-12 + A1:2014-07 + NA:2015-08",
            Self::DE2018 => "DIN EN 1993-1-1:2010-12 + A1:2014-07 + NA:2018-12",
            Self::DE2022 => "DIN EN 1993-1-1:2010-12 + A1:2014-07 + NA:2022-10",
            Self::AT2017 => "ÖNORM EN 1993-1-1:2014-10-15 + ÖNORM B 1993-1-1:2017-11-01",
        }
    }
    fn land(self) -> &'static str {
        match self {
            Self::Offen => "",
            Self::AT2017 => "AT",
            _ => "DE",
        }
    }
}
#[derive(Serialize)]
struct Ergebnis {
    gleichungen: usize,
    dimension: usize,
    pivot: f64,
    rangbeitraege: usize,
    verfahren: &'static str,
    teilraum: usize,
    anwendungen: usize,
    vorwaerts: Schranke,
    rueckwaerts: Schranke,
    positiv: Vec<Form>,
    negativ: Vec<Form>,
    hinweise: Vec<String>,
    bezugszustand: geometrie::Zustand,
}
#[derive(Serialize)]
struct Schranke {
    faktor: Option<f64>,
    innen: Option<f64>,
    pivot: Option<f64>,
    hinweis: String,
}
#[derive(Serialize)]
pub(crate) struct Form {
    pub(crate) faktor: f64,
    pub(crate) rest: f64,
    /// Anteile α φᵀGᵢφ / (φᵀKφ) für Stäbe, Schalen und Versatzarme.
    arbeit: [f64; 3],
    spitze: Spitze,
    pub(crate) u: Vec<Punkt>,
    pub(crate) drehung: Vec<Punkt>,
    biegung: Vec<[geometrie::Bogen; 2]>,
}
impl Form {
    pub(crate) fn stabweg(&self, m: &Netz, i: usize, t: f64) -> Punkt {
        geometrie::stabweg(m, self, i, t)
    }
}
#[derive(Serialize)]
enum Spitze {
    Knoten(usize),
    Stab { element: usize, t: f64 },
}

fn weiter(stop: &AtomicBool) -> R<()> {
    if stop.load(Ordering::Relaxed) {
        Err("Eigenwertanalyse abgebrochen.".into())
    } else {
        Ok(())
    }
}

impl Eingabe {
    fn index(&self, m: &Netz, l: &Lauf) -> R<usize> {
        if self.fall.trim().is_empty() {
            return Err("Einen gerechneten Lastfall oder eine Kombination auswählen.".into());
        }
        if !(1..=8).contains(&self.formen) || self.innen > 6 {
            return Err(
                "Je Richtung 1 bis 8 Eigenformen und 0 bis 6 innere Stabformen wählen.".into(),
            );
        }
        if m.faelle.len() != l.faelle.len()
            || m.faelle.iter().filter(|x| **x == self.fall).count() != 1
        {
            return Err(
                "Der Bezugsfall fehlt, ist doppelt oder der FEM-Lauf ist unvollständig.".into(),
            );
        }
        m.faelle
            .iter()
            .position(|v| *v == self.fall)
            .ok_or("Bezugsfall fehlt.".into())
    }
    fn stand(&self, run: &str) -> String {
        let mut v = self.clone();
        v.bestaetigung.clear();
        hash(&("Knicklast/1", run, v))
    }
    fn bezugsdaten(&self, s: &System, run: &str, m: &Netz) -> R<()> {
        let n = s
            .norm
            .as_ref()
            .ok_or("Das Einwirkungsmodell für den Normvergleich fehlt.")?;
        if run.trim().is_empty()
            || s.bestaetigt != run
            || n.generation != 1
            || n.probe
            || self.norm == Ausgabe::Offen
            || n.country != self.norm.land()
        {
            return Err(
                "Ausgabe, Land und bestätigtes Einwirkungsmodell der ersten Generation prüfen."
                    .into(),
            );
        }
        let aktuell = n.bilden(s)?;
        if m.regelstand != hash(&(n, &aktuell, &s.kombinationen)) {
            return Err(
                "Normansatz und Kombinationen des Gebäudelaufs sind nicht mehr aktuell.".into(),
            );
        }
        let soll = aktuell
            .iter()
            .find(|x| x.case == self.fall && x.kind == "ULS_STR")
            .ok_or("Für den elastischen Vergleich eine reguläre GZT-Kombination STR auswählen.")?;
        if !m.design.iter().any(|a| {
            a.case == soll.case
                && a.kind == soll.kind
                && a.leading == soll.leading
                && a.factors == soll.factors
        }) {
            return Err("Faktoren oder Leiteinwirkung der Kombination stimmen nicht mit der aktuellen Bemessung überein.".into());
        }
        if !self.grenze.is_finite() || self.grenze < 10. {
            return Err(
                "Der Vergleich setzt für die elastische Berechnung mindestens 10 voraus.".into(),
            );
        }
        for (text, feld) in [
            (&self.geltung, "Geltungsgrundlage"),
            (&self.fundstelle, "Fundstelle des Grenzwertes"),
            (
                &self.netzpruefung,
                "Prüfung der Netzkonvergenz und Eigenform",
            ),
        ] {
            if text.trim().chars().count() < 5
                || !text.chars().any(|c| c.is_alphabetic())
                || text.len() > 4096
            {
                return Err(format!("{feld} projektbezogen ergänzen."));
            }
        }
        Ok(())
    }
    fn einordnung(&self, s: &System, run: &str, m: &Netz, r: &Ergebnis) -> R<&'static str> {
        if !self.vergleich {
            return Err("Physikalische Eigenanalyse ohne angeforderten Normvergleich.".into());
        }
        self.bezugsdaten(s, run, m)?;
        if self.bestaetigung != self.stand(run) {
            return Err("Grundlagen, elastisches Modell und Netzkonvergenz für den aktuellen Stand bestätigen.".into());
        }
        if r.pivot < 1e-7 {
            return Err("Kondition des elastischen Systems prüfen.".into());
        }
        let (Some(a), Some(b)) = (r.vorwaerts.faktor, r.vorwaerts.innen) else {
            return Err("Kein abgesicherter positiver Lastfaktor für diese Kombination.".into());
        };
        if b >= self.grenze {
            Ok("Vergleichswert im diskreten Modell erreicht. Die Anwendbarkeit von Theorie I. Ordnung und alle übrigen Nachweise bleiben zu prüfen.")
        } else if a < self.grenze {
            Ok("Vergleichswert unterschritten. Einfluss der Verformungen im Tragwerksmodell untersuchen.")
        } else {
            Err(
                "Vergleichswert liegt im numerischen Intervall des ersten Faktors. Ergebnis offen."
                    .into(),
            )
        }
    }
}

fn validieren(m: &Netz, f: &Fall) -> R<()> {
    let n = m.punkte.len();
    let endlich = |p: &Punkt| p.iter().all(|v| v.is_finite());
    if m.iteration.is_some()
        || !m.kontakt.is_empty()
        || !m.verhalten.is_empty()
        || !f.schritte.is_empty()
    {
        return Err("Für die lineare Verzweigungsanalyse ein lineares Ausgangsmodell ohne Kontakt oder einseitig wirksame Stäbe wählen.".into());
    }
    if n == 0
        || !m.punkte.iter().all(endlich)
        || f.u.len() != n
        || f.drehung.len() != n
        || f.enden.len() != m.staebe.len()
        || f.mitte.len() != m.schalen.len()
        || f.armkraefte.len() != m.arme.len()
        || !f.u.iter().chain(&f.drehung).all(endlich)
        || !f.fehler.is_finite()
        || !(0. ..1e-5).contains(&f.fehler)
    {
        return Err(
            "Bezugszustand oder FEM-Netz fehlt, ist nicht endlich oder nicht im Gleichgewicht."
                .into(),
        );
    }
    if m.lasten
        .iter()
        .any(|&(i, d, v, j)| i >= n || d >= 6 || !v.is_finite() || j >= m.faelle.len())
        || m.lager
            .iter()
            .chain(m.fix.keys())
            .chain(m.federn.keys())
            .any(|&i| i >= n)
        || m.federn
            .values()
            .flatten()
            .any(|c| !c.is_finite() || *c < 0.)
        || m.frei.keys().any(|&i| i >= m.staebe.len())
        || m.arme
            .iter()
            .any(|a| a.bezug >= n || a.ende >= n || !endlich(&a.vektor))
        || f.armkraefte
            .iter()
            .any(|a| a.am_ende.iter().chain(&a.am_bezug).any(|x| !x.is_finite()))
    {
        return Err("Lasten, Lager, Freigaben oder Versatzarme prüfen.".into());
    }
    let positiv = |x: f64| x.is_finite() && x > 0.;
    let material = |id: &str| {
        m.material
            .get(id)
            .is_some_and(|&[e, nu]| positiv(e) && nu > -1. && nu < 0.5)
    };
    for &(a, b, w, h, ref id) in &m.staebe {
        if a >= n
            || b >= n
            || !positiv(w)
            || !positiv(h)
            || !material(id)
            || !positiv(norm(minus(m.punkte[a], m.punkte[b])))
            || m.querschnitte
                .get(id)
                .is_some_and(|q| !q.iter().copied().all(positiv))
        {
            return Err(format!(
                "{id} · Achse, Querschnitt oder Material unzulässig."
            ));
        }
    }
    for (i, (q, d, id)) in m.schalen.iter().enumerate() {
        if !matches!(q.len(), 3 | 4) || q.iter().any(|&j| j >= n) || !positiv(*d) || !material(id) {
            return Err(format!("{id} · Schalengeometrie oder Material unzulässig."));
        }
        if q.len() == 3 {
            let b = m.basis(i, id).ok_or("Schalenbasis fehlt.")?;
            for j in 0..3 {
                if !endlich(&b[j])
                    || (norm(b[j]) - 1.).abs() > 1e-8
                    || (0..j).any(|k| {
                        b[j].iter().zip(b[k]).map(|(x, y)| x * y).sum::<f64>().abs() > 1e-8
                    })
                {
                    return Err(format!("{id} · Schalenachsen sind nicht orthonormal."));
                }
            }
        }
    }
    Ok(())
}

fn rechnen(
    e: &Eingabe,
    m: &Netz,
    index: usize,
    f: &Fall,
    n: usize,
    stop: &AtomicBool,
) -> R<Ergebnis> {
    weiter(stop)?;
    validieren(m, f)?;
    let modell = geometrie::Modell::neu(m, index, f, n, e.innen, stop)?;
    eigen::loesen(m, modell, e.formen, stop)
}

pub fn ausgabe(e: &Eingabe, s: &System, run: &str, m: &Netz, l: &Lauf) -> Value {
    let mut daten = json!({
        "schema":"kionov.elastic-buckling/1","run":run,"input":e,"designApproved":false,
        "method":METHODE, "limitations":GRENZEN,
        "normalization":NORMIERUNG,"beamInterpolation":STAB,"referenceForces":SCHALEN,
        "indexing":"Elemente und Knoten in Reihenfolge des FEM-Netzes, Zählung ab 0.",
        "modalWork":"Anteile α·φᵀGᵢφ/(φᵀKφ) für Stäbe, Schalen, Versatzarme. Negative Anteile stabilisieren.",
        "accuracy":"Relatives Residuum des mit Cholesky transformierten Problems höchstens 10⁻⁷. Abgleich des ersten Betrags über K − β G bei β = 0,99999 α. Die Schranke gilt nur für das diskrete System.",
        "reverse":"Negative Faktoren gehören zur vollständigen Lastumkehr und dienen nur der Diagnose.",
        "comparisonRequested":e.vergleich, "standard":e.norm.text(), "comparisonBasis":BEZUG,
        "country":s.norm.as_ref().map(|n|&n.country),"region":s.norm.as_ref().map(|n|&n.region),
        "review":"Offen"
    });
    let r=e.index(m,l).and_then(|i|{
        daten["case"]=json!({"name":m.faelle[i],"family":m.familie(i),
            "combination":m.design.iter().find(|f|f.case==e.fall),
            "staticResidual":l.faelle[i].fehler,"load":l.faelle[i].last,"reaction":l.faelle[i].reaktion});
        rechnen(e,m,i,&l.faelle[i],l.anzahl,&AtomicBool::new(false))
    });
    match r {
        Err(err) => daten["blocked"] = json!(err),
        Ok(r) => {
            daten["alphaCr"] = json!(r.vorwaerts.faktor);
            daten["comparison"] = match e.einordnung(s, run, m, &r) {
                Ok(text) => {
                    json!({"finding":text,"threshold":e.grenze,"confirmedRun":e.bestaetigung})
                }
                Err(err) => json!({"open":err}),
            };
            daten["result"] = json!(r);
        }
    }
    daten
}
