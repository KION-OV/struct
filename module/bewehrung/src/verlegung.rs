//! Dieselben Achsen für Modell, Schnitt, Listenzeile und Auswahl.
use crate::{
    anzeige::*,
    design::*,
    fach::{Feld, Layout, Vorgabe},
};
use eframe::egui::*;

#[derive(Default)]
pub struct Ansicht {
    tab: usize,
    zone: usize,
    auswahl: Option<i32>,
    entwurf: bool,
    winkel: f32,
    fix: i32,
    raum: [Option<(Vec<u8>, std::sync::Arc<crate::kollision::Bericht>)>; 2],
    treffer: Option<usize>,
}
impl Ansicht {
    pub fn abstand(
        &mut self,
        plan: &crate::plan::Plan,
        f: &Feld,
        z: &Layout,
        entwurf: bool,
    ) -> Option<std::sync::Arc<crate::kollision::Bericht>> {
        if plan.koerper.is_empty() {
            self.raum = Default::default();
            self.treffer = None;
            return None;
        }
        let v = if entwurf { &f.entwurf } else { &f.eingabe };
        let key =
            serde_json::to_vec(&(&plan.bezug, &f.quelle, v, &f.laengs, &f.einbau, &f.kontext))
                .unwrap();
        let cache = &mut self.raum[usize::from(entwurf)];
        if cache.as_ref().is_none_or(|a| a.0 != key) {
            let r = std::sync::Arc::new(plan.raum(f, v, z));
            if self.entwurf == entwurf {
                self.treffer = r.zeilen.iter().position(|t| t.sperre);
            }
            *cache = Some((key, r));
        }
        cache.as_ref().map(|(_, r)| r.clone())
    }

    pub fn fokus(&self, f: &Feld) -> (usize, Option<i32>) {
        let v = &f.eingabe;
        let zone = if self.zone <= v.zones.len() {
            self.zone
        } else {
            0
        };
        if self.tab == 3 {
            return (zone, None);
        }
        if let Some(x) = self.auswahl {
            if let Some(&(i, _)) = f.layout(v).ok().as_ref().and_then(|z| z.stellen.get(&x)) {
                return (i, Some(x));
            }
        }
        (zone, None)
    }
    pub fn zeige_entwurf(&mut self) {
        self.entwurf = true;
    }
    pub fn zeigen(&mut self, ui: &mut Ui, f: &mut Feld, plan: &crate::plan::Plan) -> bool {
        let q = &f.quelle;
        let s = &q.structure;
        let t = &q.plan;
        ui.horizontal_wrapped(|ui| {
            for (i, name) in ["Modell", "Schnitt", "Auszug", "Vorgabe"]
                .iter()
                .enumerate()
            {
                ui.selectable_value(&mut self.tab, i, *name);
            }
            ui.separator();
            let alt = self.entwurf;
            ui.selectable_value(&mut self.entwurf, false, "Vorschau");
            ui.selectable_value(&mut self.entwurf, true, "Entwurf");
            if alt != self.entwurf {
                self.treffer = None;
            }
        });
        let mut export = false;
        if q.manuell() {
            ui.label(txt("Eigene Vorgabe · ohne Tragwerksfreigabe"));
        } else if !f.freigegeben() {
            ui.colored_label(WARNUNG, "STRUCT-Freigabe offen · nur lokaler Detailentwurf");
        }
        if q.fixture_only {
            ui.label(txt(
                "Testdaten · PLAN-Geometrie mit ergänzter Beispieldeckung und STRUCT-Testwerten",
            ));
        }
        ui.add_space(6.);
        let v = if self.entwurf { &f.entwurf } else { &f.eingabe };
        let alt = f.layout(&f.entwurf).expect("geprüfter Entwurf");
        let vorher = f.layout(&s.initial).expect("geprüfte Ausgangslage");
        let status = if self.entwurf {
            "Ausgangsstand"
        } else {
            "Vorschau"
        };
        match f.layout(v) {
            Err(e) => {
                ui.colored_label(RED, e);
            }
            Ok(z) => {
                werte(
                    ui,
                    &[
                        ("Träger", format!("{} mm", q.laenge())),
                        ("Positionen", z.stellen.len().to_string()),
                        ("Entwurf", format!("{} Stück", alt.achsen.len())),
                        (
                            status,
                            format!(
                                "{} Stück",
                                if self.entwurf {
                                    vorher.achsen.len()
                                } else {
                                    z.achsen.len()
                                }
                            ),
                        ),
                    ],
                );
                for k in &z.konflikte {
                    ui.colored_label(RED, k);
                }
                if self.auswahl.is_some_and(|x| !z.stellen.contains_key(&x)) {
                    self.auswahl = None
                }
                let raum = self.abstand(plan, f, &z, self.entwurf);
                if let Some(r) = &raum {
                    for msg in &r.offen {
                        ui.colored_label(RED, format!("PLAN · Ausgabe gesperrt · {msg}"));
                    }
                    let anzahl = r.zeilen.iter().filter(|t| t.sperre).count();
                    ui.horizontal_wrapped(|ui| {
                        ui.label(format!(
                            "PLAN · {anzahl} Abstandskonflikte · {} Einträge",
                            r.zeilen.len()
                        ));
                        if self.treffer.is_some() && ui.button("Markierung lösen").clicked() {
                            self.treffer = None
                        }
                    });
                    let liste = |ui: &mut Ui, ansicht: &mut Self| {
                        ScrollArea::vertical()
                            .id_salt("abstaende")
                            .max_height(172.)
                            .show(ui, |ui| {
                                for (j, t) in r.zeilen.iter().enumerate() {
                                    if ui
                                        .selectable_label(
                                            ansicht.treffer == Some(j),
                                            RichText::new(t.text()).color(if t.sperre {
                                                RED
                                            } else {
                                                INK
                                            }),
                                        )
                                        .clicked()
                                    {
                                        ansicht.treffer = Some(j);
                                        ansicht.tab = 1;
                                    }
                                }
                            });
                    };
                    if self.tab == 2 {
                        liste(ui, self)
                    } else {
                        ui.collapsing("Stab, Bereich und Abstand · im Schnitt zeigen", |ui| {
                            liste(ui, self)
                        });
                    }
                }
                let hit = raum
                    .as_ref()
                    .and_then(|r| self.treffer.and_then(|i| r.zeilen.get(i)));
                if let Some(h) = hit {
                    ui.colored_label(if h.sperre { RED } else { NAVY }, h.text());
                }
                match self.tab {
                    0 | 1 => self.zeichnen(ui, f, v, &z, hit),
                    2 => {
                        let x = self.auswahl.unwrap_or(v.start);
                        let (i, rect) = z.stellen[&x];
                        let (name, _, einzeln) = f.bereich(v, i);
                        let [a, b, c, d] = rect;
                        ui.label(format!("{name} · Achse {x} mm · Ø {} mm", einzeln.diameter));
                        ui.label(format!(
                            "Achsenmaß {} × {} mm · R {} · Haken {}",
                            c - a,
                            d - b,
                            einzeln
                                .radius
                                .map(|x| x.to_string())
                                .unwrap_or("offen".into()),
                            einzeln.hook.as_deref().unwrap_or("offen")
                        ));
                        if let Some(len) = einzeln.mass(rect) {
                            ui.label(format!("Rechnerische Achslänge · {len:.2} mm"));
                        } else {
                            ui.colored_label(
                                WARNUNG,
                                "Länge offen. Radius, Hakenform und Nettozugabe prüfen.",
                            );
                        }
                        band(
                            ui,
                            "Positionen und Formen · Vergleich mit dem Ausgangsstand",
                        );
                        let added = z
                            .achsen
                            .iter()
                            .filter(|x| !vorher.achsen.contains(x))
                            .count();
                        let removed = vorher
                            .achsen
                            .iter()
                            .filter(|x| !z.achsen.contains(x))
                            .count();
                        if ui
                            .selectable_label(
                                true,
                                format!(
                                    "{}   Feld   Ø {} mm    {} → {} Stück    ·    +{} / −{}",
                                    s.mark,
                                    v.diameter,
                                    vorher.achsen.len(),
                                    z.achsen.len(),
                                    added,
                                    removed
                                ),
                            )
                            .clicked()
                        {
                            self.auswahl = None;
                            self.tab = 0
                        }
                        ui.label(format!(
                            "{} Auflagerbügel gesperrt · unverändert   {:?}",
                            s.supports_mm.len(),
                            s.supports_mm
                        ));
                        ui.label(format!(
                            "Form {} · {} · {} feste Innenachsen",
                            if f.form_id(v, &z) == f.form_id(&s.initial, &vorher)
                                && v.zones == s.initial.zones
                            {
                                "unverändert"
                            } else {
                                "geändert"
                            },
                            v.steel,
                            v.locks.len()
                        ));
                        ui.label(txt("Achsen in mm · Eine Position im Schnitt öffnen"));
                        ScrollArea::vertical()
                            .id_salt("positionen")
                            .max_height(155.)
                            .show(ui, |ui| {
                                ui.horizontal_wrapped(|ui| {
                                    for &x in z.stellen.keys() {
                                        let tag = if {
                                            let (_, lager, form) = f.bereich(v, z.stellen[&x].0);
                                            lager
                                                || form.locks.contains(&x)
                                                || x == form.start
                                                || x == form.end
                                        } {
                                            "fest "
                                        } else if !vorher.achsen.contains(&x) {
                                            "+ "
                                        } else {
                                            ""
                                        };
                                        if ui
                                            .selectable_label(
                                                self.auswahl == Some(x),
                                                format!("{tag}{x}"),
                                            )
                                            .on_hover_text(f.id(x, f.bereich(v, z.stellen[&x].0).1))
                                            .clicked()
                                        {
                                            self.treffer = None;
                                            self.auswahl = Some(x);
                                            self.tab = 1
                                        }
                                    }
                                });
                            });
                        ui.label(format!(
                            "Entfallen · {:?}",
                            vorher
                                .achsen
                                .iter()
                                .filter(|x| !z.achsen.contains(x))
                                .collect::<Vec<_>>()
                        ));
                        if ui
                            .add_enabled(
                                f.freigegeben() && f.eingabe == f.entwurf && z.konflikte.is_empty(),
                                Button::new("PLAN-Prüfentwurf speichern …"),
                            )
                            .clicked()
                        {
                            export = true
                        }
                    }
                    _ => {}
                }
                if let Some(x) = self.auswahl {
                    ui.horizontal_wrapped(|ui| {
                        ui.label(f.id(x, f.bereich(v, z.stellen[&x].0).1));
                        if ui.button("Alle Feldbügel").clicked() {
                            self.auswahl = None
                        }
                        if !f.bereich(v, z.stellen[&x].0).1
                            && ui.button("Als Fixpunkt vormerken").clicked()
                        {
                            self.zone = z.stellen[&x].0.min(v.zones.len());
                            self.fix = x;
                            self.tab = 3
                        }
                    });
                }
                if v.radius.is_none() {
                    ui.colored_label(WARNUNG, "Biegeachsenradius offen. Ecken schematisch.");
                }
                if v.haken.is_none() && v.hook.as_ref().is_none_or(|h| h.trim().is_empty()) {
                    ui.colored_label(
                        WARNUNG,
                        "Doppelhaken. Keine Schnittlänge oder Fertigungsliste.",
                    );
                }
            }
        }
        if self.tab == 3 {
            if !t.exclusions_mm.is_empty() {
                ui.label(format!("Sperrbereiche in mm · {:?}", t.exclusions_mm));
            }
            band(ui, "Träger und Vorgabe");
            ui.label(format!(
                "{} · {} × {} mm · Länge {} mm",
                t.member_id,
                t.section_mm[0],
                t.section_mm[1],
                q.laenge()
            ));
            ui.label(format!(
                "Lokale Achse {} mm · Deckung links, rechts, oben, unten, Anfang, Ende {} mm",
                crate::schnittkraft::achse(f.welt()),
                t.cover_mm.map(|v| v.to_string()).join(" / ")
            ));
            if !q.manuell() {
                ui.label(format!(
                    "PLAN {} · Objektversion {} · STRUCT {} · {}",
                    t.release,
                    t.object_version,
                    s.design_revision,
                    s.release.as_deref().unwrap_or("Freigabe offen")
                ));
            } else {
                ui.label(format!("Eigene Vorgabe · {}", s.design_revision));
            }
            ui.label(format!(
                "Längsstäbe (Kennung, x, y ab Oberkante, Ø) in mm · {:?}",
                s.longitudinal_mm
            ));
            ui.label(txt(format!(
                "{} · {} · {}",
                q.request.model_id, q.request.operation_id, q.request.snapshot_hash
            )));
        }
        ui.separator();
        let old = f.eingabe.clone();
        let basis = &mut f.eingabe;
        self.zone = self.zone.min(basis.zones.len());
        ui.horizontal_wrapped(|ui| {
            ui.selectable_value(&mut self.zone, 0, "Feld");
            for (i, b) in basis.zones.iter().enumerate() {
                ui.selectable_value(&mut self.zone, i + 1, &b.name);
            }
            if ui.button("+ Bereich kopieren").clicked() {
                let mut distribution = if self.zone == 0 {
                    basis.clone()
                } else {
                    basis.zones[self.zone - 1].distribution.clone()
                };
                distribution.zones.clear();
                distribution.lagerform = None;
                distribution.locks.clear();
                self.zone = basis.zones.len() + 1;
                basis.zones.push(crate::fach::Zone {
                    name: format!("Bereich {}", self.zone),
                    support: false,
                    distribution,
                });
            }
            if self.zone > 0 && ui.button("Bereich entfernen").clicked() {
                basis.zones.remove(self.zone - 1);
                self.zone = 0;
            }
        });
        if self.tab == 3 && !s.supports_mm.is_empty() {
            ui.collapsing("Form der festen Auflager ergänzen", |ui| {
                let mut aktiv = basis.lagerform.is_some();
                if ui
                    .checkbox(&mut aktiv, "Eigene Hakenangaben für feste Auflager")
                    .changed()
                {
                    let mut form = s.initial.clone();
                    form.zones.clear();
                    form.lagerform = None;
                    basis.lagerform = aktiv.then(|| Box::new(form));
                }
                if let Some(form) = &mut basis.lagerform {
                    ui.horizontal(|ui| {
                        ui.label("Eckradius");
                        mm(ui, form.radius.get_or_insert(0));
                    });
                    if ui.button("Schließform Doppelhaken").clicked() {
                        form.hook = Some("Doppelhaken".into());
                    }
                    crate::bogen::eingabe(ui, &mut form.haken);
                }
            });
        }
        let e = if self.zone == 0 {
            basis
        } else {
            let z = &mut basis.zones[self.zone - 1];
            ui.horizontal_wrapped(|ui| {
                ui.add(TextEdit::singleline(&mut z.name).desired_width(140.));
                ui.checkbox(&mut z.support, "Auflagerzone");
            });
            &mut z.distribution
        };
        ui.horizontal_wrapped(|ui| {
            ui.label("Start");
            mm(ui, &mut e.start);
            ui.label("Ende");
            mm(ui, &mut e.end);
            ui.selectable_value(&mut e.maximum, false, "Exakt");
            ui.selectable_value(&mut e.maximum, true, "Höchstens");
            ui.add(
                TextEdit::singleline(&mut e.spacing)
                    .desired_width(80.)
                    .char_limit(24),
            );
        });
        if self.tab == 3 {
            ui.horizontal_wrapped(|ui| {
                ui.label("Ø");
                mm(ui, &mut e.diameter);
                ui.label("Seitlich");
                mm(ui, &mut e.shift);
                ui.label("Stahl");
                ui.add(
                    TextEdit::singleline(&mut e.steel)
                        .desired_width(80.)
                        .char_limit(40),
                );
            });
            ui.horizontal_wrapped(|ui| {
                let mut radius = e.radius.is_some();
                if ui.checkbox(&mut radius, "Biegeachsenradius").changed() {
                    e.radius = radius.then_some(0)
                }
                if let Some(n) = &mut e.radius {
                    mm(ui, n)
                }
                let mut hook = e.hook.clone().unwrap_or_default();
                if ui
                    .add(
                        TextEdit::singleline(&mut hook)
                            .desired_width(160.)
                            .hint_text("Doppelhaken")
                            .char_limit(100),
                    )
                    .changed()
                {
                    e.hook = (!hook.trim().is_empty()).then_some(hook)
                }
            });
            ui.horizontal_wrapped(|ui| {
                ui.vertical(|ui| crate::bogen::eingabe(ui, &mut e.haken));
                if e.haken.is_some() {
                    return;
                }
                let mut known = e.zugabe.is_some();
                if ui
                    .checkbox(&mut known, "Nettozugabe beider Haken")
                    .changed()
                {
                    e.zugabe = known.then_some(0)
                }
                if let Some(n) = &mut e.zugabe {
                    mm(ui, n)
                }
            });
            ui.horizontal_wrapped(|ui| {
                let mut gesetzt = e.anchorage.is_some();
                if ui.checkbox(&mut gesetzt, "Verankerung je Ende").changed() {
                    e.anchorage = gesetzt.then_some([0, 0]);
                }
                if let Some(a) = &mut e.anchorage {
                    mm(ui, &mut a[0]);
                    mm(ui, &mut a[1]);
                }
            });
            ui.horizontal_wrapped(|ui| {
                ui.label("Innenachse");
                mm(ui, &mut self.fix);
                if ui.button("Fixieren").clicked() && !e.locks.contains(&self.fix) {
                    e.locks.push(self.fix);
                    e.locks.sort()
                }
                e.locks.retain(|x| {
                    !ui.button(format!("{x} mm ×"))
                        .on_hover_text("Fixierung lösen")
                        .clicked()
                });
            });
        }
        ui.horizontal_wrapped(|ui| {
            let e = &mut f.eingabe;
            if ui.button("Vorschau verwerfen").clicked() {
                *e = f.entwurf.clone()
            }
            if ui
                .button(if q.manuell() {
                    "Lokale Vorgabe"
                } else {
                    "STRUCT-Vorgabe"
                })
                .clicked()
            {
                *e = s.proposal.clone()
            }
            if let Some(alt) = &f.vorher {
                if ui.button("Vorigen Stand vorschlagen").clicked() {
                    *e = alt.clone()
                }
            }
        });
        if f.eingabe != old {
            self.entwurf = false
        }
        export
    }
    fn zeichnen(
        &mut self,
        ui: &mut Ui,
        f: &Feld,
        v: &Vorgabe,
        z: &Layout,
        hit: Option<&crate::kollision::Treffer>,
    ) {
        let q = &f.quelle;
        let s = &q.structure;
        let selected = hit
            .map(|t| t.ort[0].round() as i32)
            .or(self.auswahl)
            .unwrap_or(z.achsen[0]);
        let [w, h] = q.schnitt(selected).map(|n| n as f32);
        let schnitt = self.tab == 1;
        ui.horizontal_wrapped(|ui| {
            ui.label(bold(
                format!(
                    "{} · Ø {} mm · {}–{} mm",
                    s.mark, v.diameter, v.start, v.end
                ),
                14.,
            ));
            if !schnitt {
                ui.add(
                    Slider::new(&mut self.winkel, -1.0..=1.0)
                        .show_value(false)
                        .text("Perspektive"),
                );
            }
        });
        let (p, r, resp) = flaeche(ui, flaechenhoehe(ui), false);
        if resp.dragged() && !schnitt {
            self.winkel = (self.winkel + resp.drag_delta().x / 200.).clamp(-1., 1.)
        }
        let len = q.laenge() as f32;
        let [a, b] = f.welt();
        let sin = ((b[2] - a[2]) as f32 / len).clamp(-1., 1.);
        let cos = (1. - sin * sin).sqrt();
        let yaw = 0.46 + self.winkel * 0.93;
        let basis = f.lauf.as_ref().map(|l| l.basis());
        let proj = |s: f32, x: f32, y: f32| {
            if let Some([ex, ey, ez]) = basis {
                let [u, v, w]: [f32; 3] =
                    std::array::from_fn(|i| ex[i] as f32 * s - ey[i] as f32 * x - ez[i] as f32 * y);
                return vec2(
                    u * yaw.cos() + v * yaw.sin(),
                    -w * 0.94 - (u * yaw.sin() - v * yaw.cos()) * 0.342,
                );
            }
            let along = s * cos + y * sin;
            let depth = along * yaw.sin() + x * yaw.cos();
            vec2(
                along * yaw.cos() - x * yaw.sin(),
                (y * cos - s * sin) * 0.94 - depth * 0.342,
            )
        };
        let [ua, ub] = f.ueberstand();
        let mut stations = vec![-ua, 0, q.laenge(), q.laenge() + ub];
        stations.dedup();
        stations.extend(q.plan.sections_mm.iter().map(|r| r[0]));
        let mut ext = Rect::NOTHING;
        for &a in &stations {
            let [u, v] = q.schnitt(a).map(|n| n as f32);
            for x in [0., u] {
                for y in [0., v] {
                    ext.extend_with(proj(a as f32, x, y).to_pos2());
                }
            }
        }
        let scale = if schnitt {
            ((r.height() - 38.) / h).min(r.width() / w)
        } else {
            (r.width() / ext.width()).min((r.height() - 35.) / ext.height())
        };
        let at = |a: i32, x: f32, y: f32| {
            r.center()
                + scale
                    * if schnitt {
                        vec2(x - w / 2., y - h / 2.)
                    } else {
                        proj(a as f32, x, y) - ext.center().to_vec2()
                    }
        };
        let draw = |a: i32, rect: [f32; 4], radius: f32, color: Color32, d: f32| {
            let [l, t, b, u] = rect;
            let mut pts = vec![];
            for (i, (x, y)) in [
                (b - radius, u - radius),
                (l + radius, u - radius),
                (l + radius, t + radius),
                (b - radius, t + radius),
            ]
            .into_iter()
            .enumerate()
            {
                for k in 0..=6 {
                    let vec =
                        Vec2::angled((i * 6 + k) as f32 * std::f32::consts::PI / 12.) * radius;
                    pts.push(at(a, x + vec.x, y + vec.y))
                }
            }
            p.add(Shape::closed_line(
                pts,
                Stroke::new((scale * d).max(1.25), color),
            ));
        };
        for a in if schnitt { vec![selected] } else { stations } {
            let [u, v] = q.schnitt(a).map(|n| n as f32);
            draw(a, [0., 0., u, v], 0., EDGE, 1.)
        }
        for (id, [a, b, l, re, o, u, _]) in f.oeffnungen() {
            if schnitt && ((selected as f64) < a || selected as f64 > b) {
                continue;
            }
            let ecken = |s: f64| {
                [[l, o], [re, o], [re, u], [l, u]]
                    .map(|[x, y]| at(s.round() as i32, x as f32, y as f32))
            };
            let links = ecken(a);
            let rechts = ecken(b);
            p.add(Shape::closed_line(
                links.to_vec(),
                Stroke::new(1.5_f32, RED),
            ));
            if !schnitt {
                p.add(Shape::closed_line(
                    rechts.to_vec(),
                    Stroke::new(1.5_f32, RED),
                ));
                for i in 0..4 {
                    p.line_segment([links[i], rechts[i]], Stroke::new(1_f32, RED));
                }
            }
            p.text(links[0], Align2::LEFT_BOTTOM, id, sem(11.), RED);
        }
        if !schnitt {
            for (id, von, bis) in &q.plan.exclusions_mm {
                let pts = vec![
                    at(*von, 0., 0.),
                    at(*bis, 0., 0.),
                    at(*bis, 0., h),
                    at(*von, 0., h),
                ];
                p.add(Shape::convex_polygon(
                    pts,
                    RED.linear_multiply(0.13),
                    Stroke::new(1_f32, RED),
                ));
                p.text(at(*von, 0., 0.), Align2::LEFT_BOTTOM, id, sem(11.), RED);
            }
        }
        for (id, d, e) in f.enden() {
            let col = if z.konflikte.iter().any(|k| k.contains(&id)) {
                RED
            } else {
                NAVY
            };
            let strich = Stroke::new((scale * d as f32).max(1.5), col);
            if schnitt {
                let pts = e.schnitt(selected);
                for [x, y] in &pts {
                    p.circle_filled(at(selected, *x as f32, *y as f32), strich.width / 2., col);
                }
                for pair in pts.windows(2) {
                    p.line_segment(
                        [
                            at(selected, pair[0][0] as f32, pair[0][1] as f32),
                            at(selected, pair[1][0] as f32, pair[1][1] as f32),
                        ],
                        strich,
                    );
                }
            } else {
                let pt = |[s, x, y]: [f64; 3]| {
                    r.center()
                        + scale * (proj(s as f32, x as f32, y as f32) - ext.center().to_vec2())
                };
                for pair in e.punkte.windows(2) {
                    p.line_segment([pt(pair[0]), pt(pair[1])], strich);
                }
            }
        }
        for (id, x, y, d) in &s.longitudinal_mm {
            let (von, bis) = f.grenzen(id);
            if von >= bis || schnitt && !f.vorhanden(id, selected) {
                continue;
            }
            let col = if z.konflikte.iter().any(|k| k.contains(&format!("↔ {id} ·"))) {
                RED
            } else {
                NAVY
            };
            let pt = |a| at(a, *x as f32, *y as f32);
            if schnitt {
                p.circle_filled(pt(selected), *d as f32 * scale / 2., col);
                p.text(
                    pt(selected) + vec2(0., if *y as f32 > h / 2. { -10. } else { 10. }),
                    Align2::CENTER_CENTER,
                    id,
                    sem(11.),
                    col,
                );
            } else {
                p.line_segment(
                    [pt(von), pt(bis)],
                    Stroke::new((scale * *d as f32).max(1.5), col),
                );
            }
        }
        for (&a, &(i, rect)) in &z.stellen {
            if schnitt && a != selected {
                continue;
            }
            let (_, lager, form) = f.bereich(v, i);
            let col = if z
                .konflikte
                .iter()
                .any(|k| k.contains(&format!("· {a} mm ·")))
            {
                RED
            } else if self.auswahl == Some(a) || form.locks.contains(&a) {
                WARNUNG
            } else if lager {
                SUB
            } else {
                TEAL
            };
            if let Ok(k) = form.kurve(rect) {
                let pts = k
                    .punkte()
                    .into_iter()
                    .map(|[x, y]| at(a, x as f32, y as f32))
                    .collect();
                p.add(Shape::line(
                    pts,
                    Stroke::new((scale * form.diameter as f32).max(1.25), col),
                ));
                continue;
            }
            draw(
                a,
                rect,
                form.radius.unwrap_or(0) as f32,
                col,
                form.diameter as f32,
            )
        }
        if let Some(h) = hit {
            let col = if h.sperre { RED } else { NAVY };
            let punkt = |p: [f64; 3]| at(p[0].round() as i32, p[1] as f32, p[2] as f32);
            let marker = punkt(h.ort);
            if !schnitt && h.bis - h.von > 0.1 {
                let mut a = h.ort;
                let mut b = h.ort;
                a[0] = h.von;
                b[0] = h.bis;
                p.line_segment([punkt(a), punkt(b)], Stroke::new(4_f32, col));
            }

            let mut ring = Vec::new();
            for &[a, b] in &h.kontur {
                if schnitt {
                    let s = h.ort[0];
                    for x in [a, b] {
                        if (x[0] - s).abs() < 0.001 {
                            ring.push(punkt(x))
                        }
                    }
                    if (a[0] - s) * (b[0] - s) < 0. {
                        let t = (s - a[0]) / (b[0] - a[0]);
                        ring.push(punkt(std::array::from_fn(|i| a[i] + t * (b[i] - a[i]))))
                    }
                } else {
                    p.line_segment(
                        [punkt(a), punkt(b)],
                        Stroke::new(1_f32, col.gamma_multiply(0.65)),
                    );
                }
            }
            if ring.len() >= 2 {
                let center =
                    ring.iter().fold(Vec2::ZERO, |a, x| a + x.to_vec2()) / ring.len() as f32;
                ring.sort_by(|a, b| {
                    (a.to_vec2() - center)
                        .angle()
                        .total_cmp(&(b.to_vec2() - center).angle())
                });
                p.add(Shape::closed_line(ring, Stroke::new(1.7_f32, col)));
            }
            p.line_segment([marker, punkt(h.ziel)], Stroke::new(1.6_f32, col));
            p.circle_stroke(marker, 9., Stroke::new(2.5_f32, col));
            p.text(
                r.left_top() + vec2(8., 6.),
                Align2::LEFT_TOP,
                format!("Station {:.1} · licht {:.2} mm", h.ort[0], h.licht_mm),
                sem(12.),
                col,
            );
        }
        if !schnitt && resp.clicked() {
            self.treffer = None;
            if let Some(pt) = resp.interact_pointer_pos() {
                self.auswahl = z
                    .stellen
                    .keys()
                    .min_by_key(|&&a| {
                        let [u, v] = q.schnitt(a);
                        (at(a, u as f32 / 2., v as f32 / 2.).distance(pt) * 100.) as i32
                    })
                    .copied()
            }
        }
        p.text(
            r.center_bottom(),
            Align2::CENTER_BOTTOM,
            if schnitt {
                format!("{w} × {h} mm · Achse {selected} mm")
            } else {
                format!(
                    "{} Feldbügel · {} Auflagerbügel",
                    z.achsen.len(),
                    z.stellen.len() - z.achsen.len()
                )
            },
            sem(12.),
            INK,
        );
    }
}
fn mm(ui: &mut Ui, n: &mut i32) {
    ui.add(DragValue::new(n).suffix(" mm"));
}
