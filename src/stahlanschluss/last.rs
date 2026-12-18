//! Zu jedem Stabende wird die vom Stab auf den Anschluss ausgeübte
//! Wirkung übertragen. Auch bei Exzentrizitäten bleibt der Satz unteilbar.
use super::{belegt, im_bereich, Ebene, Eingabe, Ende, Körper, Lauf, Netz, System, R};
use crate::stabschnitt;
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, BTreeSet};

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub(super) struct Handwert {
    pub fall: String,
    pub gzg: bool,
    pub werte: [f64; 6],
    pub beleg: String,
}
#[derive(Clone, Copy, Debug, Serialize)]
pub(super) struct Wirkung {
    pub kraft_kn: [f64; 3],
    pub moment_knm: [f64; 3],
}
impl Wirkung {
    // Ortsvektor vom neuen Bezugspunkt zum alten in mm.
    pub fn versetzt(&self, r: [f64; 3]) -> Self {
        let f = self.kraft_kn;
        Self {
            kraft_kn: f,
            moment_knm: std::array::from_fn(|i| {
                let (j, k) = ((i + 1) % 3, (i + 2) % 3);
                self.moment_knm[i] + (r[j] * f[k] - r[k] * f[j]) * 0.001
            }),
        }
    }
}
#[derive(Clone, Debug, Serialize)]
pub(super) struct Satz {
    pub fall: String,
    pub gzg: bool,
    pub beleg: String,
    pub faktoren: BTreeMap<String, f64>,
    pub am_schnitt: [f64; 6],
    pub am_stabende: Wirkung,
    pub am_ursprung: Wirkung,
}
impl Eingabe {
    pub fn achsen(&self) -> [&'static str; 3] {
        match (self.ebene, self.ende, self.seite_plus) {
            (Ebene::YZ, Ende::A, _) => ["+y", "+z", "+x"],
            (Ebene::YZ, Ende::B, _) => ["+y", "−z", "−x"],
            (Ebene::XY, _, true) => ["+x", "+y", "+z"],
            (Ebene::XY, _, false) => ["+x", "−y", "−z"],
            (Ebene::XZ, _, true) => ["+x", "−z", "+y"],
            (Ebene::XZ, _, false) => ["+x", "+z", "−y"],
        }
    }
    fn satz(
        &self,
        werte: [f64; 6],
        gzg: bool,
        fall: String,
        beleg: String,
        faktoren: BTreeMap<String, f64>,
    ) -> Satz {
        let innen = if self.ende == Ende::A { 1. } else { -1. };
        let seite = if self.seite_plus { 1. } else { -1. };
        let drehen = |i: usize| {
            // Schnitt am positiven x-Ufer. Die Kraft des Stabes auf das
            // Gegenstück wirkt am Anfang wie der Schnitt, am Ende umgekehrt.
            let (x, y, z) = (innen * werte[i], innen * werte[i + 1], innen * werte[i + 2]);
            match self.ebene {
                Ebene::YZ => [y, innen * z, innen * x],
                Ebene::XY => [x, seite * y, seite * z],
                Ebene::XZ => [x, -seite * z, seite * y],
            }
        };
        let am_stabende = Wirkung {
            kraft_kn: drehen(0),
            moment_knm: drehen(3),
        };
        Satz {
            fall,
            gzg,
            beleg,
            faktoren,
            am_schnitt: werte,
            am_stabende,
            am_ursprung: am_stabende.versetzt(self.hebel_mm),
        }
    }
    pub(super) fn saetze(
        &self,
        s: &System,
        t: &Körper,
        fem: Option<(&Netz, &Lauf)>,
    ) -> R<Vec<Satz>> {
        let gzg = self.art.schrauben() && self.schrauben.kategorie.gzt_und_gzg();
        let mut r = Vec::new();
        if self.manuell {
            if self.hand.is_empty() || self.hand.len() > 512 {
                return Err(
                    "Für die manuelle Übernahme 1 bis 512 vollständige Stabendschnitte eingeben."
                        .into(),
                );
            }
            let mut namen = BTreeSet::new();
            for a in &self.hand {
                if a.fall.trim().is_empty()
                    || a.fall.len() > 240
                    || !namen.insert(a.fall.trim())
                    || !belegt(&a.beleg)
                    || !a.werte.iter().all(|&x| im_bereich(x, -1e9, 1e9))
                {
                    return Err("Jeder manuelle Satz braucht einen eindeutigen Namen, einen Beleg und sechs gleichzeitige lokale Schnittgrößen.".into());
                }
                if a.gzg && !gzg {
                    return Err("GZG-Sätze sind für die Kategorie B vorgesehen.".into());
                }
                r.push(self.satz(
                    a.werte,
                    a.gzg,
                    a.fall.clone(),
                    a.beleg.clone(),
                    BTreeMap::new(),
                ));
            }
        } else {
            let (m, l) = fem.ok_or(
                "Unter Netz und Lauf das Gesamtmodell mit klassifizierten Kombinationen berechnen.",
            )?;
            let n = s
                .norm
                .as_ref()
                .ok_or("Das Einwirkungsmodell für STR-Kombinationen einrichten.")?;
            if s.iteration.is_some()
                || m.iteration.is_some()
                || l.faelle.iter().any(|f| !f.schritte.is_empty())
                || m.faelle.len() != l.faelle.len()
            {
                return Err("Eine lineare Berechnung für die automatische Übernahme der Endkräfte verwenden.".into());
            }
            if m.querschnitte.get(&t.id) != Some(&t.stabwerte()?)
                || m.material.get(&t.id) != Some(&[t.e_gpa * 1e6, t.nu.unwrap_or_default()])
            {
                return Err("Profil oder Material passen nicht zum FEM-Lauf.".into());
            }
            let indices = m
                .staebe
                .iter()
                .enumerate()
                .filter_map(|(i, x)| (x.4 == t.id).then_some(i))
                .collect::<Vec<_>>();
            let reihe = stabschnitt::auswerten(t, m, l, &indices)?;
            let relevant = |familie: &str| familie == "ULS_STR" || (familie == "SLS_CHAR" && gzg);
            let mut aktuell = n
                .bilden(s)?
                .into_iter()
                .filter(|f| relevant(f.kind))
                .map(|f| (f.case.clone(), f))
                .collect::<BTreeMap<_, _>>();
            for (i, c) in reihe.cases.into_iter().enumerate() {
                if m.faelle.get(i) != Some(&c.case) {
                    return Err("Reihenfolge der Endkräfte und Lastfälle widersprüchlich.".into());
                }
                let familie = m.familie(i);
                if !relevant(familie) {
                    continue;
                }
                let original = aktuell
                    .remove(&c.case)
                    .ok_or("Doppelte oder ungültige Kombination im Modelllauf.")?;
                let f = m
                    .design
                    .iter()
                    .find(|f| f.case == c.case)
                    .ok_or("Kombinationsbeleg fehlt.")?;
                if original.kind != familie
                    || original.factors != f.factors
                    || original.leading != f.leading
                {
                    return Err("Kombinationsregeln gegenüber dem Rechenlauf geändert.".into());
                }
                let p = match self.ende {
                    Ende::A => c.samples.first(),
                    Ende::B => c.samples.last(),
                }
                .ok_or("Stabende fehlt.")?;
                if !p.values.iter().all(|&x| im_bereich(x, -1e9, 1e9)) {
                    return Err("Unzulässige FEM-Endkräfte.".into());
                }
                r.push(self.satz(
                    p.values,
                    familie == "SLS_CHAR",
                    c.case,
                    f.text(),
                    f.factors.clone(),
                ));
            }
            if !aktuell.is_empty() {
                return Err(
                    "Für den Anschluss fehlen Bemessungskombinationen im Rechenlauf.".into(),
                );
            }
        }
        if !r.iter().any(|a| !a.gzg) {
            return Err("Kein GZT-Satz für den Anschluss vorhanden.".into());
        }
        if gzg && !r.iter().any(|a| a.gzg) {
            return Err(
                "Kategorie B erfordert zusätzlich charakteristische GZG-Kombinationen.".into(),
            );
        }
        Ok(r)
    }
}
