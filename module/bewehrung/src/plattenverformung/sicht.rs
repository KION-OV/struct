use super::*;
use egui::{Color32, DragValue, Pos2, Sense, Stroke, Ui, Vec2};
const PETROL: Color32 = Color32::from_rgb(0, 116, 112);
const ORANGE: Color32 = Color32::from_rgb(194, 92, 27);
fn zahl(ui: &mut Ui, name: &str, x: &mut f64, schritt: f64) {
    ui.label(name);
    ui.add(DragValue::new(x).speed(schritt).max_decimals(6));
}
fn text(ui: &mut Ui, name: &str, x: &mut String) {
    ui.label(name);
    ui.add(egui::TextEdit::singleline(x).desired_width(ui.available_width()));
}
fn paar(ui: &mut Ui, name: &str, x: &mut P) {
    ui.horizontal_wrapped(|ui| {
        ui.strong(name);
        zahl(ui, "x", &mut x[0], 1.);
        zahl(ui, "y", &mut x[1], 1.);
    });
}
fn zeit(ui: &mut Ui, c: &mut zeit::Klima, h: f64, phi: f64) {
    ui.strong("Klima und Bauablauf");
    ui.horizontal_wrapped(|ui| {
        ui.label("Zement");
        for (q, name) in [
            (zeit::Zement::S, "S"),
            (zeit::Zement::N, "N"),
            (zeit::Zement::R, "R"),
        ] {
            ui.selectable_value(&mut c.zement, q, name);
        }
        zahl(ui, "RH in %", &mut c.rh, 0.5);
        zahl(
            ui,
            "Temperatur bis zur Erstbelastung in °C",
            &mut c.temperatur,
            0.1,
        );
    });
    ui.small("Ab der Erstbelastung wird mit 20 °C gerechnet. Alter ab Betonage in Tagen.");
    ui.horizontal_wrapped(|ui| {
        zahl(ui, "Trocknungsbeginn ts", &mut c.ts, 0.5);
        zahl(ui, "Erstlast t0", &mut c.t0, 0.5);
        zahl(ui, "Ausbau ta", &mut c.ta, 1.);
        ui.checkbox(&mut c.endwert, "Endwert t → ∞");
        if !c.endwert {
            zahl(ui, "Beurteilung t", &mut c.t, 1.);
        }
    });
    ui.horizontal_wrapped(|ui| {
        let mut eigenes = c.h0_mm.is_some();
        if ui.checkbox(&mut eigenes, "Eigene wirksame Dicke").changed() {
            c.h0_mm = eigenes.then_some(0.);
        }
        if let Some(q) = &mut c.h0_mm {
            zahl(ui, "h0 = 2 Ac / u in mm", q, 1.);
        } else {
            ui.checkbox(&mut c.beidseitig, "Trocknung beidseitig");
            ui.label(format!(
                "h0 = {} mm",
                z(if c.beidseitig { h } else { 2. * h })
            ));
        }
    });
    let mut eigen = c.projekt.is_some();
    if ui
        .checkbox(
            &mut eigen,
            "Belegte Projektwerte anstelle des Zeitverlaufs nach Anhang B einsetzen",
        )
        .changed()
    {
        c.projekt = eigen.then(zeit::Projekt::default);
    }
    if let Some(v) = &mut c.projekt {
        ui.horizontal_wrapped(|ui| {
            zahl(ui, "φ(ta,t0)", &mut v.phi_a0, 0.01);
            zahl(ui, "φ(t,t0)", &mut v.phi_t0, 0.01);
            zahl(ui, "φ(t,ta)", &mut v.phi_ta, 0.01);
        });
        ui.horizontal_wrapped(|ui| {
            zahl(ui, "εcs(ta) in ‰", &mut v.schwinden_a_promille, 0.001);
            zahl(ui, "εcs(t) in ‰", &mut v.schwinden_t_promille, 0.001);
        });
        text(ui, "Quelle und Reife der Projektwerte", &mut v.beleg);
    }
    text(
        ui,
        &format!("Abgleich mit φeff={} aus der Flächenrechnung", z(phi)),
        &mut c.abgleich,
    );
}
fn rahmen(ringe: &[Vec<P>]) -> Option<(P, P)> {
    let mut a = [f64::INFINITY; 2];
    let mut b = [f64::NEG_INFINITY; 2];
    for p in ringe.first()? {
        for i in 0..2 {
            a[i] = a[i].min(p[i]);
            b[i] = b[i].max(p[i]);
        }
    }
    ((0..2).all(|i| zwischen(b[i] - a[i], EPS, 1e8))).then_some((a, b))
}
fn vorschau(ui: &mut Ui, s: &mut Streifen, ringe: &[Vec<P>]) {
    let Some((a, b)) = rahmen(ringe) else { return };
    let (r, _) = ui.allocate_exact_size(
        Vec2::new(ui.available_width().clamp(160., 850.), 224.),
        Sense::hover(),
    );
    let sk =
        ((r.width() - 30.) as f64 / (b[0] - a[0])).min((r.height() - 30.) as f64 / (b[1] - a[1]));
    let ort = |p: P| {
        Pos2::new(
            r.center().x + ((p[0] - (a[0] + b[0]) / 2.) * sk) as f32,
            r.center().y - ((p[1] - (a[1] + b[1]) / 2.) * sk) as f32,
        )
    };
    let stift = ui.painter_at(r);
    stift.rect_filled(r, 5., Color32::from_rgb(246, 249, 250));
    for (i, q) in ringe.iter().enumerate() {
        stift.add(egui::Shape::closed_line(
            q.iter().copied().map(ort).collect(),
            Stroke::new(
                1.7_f32,
                if i == 0 {
                    Color32::from_gray(68)
                } else {
                    ORANGE
                },
            ),
        ));
    }
    let p = ort(s.a);
    let q = ort(s.b);
    if s.laenge() > EPS && s.breite > 0. {
        let d = (q - p).normalized().rot90() * (s.breite * sk / 2.) as f32;
        stift.add(egui::Shape::convex_polygon(
            vec![p + d, q + d, q - d, p - d],
            Color32::from_rgba_unmultiplied(0, 116, 112, 37),
            Stroke::new(1_f32, PETROL),
        ));
    }
    stift.line_segment([p, q], Stroke::new(1.7_f32, PETROL));
    for (i, punkt) in [p, q].into_iter().enumerate() {
        let hit = egui::Rect::from_center_size(punkt, Vec2::splat(22.)).intersect(r);
        stift.circle_filled(punkt, 5., PETROL);
        stift.text(
            punkt + Vec2::new(0., -8.),
            egui::Align2::CENTER_BOTTOM,
            if i == 0 { "A" } else { "B" },
            egui::FontId::proportional(12.),
            PETROL,
        );
        if !hit.is_positive() {
            continue;
        }
        let reaktion = ui.interact(hit, ui.id().with(("Streifenende", i)), Sense::drag());
        if reaktion.dragged() {
            if let Some(pos) = reaktion.interact_pointer_pos() {
                let neu = [
                    ((pos.x - r.center().x) as f64 / sk + (a[0] + b[0]) / 2.).round(),
                    ((r.center().y - pos.y) as f64 / sk + (a[1] + b[1]) / 2.).round(),
                ];
                if i == 0 {
                    s.a = neu
                } else {
                    s.b = neu
                }
            }
        }
    }
    ui.small("Endpunkte mit der Maus verschieben oder die Koordinaten in den lokalen Bewehrungsachsen eingeben. Orange Linien zeigen Öffnungen.");
}
fn manuell(ui: &mut Ui, s: &mut Streifen, namen: &BTreeSet<&str>) {
    ui.strong("Schnittgrößen entlang der Achse");
    ui.checkbox(
        &mut s.konstant,
        "Manuelle GZG-Sätze gelten über die gesamte Länge, z. B. reines konstantes Moment",
    );
    if !s.profil.is_empty()
        && ui
            .button("Profile entfernen und globale Werte nutzen")
            .clicked()
    {
        s.profil.clear();
        s.konstant = true;
    }
    if s.konstant {
        return;
    }
    ui.small("Vollständige N-, M- und Q-Sätze im Bewehrungssystem. Zwischen den Stationen wird je Kombination linear interpoliert.");
    let l = s.laenge();
    if ui
        .button("Fehlende GZG-Kombinationen mit zwei leeren Stationen ergänzen")
        .clicked()
    {
        for name in namen {
            if !s.profil.iter().any(|p| p.fall == *name) {
                s.profil.push(Profil {
                    fall: (*name).into(),
                    punkte: vec![
                        Station::default(),
                        Station {
                            x_mm: l,
                            ..Default::default()
                        },
                    ],
                });
            }
        }
    }
    let mut raus = None;
    for (i, q) in s.profil.iter_mut().enumerate() {
        ui.push_id(i, |ui| {
            ui.collapsing(&q.fall, |ui| {
                if ui.small_button("Profil entfernen").clicked() {
                    raus = Some(i);
                }
                let mut entfernen = None;
                for (j, p) in q.punkte.iter_mut().enumerate() {
                    ui.horizontal_wrapped(|ui| {
                        zahl(ui, "x in mm", &mut p.x_mm, 1.);
                        for (a, x) in ["Nx", "Ny", "Nxy", "Mx", "My", "Mxy", "Qx", "Qy"]
                            .iter()
                            .zip(&mut p.werte)
                        {
                            zahl(ui, a, x, 0.01);
                        }
                        if ui.small_button("Entfernen").clicked() {
                            entfernen = Some(j);
                        }
                    });
                }
                if let Some(j) = entfernen {
                    q.punkte.remove(j);
                }
                if ui.button("Station ergänzen").clicked() {
                    q.punkte.push(Station::default());
                }
                if ui.small_button("Nach x sortieren").clicked() {
                    q.punkte.sort_by(|a, b| a.x_mm.total_cmp(&b.x_mm));
                }
            });
        });
    }
    if let Some(i) = raus {
        s.profil.remove(i);
    }
}
fn streifen(ui: &mut Ui, s: &mut Streifen, ringe: &[Vec<P>], de: bool) {
    text(ui, "Name", &mut s.name);
    ui.horizontal_wrapped(|ui| {
        for q in System::LISTE {
            if ui.selectable_value(&mut s.system, q, q.name()).changed() {
                if s.krag() {
                    s.setzung_rechts = [0.; 2];
                } else {
                    s.verdrehung_mrad = [0.; 2];
                    s.nachbar_mm = None;
                }
            }
        }
    });
    if s.krag() {
        ui.label("A liegt an der Einspannung, B am freien Ende.");
    } else {
        ui.label("A und B sind die wirksamen Auflagerpunkte. Die Endmomente ergeben sich aus dem vorliegenden Schnittgrößensatz.");
    }
    vorschau(ui, s, ringe);
    paar(ui, "A in mm", &mut s.a);
    paar(ui, "B in mm", &mut s.b);
    ui.horizontal_wrapped(|ui| {
        if ui.button("Parallel zu X").clicked() {
            s.b[1] = s.a[1];
        }
        if ui.button("Parallel zu Y").clicked() {
            s.b[0] = s.a[0];
        }
        zahl(ui, "Breite in mm", &mut s.breite, 1.);
        ui.label(format!("Spannweite {} mm", z(s.laenge())));
    });
    ui.checkbox(
        &mut s.einachsig,
        "Einachsige Wirkung für diesen Streifen belegt",
    );
    ui.horizontal_wrapped(|ui| {
        zahl(ui, "Überhöhung in mm", &mut s.ueberhoehung, 0.1);
        zahl(ui, "Durchhang bis Ende in mm", &mut s.grenze_mm, 0.1);
        zahl(ui, "Änderung nach Ausbau in mm", &mut s.ausbau_mm, 0.1);
    });
    let nenner = if s.krag() && de { 100. } else { 250. };
    if de
        && ui
            .button(format!("Richtwerte L/{} und L/500 einsetzen", z(nenner)))
            .clicked()
    {
        s.grenze_mm = s.laenge() / nenner;
        s.ausbau_mm = s.laenge() / 500.;
    }
    if s.krag() && de {
        ui.horizontal_wrapped(|ui| {
            let mut an = s.nachbar_mm.is_some();
            if ui.checkbox(&mut an, "Angrenzendes Feld").changed() {
                s.nachbar_mm = an.then_some(0.);
            }
            if let Some(q) = &mut s.nachbar_mm {
                zahl(ui, "Durchhanggrenze in mm", q, 0.1);
            }
        });
    }
    ui.collapsing("Auflagerbewegungen relativ zum Ausgangszustand", |ui| {
        ui.label("Positiv nach unten. Verdrehung positiv, wenn die Achse von A nach B abfällt.");
        for (i, name) in ["Beim Ausbau", "Am Ende"].iter().enumerate() {
            ui.horizontal_wrapped(|ui| {
                ui.strong(*name);
                zahl(ui, "A in mm", &mut s.setzung_links[i], 0.1);
                if s.krag() {
                    zahl(ui, "Drehung A in mrad", &mut s.verdrehung_mrad[i], 0.01);
                } else {
                    zahl(ui, "B in mm", &mut s.setzung_rechts[i], 0.1);
                }
            });
        }
    });
    text(
        ui,
        "Nachweis für Lastverlauf, Auflager, Spannweite, Streifenwirkung und Grenzen",
        &mut s.randbeleg,
    );
    let mut an = s.kriterium.is_some();
    if ui
        .checkbox(
            &mut an,
            "Zusätzlich die Biegeschlankheit nach 7.4.2 vergleichen",
        )
        .changed()
    {
        s.kriterium = an.then(Kriterium::default);
    }
    if let Some(q) = &mut s.kriterium {
        ui.checkbox(&mut q.trennwaende, "Empfindliche leichte Trennwände");
        if de {
            ui.checkbox(&mut q.empfindlich, "Verformungsempfindliche Ausbauelemente");
        }
        ui.horizontal_wrapped(|ui| {
            zahl(
                ui,
                "Erforderlicher Druckstahl in mm²/m",
                &mut q.as_druck,
                1.,
            );
            if de {
                ui.label(format!("K = {}", z(s.system.k())));
            } else {
                zahl(ui, "K", &mut q.k, 0.01);
                zahl(ui, "Nationale Obergrenze L/d", &mut q.obergrenze, 0.1);
            }
        });
        text(
            ui,
            "Anwendbarkeit, Druckstahl, Bezugsrichtung und nationale Fundstelle",
            &mut q.beleg,
        );
    }
}
#[allow(clippy::too_many_arguments)]
pub(crate) fn zeigen(
    ui: &mut Ui,
    v: &mut Option<Eingabe>,
    land: &str,
    region: &str,
    eben: bool,
    h: f64,
    ringe: &[Vec<P>],
    lasten: &[Last],
    man: bool,
    gzg: [f64; 4],
) {
    ui.strong("Plattenverformung · EC2 7.4");
    ui.label("Die Auswertung integriert Krümmungen zwischen zwei gewählten Punkten. Eine fehlende Breite an Öffnungen oder Rändern wird nicht überbrückt.");
    if v.is_some() && ui.small_button("Verformungsnachweis entfernen").clicked() {
        *v = None;
        return;
    }
    if !eben || !matches!(land, "DE" | "AT") || region.is_empty() {
        ui.label("Zuerst horizontale Platte, Land und Bundesland festlegen.");
        return;
    }
    let de = land == "DE";
    if v.is_none() {
        if !ui
            .button("Verformung für diese Platte untersuchen")
            .clicked()
        {
            return;
        }
        *v = Some(Eingabe {
            land: land.into(),
            region: region.into(),
            norm: norm(de).into(),
            ..Default::default()
        });
    }
    let v = v.as_mut().unwrap();
    if v.land != land || v.region != region || v.norm != norm(de) {
        ui.colored_label(ui.visuals().warn_fg_color,"Die nationale Grundlage hat sich geändert. Für den neuen Standort einen neuen Nachweis anlegen.");
        return;
    }
    ui.label(format!("{} · {} · {}", land, region, v.norm));
    if !de {
        ui.label("Nationale Ergänzungen, Projektgrenzen und die Verwendung des Zeitmodells für Österreich belegen.");
    }
    ui.small(format!(
        "Dicke {} mm · Ecm {} MPa · fctm {} MPa · fct,eff {} MPa",
        z(h),
        z(gzg[0]),
        z(gzg[1]),
        z(gzg[2])
    ));
    let fall = |art: &str| {
        lasten
            .iter()
            .filter(|l| l.art == art)
            .map(|l| l.fall.as_str())
            .collect::<BTreeSet<_>>()
    };
    let qp = fall(QP);
    let chara = fall(CHAR);
    let mut alle = fall(FREQ);
    alle.extend(&qp);
    alle.extend(&chara);
    ui.horizontal_wrapped(|ui| {
        ui.label("Vollständiger Satz vor Ausbau");
        egui::ComboBox::from_id_salt("VorAusbau")
            .selected_text(if v.vor.is_empty() {
                "SLS_QP wählen"
            } else {
                &v.vor
            })
            .show_ui(ui, |ui| {
                for n in qp {
                    ui.selectable_value(&mut v.vor, n.into(), n);
                }
            });
        ui.label("Frühere Spitzenlast");
        egui::ComboBox::from_id_salt("VorSpitze")
            .selected_text(v.spitze.as_deref().unwrap_or("Keine angesetzt"))
            .show_ui(ui, |ui| {
                ui.selectable_value(&mut v.spitze, None, "Keine angesetzt");
                for n in chara {
                    ui.selectable_value(&mut v.spitze, Some(n.into()), n);
                }
            });
    });
    ui.small("Der gewählte Satz wirkt ab t0. Die Differenz zur jeweiligen Endkombination wird ab dem Ausbau angesetzt. Eine angegebene Spitzenlast beschreibt einen früheren Belastungszustand zur Rissprüfung.");
    zeit(ui, &mut v.klima, h, gzg[3]);
    text(
        ui,
        "Fachliche Grundlage für Lastgeschichte, Klima und nationale Anwendung",
        &mut v.nachweis,
    );
    ui.separator();
    ui.strong("Streifen im Grundriss");
    let mut entfernen = None;
    for (i, s) in v.streifen.iter_mut().enumerate() {
        ui.push_id(i, |ui| {
            egui::CollapsingHeader::new(format!("{} · {} · L {} mm", i + 1, s.name, z(s.laenge())))
                .id_salt("Eingabe")
                .default_open(i == 0)
                .show(ui, |ui| {
                    streifen(ui, s, ringe, de);
                    if man {
                        manuell(ui, s, &alle);
                    }
                    if ui.small_button("Streifen entfernen").clicked() {
                        entfernen = Some(i);
                    }
                });
        });
    }
    if let Some(i) = entfernen {
        v.streifen.remove(i);
    }
    if v.streifen.len() < 48 {
        if let Some((a, b)) = rahmen(ringe) {
            ui.horizontal_wrapped(|ui| {
                for (i, name) in ["X-Streifen hinzufügen", "Y-Streifen hinzufügen"]
                    .iter()
                    .enumerate()
                {
                    if ui.button(*name).clicked() {
                        let mut start = [(a[0] + b[0]) / 2., (a[1] + b[1]) / 2.];
                        let mut ende = start;
                        start[i] = a[i];
                        ende[i] = b[i];
                        v.streifen.push(Streifen {
                            name: format!("Streifen {}", v.streifen.len() + 1),
                            a: start,
                            b: ende,
                            breite: (b[i ^ 1] - a[i ^ 1]).min(1000.),
                            ..Default::default()
                        });
                    }
                }
            });
        }
    }
    ui.small("Nach Änderungen den gesamten Flächenstand bestätigen und berechnen.");
}
