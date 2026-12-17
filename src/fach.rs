//! Gemeinsamer Systemvorschlag und FEM für den eingebetteten Prüfkörper P27.
use crate::fem::{self, Fall, Lauf, Netz, Punkt};
use crate::{anzeige::*, design::*, plan::Plan};
use eframe::egui::*;
use serde::{Deserialize, Serialize};
use std::sync::{Arc, Mutex, OnceLock};
#[derive(Clone, Copy, Debug, Serialize, Deserialize, PartialEq, Eq, Hash)]
#[serde(deny_unknown_fields)]
struct Variante {
    n: usize,
    dick: bool,
    gelenk: bool,
}
impl Variante {
    fn netz(self) -> Result<Netz, String> {
        fem::aufbauen(self.n, self.dick)
    }
}
#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
#[serde(deny_unknown_fields)]
pub struct Fach {
    modell: Variante,
    vorgeschlagen: bool,
    rechnen: bool,
    last_a: i32,
    last_b: i32,
    vergroesserung: i32,
    winkel: i32,
    netzlinien: bool,
}
static START: OnceLock<(Variante, Arc<Lauf>)> = OnceLock::new();
impl Default for Fach {
    fn default() -> Self {
        let variante = START.get().map(|(v, _)| *v);
        Self {
            modell: variante.unwrap_or(Variante {
                n: 4,
                dick: false,
                gelenk: false,
            }),
            vorgeschlagen: variante.is_some(),
            rechnen: variante.is_some(),
            last_a: 100,
            last_b: 100,
            vergroesserung: 1400,
            winkel: 29,
            netzlinien: true,
        }
    }
}
pub fn kommando(n: usize, fenster: bool) -> Result<(), String> {
    let v = Variante {
        n,
        dick: false,
        gelenk: false,
    };
    let m = v.netz()?;
    let l = fem::rechnen(&m, false)?;
    let f = l.kombinieren(1., 1.)?;
    let (i, max) = f.spitze();
    println!(
        "{}",
        serde_json::json!({"fixtureOnly":true,"model":"P27","mesh":n,"nodes":m.punkte.len(),"members":m.staebe.len(),"shells":m.schalen.len(),"equations":l.anzahl,"maxMm":max,"maxId":i,"load":f.last,"reaction":f.reaktion,"uz04My_kNm":f.my,"supports":f.lager.len(),"residualBound":f.fehler})
    );
    if fenster {
        START
            .set((v, Arc::new(l)))
            .map_err(|_| "Es läuft bereits ein Rechenfall.")?
    }
    Ok(())
}
type Fertig = Option<Result<Arc<Lauf>, String>>;
type Job = Arc<Mutex<Fertig>>;
fn berechnung(ctx: &Context, v: Variante, m: Arc<Netz>) -> Fertig {
    let id = Id::new(("fem-p27", v));
    let state: Job = if let Some(z) = ctx.data(|d| d.get_temp::<Job>(id)) {
        z
    } else {
        let basis = START
            .get()
            .filter(|(k, _)| *k == v)
            .map(|(_, l)| Ok(l.clone()));
        let fertig = basis.is_some();
        let state = Arc::new(Mutex::new(basis));
        ctx.data_mut(|d| d.insert_temp(id, state.clone()));
        if !fertig {
            let z = state.clone();
            let c = ctx.clone();
            std::thread::spawn(move || {
                let ergebnis = std::panic::catch_unwind(|| fem::rechnen(&m, v.gelenk))
                    .unwrap_or_else(|_| Err("Rechenlauf abgebrochen.".into()))
                    .map(Arc::new);
                *z.lock().unwrap() = Some(ergebnis);
                c.request_repaint();
            });
        }
        state
    };
    let result = state.lock().unwrap().clone();
    result
}
impl Fach {
    pub fn gueltig(&self) -> bool {
        [2, 4, 6].contains(&self.modell.n)
            && (!self.rechnen || self.vorgeschlagen)
            && (0..=200).contains(&self.last_a)
            && (-200..=200).contains(&self.last_b)
            && (0..=4000).contains(&self.vergroesserung)
            && (-180..=180).contains(&self.winkel)
    }
    pub fn vorschlag(&self) -> Self {
        Self {
            vorgeschlagen: true,
            ..self.clone()
        }
    }
    fn lager(&self) -> &'static str {
        if self.modell.gelenk {
            "Gelenkig"
        } else {
            "Eingespannt"
        }
    }
    pub fn empfehlung(&self) -> String {
        let Ok(m) = self.modell.netz() else {
            return "Der PLAN-Teststand ist unvollständig. Systemvorschlag gesperrt.".into();
        };
        format!("Ich verbinde 36 Stützen, 54 Träger und 17 Dachstäbe mit zwei Decken und zwei Wänden. Für die {} Fußpunkte setze ich die Variante „{}“ an. Bitte Lagerung und Testlasten vor dem Rechnen prüfen.",m.lager.len(),self.lager())
    }
    pub fn fakten(&self) -> Vec<(&'static str, String)> {
        vec![
            ("Umfang", "111 Bauteile".into()),
            ("Idealisierung", "Stäbe + Schalen".into()),
            ("Auflager", self.lager().into()),
            (
                "Decken",
                if self.modell.dick {
                    "22 cm".into()
                } else {
                    "18 cm".into()
                },
            ),
        ]
    }
    pub fn zeigen(&mut self, ui: &mut Ui, _: &Plan) {
        let key = Id::new(("netz", self.modell.n, self.modell.dick));
        let m = if let Some(m) = ui.ctx().data(|d| d.get_temp::<Arc<Netz>>(key)) {
            m
        } else {
            let Ok(m) = self.modell.netz() else {
                ui.colored_label(RED, "Netz konnte nicht aufgebaut werden.");
                return;
            };
            let m = Arc::new(m);
            ui.ctx().data_mut(|d| d.insert_temp(key, m.clone()));
            m
        };
        let ergebnis = if self.rechnen {
            berechnung(ui.ctx(), self.modell, m.clone())
        } else {
            None
        };
        let lauf = ergebnis.as_ref().and_then(|v| v.as_ref().ok());
        let varianten =
            lauf.map(|l| l.kombinieren(self.last_a as f64 / 100., self.last_b as f64 / 100.));
        let fall = varianten.as_ref().and_then(|v| v.as_ref().ok());
        let vierte = match fall {
            Some(f) => ("Max. |u|", format!("{} mm", zahl(f.spitze().1, 4))),
            None => ("Fußpunkte", m.lager.len().to_string()),
        };
        werte(
            ui,
            &[
                ("Knoten", m.punkte.len().to_string()),
                ("Stabelemente", m.staebe.len().to_string()),
                ("Schalen", m.schalen.len().to_string()),
                vierte,
            ],
        );
        zeichne(ui, &m, fall, self);
        let alt = self.modell;
        ui.horizontal_wrapped(|ui| {
            ui.label("Netz");
            for n in [2, 4, 6] {
                ui.selectable_value(&mut self.modell.n, n, format!("FE-0{n}"));
            }
            ui.separator();
            ui.label("Decke");
            ui.selectable_value(&mut self.modell.dick, false, "18 cm");
            ui.selectable_value(&mut self.modell.dick, true, "22 cm");
        });
        ui.horizontal_wrapped(|ui| {
            ui.label("Lager");
            ui.selectable_value(&mut self.modell.gelenk, false, "Eingespannt");
            ui.selectable_value(&mut self.modell.gelenk, true, "Gelenkig");
            ui.separator();
            ui.checkbox(&mut self.netzlinien, "Netz zeigen");
            ui.label("Blick");
            ui.add(
                DragValue::new(&mut self.winkel)
                    .range(-180..=180)
                    .suffix("°"),
            );
        });
        if self.modell != alt {
            self.vorgeschlagen = false;
            self.rechnen = false;
        }
        if !self.vorgeschlagen {
            if ui.button("Systemvorschlag im Modell ansehen").clicked() {
                *self = self.vorschlag();
            }
        } else if !self.rechnen {
            ui.label(txt("Alle Stützen, Träger, Dachstäbe, Wände und Decken werden gemeinsam berechnet. T1 wirkt vertikal, T2 in X-Richtung."));
            if primary(ui, "Gesamtes Modell berechnen").clicked() {
                self.rechnen = true;
            }
        } else {
            ui.horizontal_wrapped(|ui| {
                ui.label("T1 · vertikal");
                ui.add(DragValue::new(&mut self.last_a).range(0..=200).suffix(" %"));
                ui.label("T2 · seitlich");
                ui.add(
                    DragValue::new(&mut self.last_b)
                        .range(-200..=200)
                        .suffix(" %"),
                );
                ui.label("Anzeige");
                ui.add(
                    DragValue::new(&mut self.vergroesserung)
                        .speed(20)
                        .range(0..=4000)
                        .suffix("×"),
                );
            });
            match ergebnis.as_ref() {
                None => {
                    ui.horizontal(|ui| {
                        ui.spinner();
                        ui.label("Gesamtsystem wird gelöst …");
                    });
                }
                Some(Err(e)) => {
                    ui.colored_label(RED, e);
                }
                Some(Ok(l)) => {
                    if let Some(Ok(f)) = &varianten {
                        let (i, _) = f.spitze();
                        let moment = f.my.iter().flatten().map(|x| x.abs()).fold(0., f64::max);
                        ui.label(bold(
                            format!(
                                "{} Gleichungen · Maximum am Knoten {i} · |My| an UZ-04 bis {} kNm",
                                zahl(l.anzahl as f64, 0),
                                zahl(moment, 2)
                            ),
                            13.,
                        ));
                        ui.label(txt(format!("Summe der Auflagerkräfte in kN · X {}   Y {}   Z {}   ·   Testlasten ohne Eigengewicht",zahl(f.reaktion[0],1),zahl(f.reaktion[1],1),zahl(f.reaktion[2],1))));
                    } else {
                        ui.colored_label(
                            WARNUNG,
                            "Für ein Ergebnis mindestens eine Testlast wählen.",
                        );
                    }
                }
            }
            if ui.button("Zum System zurück").clicked() {
                self.rechnen = false;
            }
        }
    }
}
fn skala(k: f32) -> Color32 {
    let t = k.clamp(0., 1.) * 4.;
    let i = (t as usize).min(3);
    let farben = [
        [45., 92., 191.],
        [0., 181., 217.],
        [81., 218., 163.],
        [252., 211., 89.],
        [245., 93., 65.],
    ];
    let c = |j: usize| (farben[i][j] + (farben[i + 1][j] - farben[i][j]) * (t - i as f32)) as u8;
    Color32::from_rgb(c(0), c(1), c(2))
}
fn zeichne(ui: &mut Ui, m: &Netz, f: Option<&Fall>, fach: &mut Fach) {
    let (p, r, resp) = flaeche(ui, (flaechenhoehe(ui) + 30.).clamp(280., 530.), true);
    if resp.dragged() {
        fach.winkel =
            (fach.winkel + (resp.drag_delta().x * 0.7).round() as i32 + 180).rem_euclid(360) - 180;
    }
    let farbe = Color32::from_rgb(149, 184, 207);
    let winkel = (fach.winkel as f64).to_radians();
    let (s, c) = winkel.sin_cos();
    let proj = |[x, y, z]: Punkt| {
        let a = x - 15.;
        let b = y - 4.;
        let tief = s * a + c * b;
        [
            a * c - b * s,
            -0.39 * tief - 0.921 * z,
            0.921 * tief - 0.39 * z,
        ]
    };
    let punkte: Vec<_> = m
        .punkte
        .iter()
        .enumerate()
        .map(|(i, a)| {
            if let Some(res) = f {
                proj(std::array::from_fn(|j| {
                    a[j] + res.u[i][j] * fach.vergroesserung as f64 / 1000.
                }))
            } else {
                proj(*a)
            }
        })
        .collect();
    let ext = |j: usize| {
        punkte
            .iter()
            .fold((f64::INFINITY, f64::NEG_INFINITY), |(a, b), u| {
                (a.min(u[j]), b.max(u[j]))
            })
    };
    let (x0, x1) = ext(0);
    let (y0, y1) = ext(1);
    let zoom = ((r.width() - 30.) as f64 / (x1 - x0)).min((r.height() - 68.) as f64 / (y1 - y0));
    let screen = |v: [f64; 3]| {
        r.center()
            + vec2(
                ((v[0] - (x0 + x1) / 2.) * zoom) as f32,
                ((v[1] - (y0 + y1) / 2.) * zoom) as f32,
            )
    };
    let punkt = |i: usize| screen(punkte[i]);
    let peak = f.map(|q| q.spitze()).unwrap_or((0, 1.));
    let color = |i: usize| f.map_or(0., |o| (fem::norm(o.u[i]) / peak.1.max(1e-14)) as f32);
    for a in -1..=6 {
        let x = 6. * a as f64;
        p.line_segment(
            [screen(proj([x, -2., 0.])), screen(proj([x, 10., 0.]))],
            Stroke::new(0.7_f32, Color32::from_rgb(43, 68, 87)),
        );
    }
    for a in -1..=3 {
        let y = 4. * a as f64;
        p.line_segment(
            [screen(proj([-4., y, 0.])), screen(proj([34., y, 0.]))],
            Stroke::new(0.7_f32, Color32::from_rgb(43, 68, 87)),
        );
    }
    let mut draw = vec![];
    for (q, _, id) in &m.schalen {
        let level = q.iter().map(|i| punkte[*i][2]).sum::<f64>() / 4.;
        let t = q.iter().map(|i| color(*i)).sum::<f32>() / 4.;
        let fill = if f.is_some() {
            skala(t)
        } else if id.starts_with("Wand") {
            Color32::from_rgb(43, 137, 156)
        } else {
            Color32::from_rgb(64, 100, 134)
        };
        let line = if fach.netzlinien {
            Stroke::new(0.7_f32, Color32::from_rgba_unmultiplied(171, 219, 239, 149))
        } else {
            Stroke::NONE
        };
        draw.push((
            level,
            Shape::convex_polygon(q.map(punkt).to_vec(), fill, line),
        ));
    }
    for (a, b, _, _, id) in &m.staebe {
        let col = if f.is_some() {
            skala((color(*a) + color(*b)) / 2.)
        } else if id.starts_with("S-") {
            AQUA
        } else {
            WHITE
        };
        let w: f32 = if id.starts_with("S-") {
            3.
        } else if id.starts_with("D-") {
            2.5
        } else {
            1.8
        };
        let level = (punkte[*a][2] + punkte[*b][2]) / 2. - 0.06;
        draw.push((
            level,
            Shape::line_segment([punkt(*a), punkt(*b)], Stroke::new(w, col)),
        ));
    }
    draw.sort_by(|a, b| b.0.total_cmp(&a.0));
    p.extend(draw.into_iter().map(|(_, s)| s));
    for n in &m.lager {
        let a = punkt(*n);
        p.add(Shape::convex_polygon(
            vec![a, a + vec2(-4., 6.), a + vec2(4., 6.)],
            Color32::from_rgb(254, 202, 99),
            Stroke::NONE,
        ));
    }
    let titel = if f.is_some() {
        "Verschiebung |u| · mm"
    } else if fach.vorgeschlagen {
        "Systemvorschlag · P27"
    } else {
        "Tragmodell · P27"
    };
    p.text(r.left_top(), Align2::LEFT_TOP, titel, sem(13.), WHITE);
    p.text(
        r.right_top(),
        Align2::RIGHT_TOP,
        format!("FE-0{}  /  Gesamtmodell", fach.modell.n),
        sem(12.),
        farbe,
    );
    if f.is_some() {
        p.circle_stroke(punkt(peak.0), 6., Stroke::new(1.7_f32, WHITE));
        let dy = r.bottom() - 12.;
        let w = (r.width() - 207.).clamp(100., 235.);
        p.text(
            pos2(r.left(), dy),
            Align2::LEFT_CENTER,
            "0",
            sem(12.),
            WHITE,
        );
        for i in 0..80 {
            p.rect_filled(
                Rect::from_min_size(
                    pos2(r.left() + 15. + w * i as f32 / 80., dy - 4.),
                    vec2(w / 80. + 0.7, 8.),
                ),
                0,
                skala(i as f32 / 79.),
            );
        }
        p.text(
            pos2(r.left() + w + 23., dy),
            Align2::LEFT_CENTER,
            zahl(peak.1, 4),
            sem(12.),
            WHITE,
        );
        p.text(
            pos2(r.right(), dy),
            Align2::RIGHT_CENTER,
            format!("Verformung {}×", fach.vergroesserung),
            sem(12.),
            farbe,
        );
    } else {
        p.text(
            r.left_bottom(),
            Align2::LEFT_BOTTOM,
            "Gelb · Auflager     Türkis · Stützen",
            sem(12.),
            farbe,
        );
        p.text(
            r.right_bottom(),
            Align2::RIGHT_BOTTOM,
            "Ziehen zum Drehen",
            sem(12.),
            farbe,
        );
    }
}
pub fn pruefe(p: &Plan) -> String {
    format!("PLAN liefert {} Wände und {} Zeichenobjekte. Tragfunktion, Geschossbezug, Steifigkeiten, Verbindungen, Lager und Lasten sind vor einer Simulation an diesem Projekt zu klären. Der FEM-Lauf bleibt auf P27 begrenzt.",p.anzahl("Wand"),p.teile.len())
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn system_vor_berechnung() {
        let f = Fach::default();
        assert!(!f.vorgeschlagen);
        let g = f.vorschlag();
        assert!(g.vorgeschlagen && !g.rechnen);
        assert!(Fach { rechnen: true, ..g }.gueltig());
        assert!(!Fach { rechnen: true, ..f }.gueltig());
    }
}
