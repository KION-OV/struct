//! Ausschnitt für die Zeichnung. Die sechs Grenzen und der Ausblendzustand
//! werden niemals in den FEM- oder PLAN-Stand geschrieben.
use super::*;
use std::collections::BTreeSet;

#[derive(Default)]
pub(super) struct Ausschnitt {
    pub aus: BTreeSet<String>,
    pub glas: Option<String>,
    pub box3d: Option<[Punkt; 2]>,
    pub entwurf: Option<[Punkt; 2]>,
    rand: f64,
}
impl Ausschnitt {
    pub fn aktiv(&self) -> bool {
        !self.aus.is_empty() || self.glas.is_some() || self.box3d.is_some()
    }
    pub fn reset(&mut self) {
        self.aus.clear();
        self.glas = None;
        self.box3d = None;
        self.entwurf = None;
    }
    pub fn zeigen(&mut self, id: &str) {
        self.aus.remove(id);
        if self.glas.as_deref() == Some(id) {
            self.glas = None
        }
    }
    fn umfang(&self, z: &Szene, id: Option<&str>) -> Option<[Punkt; 2]> {
        let ziel = |nr| id.is_none_or(|s| z.objekt(nr).is_some_and(|t| t.id == s));
        let p = z
            .flaechen
            .iter()
            .filter(|x| ziel(x.2))
            .flat_map(|x| x.0)
            .chain(z.linien.iter().filter(|x| ziel(x.2)).flat_map(|x| x.0))
            .chain(z.marken.iter().filter(|m| ziel(m.id)).map(|m| m.p));
        let mut a = [f64::INFINITY; 3];
        let mut b = [f64::NEG_INFINITY; 3];
        for q in p {
            for j in 0..3 {
                a[j] = a[j].min(q[j]);
                b[j] = b[j].max(q[j]);
            }
        }
        let d = [self.rand.max(0.001); 3];
        a[0].is_finite().then(|| [minus(a, d), plus(b, d)])
    }
    pub fn objekt(&mut self, ui: &mut Ui, wahl: Option<&str>) {
        if let Some(id) = wahl.filter(|id| !id.is_empty()) {
            ui.horizontal_wrapped(|ui| {
                let weg = self.aus.contains(id);
                if ui
                    .button(if weg { "Einblenden" } else { "Ausblenden" })
                    .clicked()
                {
                    self.zeigen(id);
                    if !weg {
                        self.aus.insert(id.into());
                    }
                    ui.close_menu()
                }
                let glas = self.glas.as_deref() == Some(id);
                if ui
                    .button(if glas { "Deckend" } else { "Transparent" })
                    .on_hover_text("Auswahl als Referenz zeigen und dahinter wählen")
                    .clicked()
                {
                    self.aus.remove(id);
                    self.glas = (!glas).then(|| id.to_owned());
                    ui.close_menu();
                }
            });
        }
        if self.glas.is_some() || !self.aus.is_empty() {
            let n = self.aus.len() + usize::from(self.glas.is_some());
            if ui
                .button(if n == 1 {
                    "Bauteil wieder sichtbar".into()
                } else {
                    format!("{n} Bauteile wieder sichtbar")
                })
                .clicked()
            {
                self.aus.clear();
                self.glas = None;
                ui.close_menu()
            }
        }
    }
    pub fn menue(&mut self, ui: &mut Ui, z: &Szene, wahl: Option<&str>) -> bool {
        let mut einpassen = false;
        ui.menu_button(
            if self.box3d.is_none() {
                "Schnittbox"
            } else {
                "Schnittbox aktiv"
            },
            |ui| {
                ui.set_max_width(347.);
                ui.strong("Räumlicher Ausschnitt · m");
                ui.small("Projektachsen XYZ · nur Darstellung");
                ui.horizontal_wrapped(|ui| {
                    ui.add(
                        DragValue::new(&mut self.rand)
                            .speed(0.02)
                            .range(0. ..=10000.)
                            .prefix("Rand ")
                            .suffix(" m"),
                    );
                    if ui
                        .button("Sichtbares")
                        .on_hover_text("Grenzen aus der aktuell sichtbaren Geometrie ermitteln")
                        .clicked()
                    {
                        self.entwurf = self.umfang(z, None);
                    }
                    if ui
                        .add_enabled(wahl.is_some(), Button::new("Um Auswahl"))
                        .clicked()
                    {
                        self.entwurf = self.umfang(z, wahl);
                    }
                });
                if let Some([a, b]) = &mut self.entwurf {
                    Grid::new("3d-box").num_columns(3).show(ui, |ui| {
                        ui.label("");
                        ui.label("Von");
                        ui.label("Bis");
                        ui.end_row();
                        for (j, n) in ["X", "Y", "Z"].iter().enumerate() {
                            ui.strong(*n);
                            for v in [&mut a[j], &mut b[j]] {
                                ui.add(
                                    DragValue::new(v)
                                        .speed(0.005)
                                        .max_decimals(5)
                                        .range(-1e6..=1e6),
                                );
                            }
                            ui.end_row();
                        }
                    });
                    let ok =
                        (0..3).all(|j| a[j].is_finite() && b[j].is_finite() && b[j] - a[j] > 1e-5);
                    if !ok {
                        ui.colored_label(RED, "Jede Untergrenze muss unter der Obergrenze liegen.");
                    }
                    if ui.add_enabled(ok, Button::new("Box anwenden")).clicked() {
                        self.box3d = Some([*a, *b]);
                        einpassen = true;
                        ui.close_menu();
                    }
                } else {
                    ui.label("Mit „Sichtbares“ oder „Um Auswahl“ die Grenzen einsetzen.");
                }
                if self.box3d.is_some() && ui.button("Box lösen").clicked() {
                    self.box3d = None;
                    einpassen = true;
                    ui.close_menu();
                }
            },
        );
        einpassen
    }
}
fn enthaelt([a, b]: [Punkt; 2], p: Punkt) -> bool {
    (0..3).all(|j| p[j] >= a[j] - 1e-8 && p[j] <= b[j] + 1e-8)
}
/// Einmalig beim Übernehmen schneiden. Danach greifen Bild, Auswahl und
/// Einpassen auf identische Primitiven zu. Die bewegliche Ebene bleibt frei.
impl Szene {
    pub(super) fn boxen(&mut self, grenzen: [Punkt; 2], koerper: bool, stahl: bool) {
        let n = self.flaechen.len();
        if koerper || stahl {
            for j in 0..3 {
                for i in 0..2 {
                    self.schnittkontur((j, grenzen[i][j], i == 0), stahl, n);
                }
            }
        }
        let [a, b] = grenzen;
        let mut alt = std::mem::take(&mut self.flaechen);
        self.flaechen.reserve(alt.len().min(75000));
        for (tri, c, id) in alt.drain(..) {
            if tri.iter().all(|&p| enthaelt(grenzen, p)) {
                self.flaechen.push((tri, c, id));
                continue;
            }
            if (0..3).any(|j| tri.iter().all(|q| q[j] < a[j]) || tri.iter().all(|q| q[j] > b[j])) {
                continue;
            }
            let mut poly = tri.to_vec();
            for j in 0..3 {
                poly = lastbild::schneiden(&poly, |p| p[j] - a[j]);
                poly = lastbild::schneiden(&poly, |p| b[j] - p[j]);
            }
            for i in 2..poly.len() {
                let [x, y, z] = [poly[0], poly[i - 1], poly[i]];
                if norm(kreuz(minus(y, x), minus(z, x))) > 1e-14 {
                    self.flaechen.push(([x, y, z], c, id))
                }
            }
        }
        self.linien.retain_mut(|(p, ..)| {
            for j in 0..3 {
                for (h, k) in [(a[j], 1.), (b[j], -1.)] {
                    let u = (p[0][j] - h) * k;
                    let v = (p[1][j] - h) * k;
                    if u < 0. && v < 0. {
                        return false;
                    }
                    if (u < 0.) != (v < 0.) {
                        let t = u / (u - v);
                        p[usize::from(v < 0.)] = plus(p[0], mal(minus(p[1], p[0]), t));
                    }
                }
            }
            true
        });
        self.marken.retain(|m| enthaelt(grenzen, m.p));
        self.fang.retain(|&p| enthaelt(grenzen, p));
        self.namen.retain(|(p, _)| enthaelt(grenzen, *p));
        self.beschriftung.retain(|(p, ..)| enthaelt(grenzen, *p));
        self.zahlen.retain(|(p, ..)| enthaelt(grenzen, *p));
        if self.flaechen.is_empty() && self.linien.is_empty() && self.marken.is_empty() {
            self.offen
                .push("Die Box enthält keine sichtbare Geometrie.".into());
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn box_beschneidet_zeichnung_und_fangpunkte() {
        let mut z = Szene::default();
        let a = [0., 0., -1.];
        let b = [2., 1., 1.];
        let c = [55, 76, 101];
        let id = z.teil("A", "Test".into(), None);
        z.vier(
            [[-1., -1., 0.], [3., -1., 0.], [3., 2., 0.], [-1., 2., 0.]],
            c,
            id,
        );
        z.linie([3., 0.5, 0.], [-1., 0.5, 0.], c, id, 1.);
        z.marke([1., 0., 2.], id, None, c, "△");
        z.fang = vec![[1., 0., 2.], b];
        z.boxen([a, b], false, false);
        assert!(z
            .flaechen
            .iter()
            .flat_map(|x| x.0)
            .all(|p| enthaelt([a, b], p)));
        let f = z
            .flaechen
            .iter()
            .map(|&([u, v, w], _, _)| 0.5 * norm(kreuz(minus(v, u), minus(w, u))))
            .sum::<f64>();
        assert!((f - 2.).abs() < 1e-10);
        assert_eq!(z.linien[0].0, [[2., 0.5, 0.], [0., 0.5, 0.]]);
        assert!(z.marken.is_empty());
        assert_eq!(z.fang, vec![b]);
    }
}
