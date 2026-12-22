use super::*;
use crate::design::{EDGE, INK, RED, SUB, TEAL, WARNUNG};
use egui::{Color32, Rect, RichText, Sense, Stroke, Ui};
use std::sync::mpsc::{self, Receiver, TryRecvError};

#[derive(Default)]
pub struct Sicht {
    index: usize,
    seite: usize,
    fall: usize,
    wechsel: bool,
    loeschen: bool,
    pfad: String,
    ziel: String,
    info: String,
    problem: bool,
    import: Option<Eingabe>,
    rechnung: Option<(String, Receiver<R<Vec<Ergebnis>>>)>,
    fertig: Option<(String, Vec<Ergebnis>)>,
    geo: Option<(String, R<betondeckung::Geometrie>)>,
}
fn text(ui: &mut Ui, name: &str, v: &mut String) {
    let l = ui.label(name);
    ui.add(
        egui::TextEdit::singleline(v)
            .char_limit(4096)
            .hint_text("Noch offen")
            .desired_width(ui.available_width()),
    )
    .labelled_by(l.id);
}
fn zahl(ui: &mut Ui, name: &str, v: &mut f64, schritt: f64) {
    ui.horizontal_wrapped(|ui| {
        let l = ui.label(name);
        ui.add_sized(
            [105., 23.],
            egui::DragValue::new(v)
                .speed(schritt)
                .max_decimals(8)
                .custom_parser(|s| {
                    s.trim()
                        .replace(',', ".")
                        .parse::<f64>()
                        .ok()
                        .filter(|x| x.is_finite())
                })
                .custom_formatter(|n, _| {
                    format!("{n:.8}")
                        .trim_end_matches('0')
                        .trim_end_matches('.')
                        .replace('.', ",")
                }),
        )
        .labelled_by(l.id);
    });
}
fn paar(ui: &mut Ui, name: &str, v: &mut P, schritt: f64) {
    ui.horizontal_wrapped(|ui| {
        ui.strong(name);
        zahl(ui, "x", &mut v[0], schritt);
        zahl(ui, "y", &mut v[1], schritt);
    });
}
fn quelle(ui: &mut Ui, f: &mut Fundament) {
    let fest = f.herkunft.is_some();
    if let Some(q) = &f.herkunft {
        ui.strong("STRUCT · Auflagerkräfte aus geprüftem Import");
        if q.synthetisch {
            ui.colored_label(WARNUNG, "Synthetische Einwirkungen. Keine Projektlasten.");
        }
        ui.label(format!("{} · {} · {}", q.modell, q.regel, q.lauf));
        ui.small(format!("SHA-256 des Berichts · {}", q.bericht));
        ui.collapsing("Lasten zur manuellen Bearbeitung übernehmen",|ui|{
            ui.label("Die Verbindung zum STRUCT-Lauf wird gelöst. Sohlenkräfte und Gewichtsfaktoren bleiben erhalten.");
            if ui.button("Kombinationen in eigene Eingabe umwandeln").clicked(){
                f.trennen();
            }
        });
    } else {
        ui.strong("Eigene Lasten im lokalen System");
        if let Some(q) = &f.vorlage {
            ui.small(format!(
                "Übernommen aus Lauf {} · Lasten und Kombinationsbelege erneut prüfen.",
                q.lauf
            ));
            if q.synthetisch {
                ui.colored_label(WARNUNG, "Synthetische Vorlage. Keine Projektlasten.");
            }
        }
    }
    ui.add_enabled_ui(!fest, |ui| {
        text(ui, "Fundamentkennung", &mut f.id);
        let alt = f.land.clone();
        ui.horizontal_wrapped(|ui| {
            ui.selectable_value(&mut f.land, "DE".to_owned(), "Deutschland");
            ui.selectable_value(&mut f.land, "AT".to_owned(), "Österreich");
        });
        if alt != f.land {
            f.norm = if f.de() { DIN } else { OEN }.into();
            f.at = if f.de() {
                None
            } else {
                Some(National::default())
            };
            f.region.clear();
            f.normbeleg.clear();
            f.pruefer.clear();
            f.stand.clear();
        }
        text(ui, "Bundesland", &mut f.region);
    });
    text(
        ui,
        "EC2-Grundnorm und nationaler Anhang mit Änderung",
        &mut f.norm,
    );
    text(
        ui,
        "Geltung, Landesvorschrift und Fundstelle",
        &mut f.normbeleg,
    );
    text(
        ui,
        "Tragmodell und Eignung der Kragstreifen",
        &mut f.verfahren,
    );
    text(
        ui,
        "Baugrundgutachten und Annahmen zum starren Kontakt",
        &mut f.boden,
    );
    text(
        ui,
        "Anschluss, horizontale Lasten und Torsion",
        &mut f.horizontal,
    );
    ui.label("Rechteckiges Einzelfundament, eine rechteckige Stütze, konstante Dicke und starre horizontale Sohle. Geotechnik, Gesamtstabilität, Verformungen und Bauzustände getrennt prüfen.");
    ui.collapsing("Quellen", |ui| {
        for &(titel, url) in QUELLEN {
            ui.hyperlink_to(titel, url);
        }
    });
}
fn geometrie(ui: &mut Ui, f: &mut Fundament) {
    ui.add_enabled_ui(f.herkunft.is_none(), |ui| {
        ui.strong("Fundament im PLAN-Modell");
        ui.horizontal_wrapped(|ui| {
            for (i, x) in f.ort.iter_mut().enumerate() {
                zahl(ui, ["X in m", "Y in m", "Z in m"][i], x, 0.01);
            }
        });
        zahl(ui, "Lokale x-Achse um +Z in Grad", &mut f.winkel, 0.5);
        paar(ui, "Seiten in mm", &mut f.b, 5.);
        zahl(ui, "Höhe h in mm", &mut f.h, 5.);
        zahl(ui, "Gründungstiefe ab Gelände in mm", &mut f.tiefe, 5.);
        ui.strong("Wichten in kN/m³");
        ui.horizontal_wrapped(|ui| {
            zahl(ui, "Beton", &mut f.beton, 0.1);
            zahl(ui, "Erde", &mut f.erde, 0.1);
            zahl(ui, "Gesättigt", &mut f.satt, 0.1);
            zahl(ui, "Wasser", &mut f.wasser, 0.1);
        });
    });
    ui.strong("Lasteinleitungsfläche");
    paar(ui, "Stützenabmessungen in mm", &mut f.c, 2.);
    paar(ui, "Stützenmitte ab Sohlenmitte in mm", &mut f.mitte, 2.);
    ui.small("Der Versatz der Stütze ändert die Hebelarme der Schnitte. Die eingegebenen Momente am Sohlenmittelpunkt enthalten bereits sämtliche Versätze.");
    ui.strong("Normalbeton und Betonstahl");
    ui.horizontal_wrapped(|ui| {
        zahl(ui, "fck in MPa", &mut f.fck, 1.);
        zahl(ui, "fyk in MPa", &mut f.fyk, 1.);
        zahl(ui, "Größtkorn in mm", &mut f.dg, 0.5);
        zahl(ui, "Stahldichte in kg/m³", &mut f.dichte, 1.);
    });
    ui.strong("Gebrauchstauglichkeit");
    ui.horizontal_wrapped(|ui| {
        zahl(ui, "Grenzrissbreite in mm", &mut f.wlim, 0.005);
        zahl(ui, "Kriechbeiwert", &mut f.kriechen, 0.01);
    });
    ui.label("Zusätzliche Mindestbewehrung für Zwang je Lage in mm²/m");
    ui.horizontal_wrapped(|ui| {
        for (i, a) in f.zwang.iter_mut().enumerate() {
            zahl(ui, LAGEN[i], a, 1.)
        }
    });
    text(
        ui,
        "Belege für Exposition, Rissgrenze, Kriechen und Zwang",
        &mut f.risse,
    );
}

fn national(ui: &mut Ui, f: &mut Fundament) {
    if f.de() {
        ui.strong("Deutschland · hinterlegte Regeln der ersten Generation");
        ui.label(DIN);
        ui.label("Ständige und vorübergehende Situationen, B500. γC 1,50 · γS 1,15 · αcc 0,85. Mindestbewehrung für das Rissmoment, Stabstahl mindestens 10 mm.");
        ui.label("CRd,c = 0,15/γC für Fundamente. Kritischer Rundschnitt iterativ, β mindestens 1,10. Zwei gleich stark bewehrte Reihen bei 0,3d und 0,8d nehmen die erhöhte Restkraft ohne Betonanteil auf.");
        ui.label("Die weiteren Reihen sind hier auf höchstens 0,5d radial begrenzt. Durchstanzgrenze 1,4 vRd,c am iterativ bestimmten Rundschnitt.");
        return;
    }
    if f.land != "AT" {
        ui.label("Zuerst das Land festlegen.");
        return;
    }
    let n = f.at.get_or_insert_with(Default::default);
    ui.strong("Österreich · projektbezogene nationale Festlegungen");
    ui.label("Die Werte aus der vereinbarten Ausgabe der ÖNORM und dem Projekt nachweisen. Nur ausgewiesene nationale Ansätze verwenden. Rechenwerte einschließlich Teilsicherheiten eintragen.");
    text(
        ui,
        "Ausgabe, Tabellen und Beleg aller Werte einschließlich Nullansätzen",
        &mut n.beleg,
    );
    macro_rules! felder{($titel:literal,$($id:ident=>$label:literal),+$(,)?)=>{
        ui.collapsing($titel,|ui|{$(zahl(ui,$label,&mut n.$id,0.001);)+});
    }}
    felder!("Material und Verlegung",
        gamma_c=>"γC",gamma_s=>"γS",acc=>"αcc",act_b=>"αct für Verbund",
        verbund_unten=>"Guter Verbund unten bis mm",mindestdicke=>"Mindestdicke in mm",
        phi_min=>"Mindestdurchmesser in mm",abstand=>"Zulässige Teilung in mm",k1=>"Abstand k1 × Ø",k2=>"Abstand dg + k2 in mm",
        as_min=>"As,min / bd",as_fct=>"As-Faktor für fctm / fyk",as_max=>"As,max / Ac",quer_min=>"Anteil quer",xi=>"Grenze x / d");
    felder!("Querkraft und Rundschnitt",c_schub=>"CRd,c Schub",c_stanz=>"CRd,c Durchstanzen",
        v600=>"vmin-Faktor bis 600 mm",v800=>"vmin-Faktor ab 800 mm",rho_max=>"Grenze ρl",beta_min=>"Mindestwert β",
        vmax=>"Faktor vRd,max / vRd,c im kritischen Schnitt, 0 ohne Vergleich",vmax_rand=>"Grenze am Stützenrand in MPa, 0 ohne Vergleich",entlastung=>"Abziehbarer Anteil der Nettobodenreaktion");
    paar(ui, "k für Mx und My", &mut n.k_stanz, 0.01);
    ui.checkbox(
        &mut n.zwei_reihen,
        "Gewähltes Kraftmodell mit zwei Reihen ohne Betonanteil nachgewiesen",
    );
    felder!("Durchstanzbewehrung",fyd_eff=>"fywd,ef in MPa",phi_d=>"Höchstdurchmesser / d",out=>"Außenabstand / d",erste=>"Erste Reihe a / d",zweite=>"Zweite Reihe a / d",weitere=>"Maximaler Folgeabstand / d",anteil_weitere=>"Folgereihe als Anteil von βV / fywd,ef",asw_min=>"Mindestbügel-Faktor vor √fck / fyk",tangential=>"Tangentialabstand / d");
    felder!("Verankerung und Risse",lb_min_phi=>"Mindestlänge in Ø",lb_min_mm=>"Mindestlänge in mm",lb_min_faktor=>"Mindestanteil lb,rqd",faktor_querzug=>"Faktor bei Querzug",riss_k3=>"Rissabstand k3",riss_k14=>"Rissabstand k1 × k2 × k4",kt=>"kt",char_c=>"Charakteristisch σc / fck",char_s=>"Charakteristisch σs / fyk",qp_c=>"Quasi-ständig σc / fck");
    ui.checkbox(
        &mut n.anker_min_fyd,
        "lb,min mit fyd statt tatsächlicher Stahlspannung",
    );
}
fn lasten(ui: &mut Ui, f: &mut Fundament, akt: &mut usize) {
    let frei = f.herkunft.is_none();
    ui.label("Bemessungswerte am Sohlenmittelpunkt in lokalen Achsen. +z nach oben, Druckkraft Fz negativ. Gewichte und Wasser separat ansetzen.");
    ui.add_enabled_ui(frei, |ui| {
        ui.checkbox(
            &mut f.ohne_gewicht,
            "In den Kräften fehlen Fundamentgewicht, Erdauflast und Auftrieb vollständig.",
        );
        if ui.button("Lastkombination ergänzen").clicked() {
            *akt = f.lasten.len();
            f.lasten.push(Last::default());
        }
    });
    if f.lasten.is_empty() {
        return;
    }
    *akt = (*akt).min(f.lasten.len() - 1);
    egui::ComboBox::from_id_salt("Fall")
        .selected_text(format!("{} · {}", *akt + 1, f.lasten[*akt].name))
        .show_ui(ui, |ui| {
            for (i, l) in f.lasten.iter().enumerate() {
                ui.selectable_value(akt, i, format!("{} · {} · {}", i + 1, l.art, l.name));
            }
        });
    let l = &mut f.lasten[*akt];
    ui.push_id(*akt, |ui| {
        ui.add_enabled_ui(frei, |ui| {
            text(ui, "Eindeutige Bezeichnung", &mut l.name);
            ui.horizontal_wrapped(|ui| {
                for art in ART {
                    if ui.selectable_value(&mut l.art, art.into(), art).clicked()
                        && art != "ULS_STR"
                    {
                        l.faktoren = [1.; 3];
                    }
                }
            });
            text(
                ui,
                "Situation, Herkunft und Nachweis der Bemessungswerte",
                &mut l.beleg,
            );
            ui.horizontal_wrapped(|ui| {
                for (i, x) in l.aktion.iter_mut().enumerate() {
                    zahl(
                        ui,
                        ["Fx kN", "Fy kN", "Fz kN", "Mx kNm", "My kNm", "Mz kNm"][i],
                        x,
                        0.1,
                    );
                }
            });
            zahl(ui, "Wasserdruckhöhe über Sohle in mm", &mut l.wasser_mm, 1.);
            ui.add_enabled_ui(l.art == "ULS_STR", |ui| {
                ui.horizontal_wrapped(|ui| {
                    for (i, x) in l.faktoren.iter_mut().enumerate() {
                        zahl(ui, ["γ Beton", "γ Erde", "γ Wasser"][i], x, 0.01);
                    }
                });
            });
        });
        if !l.kombination.is_empty() {
            ui.small(format!("Bereits kombiniert · {}", l.kombination));
        }
        let mut beta = l.beta.is_some();
        if ui
            .checkbox(&mut beta, "Zusätzliche Untergrenze für β")
            .changed()
        {
            l.beta = beta.then_some(1.);
        }
        if let Some(q) = &mut l.beta {
            zahl(ui, "β", &mut *q, 0.01)
        }
    });
    if frei && ui.small_button("Aktuelle Kombination entfernen").clicked() {
        f.lasten.remove(*akt);
    }
}

fn stahl(ui: &mut Ui, f: &mut Fundament) {
    ui.strong("Planabstand zum äußersten Stahl in mm");
    ui.horizontal_wrapped(|ui| {
        for (i, x) in f.deck.iter_mut().enumerate() {
            zahl(ui, SEITEN[i], x, 0.5);
        }
    });
    for seite in 0..2 {
        ui.horizontal_wrapped(|ui| {
            ui.strong(if seite == 0 {
                "Unteres Netz"
            } else {
                "Oberes Netz"
            });
            ui.selectable_value(&mut f.y_aussen[seite], false, "x außen");
            ui.selectable_value(&mut f.y_aussen[seite], true, "y außen");
        });
        for i in seite * 2..seite * 2 + 2 {
            ui.horizontal_wrapped(|ui| {
                ui.label(LAGEN[i]);
                zahl(ui, "Ø mm", &mut f.lagen[i].phi, 0.5);
                zahl(ui, "Teilung höchstens mm", &mut f.lagen[i].teilung, 1.);
            });
        }
    }
    ui.checkbox(
        &mut f.querzug,
        "Querzug im Verankerungsbereich mit erhöhter Verankerungslänge",
    );
    text(
        ui,
        "Verbund, Verankerung, Betonierlage und Querzug",
        &mut f.beleg_verankerung,
    );
    ui.separator();
    ui.strong("Durchstanzbewehrung");
    ui.label("Geschlossene Bügel mit zwei senkrechten Schenkeln und 135°-Haken. Reihen von innen nach außen. Der Abstand a/d bezieht sich auf die Stützenkante.");
    if ui.button("Bügelreihe hinzufügen").clicked() {
        let mut r = f.ringe.last().cloned().unwrap_or_default();
        let anzahl = f.ringe.len();
        if f.de() {
            r.a_d = 0.3 + 0.5 * anzahl as f64
        } else if let Some(q) = &f.at {
            r.a_d = match anzahl {
                0 => q.erste,
                1 => q.zweite,
                _ => r.a_d + q.weitere,
            }
        }
        f.ringe.push(r);
    }
    let mut loeschen = None;
    for (i, r) in f.ringe.iter_mut().enumerate() {
        ui.push_id(i, |ui| {
            ui.group(|ui| {
                ui.horizontal_wrapped(|ui| {
                    ui.strong(format!("Reihe {}", i + 1));
                    zahl(ui, "a/d", &mut r.a_d, 0.005);
                    ui.label("Anzahl Bügel");
                    ui.add(egui::DragValue::new(&mut r.zahl));
                    if ui.small_button("Entfernen").clicked() {
                        loeschen = Some(i)
                    }
                });
                ui.horizontal_wrapped(|ui| {
                    zahl(ui, "Ø mm", &mut r.phi, 0.5);
                    zahl(ui, "Achsbreite mm", &mut r.buegelbreite, 1.);
                    zahl(ui, "Dorndurchmesser mm", &mut r.dorn, 1.);
                    zahl(ui, "Hakenende mm", &mut r.auslauf, 1.);
                });
            });
        });
    }
    if let Some(i) = loeschen {
        f.ringe.remove(i);
    }
    if !f.ringe.is_empty() {
        text(
            ui,
            "Nachweis für räumliche Schließung, Einbindung beider Netze und Biegeform",
            &mut f.buegelnachweis,
        );
    }
}
fn zeichnen(ui: &mut Ui, f: &Fundament, e: &Ergebnis, l: &Fall) {
    let h = ui.available_width().clamp(170., 350.);
    let (rect, _) = ui.allocate_exact_size(egui::vec2(ui.available_width(), h), Sense::hover());
    let k = (((rect.width() - 24.).max(1.) / f.b[0] as f32).min((h - 24.) / f.b[1] as f32)) as f64;
    let ort = |x: f64, y: f64| rect.center() + egui::vec2((x * k) as f32, (-y * k) as f32);
    let p = ui.painter_at(rect);
    let a = Rect::from_two_pos(
        ort(-f.b[0] / 2., -f.b[1] / 2.),
        ort(f.b[0] / 2., f.b[1] / 2.),
    );
    p.rect_filled(a, 0., Color32::from_rgb(233, 237, 240));
    p.add(egui::Shape::convex_polygon(
        l.kontakt
            .polygon_m
            .iter()
            .map(|q| ort(q[0] * 1000., q[1] * 1000.))
            .collect(),
        Color32::from_rgb(219, 244, 245),
        Stroke::new(1.0_f32, TEAL),
    ));
    for b in e.bewehrung.staebe.iter().filter(|s| s.pos <= 2) {
        let punkt = |p: Ort| ort(p[0], p[1]);
        p.line_segment(
            [punkt(b.lokal_mm[0]), punkt(b.lokal_mm[1])],
            Stroke::new(1.0_f32, if b.pos == 1 { TEAL } else { SUB }),
        );
    }
    let stuetze = Rect::from_center_size(
        ort(f.mitte[0], f.mitte[1]),
        egui::vec2((k * f.c[0]) as f32, (k * f.c[1]) as f32),
    );
    p.rect_filled(stuetze, 0., INK);
    if let Some(q) = &l.stanzen {
        let r = (k * q.kritisch.a_mm) as f32;
        p.rect_stroke(
            stuetze.expand(r),
            r,
            Stroke::new(1.7_f32, WARNUNG),
            egui::StrokeKind::Middle,
        );
    }
    for r in &e.bewehrung.ringe {
        for s in &r.schenkel {
            p.circle_filled(ort(s[0], s[1]), 2., WARNUNG);
        }
    }
    p.circle_filled(
        ort(l.kontakt.e_m[0] * 1000., l.kontakt.e_m[1] * 1000.),
        3.,
        RED,
    );
    p.rect_stroke(a, 0., Stroke::new(1.0_f32, EDGE), egui::StrokeKind::Middle);
}
fn ergebnis(ui: &mut Ui, f: &Fundament, e: &Ergebnis, akt: &mut usize) {
    ui.label(
        RichText::new(format!(
            "{} Positionen · {} Stäbe · {} kg",
            e.bewehrung.positionen.len(),
            e.bewehrung.staebe.len(),
            z(e.bewehrung.masse_kg)
        ))
        .strong()
        .color(INK),
    );
    ui.colored_label(
        if !e.fehler.is_empty() {
            RED
        } else if !e.offen.is_empty() {
            WARNUNG
        } else {
            TEAL
        },
        format!(
            "{} Abweichungen · {} offene Punkte",
            e.fehler.len(),
            e.offen.len()
        ),
    );
    if !e.fehler.is_empty() || !e.offen.is_empty() {
        egui::CollapsingHeader::new("Prüfhinweise")
            .default_open(true)
            .show(ui, |ui| {
                for m in &e.fehler {
                    ui.colored_label(RED, m);
                }
                for m in &e.offen {
                    ui.colored_label(WARNUNG, m);
                }
            });
    }
    *akt = (*akt).min(e.faelle.len() - 1);
    egui::ComboBox::from_id_salt("Bemessungsfall")
        .selected_text(&e.faelle[*akt].name)
        .show_ui(ui, |ui| {
            for (i, l) in e.faelle.iter().enumerate() {
                ui.selectable_value(akt, i, format!("{} · {}", l.art, l.name));
            }
        });
    let l = &e.faelle[*akt];
    let s = &l.kontakt;
    zeichnen(ui, f, e, l);
    ui.small("Unteres Netz · Grün zeigt die Druckfläche, Grau die klaffende Fuge. Der rote Punkt markiert die Resultierende.");
    ui.label(format!(
        "N {} kN · Druckfläche {} m² · Eckdrücke {} / {} / {} / {} kPa",
        z(s.n_kn),
        z(s.flaeche_m2),
        z(s.ecken_kpa[0]),
        z(s.ecken_kpa[1]),
        z(s.ecken_kpa[2]),
        z(s.ecken_kpa[3])
    ));
    if let Some(q) = &l.stanzen {
        let k = &q.kritisch;
        ui.label(format!(
            "Durchstanzen · a {} mm · β {} · vEd {} / vRd,c {} MPa · η {}",
            z(k.a_mm),
            z(k.beta),
            z(k.ved_mpa),
            z(k.vrd_mpa),
            z(k.eta)
        ));
        ui.label(format!(
            "VEd,red {} kN · Asw,1+2 {} mm² · d {} mm",
            z(k.v_red_kn),
            z(q.asw_12_mm2),
            z(q.d_mm)
        ));
        for b in &q.reihen {
            ui.label(format!(
                "Reihe {} · Asw {} / {} mm² · η {}",
                b.reihe,
                z(b.asw_vorh),
                z(b.asw_erf),
                z(b.eta)
            ));
        }
    }
    ui.collapsing("Schnitte und Streifen", |ui| {
        for q in &l.schnitte {
            ui.strong(format!(
                "{} · {} · M {} kNm · V {} kN",
                q.rand,
                q.streifen,
                z(q.m_anschnitt_knm),
                z(q.v_anschnitt_kn)
            ));
            for l in &q.lagen {
                if let Some(g) = &l.gzg {
                    ui.label(format!(
                        "{} · σs {} MPa · σc {} MPa · wk {} mm",
                        l.lage,
                        z(g.sigma_s),
                        z(g.sigma_c),
                        z(g.wk_mm)
                    ));
                } else {
                    ui.label(format!(
                        "{} · As {} / {} mm²/m · ηV {}",
                        l.lage,
                        z(l.as_vorh),
                        z(l.as_erf),
                        z(q.eta_v)
                    ));
                }
                if let Some(a) = &l.anker {
                    ui.label(format!(
                        "Verankerung · {} mm benötigt, {} mm verfügbar.",
                        z(a.lb_mm),
                        z(a.frei_mm)
                    ));
                }
            }
        }
    });
    ui.collapsing("Stahlliste", |ui| {
        for q in &e.bewehrung.positionen {
            ui.label(format!(
                "Pos. {} · {} · {} × Ø {} · {} mm · {} kg",
                q.pos,
                q.text,
                q.anzahl,
                z(q.phi),
                z(q.einzeln_mm),
                z(q.kg)
            ));
        }
    });
    if let Some(d) = &e.deckung {
        deckung::anzeigen(ui, d)
    }
}

impl Sicht {
    #[cfg(test)]
    pub(super) fn pruefseite(&mut self, seite: usize, p: &Plan, v: &Eingabe) {
        self.seite = seite;
        if seite == 6 {
            let sig = v.starten(p).unwrap();
            self.fertig = Some((hash(&(&p.bezug, &p.modell, v)), v.rechnen(&sig).unwrap()));
        }
    }
    fn meldung(&mut self, err: bool, msg: impl Into<String>) {
        self.problem = err;
        self.info = msg.into();
    }
    fn eingang(&mut self, ui: &mut Ui, p: &Plan, v: &mut Option<Eingabe>) {
        ui.horizontal_wrapped(|ui| {
            if ui.button("Eigenes Fundament anlegen").clicked() {
                let e = v.get_or_insert_with(|| Eingabe::neu(p));
                if !e.passt(p) {
                    self.meldung(
                        true,
                        "Die Eingabe ist einer anderen PLAN-Revision zugeordnet.",
                    );
                    return;
                }
                self.index = e.fundamente.len();
                self.seite = 0;
                self.fall = 0;
                let mut neu = Fundament {
                    id: format!("F-{:02}", self.index + 1),
                    ..Default::default()
                };
                if let Some(q) = e.fundamente.first() {
                    neu.land = q.land.clone();
                    neu.region = q.region.clone();
                    neu.norm = q.norm.clone();
                    neu.at = q.at.clone();
                }
                e.fundamente.push(neu);
            }
            if v.is_some() && ui.button("Entwurf entfernen").clicked() {
                self.loeschen = true;
            }
        });
        if self.loeschen {
            ui.horizontal_wrapped(|ui| {
                ui.label("Alle Fundamentangaben entfernen?");
                if ui.button("Entfernen").clicked() {
                    *v = None;
                    self.loeschen = false;
                    self.fertig = None;
                }
                if ui.button("Abbrechen").clicked() {
                    self.loeschen = false;
                }
            });
        }
        egui::CollapsingHeader::new("Gesamtmodell oder Fundamentplan")
            .open(self.import.as_ref().map(|_| true))
            .default_open(v.is_none())
            .show(ui, |ui| {
                let vorher = self.pfad.clone();
                text(ui, "JSON-Datei", &mut self.pfad);
                if self.pfad != vorher {
                    self.import = None;
                }
                ui.horizontal_wrapped(|ui| {
                    #[cfg(windows)]
                    if ui.button("Datei auswählen").clicked() {
                        if let Some(path) = rfd::FileDialog::new()
                            .add_filter("JSON", &["json"])
                            .pick_file()
                        {
                            self.pfad = path.display().to_string();
                            self.import = None;
                        }
                    }
                    if ui.button("Zuordnung prüfen").clicked() {
                        self.import = None;
                        match eingang::datei(Path::new(self.pfad.trim()), p) {
                            Ok(daten) => {
                                self.meldung(
                                    false,
                                    format!(
                                        "{} Fundamente für die aktuelle PLAN-Revision verfügbar.",
                                        daten.fundamente.len()
                                    ),
                                );
                                self.import = Some(daten)
                            }
                            Err(m) => self.meldung(true, m),
                        }
                    }
                });
                if let Some(d) = self.import.as_ref() {
                    for f in &d.fundamente {
                        ui.label(format!(
                            "{} · {} · {} · {} Lasten",
                            f.id,
                            f.land,
                            f.region,
                            f.lasten.len()
                        ));
                    }
                    if ui
                        .button(if v.is_some() {
                            "Aktuelle Fundamente durch geprüfte Eingabe ersetzen"
                        } else {
                            "Geprüfte Fundamente übernehmen"
                        })
                        .clicked()
                    {
                        if d.passt(p) {
                            *v = self.import.take();
                            self.index = 0;
                            self.seite = 0;
                            self.fall = 0;
                            self.fertig = None;
                            self.info.clear();
                        } else {
                            self.meldung(true, "PLAN-Revision wurde geändert. Erneut prüfen.");
                            self.import = None;
                        }
                    }
                }
            });
    }
    fn berechnen(&mut self, ui: &mut Ui, p: &Plan, v: &Eingabe, key: &str) {
        if let Some((stand, rx)) = &self.rechnung {
            if stand != key {
                self.rechnung = None
            } else {
                match rx.try_recv() {
                    Ok(Ok(e)) => {
                        self.fertig = Some((key.into(), e));
                        self.rechnung = None;
                        self.info.clear();
                    }
                    Ok(Err(m)) => {
                        self.meldung(true, m);
                        self.rechnung = None;
                    }
                    Err(TryRecvError::Disconnected) => {
                        self.meldung(true, "Berechnung wurde unterbrochen.");
                        self.rechnung = None;
                    }
                    Err(TryRecvError::Empty) => {
                        ui.spinner();
                        ui.label("Fundamente werden berechnet …");
                    }
                }
            }
        }
        if ui
            .add_enabled(
                self.rechnung.is_none(),
                egui::Button::new("Alle Fundamente berechnen"),
            )
            .clicked()
        {
            match v.starten(p) {
                Err(m) => self.meldung(true, m),
                Ok(sig) => {
                    let (tx, rx) = mpsc::channel();
                    let v = v.clone();
                    let ctx = ui.ctx().clone();
                    self.rechnung = Some((key.into(), rx));
                    self.fertig = None;
                    std::thread::spawn(move || {
                        let _ = tx.send(v.rechnen(&sig));
                        ctx.request_repaint();
                    });
                }
            }
        }
        let Some((stand, e)) = &self.fertig else {
            return;
        };
        if stand != key {
            ui.colored_label(WARNUNG, "Geänderte Eingaben. Berechnung aktualisieren.");
            return;
        }
        let Some(q) = e.get(self.index) else { return };
        ergebnis(ui, &v.fundamente[self.index], q, &mut self.fall);
        ui.separator();
        text(ui, "Neue HTML- oder JSON-Datei", &mut self.ziel);
        let mut sichern = false;
        ui.horizontal_wrapped(|ui| {
            #[cfg(windows)]
            for ext in ["html", "json"] {
                if ui
                    .button(format!("{} wählen", ext.to_ascii_uppercase()))
                    .clicked()
                {
                    if let Some(path) = rfd::FileDialog::new()
                        .add_filter(ext, &[ext])
                        .set_file_name(format!("Fundamentplan.{ext}"))
                        .save_file()
                    {
                        self.ziel = path.display().to_string();
                    }
                }
            }
            sichern = ui.button("Fundamentplan speichern").clicked();
        });
        if sichern {
            match ausgabe::speichern(Path::new(self.ziel.trim()), p, v, e) {
                Ok(()) => self.meldung(false, "Fundamentplan gespeichert und erneut gelesen."),
                Err(m) => self.meldung(true, m),
            }
        }
    }
    pub(crate) fn wahl(&mut self, _p: &Plan, v: Option<&Eingabe>, id: &str) {
        if let Some(i) = v.and_then(|e| e.fundamente.iter().position(|f| f.id == id)) {
            self.index = i;
            self.fall = 0;
            self.wechsel = false;
            self.loeschen = false;
        }
    }
    pub(crate) fn aktiv<'a>(&self, v: Option<&'a Eingabe>) -> Option<&'a str> {
        Some(v?.fundamente.get(self.index)?.id.as_str())
    }
    pub fn zeigen(&mut self, ui: &mut Ui, p: &Plan, v: &mut Option<Eingabe>) {
        ui.heading("Einzelfundamente");
        ui.label(
            RichText::new(
                "Betonbemessung nach EC2 · Getrennte Prüfung von Baugrund und Standsicherheit",
            )
            .color(SUB),
        );
        self.eingang(ui, p, v);
        if !self.info.is_empty() {
            ui.colored_label(if self.problem { RED } else { TEAL }, &self.info);
        }
        let Some(e) = v else { return };
        if !e.passt(p) {
            ui.colored_label(
                WARNUNG,
                "Fremder PLAN-Stand. Passendes Modell öffnen oder die Fundamentdaten neu anlegen.",
            );
            return;
        }
        if e.fundamente.is_empty() {
            return;
        }
        self.index = self.index.min(e.fundamente.len() - 1);
        ui.horizontal_wrapped(|ui| {
            for (i, f) in e.fundamente.iter().enumerate() {
                if ui.selectable_value(&mut self.index, i, &f.id).changed() {
                    self.fall = 0;
                    self.wechsel = false;
                }
            }
            if ui.button("Fundament entfernen …").clicked() {
                self.wechsel = true;
            }
        });
        if self.wechsel {
            if ui.button("Ausgewähltes Fundament löschen").clicked() {
                e.fundamente.remove(self.index);
                self.wechsel = false;
                if e.fundamente.is_empty() {
                    *v = None
                }
                return;
            }
            if ui.button("Behalten").clicked() {
                self.wechsel = false
            }
        }
        ui.horizontal_wrapped(|ui| {
            for (i, t) in [
                "Projekt",
                "Geometrie",
                "Lasten",
                "Bewehrung",
                "Normwerte",
                "Deckung",
                "Prüfen und ausgeben",
            ]
            .iter()
            .enumerate()
            {
                ui.selectable_value(&mut self.seite, i, *t);
            }
        });
        ui.separator();
        let f = &mut e.fundamente[self.index];
        ui.push_id(("Fundament",self.index),|ui|match self.seite{
            0=>quelle(ui,f),1=>geometrie(ui,f),2=>lasten(ui,f,&mut self.fall),3=>stahl(ui,f),4=>national(ui,f),
            5=>{
                let key=hash(&((&f.id,&f.land,&f.region),f.b,f.h,f.mitte,f.c,&f.lagen,&f.ringe,f.y_aussen,f.deck,f.fck,f.fyk,f.dg,f.dichte,&f.at));
                if self.geo.as_ref().is_none_or(|(s,_)|s!=&key){
                    self.geo=Some((key,f.verlegen().and_then(|b|b.deckung(f))));
                }
                match &self.geo.as_ref().unwrap().1{
                    Ok(g)=>g.zeigen(ui,&mut f.deckung,&f.land,&f.region,&f.id),
                    Err(m)=>betondeckung::unvollstaendig(ui,&mut f.deckung,m.clone())
                }
            }
            _=>{
                text(ui,"Prüfvermerk für dieses Fundament",&mut f.pruefer);
                let sig=f.signatur(p);
                if f.stand==sig&&beleg(&f.pruefer){
                    ui.colored_label(TEAL,"Kombinationen und Eingaben bestätigt. Keine Freigabe.");
                    if ui.small_button("Bestätigung zurücknehmen").clicked(){f.stand.clear();}
                }else if ui.button("Eingaben, Lastzuordnung und Modell bestätigen").clicked(){
                    match f.pruefen().and_then(|_|pruefe(beleg(&f.pruefer),"Prüfvermerk angeben.")){
                        Ok(())=>{f.stand=sig;self.info.clear();},Err(m)=>self.meldung(true,m)
                    }
                }
                ui.label("Nach Änderungen pro Fundament neu bestätigen. Die Ausgabe erfordert den aktuellen Stand aller Fundamente.");
            }
        });
        if self.seite == 6 {
            let key = hash(&(&p.bezug, &p.modell, &e));
            self.berechnen(ui, p, e, &key);
        }
    }
}

impl Sicht {
    pub(crate) fn gesamtlauf(
        &mut self,
        p: &Plan,
        bytes: &[u8],
        _wahl: Option<&str>,
    ) -> Result<(), String> {
        self.import = None;
        let neu = eingang::lesen(bytes, p)?;
        self.info.clear();
        self.import = Some(neu);
        Ok(())
    }
}
