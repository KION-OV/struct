//! Zweite, explizite Annahme zur Lagerung. Vier Läufe statt eines Vergleichs
//! ungleicher Netze und zugleich verschiedener Randbedingungen.
//! Die Variante erhält nie einen eigenen Freigabe- oder Bemessungsstatus.
use super::*;
use crate::{
    linienlager::Linie,
    system::{hash, Lager},
};
mod effekt;
mod sicht;
#[cfg(test)]
mod tests;
pub(crate) use sicht::eingabe;

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct Lagerbild {
    pub(crate) name: String,
    pub(crate) zuordnung: String,
    punkte: Vec<Lager>,
    linien: Vec<Linie>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub(crate) flaechen: Vec<crate::polster::Auflager>,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct Studie {
    schema: &'static str,
    design_approved: bool,
    name: String,
    basis: String,
    primary_runs: [String; 2],
    variant_runs: [String; 2],
    /// In der Reihenfolge des jeweiligen FEM-Laufs. Nur die Lagerung darf sich ändern.
    equations: [[usize; 2]; 2],
    support_balance: Bilanz,
    variant_mesh_criteria: ziel::Pruefung,
    #[serde(skip_serializing_if = "Option::is_none")]
    variant_movement_pairs: Option<[Vec<schnitte::geschoss::Daten>; 2]>,
    #[serde(skip_serializing_if = "Option::is_none")]
    variant_pads: Option<[Vec<crate::polster::Daten>; 2]>,
    #[serde(skip_serializing_if = "Option::is_none")]
    variant_shear_recovery: Option<[schnitte::schub::Kontrolle; 2]>,
    #[serde(skip_serializing_if = "Option::is_none")]
    variant_lines: Option<[Vec<schnitte::linie::Strecke>; 2]>,
    cases: Vec<Modellfall>,
    open: Vec<String>,
}
#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct Modellfall {
    case: String,
    family: &'static str,
    responses: [effekt::Effekt; 2],
    sections: Vec<Schnittpaar>,
}
#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct Schnittpaar {
    name: String,
    origin_m: Punkt,
    geometric: bool,
    /// Reihenfolge je Paar ist immer [Grundnetz, Kontrollnetz].
    primary: Paar,
    variant: Paar,
    model_difference: Paar,
    mesh_change_primary: Kraft,
    mesh_change_variant: Kraft,
    /// Wie sehr ändert sich die Aussage zum Lagereinfluss mit der Netzstufe?
    interaction: Kraft,
}

impl Lagerbild {
    fn von(s: &System) -> Self {
        Self {
            punkte: s.lager.clone(),
            linien: s.linienlager.clone(),
            flaechen: s.auflagerflaechen.clone(),
            ..Self::default()
        }
    }
    fn modell(&self, s: &System) -> R<System> {
        if self.name.trim().is_empty()
            || self.name.len() > 256
            || self.zuordnung.trim().chars().count() < 8
            || self.zuordnung.len() > 4096
        {
            return Err("Bezeichnung und Beleg für die zweite Lagerannahme ergänzen.".into());
        }
        if s.iteration.is_some()
            || self
                .flaechen
                .iter()
                .chain(&s.auflagerflaechen)
                .any(|p| p.wirkung != Some(crate::polster::Wirkung::ZugUndDruck))
            || s.ersatzbeben.is_some()
            || s.teile
                .iter()
                .any(|t| t.verhalten.is_some() || t.bettung.as_ref().is_some_and(|v| v.nur_druck))
            || self
                .punkte
                .iter()
                .chain(&s.lager)
                .any(|p| p.kontakt.unwrap_or_default() != [0; 3])
        {
            return Err("Nur lineare Statik mit beidseitigen Lagern. Kontakt, Ausfall, II. Ordnung und von der Lagerung abhängige Erdbebenlasten gesondert untersuchen.".into());
        }
        if self.punkte.len() > 6000
            || self
                .punkte
                .iter()
                .any(|p| p.ort.iter().any(|x| !x.is_finite() || x.abs() > 1e6))
        {
            return Err(
                "Höchstens 6.000 Punktlager mit gültigen Koordinaten in Metern verwenden.".into(),
            );
        }
        let mut v = s.clone();
        v.lager = self.punkte.clone();
        v.linienlager = self.linien.clone();
        v.auflagerflaechen = self.flaechen.clone();
        v.kontrollnetz = None;
        v.netzfolge = None;
        v.bestaetigt.clear();
        // Reguläre Prüfung der Namen, gewählten Schalen, Längen und Steifigkeiten.
        crate::linienlager::anker(&v, &mut vec![])?;
        Ok(v)
    }
    /// Kein erneutes Rastern und keine Nummernübertragung über eine Toleranzsuche.
    /// Sämtliche Lasten, Elemente, Achsen und Steifigkeiten der Bauteile bleiben gleich.
    fn netz(v: &System, m: &Netz) -> R<Netz> {
        if m.iteration.is_some() || !m.kontakt.is_empty() || !m.verhalten.is_empty() {
            return Err("Nur ein unveränderter linearer Lastansatz ist vergleichbar.".into());
        }
        let mut n = m.clone();
        n.fix.clear();
        n.federn.clear();
        n.lager.clear();
        n.verteilt.clear();
        n.polster.clear();
        let anteile = v
            .teile
            .iter()
            .filter(|t| t.bettung.is_some())
            .map(|t| (t.id.clone(), crate::bettung::koeffizienten(m, &t.id)))
            .collect();
        let vorhanden = m.punkte.len();
        for p in &v.lager {
            if n.knoten(p.ort) >= vorhanden {
                return Err(format!("Lager {:?} · keine gemeinsame Knotenlage. Beide Netzstufen müssen den Lagerpunkt bereits enthalten.",p.ort));
            }
        }
        v.lager_einsetzen(&mut n, &anteile, |i, _| i < vorhanden)?;
        if n.punkte.len() != vorhanden || !n.kontakt.is_empty() {
            return Err("Verändertes Netz oder Kontakte in der Variante.".into());
        }
        for a in &n.arme {
            if n.lager.contains(&a.ende) || (a.ziel.is_empty() && !n.lager.contains(&a.bezug)) {
                return Err(format!("{} · Starrarm würde am Bezug sein Lager verlieren oder am abhängigen Ende gehalten.",a.id));
            }
        }
        if m.lager == n.lager
            && n.polster.len() == m.polster.len()
            && n.polster
                .iter()
                .all(|q| m.polster.iter().any(|e| e.gleich(q)))
            && m.lager.iter().all(|i| {
                m.fix.get(i).copied().unwrap_or_default()
                    == n.fix.get(i).copied().unwrap_or_default()
                    && m.federn.get(i).copied().unwrap_or_default()
                        == n.federn.get(i).copied().unwrap_or_default()
            })
        {
            return Err("Gleiche wirksame Lagerung. Für einen Vergleich die zweite Annahme ändern oder entfernen.".into());
        }
        if let Some(plan) = &v.schnitte {
            plan.pruefen(v, &n)?;
        }
        Ok(n)
    }
    pub(crate) fn vorbereiten(&self, s: &System, a: &Netz, b: &Netz) -> R<()> {
        let v = self.modell(s)?;
        Self::netz(&v, a).map_err(|e| format!("Grundnetz · {e}"))?;
        Self::netz(&v, b).map_err(|e| format!("Kontrollnetz · {e}"))?;
        Ok(())
    }
    pub(in crate::netzpruefung::kontrolle) fn rechnen(
        &self,
        s: &System,
        runs: [&str; 2],
        p: &vergleich::Rechnung<'_>,
        original: &Bilanz,
    ) -> R<Studie> {
        let v = self.modell(s)?;
        let stop = p.stop;
        abbrechen(stop)?;
        let a = Self::netz(&v, p.m)?;
        let b = Self::netz(&v, p.b)?;
        let variant_runs = runs.map(|run| hash(&("kionov.support-assumption/1", run, self)));
        let f = fem::mit_abbruch(&a, false, stop).map_err(|e| format!("Grundnetz · {e}"))?;
        abbrechen(stop)?;
        let g = fem::mit_abbruch(&b, false, stop).map_err(|e| format!("Kontrollnetz · {e}"))?;
        let mut sa = schnitte::Bericht::neu(&v, &variant_runs[0], &a, &f, stop)?;
        let mut sb = schnitte::Bericht::neu(&v, &variant_runs[1], &b, &g, stop)?;
        let mut z = ziel::Pruefung::neu(s);
        p.feld.schubfelder(&a, &b, &sa, &mut sb, &mut z, stop)?;
        z.schnitte(&sa, &sb)?;
        for block in [&mut sa, &mut sb] {
            if let Some(c) = &mut block.shear_recovery {
                c.raster_freigeben();
            }
        }
        // Die Geometrie ist identisch. Nur Schnitt- und Lagerkriterien können
        // aus dieser Bilanz abgeleitet werden. Keine Bauteilfreigabe daraus.
        let mut alt = vergleich::Rechnung {
            m: &a,
            l: &f,
            b: &b,
            g: &g,
            stop,
            feld: p.feld,
            offen: BTreeMap::new(),
            ziel: z,
        };
        let support_balance = Bilanz::neu(&v, &mut alt, &sa, Some(&sb))?;
        let mut cases = Vec::new();
        let mut open = Vec::new();
        if original.cases.len() != support_balance.cases.len()
            || original.cases.len() != a.faelle.len()
        {
            return Err("Lagerreaktionen fehlen.".into());
        }
        for (k, (vor, nach)) in original
            .cases
            .iter()
            .zip(&support_balance.cases)
            .enumerate()
        {
            abbrechen(stop)?;
            if vor.case != nach.case
                || vor.family != nach.family
                || vor.cuts.len() != nach.cuts.len()
                || vor.case != a.faelle[k]
            {
                return Err(
                    "Andere Kombination oder Kontrollschnitte in der Lagerungsvariante.".into(),
                );
            }
            let mut sections = Vec::new();
            for (x, y) in vor.cuts.iter().zip(&nach.cuts) {
                if x.name != y.name
                    || x.origin_m != y.origin_m
                    || x.geometric != y.geometric
                    || (0..2).any(|j| {
                        !rest_ok(
                            ab(y.external[j], x.external[j]),
                            normierung(&[y.external[j], x.external[j]]),
                        )
                    })
                {
                    return Err(format!(
                        "{} · Last oder Schnittlage weicht zwischen den Lagerannahmen ab.",
                        x.name
                    ));
                }
                let model_difference: Paar =
                    std::array::from_fn(|j| ab(y.internal[j], x.internal[j]));
                let interaction = ab(model_difference[1], model_difference[0]);
                for j in 0..2 {
                    let d = ab(y.supports[j], x.supports[j]);
                    if !rest_ok(
                        ab(model_difference[j], d),
                        normierung(&[x.internal[j], y.internal[j], x.supports[j], y.supports[j]]),
                    ) {
                        open.push(format!("{} · {} · Änderung der Lagerbeiträge und Schnittresultierenden abgleichen.",vor.case,x.name));
                    }
                }
                sections.push(Schnittpaar {
                    name: x.name.clone(),
                    origin_m: x.origin_m,
                    geometric: x.geometric,
                    primary: x.internal,
                    variant: y.internal,
                    model_difference,
                    mesh_change_primary: ab(x.internal[1], x.internal[0]),
                    mesh_change_variant: ab(y.internal[1], y.internal[0]),
                    interaction,
                });
            }
            let responses = [
                effekt::neu(&a, &p.l.faelle[k], &f.faelle[k], k)?,
                effekt::neu(&b, &p.g.faelle[k], &g.faelle[k], k)?,
            ];
            cases.push(Modellfall {
                case: vor.case.clone(),
                family: vor.family,
                responses,
                sections,
            });
        }
        if !original.open.is_empty() || !support_balance.open.is_empty() {
            open.push("Mindestens eine Lagerbilanz ist offen.".into());
        }
        if cases.iter().any(|f| {
            f.responses.iter().any(|v| {
                v.variant_vertical_min
                    .as_ref()
                    .is_some_and(|x| x.value < -1e-6)
            })
        }) {
            open.push("Negative vertikale Reaktion in B. Tragfähigkeit der Rückhaltung oder Kontakt mit Abheben gesondert untersuchen.".into());
        }
        if support_balance.exceeded > 0 || alt.ziel.exceeded > 0 || !alt.ziel.offen.is_empty() {
            open.push("Die numerischen Projektziele sind in B noch offen. Lager- und Schnittwerte je Netz prüfen.".into());
        } else if alt.ziel.limits.is_none() {
            open.push("Ohne Projektgrenzen bleibt die Netzempfindlichkeit von B offen.".into());
        }
        if cases
            .iter()
            .any(|f| f.responses.iter().any(|v| v.incomplete_bars > 0))
        {
            open.push("In einzelnen Stäben können nur Knotenwege verglichen werden.".into());
        }
        Ok(Studie {
            schema: "kionov.support-sensitivity/1",
            design_approved: false,
            name: self.name.clone(),
            basis: self.zuordnung.clone(),
            primary_runs: runs.map(str::to_string),
            variant_runs,
            equations: [[p.l.anzahl, p.g.anzahl], [f.anzahl, g.anzahl]],
            support_balance,
            variant_mesh_criteria: alt.ziel,
            variant_pads: (!sa.pads.is_empty()).then_some([sa.pads, sb.pads]),
            variant_lines: sa.shear_recovery.as_ref().map(|_| [sa.lines, sb.lines]),
            variant_shear_recovery: sa
                .shear_recovery
                .zip(sb.shear_recovery)
                .map(|(x, y)| [x, y]),
            variant_movement_pairs: (!sa.movement_pairs.is_empty())
                .then_some([sa.movement_pairs, sb.movement_pairs]),
            cases,
            open,
        })
    }
}
