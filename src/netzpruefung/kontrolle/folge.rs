//! Aufeinanderfolgende vollständige Gebäudeläufe. Jeder Schritt übernimmt
//! ausschließlich die räumliche Diskretisierung. Auch bei einer lokalen
//! Fragestellung bleibt die Menge aller Bauteile und Fälle unverändert.
use super::*;
use crate::{
    netzpruefung::lokal::{Bereich, Kreis},
    system::plus,
};
mod feld;
mod marken;
mod messung;
mod sicht;
pub(crate) use sicht::eingabe;
#[cfg(test)]
mod tests;

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct Auftrag {
    /// Anzahl Netzpaare einschließlich des zunächst gewählten Paares.
    pub schritte: usize,
    /// Algorithmische Parameter für die Markierung, keine Fachgrenzwerte.
    pub anteil_prozent: f64,
    pub bereiche: usize,
    pub radius_m: Option<f64>,
    pub max_elemente: usize,
    /// Bei dieser Auswertung ist das Ziel die Bilanz und der Ausgleich
    /// aller vorab definierten Anschlussräume. Der Gesamtvergleich bleibt.
    pub anschlussraeume: bool,
    pub begruendung: String,
}
impl Default for Auftrag {
    fn default() -> Self {
        Self {
            schritte: 3,
            anteil_prozent: 60.,
            bereiche: 12,
            radius_m: None,
            max_elemente: crate::system::MAX_ELEMENTE,
            anschlussraeume: false,
            begruendung: String::new(),
        }
    }
}
impl Auftrag {
    pub(crate) fn pruefen(&self, s: &System) -> R<()> {
        let k = s
            .kontrollnetz
            .as_ref()
            .ok_or("Automatische Verfeinerung benötigt ein erstes Kontrollnetz.")?;
        k.pruefen(s)?;
        if k.lagerbild.is_some() {
            return Err("Für die automatische Netzfolge die zu untersuchende Lagerung festlegen. A/B separat mit zwei identischen Netzstufen rechnen.".into());
        }
        let p = s
            .schnitte
            .as_ref()
            .ok_or("Für die Netzfolge Schnitte und Rechenziele anlegen.")?;
        let g = p
            .grenzen
            .as_ref()
            .ok_or("Für die Netzfolge numerische Ziele mit Quelle angeben.")?;
        // Kein willkürlicher Nenner bei verschwindenden Schnittgrößen.
        if [
            g.kraft_kn,
            g.moment_knm,
            g.weg_mm,
            g.kraft_kn_m,
            g.moment_knm_m,
        ]
        .iter()
        .any(|v| !v.is_finite() || *v <= 0.)
        {
            return Err("Netzfolge · Für jede Einheit eine positive absolute Toleranz angeben, auch bei Nulldurchgängen.".into());
        }
        if self.anschlussraeume
            && (!p.ebenen.iter().any(|e| e.kasten.is_some())
                || (!s.schubkontrolle && !s.innenrotation))
        {
            return Err("Netzfolge am Anschluss · Kontrollraum anlegen und Schubkontrolle oder innere Drehungen aktivieren.".into());
        }
        if !(2..=6).contains(&self.schritte)
            || !(1..=64).contains(&self.bereiche)
            || !(1.0..=100.).contains(&self.anteil_prozent)
            || self.radius_m.is_some_and(|r| !(0.001..=500.).contains(&r))
            || !(1..=crate::system::MAX_ELEMENTE).contains(&self.max_elemente)
            || self.begruendung.trim().is_empty()
        {
            return Err("Netzfolge · Ziel begründen. 2 bis 6 Vergleiche, 1 bis 64 örtliche Bereiche, Anteil 1 bis 100 %, positiver Radius und Elementgrenze erforderlich.".into());
        }
        Ok(())
    }
    pub(super) fn groesse(&self, m: &Netz) -> R<()> {
        let n = m.schalen.len() + m.staebe.len();
        if n > self.max_elemente {
            return Err(format!(
                "Geplantes Netz mit {n} Elementen über der gewählten Grenze von {}.",
                self.max_elemente
            ));
        }
        Ok(())
    }
}

#[derive(Serialize, Clone, PartialEq)]
#[serde(rename_all = "camelCase")]
struct Raster {
    subdivisions: usize,
    target_m: Option<f64>,
    regions: Vec<Bereich>,
}
impl Raster {
    fn aus(s: &System) -> Self {
        Self {
            subdivisions: s.teilung,
            target_m: s.zielweite,
            regions: s.verdichtung.clone(),
        }
    }
    fn einstellen(&self, s: &mut System) {
        s.teilung = self.subdivisions;
        s.zielweite = self.target_m;
        s.verdichtung = self.regions.clone();
        s.netzfolge = None;
        s.kontrollnetz = None;
        s.bestaetigt.clear();
    }
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct Folge {
    schema: &'static str,
    run: String,
    method: &'static str,
    request: Auftrag,
    initial: Raster,
    cases: Vec<String>,
    steps: Vec<Schritt>,
    pub(crate) target_met: bool,
    pub(crate) whole_verified: bool,
    pub(crate) termination: String,
    design_approved: bool,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct Schritt {
    number: usize,
    from: String,
    to: String,
    reason: String,
    settings: Raster,
    size: Modell,
    loads: Vec<Lastvergleich>,
    comparisons: usize,
    exceeded: usize,
    open: BTreeMap<String, String>,
    coverage: BTreeMap<String, ziel::Deckung>,
    member_values: BTreeMap<String, BTreeMap<&'static str, ziel::Fund>>,
    section_values: BTreeMap<String, BTreeMap<&'static str, ziel::Fund>>,
    fields: feld::Ergebnis,
    joints: messung::Raeume,
    locally_consistent: bool,
    complete: bool,
    consecutive: usize,
    marked: marken::Markierung,
    next: String,
}
#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct Lastvergleich {
    case: String,
    reference: [f64; 6],
    refined: [f64; 6],
    reference_error: f64,
    refined_error: f64,
}

struct Geloest {
    m: Netz,
    l: Lauf,
    schnitte: schnitte::Bericht,
}
#[derive(Clone, Copy)]
struct Sichtlauf<'a> {
    m: &'a Netz,
    l: &'a Lauf,
    schnitte: &'a schnitte::Bericht,
}
impl Geloest {
    fn daten(&self) -> Sichtlauf<'_> {
        Sichtlauf {
            m: &self.m,
            l: &self.l,
            schnitte: &self.schnitte,
        }
    }
}
fn nachrechnen(
    s: &System,
    p: &Plan,
    vor: Sichtlauf<'_>,
    m: Netz,
    stop: &AtomicBool,
) -> R<(Geloest, ziel::Pruefung, flaechen::Flächen)> {
    abbrechen(stop)?;
    p.aktuell()?;
    gleiches_system(vor.m, &m)?;
    let mut ziel = ziel::Pruefung::neu(s);
    let feld = flaechen::Flächen::abbilden(vor.m, &m, stop, &mut ziel)?;
    let l = fem::mit_abbruch(&m, false, stop)?;
    let mut rechnung = vergleich::Rechnung {
        m: vor.m,
        l: vor.l,
        b: &m,
        g: &l,
        feld: &feld,
        stop,
        offen: BTreeMap::new(),
        ziel,
    };
    // Dieselbe vollständige Auswertung wie im ersten Netzpaar, inklusive
    // aller Lastresultierenden und identischer Stabstationen.
    drop(rechnung.auswerten(s, "")?);
    let run = s.stand(p);
    let mut schnitte = schnitte::Bericht::neu(s, &run, &m, &l, stop)?;
    feld.schubfelder(
        vor.m,
        &m,
        vor.schnitte,
        &mut schnitte,
        &mut rechnung.ziel,
        stop,
    )?;
    for (a, b) in vor.schnitte.cuts.iter().zip(&mut schnitte.cuts) {
        if let (Some(x), Some(y)) = (&a.boundary, &mut b.boundary) {
            y.aufloesung(x, vor.m, &m)?;
            for d in &y.mesh_resolution {
                if !d.fully_finer {
                    rechnung.ziel.offen.insert(
                        format!("{} · {} · {}", a.plane.name, d.member, d.side),
                        format!(
                            "{:.2} % der Schnittlänge tatsächlich in beiden Richtungen feiner.",
                            100. * d.finer_share
                        ),
                    );
                }
            }
        }
    }
    rechnung.ziel.schnitte(vor.schnitte, &schnitte)?;
    rechnung.ziel.offen.extend(rechnung.offen.clone());
    drop(lager::Bilanz::neu(
        s,
        &mut rechnung,
        vor.schnitte,
        Some(&schnitte),
    )?);
    rechnung.ziel.abschliessen();
    let ziel = rechnung.ziel;
    Ok((Geloest { m, l, schnitte }, ziel, feld))
}
impl Auftrag {
    #[allow(clippy::too_many_arguments)]
    pub(super) fn rechnen(
        &self,
        s: &System,
        p: &Plan,
        run: &str,
        netz: &str,
        modell: &vergleich::Rechnung<'_>,
        a: &schnitte::Bericht,
        b: Option<&schnitte::Bericht>,
    ) -> R<Folge> {
        self.pruefen(s)?;
        if s.stand(p) != run || s.bestaetigt != run || s.pruefer.trim().is_empty() {
            return Err("Netzfolge benötigt den bestätigten Ausgangslauf.".into());
        }
        let stop = modell.stop;
        let mut aktuell = s.clone();
        uebernehmen(&mut aktuell, false)?;
        if aktuell.stand(p) != netz {
            return Err("Das Basisnetz der automatischen Folge ist veraltet.".into());
        }
        let mut folge=Folge{
            schema:"kionov.adaptive-mesh/1",run:run.into(),request:self.clone(),initial:Raster::aus(s),
            method:"Alle Lastfälle und Kombinationen je unverändertem Gebäude. Vergleiche zwischen benachbarten Netzen. Zwei unmittelbar aufeinanderfolgende, vollständig feiner belegte Vergleiche für das gewählte Ziel. Keine Extrapolation oder Bemessungsfreigabe.",
            cases:modell.m.faelle.clone(),steps:vec![],target_met:false,whole_verified:false,termination:String::new(),design_approved:false,
        };
        let vorher = Sichtlauf {
            m: modell.m,
            l: modell.l,
            schnitte: a,
        };
        let zweite = Sichtlauf {
            m: modell.b,
            l: modell.g,
            schnitte: b.ok_or("Kontrollschnitte fehlen.")?,
        };
        let mut marken =
            folge.messen(&aktuell, p, vorher, zweite, modell.feld, &modell.ziel, stop)?;
        let mut stand = None::<Geloest>;
        loop {
            abbrechen(stop)?;
            if folge.target_met {
                folge.termination=if self.anschlussraeume{
                    "Zwei aufeinanderfolgende Vergleiche der Raumresultierenden innerhalb der Ziele. Einzelspitzen und übriges Gebäude getrennt prüfen."
                }else{"Zwei aufeinanderfolgende vollständige Netzvergleiche innerhalb der Rechenziele. Gilt nur für die berechneten Messgrößen."}.into();
                break;
            }
            if folge.steps.len() >= self.schritte {
                folge.termination="Gewählte Schrittzahl erreicht. Zwei belastbare Folgepaare für das Rechenziel fehlen.".into();
                break;
            }
            let vor = stand.as_ref().map(Geloest::daten).unwrap_or(zweite);
            let letzte = folge.steps.last_mut().unwrap();
            let v = match self.planen(&aktuell, p, vor, letzte, &mut marken, stop) {
                Ok(q) => q,
                Err(e) => {
                    abbrechen(stop)?;
                    folge.termination = e;
                    break;
                }
            };
            let (naechste, m) = v;
            let (neu, ziel, feld) = match nachrechnen(&naechste, p, vor, m, stop) {
                Ok(q) => q,
                Err(e) => {
                    abbrechen(stop)?;
                    folge.termination = format!("Kontrolllauf offen · {e}");
                    break;
                }
            };
            marken = folge.messen(&naechste, p, vor, neu.daten(), &feld, &ziel, stop)?;
            stand = Some(neu);
            aktuell = naechste;
        }
        p.aktuell()?;
        Ok(folge)
    }
}

impl Folge {
    #[allow(clippy::too_many_arguments)]
    fn messen(
        &mut self,
        s: &System,
        p: &Plan,
        vor: Sichtlauf<'_>,
        neu: Sichtlauf<'_>,
        feld: &flaechen::Flächen,
        ziel: &ziel::Pruefung,
        stop: &AtomicBool,
    ) -> R<Vec<feld::Fund>> {
        let grenzen = ziel.limits.as_ref().ok_or("Numerische Ziele fehlen.")?;
        let (fields, marks) = feld::auswerten(s, vor, neu, feld, grenzen, stop)?;
        let joints = messung::auswerten(vor, neu, grenzen)?;
        let last = self.steps.last();
        let locally_consistent = joints.complete && !joints.rooms.is_empty();
        let complete = ziel.comparisons > 0
            && ziel.exceeded == 0
            && ziel.offen.is_empty()
            && !ziel.coverage.is_empty()
            && ziel.coverage.values().all(ziel::Deckung::voll)
            && fields.exceeded == 0
            && fields.uncertain == 0
            && joints.complete
            && joints.direct_exceeded == 0
            && joints.warnings.is_empty()
            && neu
                .schnitte
                .shear_recovery
                .as_ref()
                .is_none_or(|q| q.open.is_empty());
        let ok = if self.request.anschlussraeume {
            locally_consistent
        } else {
            complete
        };
        let consecutive = if ok {
            1 + last.map_or(0, |x| x.consecutive)
        } else {
            0
        };
        self.whole_verified = complete && last.is_some_and(|x| x.complete);
        self.target_met = consecutive >= 2;
        let loads = self
            .cases
            .iter()
            .zip(vor.l.faelle.iter().zip(&neu.l.faelle))
            .map(|(name, (a, b))| Lastvergleich {
                case: name.clone(),
                reference: a.last,
                refined: b.last,
                reference_error: a.fehler,
                refined_error: b.fehler,
            })
            .collect::<Vec<_>>();
        if loads.len() != self.cases.len() {
            return Err("Die Netzfolge enthält unvollständige Lastfälle.".into());
        }
        let mut schritt = Schritt {
            number: self.steps.len() + 1,
            from: last.map_or_else(|| self.run.clone(), |x| x.to.clone()),
            reason: last.map_or_else(
                || "Erstes Kontrollnetz aus bestätigter Eingabe".into(),
                |x| x.next.clone(),
            ),
            to: s.stand(p),
            settings: Raster::aus(s),
            size: Modell::neu(neu.m, s.teilung, s.zielweite),
            loads,
            comparisons: ziel.comparisons,
            exceeded: ziel.exceeded,
            open: ziel.offen.clone(),
            coverage: ziel.coverage.clone(),
            member_values: ziel.members.clone(),
            section_values: ziel.sections.clone(),
            fields,
            joints,
            locally_consistent,
            complete,
            consecutive,
            marked: Default::default(),
            next: String::new(),
        };
        schritt.marked.diagnose(&marks, neu.m, s, last);
        self.steps.push(schritt);
        Ok(marks)
    }

    pub(crate) fn uebernehmen(&self, s: &mut System, p: &Plan, index: usize) -> R<()> {
        p.aktuell()?;
        if s.stand(p) != self.run
            || s.bestaetigt != self.run
            || s.netzfolge.as_ref() != Some(&self.request)
        {
            return Err("Diese Netzfolge gehört zu einem anderen Eingabestand.".into());
        }
        let schritt = self.steps.get(index).ok_or("Netzstufe fehlt.")?;
        let mut neu = s.clone();
        schritt.settings.einstellen(&mut neu);
        if neu.stand(p) != schritt.to {
            return Err("Die geprüften Netzparameter sind nicht mehr reproduzierbar.".into());
        }
        let m = neu.netz(p)?;
        if m.punkte.len() != schritt.size.nodes
            || m.schalen.len() != schritt.size.shells
            || m.staebe.len() != schritt.size.bars
            || m.faelle != self.cases
        {
            return Err("Schritt, Elemente oder Fälle stimmen nicht mehr überein.".into());
        }
        p.aktuell()?;
        *s = neu;
        Ok(())
    }
}
