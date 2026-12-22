//! Explosionsdarstellung wie in PLAN. Die Verschiebungen werden erst nach
//! dem Bau der Szene angewandt, nie an Quell-, Last- oder FE-Koordinaten.
use super::*;
use std::collections::{BTreeMap, BTreeSet};

impl Raum {
    fn bauteilsicht(&self) -> bool {
        matches!(
            self.modus,
            Modus::Koerper | Modus::Achsen | Modus::Last | Modus::Karte | Modus::Bewehrung
        )
    }
    pub(super) fn abstand_menue(&mut self, ui: &mut Ui, d: &Daten) {
        if !self.bauteilsicht()
            || self.vergleicht()
            || self.entwurf.aktiv()
            || d.vorschau
            || d.p.bezug.beispiel
        {
            return;
        }
        let mut ebene = None;
        let mehrere = d.system.teile.iter().any(|t| {
            if t.geschoss.is_empty() {
                return false;
            }
            *ebene.get_or_insert(t.geschoss.as_str()) != t.geschoss
        });
        if !mehrere && self.abstand == 0. {
            return;
        }
        ui.menu_button("Geschossabstand",|ui|{
            ui.set_max_width(294.);
            ui.small("Nur im Bild · Geschosse nach oben auseinanderziehen. Maße, Punktlager und starre Anschlüsse bleiben am ungeteilten Modell.");
            let mut gap=self.abstand;
            ui.add(Slider::new(&mut gap,0.0..=10.).suffix(" m").max_decimals(2));
            if ui.button("Originale Höhen").clicked(){gap=0.;}
            if gap!=self.abstand{
                self.abstand=gap;
                self.filter.clear();
                self.schnitt=None;
                self.sicht.box3d=None;
                self.sicht.entwurf=None;
                self.solo=false;
                self.einpassen();
            }
        });
    }
    pub(super) fn originalhoehe(&mut self, d: &Daten) {
        if self.abstand <= 0. {
            return;
        }
        if !self.bauteilsicht()
            || self.vergleicht()
            || d.vorschau
            || d.p.bezug.beispiel
            || self.entwurf.aktiv()
            || self.schnitt.is_some()
            || self.sicht.box3d.is_some()
            || self.solo
            || !self.filter.is_empty()
        {
            self.abstand = 0.;
            let ziel = self.fokus.take();
            self.einpassen();
            self.fokus = ziel;
        }
    }
}

fn zuordnung<'a>(d: &Daten<'a>) -> BTreeMap<&'a str, usize> {
    let s = d.system;
    let p = d.p;
    let mut ids = BTreeMap::new();
    if !p.lokal() {
        let quelle = p
            .teile
            .iter()
            .map(|q| (q.token.as_str(), q))
            .collect::<BTreeMap<_, _>>();
        for t in &s.teile {
            let zuordnung = quelle
                .get(t.id.as_str())
                .filter(|q| p.ebenen.get(q.geschoss) == Some(&t.geschoss));
            if let Some(q) = zuordnung {
                let ix = if q.art == "Dach" && q.geschoss + 1 == p.ebenen.len() {
                    p.ebenen.len()
                } else {
                    q.geschoss
                };
                ids.insert(t.id.as_str(), ix);
            } else {
                let mut g = p
                    .ebenen
                    .iter()
                    .enumerate()
                    .filter(|(_, name)| **name == t.geschoss && !name.is_empty());
                if let Some((ix, _)) = g.next().filter(|_| g.next().is_none()) {
                    ids.insert(t.id.as_str(), ix);
                }
            }
        }
    } else {
        // Lokale Modelle haben keinen PLAN-Geschossindex. Gleich hohe
        // Unterkanten erhalten dieselbe Stufe. Die Reihenfolge ist nur grafisch.
        let mut z = BTreeMap::<&str, f64>::new();
        for t in &s.teile {
            if t.geschoss.trim().is_empty() {
                continue;
            }
            if let Some(u) = t
                .eckpunkte()
                .iter()
                .map(|p| p[2])
                .filter(|x| x.is_finite())
                .min_by(f64::total_cmp)
            {
                let wert = z.entry(&t.geschoss).or_insert(u);
                *wert = wert.min(u);
            }
        }
        let mut stufen = z.values().copied().collect::<Vec<_>>();
        stufen.sort_by(f64::total_cmp);
        stufen.dedup_by(|a, b| (*a - *b).abs() < 1e-6);
        for t in &s.teile {
            if let Some(h) = z.get(t.geschoss.as_str()) {
                let index = stufen.partition_point(|u| *u < *h - 1e-6);
                ids.insert(t.id.as_str(), index);
            }
        }
    }
    ids
}
impl Szene {
    pub(super) fn spreizen(&mut self, d: &Daten, gap: f64) {
        if gap <= 0. {
            return;
        }
        self.original_z = Some(
            szene::grenzen(
                self.flaechen
                    .iter()
                    .flat_map(|x| x.0)
                    .chain(self.linien.iter().flat_map(|x| x.0))
                    .chain(self.marken.iter().map(|m| m.p)),
            )
            .0[2],
        );
        let ids = zuordnung(d);
        let mut offen = BTreeSet::new();
        let delta = |id: &str| ids.get(id).copied().unwrap_or_default() as f64 * gap;
        let mut dz = vec![0.];
        for t in &mut self.obj {
            let h = delta(&t.id);
            dz.push(h);
            if !ids.contains_key(t.id.as_str()) && !t.id.is_empty() && !self.fachfarben {
                offen.insert(t.id.clone());
            }
            if h != 0. {
                t.info.push_str(&format!(
                    "\nNur im Bild um {h:.2} m angehoben · Angaben in Originalkoordinaten"
                ));
            }
        }
        if !offen.is_empty() {
            self.offen.push(format!(
                "Ohne eindeutiges Geschoss auf Originalhöhe · {}",
                offen.into_iter().collect::<Vec<_>>().join(", ")
            ));
        }
        for (f, _, id) in &mut self.flaechen {
            for q in f {
                q[2] += dz[*id as usize];
            }
        }
        for (e, _, id, _) in &mut self.linien {
            for q in e {
                q[2] += dz[*id as usize];
            }
        }
        for m in &mut self.marken {
            m.p[2] += dz[m.id as usize];
        }
        for (q, id) in &mut self.namen {
            q[2] += delta(id);
        }
        for (q, _, id) in &mut self.beschriftung {
            q[2] += dz[*id as usize];
        }
        self.fang.clear();
    }
}
