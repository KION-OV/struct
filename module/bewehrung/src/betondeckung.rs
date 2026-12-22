//! Kopplung der Deckungsprüfung an die reale Lage der Bewehrung.
//! Bei identischen Durchmessern derselben Gruppe ist die geringste Deckung maßgebend.
use crate::deckung::{self, Eingabe, Ergebnis, Kontext, Seite};
use eframe::egui;
type R<T> = Result<T, String>;
#[derive(Default)]
pub struct Geometrie {
    seiten: Vec<Seite>,
    innen: Vec<Vec<f64>>,
}
impl Geometrie {
    /// Je Gruppe Durchmesser, Abstand der Stahloberfläche vom Beton und
    /// optional der von dieser Seite aus relevante Achsabstand für den Brand.
    pub fn zufuegen(&mut self, name: &str, gruppen: &[(f64, f64, Option<f64>)]) -> R<()> {
        if gruppen.is_empty()
            || gruppen.iter().any(|&(d, c, a)| {
                d <= 0.
                    || !d.is_finite()
                    || !c.is_finite()
                    || c < -1e-6
                    || a.is_some_and(|x| !x.is_finite() || x <= 0.)
            })
        {
            return Err(format!(
                "{name} · Die Bewehrung fehlt oder liegt außerhalb des Betons."
            ));
        }
        let ist = gruppen
            .iter()
            .map(|g| g.1)
            .fold(f64::INFINITY, f64::min)
            .max(0.);
        self.innen
            .push(gruppen.iter().map(|g| (g.1 - ist).max(0.)).collect());
        self.seiten.push(Seite {
            name: name.into(),
            ist_mm: ist,
            staebe_mm: gruppen.iter().map(|v| v.0).collect(),
            achsabstand_mm: gruppen.iter().filter_map(|v| v.2).min_by(f64::total_cmp),
        });
        Ok(())
    }
    fn kontext<'a>(&'a self, land: &'a str, region: &'a str, name: &'a str) -> Kontext<'a> {
        Kontext {
            land,
            region,
            name,
            seiten: &self.seiten,
        }
    }
    fn abgleich(&self, v: &Eingabe) -> R<()> {
        for (s, l) in self.seiten.iter().zip(&self.innen) {
            v.lage(&s.name, l)?
        }
        Ok(())
    }
    pub fn pruefen(
        &self,
        v: &Eingabe,
        land: &str,
        region: &str,
        name: &str,
        fck: f64,
        dg: Option<f64>,
    ) -> R<Ergebnis> {
        v.abgleich(fck, dg)?;
        self.abgleich(v)?;
        deckung::rechnen(v, &self.kontext(land, region, name))
    }
    pub fn zeigen(
        &self,
        ui: &mut egui::Ui,
        v: &mut Option<Eingabe>,
        land: &str,
        region: &str,
        name: &str,
    ) {
        let k = self.kontext(land, region, name);
        ui.collapsing("Gemessene Deckung und Lagen", |ui| {
            for (s, l) in self.seiten.iter().zip(&self.innen) {
                ui.strong(&s.name);
                ui.horizontal_wrapped(|ui| {
                    for (j, (&d, &rueck)) in s.staebe_mm.iter().zip(l).enumerate() {
                        ui.label(format!(
                            "{} · Ø {d:.1} mm · Deckung {:.2} mm · innen {rueck:.2} mm",
                            j + 1,
                            s.ist_mm + rueck
                        ));
                    }
                });
            }
        });
        if let Some(q) = v.as_ref() {
            if let Err(m) = self.abgleich(q) {
                ui.colored_label(ui.visuals().warn_fg_color, m);
                if ui.button("Lagen aus der Verlegung übernehmen").clicked() {
                    let r = self
                        .seiten
                        .iter()
                        .zip(&self.innen)
                        .try_fold(q.clone(), |a, (s, row)| a.mit_lagen(&s.name, row));
                    match r {
                        Ok(x) => *v = Some(x),
                        Err(e) => {
                            ui.colored_label(ui.visuals().error_fg_color, e);
                        }
                    }
                }
            }
        }
        deckung::zeigen(ui, v, &k);
    }
    #[cfg(test)]
    pub(crate) fn beispiel(&self, land: &str, region: &str, name: &str) -> Eingabe {
        deckung::pruefeingabe_mit_lagen(&self.kontext(land, region, name), &self.innen)
    }
}
pub fn unvollstaendig(ui: &mut egui::Ui, v: &mut Option<Eingabe>, e: String) {
    ui.colored_label(ui.visuals().error_fg_color, e);
    if v.is_some() && ui.button("Prüfung der Betondeckung entfernen").clicked() {
        *v = None
    }
}
