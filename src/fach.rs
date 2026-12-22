//! Gemeinsamer Systemvorschlag und FEM für den eingebetteten Prüfkörper P27.
use crate::fem::{self, Fall, Lauf, Netz, Punkt};
use crate::{anzeige::*, design::*, plan::Plan};
use eframe::egui::*;
use serde::{Deserialize, Serialize};
use std::sync::atomic::{AtomicBool, Ordering};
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
    #[serde(default)]
    pub bilanz: crate::bilanz::Bilanz,
    modell: Variante,
    vorgeschlagen: bool,
    rechnen: bool,
    last_a: i32,
    last_b: i32,
    vergroesserung: i32,
    winkel: i32,
    netzlinien: bool,
    #[serde(default)]
    kombinationen: Vec<[i32; 2]>,
}
static START: OnceLock<(Variante, Arc<Lauf>)> = OnceLock::new();
impl Default for Fach {
    fn default() -> Self {
        let variante = START.get().map(|(v, _)| *v);
        Self {
            bilanz: crate::bilanz::Bilanz::start(variante.is_some()),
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
            kombinationen: vec![],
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
        serde_json::json!({"fixtureOnly":true,"model":"P27","mesh":n,"nodes":m.punkte.len(),"members":m.staebe.len(),"shells":m.schalen.len(),"equations":l.anzahl,"maxMm":max,"maxId":i,"load":f.last,"reaction":f.reaktion,"memberResult":bauteil(&Plan::beispiel(),&m,&f)?,"uz04My_kNm":f.my,"supports":f.lager.len(),"residualBound":f.fehler})
    );
    if fenster {
        START
            .set((v, Arc::new(l)))
            .map_err(|_| "Es läuft bereits ein Rechenfall.")?
    }
    Ok(())
}
type Fertig = Option<Result<Arc<Lauf>, String>>;
type Job = (Arc<Mutex<Fertig>>, Arc<AtomicBool>);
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
        let state = (
            Arc::new(Mutex::new(basis)),
            Arc::new(AtomicBool::new(false)),
        );
        ctx.data_mut(|d| d.insert_temp(id, state.clone()));
        if !fertig {
            let z = state.clone();
            let c = ctx.clone();
            std::thread::spawn(move || {
                let ergebnis = std::panic::catch_unwind(|| fem::mit_abbruch(&m, v.gelenk, &z.1))
                    .unwrap_or_else(|_| Err("Rechenlauf abgebrochen.".into()))
                    .map(Arc::new);
                *z.0.lock().unwrap() = Some(ergebnis);
                c.request_repaint();
            });
        }
        state
    };
    let result = state.0.lock().unwrap().clone();
    result
}
impl Fach {
    pub fn anzeige(&mut self, ui: &mut Ui) {
        ui.horizontal_wrapped(|ui| {
            ui.label("Anzeige");
            ui.add(
                DragValue::new(&mut self.vergroesserung)
                    .range(0..=4000)
                    .suffix("×"),
            );
            ui.checkbox(&mut self.netzlinien, "Netz");
            ui.add(
                DragValue::new(&mut self.winkel)
                    .range(-180..=180)
                    .suffix("°"),
            );
        });
    }
    pub fn passt(&self, p: &Plan) -> bool {
        self.bilanz.valide(p)
            && (!self.rechnen || self.modell.netz().is_ok_and(|m| self.bilanz.bereit(p, &m)))
    }
    pub fn gueltig(&self) -> bool {
        self.kombinationen.len() <= 100
            && self.kombinationen.iter().all(|[a, b]| {
                (0..=200).contains(a) && (-200..=200).contains(b) && (*a != 0 || *b != 0)
            })
            && [2, 4, 6].contains(&self.modell.n)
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
    pub fn zeigen(
        &mut self,
        ui: &mut Ui,
        plan: &Plan,
        wahl: &mut Option<String>,
        raum: &mut crate::raum::Raum,
    ) {
        ui.collapsing("Objektbilanz und Annahmen · alle Geschosse", |ui| {
            self.bilanz.zeigen(ui, plan, wahl)
        });
        let key = Id::new(("netz", self.modell.n, self.modell.dick));
        let m = if let Some(m) = ui.ctx().data(|d| d.get_temp::<Arc<Netz>>(key)) {
            m
        } else {
            let Ok(m) = self.modell.netz() else {
                ui.colored_label(RED, "Netz konnte nicht aufgebaut werden.");
                return;
            };
            if let Err(e) = m.pruefen() {
                ui.colored_label(RED, e);
                return;
            }
            let m = Arc::new(m);
            ui.ctx().data_mut(|d| d.insert_temp(key, m.clone()));
            m
        };
        let bereit = self.bilanz.bereit(plan, &m);
        if !bereit {
            self.rechnen = false;
        }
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
        let key = format!(
            "P27-{:?}-{}-{}-{}",
            self.modell,
            self.last_a,
            self.last_b,
            fall.is_some()
        );
        raum.zeigen(
            ui,
            crate::raum::Daten {
                gesamt: None,
                formen: vec![],
                stand: None,
                p: plan,
                system: &Default::default(),
                netz: Some(&m),
                lauf: None,
                probe: fall,
                fall: 0,
                vorschau: false,
            },
            wahl,
            &key,
            if fall.is_some() { 4 } else { 3 },
        );
        ui.collapsing("Weitere P27-Projektion", |ui| {
            zeichne(ui, &m, fall, self, wahl, bereit)
        });
        if let (Some(l), Some(f)) = (lauf, fall) {
            self.ergebnis(ui, &m, l, f, wahl);
        }

        ui.collapsing("Lasten und Referenzfälle", |ui| {
            crate::last::anzeigen(ui, &m)
        });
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
            self.bilanz.lager = false;
            self.bilanz.waende = [false; 2];
            self.vorgeschlagen = false;
            self.rechnen = false;
        }
        if !self.vorgeschlagen {
            if ui.button("Systemvorschlag im Modell ansehen").clicked() {
                *self = self.vorschlag();
            }
        } else if !self.rechnen {
            ui.label(txt("Alle Stützen, Träger, Dachstäbe, Wände und Decken werden gemeinsam berechnet. T1 wirkt vertikal, T2 in X-Richtung."));
            ui.horizontal_wrapped(|ui| {
                for i in 0..2 {
                    ui.checkbox(
                        &mut self.bilanz.waende[i],
                        format!("Wand-{} als Scheibe", i + 1),
                    );
                }
                let lager = self.lager();
                ui.checkbox(
                    &mut self.bilanz.lager,
                    format!("Fußlager geprüft · {lager}"),
                );
            });
            if !self.bilanz.bereit(plan, &m) {
                ui.colored_label(WARNUNG,"Rechnung gesperrt. Wandscheiben, Lager und Objektbilanz prüfen. Nur die P27-Testannahmen sind rechenbar.");
            } else if primary(ui, "Gesamtes Modell berechnen").clicked() {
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
            ui.horizontal_wrapped(|ui| {
                let k = [self.last_a, self.last_b];
                if ui
                    .add_enabled(
                        k != [0, 0]
                            && self.kombinationen.len() < 100
                            && !self.kombinationen.contains(&k),
                        Button::new("Kombination merken"),
                    )
                    .clicked()
                {
                    self.kombinationen.push(k)
                }
                for (i, &[a, b]) in self.kombinationen.iter().enumerate() {
                    if ui
                        .selectable_label(k == [a, b], format!("K{} · {a} / {b} %", i + 1))
                        .clicked()
                    {
                        self.last_a = a;
                        self.last_b = b;
                    }
                }
            });
            match ergebnis.as_ref() {
                None => {
                    ui.horizontal(|ui| {
                        ui.spinner();
                        ui.label("Gesamtsystem wird gelöst …");
                        if ui.button("Abbrechen").clicked() {
                            let id = Id::new(("fem-p27", self.modell));
                            ui.ctx().data_mut(|d| {
                                if let Some(job) = d.get_temp::<Job>(id) {
                                    job.1.store(true, Ordering::Relaxed);
                                }
                                d.remove::<Job>(id);
                            });
                            self.rechnen = false;
                        }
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
pub fn zeichne(
    ui: &mut Ui,
    m: &Netz,
    f: Option<&Fall>,
    fach: &mut Fach,
    wahl: &mut Option<String>,
    bereit: bool,
) {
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
    if m.faelle.is_empty() {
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
    }
    if let Some(pos) = resp.interact_pointer_pos().filter(|_| resp.clicked()) {
        let mut dist = 7.;
        let mut hit = None;
        for (a, b, _, _, id) in &m.staebe {
            let x = punkt(*a);
            let d = punkt(*b) - x;
            let z = x + d * ((pos - x).dot(d) / d.length_sq().max(0.001)).clamp(0., 1.);
            if pos.distance(z) < dist {
                dist = pos.distance(z);
                hit = Some(id)
            }
        }
        for a in &m.arme {
            let x = punkt(a.bezug);
            let d = punkt(a.ende) - x;
            let z = x + d * ((pos - x).dot(d) / d.length_sq().max(0.001)).clamp(0., 1.);
            if pos.distance(z) <= dist {
                dist = pos.distance(z);
                hit = Some(&a.id);
            }
        }
        if hit.is_none() {
            hit = m
                .schalen
                .iter()
                .filter(|(q, _, _)| {
                    let e: Vec<_> = q.iter().copied().map(punkt).collect();
                    let cross: Vec<_> = (0..e.len())
                        .map(|i| (e[(i + 1) % e.len()] - e[i]).rot90().dot(pos - e[i]))
                        .collect();
                    cross.iter().all(|v| *v >= 0.) || cross.iter().all(|v| *v <= 0.)
                })
                .min_by(|a, b| punkte[a.0[0]][2].total_cmp(&punkte[b.0[0]][2]))
                .map(|s| &s.2);
        }
        if let Some(id) = hit {
            *wahl = Some(id.clone());
        }
    }
    let mut draw = vec![];
    for (q, _, id) in &m.schalen {
        let level = q.iter().map(|i| punkte[*i][2]).sum::<f64>() / q.len() as f64;
        let t = q.iter().map(|i| color(*i)).sum::<f32>() / q.len() as f32;
        let fill = if f.is_some() {
            skala(t)
        } else if id.starts_with("Wand") {
            Color32::from_rgb(43, 137, 156)
        } else {
            Color32::from_rgb(64, 100, 134)
        };
        let line = if wahl.as_ref() == Some(id) {
            Stroke::new(1.4_f32, Color32::GOLD)
        } else if fach.netzlinien {
            Stroke::new(0.7_f32, Color32::from_rgba_unmultiplied(171, 219, 239, 149))
        } else {
            Stroke::NONE
        };
        draw.push((
            level,
            Shape::convex_polygon(q.iter().copied().map(punkt).collect(), fill, line),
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
            Shape::line_segment(
                [punkt(*a), punkt(*b)],
                if wahl.as_ref() == Some(id) {
                    Stroke::new(4_f32, Color32::GOLD)
                } else {
                    Stroke::new(w, col)
                },
            ),
        ));
    }
    draw.sort_by(|a, b| b.0.total_cmp(&a.0));
    p.extend(draw.into_iter().map(|(_, s)| s));
    for a in &m.arme {
        let col = if wahl.as_ref() == Some(&a.id) {
            Color32::GOLD
        } else {
            Color32::from_rgb(255, 136, 59)
        };
        p.line_segment([punkt(a.bezug), punkt(a.ende)], Stroke::new(3_f32, col));
        p.circle_stroke(punkt(a.bezug), 5., Stroke::new(1.7_f32, col));
    }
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
    } else if !m.faelle.is_empty() {
        "Tragmodell · Entwurf"
    } else if fach.vorgeschlagen {
        "Systemvorschlag · P27"
    } else {
        "Tragmodell · P27"
    };
    p.text(r.left_top(), Align2::LEFT_TOP, titel, sem(13.), WHITE);
    p.text(
        r.right_top(),
        Align2::RIGHT_TOP,
        if !m.faelle.is_empty() {
            format!("{} Knoten", m.punkte.len())
        } else {
            format!(
                "FE-0{} · {}",
                fach.modell.n,
                if bereit { "Gesamtmodell" } else { "Entwurf" }
            )
        },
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
    format!("Lokale Regel · Reine Linien, Maße und Kreise ohne Tragzuordnung als nichttragend einordnen. Manuelle Sperren bleiben erhalten. PLAN liefert {} Wände und {} Zeichenobjekte. Tragfunktion, Geschossbezug, Steifigkeiten, Verbindungen, Lager und Lasten sind vor einer Simulation an diesem Projekt zu klären. Die Rechnung erfordert ein geprüftes Fachmodell.",p.anzahl("Wand"),p.teile.len())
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

impl Fach {
    fn ergebnis(&mut self, ui: &mut Ui, m: &Netz, l: &Lauf, f: &Fall, wahl: &mut Option<String>) {
        let id = wahl.as_deref().unwrap_or("UZ-04");
        let mut knoten = std::collections::BTreeSet::new();
        let mut staebe = vec![];
        let mut flaechen = vec![];
        for (i, (a, b, _, _, s)) in m.staebe.iter().enumerate() {
            if s == id {
                staebe.push(i);
                knoten.extend([*a, *b]);
            }
        }
        for (i, (q, _, s)) in m.schalen.iter().enumerate() {
            if s == id {
                flaechen.push(i);
                knoten.extend(q.iter().copied());
            }
        }
        band(
            ui,
            &format!(
                "{} · {} Knoten · {} Elemente aus dem Gebäudelauf",
                id,
                knoten.len(),
                staebe.len() + flaechen.len()
            ),
        );
        let mut huelle = (0., *knoten.first().unwrap_or(&0), 0);
        for &i in &knoten {
            for (j, fall) in l.faelle.iter().enumerate() {
                let v = fall.u[i][2];
                if v.abs() > f64::abs(huelle.0) {
                    huelle = (v, i, j)
                }
            }
        }
        if ui
            .button(format!(
                "Größtes |uz| der Einzellasten · T{} · Knoten {} · {:+.4} mm",
                huelle.2 + 1,
                huelle.1,
                huelle.0
            ))
            .clicked()
        {
            (self.last_a, self.last_b) = if huelle.2 == 0 { (100, 0) } else { (0, 100) };
        }
        ui.collapsing("Knoten und Elementkräfte",|ui|{
 ui.label(txt("Global X / Y / Z · Verschiebungen in mm · ungeglättet"));
 ScrollArea::vertical().id_salt("knoten").max_height(240.).show(ui,|ui|{
 for i in knoten{ui.monospace(format!("K{i}  {:+.4?}",f.u[i]));}
 if !staebe.is_empty(){ui.label(txt("Lokale Endkräfte A / B · x von A nach B, z Richtung global Z (bei Stützen X), y = z × x. N, Vy, Vz in kN · Mt, My, Mz in kNm"));}
 for i in staebe{let (a,b,_,_,_)=m.staebe[i];let v=f.enden[i];ui.label(format!("Stab {i} · K{a} → K{b}"));for w in v.chunks(6){ui.monospace(format!("{w:+.3?}"));}}
 for i in flaechen{ui.label(format!("Schale {i} · {:?} · innere Knotenkräfte {} in kN {:+.3?}",m.schalen[i].0,if id.starts_with("Decke"){"Z"}else{"Y"},f.schalen[i]));}
 });
 });
        ui.collapsing("Lager und Gleichgewicht", |ui| {
            ui.label(format!(
                "Global X Y Z · kN, kNm · Restfehler ≤ {:.2e}",
                f.fehler
            ));
            ui.label(format!("Last {:+.3?}", f.last));
            ui.label(format!("Reaktion {:+.3?}", f.reaktion));
            for (k, v) in m.lager.iter().zip(&f.lager) {
                ui.monospace(format!("K{k} {v:+.3?}"));
            }
        });
        ui.collapsing("Netzvergleich · gleiche Lager, Dicke und Faktoren",|ui|{
 ui.label(txt("Zuerst die gewünschten Netzstufen einzeln prüfen und rechnen. Änderungen beziehen sich auf den vorherigen verfügbaren Lauf."));
 let mut alt:Option<f64>=None;
 for n in [2,4,6]{
 let v=Variante{n,..self.modell};
 let job=ui.ctx().data(|d|d.get_temp::<Job>(Id::new(("fem-p27",v))));
 let wert=job.and_then(|j|j.0.lock().ok()?.clone()?.ok()).and_then(|l|l.kombinieren(self.last_a as f64/100.,self.last_b as f64/100.).ok());
 if let Some(f)=wert{let u=f.spitze().1;let diff=alt.filter(|a|*a>0.).map(|a|format!("{:+.2} %",100.*(u/a-1.))).unwrap_or_default();
 ui.label(format!("FE-0{n} · {} Knoten · max. |u| {u:.5} mm · {diff}",f.u.len()));alt=Some(u);
 }else{ui.label(format!("FE-0{n} · kein abgeschlossener Lauf"));}
 }
 ui.label(txt("Das Gleichgewicht allein bestätigt keine Netzkonvergenz."));
 });
    }
    pub fn austausch(&self, p: &Plan) -> Result<serde_json::Value, String> {
        let a: serde_json::Value =
            serde_json::from_str(include_str!("../beispiele/uebergabe.json"))
                .map_err(|e| e.to_string())?;
        if !self.vorgeschlagen {
            return Err("Zuerst einen Systemvorschlag übernehmen.".into());
        }
        let mut out = self.bilanz.entwurf(p, a["request"].clone())?;
        let daten = &mut out["result"]["payload"];
        daten["variant"] = serde_json::json!({"mesh":self.modell.n,"support":self.lager(),"slabM":if self.modell.dick{0.22}else{0.18},"factorsPercent":[self.last_a,self.last_b],"combinationsPercent":self.kombinationen,"selfWeight":false,"proposed":self.vorgeschlagen});
        if self.rechnen && self.passt(p) {
            let m = self.modell.netz()?;
            let l = fem::rechnen(&m, self.modell.gelenk)?;
            let f = l.kombinieren(self.last_a as f64 / 100., self.last_b as f64 / 100.)?;
            daten["memberResult"] = bauteil(p, &m, &f)?;
        }
        Ok(out)
    }
}
fn bauteil(p: &Plan, m: &Netz, f: &Fall) -> Result<serde_json::Value, String> {
    let t = &p.teile[p.index("UZ-04").ok_or("UZ-04 fehlt")?];
    let mut punkte = vec![];
    let mut elemente = vec![];
    for (i, (a, b, _, _, id)) in m.staebe.iter().enumerate().filter(|(_, s)| s.4 == t.token) {
        if punkte.is_empty() {
            punkte.push(*a)
        }
        punkte.push(*b);
        elemente.push(serde_json::json!({"id":i,"memberId":id,"nodes":[a,b],"localEndForcesKnKnm":f.enden[i]}));
    }
    let knoten:Vec<_>=punkte.iter().map(|&i|serde_json::json!({"id":i,"xyzM":m.punkte[i],"displacementM":f.u[i].map(|v|v/1000.)})).collect();
    Ok(
        serde_json::json!({"memberId":t.token,"projectId":p.bezug.projekt_id,"modelId":p.modell,"revisionId":p.bezug.revision,"snapshotHash":p.bezug.digest,"axisM":t.fach.linie,"sectionM":[t.dicke,t.hoehe],"fixtureOnly":true,"designApproved":false,"release":null,"nodes":knoten,"elements":elemente}),
    )
}
