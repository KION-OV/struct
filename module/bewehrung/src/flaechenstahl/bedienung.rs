use super::*;
use crate::design::{self, INK, RED, SUB, TEAL, WARNUNG};
use egui::{RichText, Ui};
use std::fmt::Write;

fn name(v: &Eingabe, i: usize) -> &'static str {
    if v.wand {
        ["−Z · x", "−Z · y", "+Z · x", "+Z · y"][i]
    } else {
        LAGEN[i]
    }
}

pub(super) fn zahl(ui: &mut Ui, label: &str, x: &mut f64, schritt: f64) {
    ui.horizontal_wrapped(|ui| {
        let l = ui.label(label);
        let width = if schritt < 0.01 { 109. } else { 91. };
        ui.add_sized(
            [width, 23.],
            egui::DragValue::new(x)
                .speed(schritt)
                .max_decimals(7)
                .custom_parser(|s| {
                    s.trim()
                        .replace(',', ".")
                        .parse::<f64>()
                        .ok()
                        .filter(|x| x.is_finite())
                })
                .custom_formatter(|n, _| {
                    let s = format!("{n:.7}");
                    s.trim_end_matches('0')
                        .trim_end_matches('.')
                        .replace('.', ",")
                }),
        )
        .labelled_by(l.id);
    });
}

pub(super) fn text(ui: &mut Ui, bez: &str, x: &mut String) {
    let l = ui.label(bez);
    ui.add(
        egui::TextEdit::singleline(x)
            .char_limit(4096)
            .hint_text("Noch offen")
            .desired_width(ui.available_width()),
    )
    .labelled_by(l.id);
}

fn quelle(ui: &mut Ui, v: &mut Eingabe, land: &str, region: &str) {
    ui.horizontal_wrapped(|ui| {
        ui.strong(if v.wand {
            "Wand oder Scheibe"
        } else {
            "Platte"
        });
        ui.label(format!("{land} · {region} · EC2, Generation 1"));
    });
    ui.small("Bauteilart und Achsen sind in der Geometrie festgelegt.");
    if v.wand {
        ui.label("Y ist vertikal. Die beiden Wandseiten entsprechen −Z und +Z. Bei überwiegender Plattenbiegung die Bemessungsart fachlich prüfen.");
        ui.checkbox(&mut v.schlank, "Schlanke Wand nach 5.8.3.1");
        if land == "DE" {
            ui.checkbox(
                &mut v.durchlaufend,
                "Durchlaufende Decken nach Tabelle NA.9.3",
            );
        }
    } else {
        ui.label("Zug ist positiv. Positive Momente ziehen an der Unterseite −Z.");
    }
    if land == "DE" {
        if ui
            .button("Deutsche Regeln für Ortbeton und B500 einsetzen")
            .clicked()
        {
            v.zuordnen(land, region);
        }
        ui.small("Nationaler Anhang 2013-04 mit Änderung A1 vom Dezember 2015. Landesrecht und Anwendungsbereich am Projekt prüfen.");
    } else if land == "AT" {
        if v.land != land || v.region != region.trim() {
            if ui
                .button("Österreichische Projektwerte neu zuordnen")
                .clicked()
            {
                v.zuordnen(land, region);
            }
        }
        ui.small("Die österreichischen Beiwerte mit Fundstellen aus der gültigen ÖNORM eintragen. Angaben anderer Länder werden beim Wechsel verworfen.");
    }
    if v.land != land || region.trim() != v.region {
        ui.colored_label(WARNUNG, "Land und Bundesland sind noch nicht zugeordnet.");
    }
    text(
        ui,
        "Grundnorm und nationaler Anhang mit Ausgabedatum",
        &mut v.norm,
    );
    text(
        ui,
        "Quellen für Material, nationale Beiwerte und Abschnitte",
        &mut v.quelle,
    );
    text(
        ui,
        "Baurechtsstand und Anwendbarkeit auf dieses Bauteil",
        &mut v.nachweis,
    );
    if v.synthetisch {
        ui.colored_label(WARNUNG, "Dieser Eingabesatz stammt aus einem Softwaretest.");
    }
}

fn geometrie(ui: &mut Ui, v: &mut Eingabe, h: f64) {
    zahl(ui, "Nennmaß erforderlich [mm]", &mut v.c_soll, 1.);
    zahl(ui, "Größtkorn [mm]", &mut v.korndurchmesser, 1.);
    zahl(
        ui,
        "Deckung am Rand und an Öffnungen [mm]",
        &mut v.rand_mm,
        1.,
    );
    for side in 0..2 {
        ui.group(|ui| {
            let titel = if v.wand {
                ["Wandseite −Z", "Wandseite +Z"][side]
            } else {
                ["Unterseite −Z", "Oberseite +Z"][side]
            };
            ui.strong(titel);
            ui.horizontal_wrapped(|ui| {
                zahl(ui, "Deckung [mm]", &mut v.deckung_mm[side], 1.);
                ui.selectable_value(&mut v.aussen_y[side], false, "X außen");
                ui.selectable_value(&mut v.aussen_y[side], true, "Y außen");
            });
            for i in [2 * side, 2 * side + 1] {
                ui.push_id(i, |ui| {
                    ui.horizontal_wrapped(|ui| {
                        ui.strong(["X", "Y"][i % 2]);
                        zahl(ui, "Ø [mm]", &mut v.stab_mm[i], 1.);
                        zahl(ui, "Teilung [mm]", &mut v.teilung_mm[i], 5.);
                        let phi = v.stab_mm[i];
                        let s = v.teilung_mm[i];
                        if phi > 0. && s > 0. {
                            ui.colored_label(
                                TEAL,
                                format!(
                                    "{} mm²/m",
                                    dez(std::f64::consts::PI * 250. * phi * phi / s)
                                ),
                            );
                        }
                    });
                    zahl(
                        ui,
                        "Untergrenze aus Zwang und Zusatznachweisen [mm²/m]",
                        &mut v.zusatzprofil[i],
                        5.,
                    );
                });
            }
        });
    }
    text(
        ui,
        "Herkunft der Untergrenzen, auch bei entfallendem Zwang",
        &mut v.zwang,
    );
    text(
        ui,
        "Beleg für vollständig weitergeführte Stäbe über lbd + d. Leer lässt ρl bei null.",
        &mut v.verankerung,
    );
    match lagen(v, h) {
        Err(e) => {
            ui.colored_label(WARNUNG, e);
        }
        Ok(l) => {
            let breite = ui.available_width();
            if breite >= 212. {
                let (rect, _) =
                    ui.allocate_exact_size(egui::vec2(breite, 148.), egui::Sense::hover());
                let p = ui.painter();
                let beton = egui::Rect::from_min_max(
                    rect.min + egui::vec2(4., 12.),
                    rect.max - egui::vec2(4., 12.),
                );
                p.rect_filled(beton, 4., design::PAPER);
                p.rect_stroke(
                    beton,
                    4.,
                    egui::Stroke::new(1.0_f32, design::EDGE),
                    egui::StrokeKind::Inside,
                );
                let mut ids = [0, 1, 2, 3];
                let tiefe = |i: usize| if i < 2 { h - l[i][2] } else { l[i][2] };
                ids.sort_by(|&a, &b| tiefe(a).total_cmp(&tiefe(b)));
                for (j, &i) in ids.iter().enumerate() {
                    let col = if i % 2 == 0 { TEAL } else { INK };
                    let stroke = egui::Stroke::new(1.0_f32, col);
                    let y = beton.top() + beton.height() * (tiefe(i) / h) as f32;
                    let mark = egui::pos2(beton.left() + beton.width() * 0.32, y);
                    let yy = beton.top() + beton.height() * [0.10, 0.30, 0.70, 0.90][j];
                    let label = egui::pos2(beton.left() + beton.width() * 0.48, yy);
                    let radius = ((l[i][0] / h) as f32 * beton.height() / 2.).clamp(1.3, 7.);
                    if i % 2 == 0 {
                        p.line_segment(
                            [egui::pos2(beton.left() + 9., y), mark],
                            egui::Stroke::new(2. * radius, col),
                        );
                    } else {
                        for n in 0..4 {
                            p.circle_filled(
                                egui::pos2(mark.x - beton.width() * 0.08 * n as f32, y),
                                radius,
                                col,
                            );
                        }
                    }
                    p.line_segment([mark, label - egui::vec2(4., 0.)], stroke);
                    p.text(
                        label,
                        egui::Align2::LEFT_CENTER,
                        format!("{} · {} mm", name(v, i), dez(l[i][2])),
                        egui::FontId::proportional(11.),
                        col,
                    );
                }
            }
            ui.small(format!(
                "Stabachsen von der jeweiligen Außenfläche. Dicke {} mm. Längsteilung schematisch.",
                dez(h)
            ));
        }
    }
}

fn stoff(ui: &mut Ui, v: &mut Eingabe) {
    ui.horizontal_wrapped(|ui| {
        ui.label("Normalbeton nach Tabelle 3.1");
        egui::ComboBox::from_id_salt("flklasse")
            .selected_text(if v.fck > 0. {
                format!("fck = {}", dez(v.fck))
            } else {
                "Klasse wählen".into()
            })
            .show_ui(ui, |ui| {
                for (f, w, t, e) in [
                    (12., 15, 1.6, 27.),
                    (16., 20, 1.9, 29.),
                    (20., 25, 2.2, 30.),
                    (25., 30, 2.6, 31.),
                    (30., 37, 2.9, 33.),
                    (35., 45, 3.2, 34.),
                    (40., 50, 3.5, 35.),
                    (45., 55, 3.8, 36.),
                    (50., 60, 4.1, 37.),
                ] {
                    if ui
                        .selectable_label(v.fck == f, format!("C{f}/{w}"))
                        .clicked()
                    {
                        v.fck = f;
                        v.fctm = t;
                        v.ecm = e * 1000.;
                    }
                }
            });
    });
    ui.small("Die Auswahl setzt fck, fctm und Ecm. Gesteinskörnung und Alter beim ersten Riss gesondert beachten.");
    zahl(ui, "fck [MPa]", &mut v.fck, 1.);
    zahl(ui, "fctm [MPa]", &mut v.fctm, 0.1);
    zahl(ui, "Ecm [MPa]", &mut v.ecm, 100.);
    zahl(ui, "fct,eff bei Rissbildung [MPa]", &mut v.fct_eff, 0.05);
    if v.land == "DE" {
        let mut ja = v.verbundgrenze_de.is_some();
        if ui
            .checkbox(
                &mut ja,
                "Rissabstand für Einzelstäbe begrenzen · DIN NA 7.3.4 (3)",
            )
            .changed()
        {
            v.verbundgrenze_de = ja.then(String::new);
        }
        if let Some(beleg) = &mut v.verbundgrenze_de {
            ui.small("Nur bei enger Teilung nach (7.11). Die separate Schrägrisskontrolle bleibt ungekürzt. Verbund, Lage und fct,eff je Bauteil belegen.");
            ui.add(egui::TextEdit::singleline(beleg).hint_text("Fundstelle oder Planverweis"));
        }
    }
    zahl(ui, "Bewehrung fyk [MPa]", &mut v.fyk, 10.);
    zahl(ui, "Zulässige Stahlzugdehnung [‰]", &mut v.eps_ud, 0.5);
    zahl(
        ui,
        "Effektive Kriechzahl für Dauerlast",
        &mut v.phi_eff,
        0.05,
    );
    text(ui, "Exposition und Zusatzanforderungen", &mut v.exposition);
    zahl(ui, "Zulässige Rissbreite [mm]", &mut v.w_max, 0.01);
    ui.label("Risse werden quasi-ständig verglichen.");
    ui.checkbox(
        &mut v.haeufig_riss,
        "Häufige Kombination zusätzlich vergleichen",
    );
    ui.checkbox(
        &mut v.selten_riss,
        "Charakteristische Kombination zusätzlich vergleichen",
    );
}
/// Dieselben Parameterbezeichnungen für Eingabe und Prüfausgabe.
fn beiwerte(v: &mut Eingabe, mut feld: impl FnMut(&str, &mut f64, f64)) {
    let de = v.land == "DE";
    let r = &mut v.regeln;
    feld("2.4 · γC", &mut r.gamma_c, 0.01);
    feld("2.4 · γS", &mut r.gamma_s, 0.01);
    feld("3.1 · αcc", &mut r.alpha_cc, 0.01);
    feld("6.5 · ν′ für gerissene Druckfelder", &mut r.nu_strut, 0.005);
    feld("6.2 · CRd,c einschließlich γC", &mut r.crdc, 0.001);
    feld("6.2 · k1 in (6.2)", &mut r.schub_k1, 0.001);
    feld("6.2 · Faktor vmin bei d ≤ 600 mm", &mut r.v_600, 0.0005);
    feld("6.2 · Faktor vmin bei d ≥ 800 mm", &mut r.v_800, 0.0005);
    feld("7.2 · σc / fck charakteristisch", &mut r.c_char, 0.01);
    feld("7.2 · σc / fck für lineares Kriechen", &mut r.c_qp, 0.01);
    feld("7.2 · σs / fyk charakteristisch", &mut r.s_char, 0.01);
    feld("7.3 · kt für anhaltende Beanspruchung", &mut r.kt, 0.01);
    feld("7.3 · k3 für den Rissabstand", &mut r.riss_k3, 0.1);
    feld(
        "7.3 · k1 × k2 × k4 für die ungünstigste Dehnungsverteilung",
        &mut r.riss_k14,
        0.001,
    );
    feld(
        "8.2 · k1 als Faktor des Durchmessers",
        &mut r.licht_k1,
        0.01,
    );
    feld("8.2 · k2 zum Größtkorn [mm]", &mut r.licht_k2, 1.);
    feld(
        "9 · As,max / Ac beider Seiten je Richtung",
        &mut r.max_bewehrung,
        0.001,
    );
    if !de {
        feld("9 · Mindestdicke [mm]", &mut v.mindestdicke, 5.);
    }
    if v.wand {
        feld("9.6 · As,v,min / Ac insgesamt", &mut r.wand_v, 0.0001);
        feld("9.6 · Anteil von |Ny| / fyd", &mut r.wand_v_n, 0.01);
        feld("9.6 · As,h,min / Ac insgesamt", &mut r.wand_h, 0.0001);
        feld("9.6 · Mindestanteil As,h / As,v", &mut r.wand_h_v, 0.01);
        feld(
            "9.6 · Kleinster Durchmesseranteil horizontal zu vertikal",
            &mut r.wand_h_phi,
            0.01,
        );
        feld("9.6 · Teilung vertikal höchstens [mm]", &mut r.wand_s_v, 5.);
        feld(
            "9.6 · Teilung vertikal höchstens × h, 0 bei Entfall",
            &mut r.wand_ks_v,
            0.1,
        );
        feld(
            "9.6 · Teilung horizontal höchstens [mm]",
            &mut r.wand_s_h,
            5.,
        );
        feld(
            "9.6 · Teilung horizontal höchstens × h, 0 bei Entfall",
            &mut r.wand_ks_h,
            0.1,
        );
    } else {
        if !de {
            feld(
                "9.2 · Mindestanteil As / (b × d)",
                &mut r.platte_min,
                0.0001,
            );
            feld("9.2 · Faktor vor fctm / fyk", &mut r.platte_fct, 0.01);
            feld("9.3 · Teilung höchstens [mm]", &mut r.platte_s, 5.);
            feld(
                "9.3 · Teilung höchstens × h, 0 bei Entfall",
                &mut r.platte_sh,
                0.1,
            );
        }
        feld(
            "9.3 · Anteil in der schwächeren Richtung",
            &mut r.platte_quer,
            0.01,
        );
    }
}

pub fn zeigen(ui: &mut Ui, v: &mut Eingabe, dicke_mm: f64, land: &str, region: &str) {
    ui.push_id("schale_ec2",|ui|{
        ui.strong("Flächenbemessung");
        quelle(ui,v,land,region);
        egui::CollapsingHeader::new("Beton, Bewehrungsstahl und Rissgrenze").default_open(v.fck==0.)
            .show(ui,|ui|stoff(ui,v));
        egui::CollapsingHeader::new("Vier Lagen, Betondeckung und Verankerung").default_open(true)
            .show(ui,|ui|geometrie(ui,v,dicke_mm));
        egui::CollapsingHeader::new(format!("Erstriss und Zwang · {} Fälle",v.rissfaelle.len())).id_salt("fl_erstriss")
            .show(ui,|ui|zwang::zeigen(ui,v,dicke_mm));
        egui::CollapsingHeader::new("Nationale Beiwerte und Anwendungsgrenzen")
            .default_open(land=="AT"&&v.regeln.gamma_c==0.).show(ui,|ui|{
            ui.label("Anteile als Dezimalzahl. Der Faktor für vmin schließt γC ein und wird mit k hoch 1,5 und √fck multipliziert.");
            if land=="DE" {
                ui.small("Festes Ortbetonprofil. Die Grenzwerte für Platten und schlanke Wände berücksichtigen Dicke und Druckkraft.");
            }else{
                ui.small("Auch Nullwerte und projektbezogene Einschränkungen in den Fundstellen belegen. Für den gewählten Anwendungsbereich die strengsten geltenden Grenzwerte einsetzen.");
            }
            ui.add_enabled_ui(land=="AT"&&v.land==land,|ui|beiwerte(v,|t,x,s|zahl(ui,t,x,s)));
        });
        ui.separator();
        match v.daten(dicke_mm,land,region) {
            Ok(q)=>{
                ui.label(format!("fcd = {} MPa · gerissenes Druckfeld {} MPa · fyd = {} MPa · lichte Höhe {} mm",dez(q.fcd),dez(q.fcd_feld),dez(q.fyd),dez(q.licht)));
                let sign=v.signatur(dicke_mm);
                if v.stand==sign {
                    ui.colored_label(TEAL,"Flächeneingaben für diesen Querschnitt bestätigt.");
                    if ui.button("Bestätigung zurücknehmen").clicked(){v.stand.clear();}
                }else if ui.button("Eingaben und Geltung für diese Dicke bestätigen").clicked(){v.stand=sign;}
            }
            Err(e)=>{ui.colored_label(WARNUNG,e);}
        }
    });
}

fn daten(s: &Spitze) -> String {
    let werte = |k: [f64; 8]| k.map(dez).join(" / ");
    let mut t = format!(
        "{} · {} · Element {} · {}",
        s.eingang.fall,
        s.eingang.art,
        s.eingang.element,
        werte(s.eingang.werte)
    );
    if let Some([a, b, c]) = s.baryzentrisch {
        t.push_str(&format!(
            " · Anteile der drei Eckknoten {a:.5} / {b:.5} / {c:.5}"
        ));
    }
    if s.rechenwerte != s.eingang.werte {
        t.push_str(&format!(" · Mit Mindestausmitte {}", werte(s.rechenwerte)));
    }
    t
}

fn status(e: &Ergebnis) -> String {
    format!("{} Elemente · {} Schnittgrößensätze · {} Ortsauswertungen · {} ohne vollständigen STR-Bedarf · {} Überschreitungen · {} offene Punkte",
        e.anzahl_elemente,e.anzahl,e.stationen,e.ohne_bedarf.len(),e.fehler.len(),e.offen.len())
}

fn lagertext(e: &Ergebnis, i: usize) -> String {
    format!(
        "{} · Ansatz {} · vorhanden {} · Achse {} mm · Raster {} · Teilung bis {} mm",
        name(&e.eingabe, i),
        if e.je_element.is_empty() {
            "offen".into()
        } else {
            format!("{} mm²/m", dez(e.maxima[i]))
        },
        e.vorhanden[i]
            .map(|x| format!("{} mm²/m", dez(x)))
            .unwrap_or_else(|| "offen".into()),
        dez(e.achse_mm[i]),
        e.raster_mm[i]
            .map(|x| format!("{} mm", dez(x)))
            .unwrap_or_else(|| "offen".into()),
        dez(e.achsabstand_max_mm[i])
    )
}

const VEK:&str="Reihenfolge der Schnittgrößen je Meter. Nx, Ny, Nxy in kN, Mx, My, Mxy in kNm, Qx und Qy in kN.";
const ANSATZ:&str="Die Flächenansätze sind gemeinsam zurückgerechnete GZT-Bewehrungsvorschläge an den eingegebenen Achsen. GZG und Querkraft sind für die vorhandenen Stäbe gerechnet. Geänderte Stäbe neu nachweisen.";
const KEIN:&str="Für einzelne Elemente fehlt ein belastbarer STR-Satz. Angezeigte Maxima betreffen nur auswertbare Kombinationen. Keine Gesamtdeckung ableiten.";

pub fn anzeigen(ui: &mut Ui, e: &Ergebnis) {
    ui.strong("EC2 · Bemessung der Flächenbewehrung");
    ui.label(status(e));
    if !e.ohne_bedarf.is_empty() {
        ui.colored_label(WARNUNG, KEIN);
    }
    for i in 0..4 {
        let col = if e.vorhanden[i].is_some_and(|x| e.maxima[i] > x + 1e-8) {
            RED
        } else {
            INK
        };
        ui.colored_label(col, lagertext(e, i));
    }
    ui.small(ANSATZ);
    if !e.erstriss.is_empty() {
        ui.collapsing("Erstriss und Mindeststahl nach 7.3.2", |ui| {
            for w in &e.erstriss {
                ui.label(w.quelle());
            }
        });
    }
    for f in &e.fehler {
        ui.colored_label(RED, f);
    }
    egui::CollapsingHeader::new(format!("Offene Nachweise ({})", e.offen.len()))
        .default_open(true)
        .show(ui, |ui| {
            for f in &e.offen {
                ui.colored_label(WARNUNG, f);
            }
        });
    egui::CollapsingHeader::new("Maßgebende Elemente und Kraftsätze")
        .default_open(true)
        .show(ui, |ui| {
            ui.small(VEK);
            for (titel, s) in &e.spitzen {
                let zeile = if titel.contains("Ungelöster") {
                    titel.clone()
                } else {
                    format!("{titel} · η = {}", dez(s.ausnutzung))
                };
                ui.collapsing(
                    RichText::new(zeile).color(if s.ausnutzung > 1. + 1e-8 { RED } else { INK }),
                    |ui| {
                        ui.label(&s.hinweis);
                        ui.colored_label(SUB, daten(s));
                    },
                );
            }
        });
}

fn esc(s: &str) -> String {
    s.replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
        .replace('"', "&quot;")
        .replace('\'', "&#39;")
}

pub fn bericht(e: &Ergebnis) -> String {
    let v = &e.eingabe;
    let mut s = String::from("<section><h2>EC2 · Flächenbewehrung</h2>");
    let par = |s: &mut String, t: &str| {
        let _ = write!(s, "<p>{}</p>", esc(t));
    };
    par(&mut s, &status(e));
    if v.synthetisch {
        par(
            &mut s,
            "Synthetische Prüfannahmen. Keine nationalen Projektwerte.",
        );
    }
    par(
        &mut s,
        &format!(
            "{} · {} · {} · {} mm · {}",
            v.land,
            v.region,
            if v.wand {
                "Wand mit Y vertikal"
            } else {
                "Platte"
            },
            dez(e.dicke_mm),
            v.norm
        ),
    );
    par(
        &mut s,
        &format!("Regeln und Baustoffe · {} · {}", v.quelle, v.nachweis),
    );
    if let Some(beleg) = &v.verbundgrenze_de {
        par(&mut s,&format!("DIN NA 7.3.4 (3) · Einzelstäbe im Verbund. Bei (7.11) höchstens σs · Ø / (3,6 · fct,eff). Beleg {beleg}"));
    }
    par(
        &mut s,
        &format!(
            "Ausgewertet · {}",
            e.nach_art
                .iter()
                .map(|(k, n)| format!("{k} × {n}"))
                .collect::<Vec<_>>()
                .join(" · ")
        ),
    );
    par(&mut s, ANSATZ);
    if !e.ohne_bedarf.is_empty() {
        par(&mut s, KEIN);
    }
    s.push_str("<h3>Querschnitt und Grenzen</h3>");
    par(&mut s,&format!("Normalbeton · fck = {} MPa · fctm = {} MPa · fct,eff = {} MPa · Ecm = {} MPa · fcd = {} MPa · fcd im gerissenen Feld = {} MPa",dez(v.fck),dez(v.fctm),dez(v.fct_eff),dez(v.ecm),dez(e.fcd_mpa),dez(e.fcd_feld_mpa)));
    par(&mut s,&format!("Stahl · fyk = {} MPa · fyd = {} MPa · Es = 200 GPa · horizontales Plateau · εs,lim = {} ‰",dez(v.fyk),dez(e.fyd_mpa),dez(v.eps_ud)));
    par(
        &mut s,
        &format!(
            "{} · zulässige Rissbreite {} mm · φeff = {} · quasi-ständig{}{}",
            v.exposition,
            dez(v.w_max),
            dez(v.phi_eff),
            if v.haeufig_riss { " und häufig" } else { "" },
            if v.selten_riss {
                " und charakteristisch"
            } else {
                ""
            }
        ),
    );
    par(&mut s,&format!("Deckung unten / oben / Rand {} / {} / {} mm · Soll {} mm · Größtkorn {} mm · lichte Höhe {} mm",dez(v.deckung_mm[0]),dez(v.deckung_mm[1]),dez(v.rand_mm),dez(v.c_soll),dez(v.korndurchmesser),dez(e.licht_mm)));
    if v.wand {
        par(
            &mut s,
            &format!(
                "Schlanke Wand {} · durchlaufende Decken {}",
                if v.schlank { "ja" } else { "nein" },
                if v.durchlaufend { "ja" } else { "nein" }
            ),
        );
    }
    for i in 0..4 {
        par(
            &mut s,
            &format!(
                "{} · Ø {} mm · Vorgabe höchstens {} mm · zusätzliche Untergrenze {} mm²/m",
                lagertext(e, i),
                dez(v.stab_mm[i]),
                dez(v.teilung_mm[i]),
                dez(v.zusatzprofil[i])
            ),
        );
    }
    par(&mut s, &format!("Zwang und Mindestwerte · {}", v.zwang));
    for w in &e.erstriss {
        par(&mut s, &w.quelle());
    }
    par(
        &mut s,
        &format!(
            "Zugkraftdeckung · {}",
            if v.verankerung.trim().is_empty() {
                "offen"
            } else {
                &v.verankerung
            }
        ),
    );
    s.push_str("<h3>Prüfbedarf</h3><ul>");
    for f in &e.fehler {
        let _ = write!(s, "<li><strong>Abweichung</strong> · {}</li>", esc(f));
    }
    for f in &e.offen {
        let _ = write!(s, "<li>Offen · {}</li>", esc(f));
    }
    s.push_str("</ul><h3>Maßgebende Elemente</h3>");
    par(&mut s, VEK);
    for (titel, z) in &e.spitzen {
        let grad = if titel.contains("Ungelöster") {
            String::new()
        } else {
            format!(" · η = {}", dez(z.ausnutzung))
        };
        let _ = write!(
            s,
            "<p><strong>{}{}</strong><br>{}<br>{}</p>",
            esc(titel),
            grad,
            esc(&z.hinweis),
            esc(&daten(z))
        );
    }
    s.push_str("<h3>Nationale und projektspezifische Beiwerte</h3>");
    let mut werte = Vec::new();
    beiwerte(&mut v.clone(), |t, x, _| {
        werte.push(format!("{t} = {}", dez(*x)))
    });
    par(&mut s, &werte.join(" · "));
    par(
        &mut s,
        &format!("Prüfwert der bestätigten Eingabe · {}", e.eingabe.stand),
    );
    s.push_str(
        "<p>Lokale Querschnittsrechnung ohne Bemessungs- oder Ausführungsfreigabe.</p></section>",
    );
    s
}
