//! Eingaben, fachliche Bestätigung und fallbezogene Auswertung im STRUCT-Arbeitsbereich.
use super::{gebrauch::Bezug, profil::Katalog, stabilitaet::Haltung, *};
use eframe::egui::{self, pos2, vec2, ComboBox, DragValue, Rect, Sense, Stroke, Ui};

fn fmt(x: f64) -> String {
    format!("{:.3}", if x.abs() < 0.0005 { 0. } else { x }).replace('.', ",")
}
fn zahl(ui: &mut Ui, name: &str, x: &mut f64, schritt: f64) {
    ui.horizontal(|ui| {
        ui.label(name);
        ui.add(
            DragValue::new(x)
                .speed(schritt)
                .max_decimals(7)
                .custom_parser(|s| {
                    s.trim()
                        .replace(',', ".")
                        .replace('−', "-")
                        .parse::<f64>()
                        .ok()
                        .filter(|x| x.is_finite())
                }),
        );
    });
}
fn text(ui: &mut Ui, name: &str, x: &mut String) {
    ui.label(name);
    ui.add(
        egui::TextEdit::singleline(x)
            .desired_width(f32::INFINITY)
            .char_limit(950),
    );
}
fn hinweis(ui: &mut Ui, msg: impl Into<String>) {
    ui.colored_label(ui.visuals().warn_fg_color, msg.into());
}

pub fn profil_ui(ui: &mut Ui, t: &mut Körper) {
    let mut aktiv = t.stahlprofil.is_some();
    if ui
        .checkbox(
            &mut aktiv,
            "Profil für Steifigkeit und Eigengewicht · Stahl oder Aluminium",
        )
        .changed()
    {
        t.stahlprofil = aktiv.then(Profil::default);
    }
    let Some(p) = t.stahlprofil.as_mut() else {
        return;
    };
    ui.push_id("stahlprofil",|ui|{
        ui.horizontal_wrapped(|ui|{
            let mut form=p.form;
            ComboBox::from_id_salt("form").selected_text(form.titel()).show_ui(ui,|ui|{
                for art in Form::ALLE {ui.selectable_value(&mut form,art,art.titel());}
            });
            if form!=p.form { *p=Profil{form,..Default::default()}; }
            if ui.button("IPE 300 einsetzen").on_hover_text("Ersetzt Maße und Profil durch das gewalzte IPE 300.").clicked() {
                *p=Profil::ipe300();
                (t.b,t.h)=(0.15,0.3);
            }
            if ui.button("HE 200 B einsetzen").on_hover_text("Ersetzt Maße und Profil durch das gewalzte HE 200 B.").clicked() {
                *p=Profil::heb200();
                (t.b,t.h)=(0.2,0.2);
            }
        });
        ui.small("Außenmaße oben in m · Breite in y, Höhe in z · Profilmaße hier in mm");
        if p.form.i() {
            ui.horizontal_wrapped(|ui|{
                zahl(ui,"Steg",&mut p.steg_mm,0.1);
                zahl(ui,"Flansch",&mut p.gurt_mm,0.1);
                if p.form==Form::Walz {zahl(ui,"Ausrundung",&mut p.radius_mm,0.1);}
            });
            let mut katalog=p.katalog.is_some();
            if ui.checkbox(&mut katalog,"Torsions- und Wölbkennwerte aus Profiltabelle verwenden").changed() {
                p.katalog=katalog.then(Katalog::default);
            }
            if let Some(k)=&mut p.katalog {
                ui.horizontal_wrapped(|ui|{
                    zahl(ui,"Iₜ · cm⁴",&mut k.j_cm4,0.05);
                    zahl(ui,"Iω · cm⁶",&mut k.iw_cm6,10.);
                });
                text(ui,"Profilbezeichnung, Tabellenquelle und Ausgabe",&mut k.quelle);
                let key=p.katalog_key(t.b,t.h);
                if p.katalog.as_ref().unwrap().bestaetigt!=key && ui.button("Tabellenwerte für diese Abmessungen bestätigen").clicked() {
                    p.katalog.as_mut().unwrap().bestaetigt=key;
                }
            } else {
                ui.small("Torsion aus Geometrie nach SCI P385. Für ein katalogisiertes Profil Iₜ und Iω mit der Tabelle abgleichen.");
            }
        } else if p.form.rhs() {
            ui.horizontal_wrapped(|ui|{
                zahl(ui,"Wand",&mut p.steg_mm,0.1);
                zahl(ui,"Radius außen",&mut p.radius_mm,0.1);
                zahl(ui,"Radius innen",&mut p.innenradius_mm,0.1);
            });
        } else if p.form.chs() {
            ui.small("Breite und Höhe entsprechen dem Außendurchmesser.");
            zahl(ui,"Wand",&mut p.steg_mm,0.1);
        }
        if ui.button("E = 210 GPa und ν = 0,3 setzen").on_hover_text("G wird aus E und ν bestimmt. Baustoff und Wichte bleiben unverändert.").clicked() {
            t.e_gpa=210.;
            t.nu=Some(0.3);
            t.g_gpa=None;
        }
    });
}

fn zeichnung(ui: &mut Ui, p: &Profil, q: &Werte) {
    let breite = ui.available_width().max(80.);
    let (a, _) = ui.allocate_exact_size(vec2(breite, 165.), Sense::hover());
    if !ui.is_rect_visible(a) {
        return;
    }
    let farbe = ui.visuals().selection.bg_fill;
    let linie = Stroke::new(1_f32, ui.visuals().weak_text_color());
    let hintergrund = ui.visuals().extreme_bg_color;
    let painter = ui.painter_at(a);
    painter.rect_filled(a, 5., hintergrund);
    let z = a.center();
    let faktor = ((a.width() - 12.) / q.b_mm as f32).min((a.height() - 24.) / q.h_mm as f32);
    let (w, h) = (q.b_mm as f32 * faktor, q.h_mm as f32 * faktor);
    let (tw, tf, r) = (
        p.steg_mm as f32 * faktor,
        p.gurt_mm as f32 * faktor,
        p.radius_mm as f32 * faktor,
    );
    let huelle = Rect::from_center_size(z, vec2(w, h));
    if p.form.i() {
        painter.rect_filled(Rect::from_center_size(z, vec2(tw, h)), 0., farbe);
        for sz in [-1., 1.] {
            painter.rect_filled(
                Rect::from_center_size(z + vec2(0., sz * (h - tf) / 2.), vec2(w, tf)),
                0.,
                farbe,
            );
            if r > 0. {
                for sy in [-1., 1.] {
                    let ecke = z + vec2(sy * (tw / 2. + r), sz * (h / 2. - tf - r));
                    for i in 0..16 {
                        let t = i as f32 / 16.;
                        let dy = r * (1. - (1. - t * t).sqrt());
                        let a = ecke + vec2(-sy * r, sz * (t + 1. / 16.) * r);
                        painter.rect_filled(
                            Rect::from_two_pos(a, a + vec2(sy * dy, -sz * r / 16.)),
                            0.,
                            farbe,
                        );
                    }
                }
            }
        }
    } else if p.form.chs() {
        painter.circle_filled(z, w / 2., farbe);
        painter.circle_filled(z, w / 2. - tw, hintergrund);
    } else {
        painter.rect_filled(huelle, r, farbe);
        if p.form.rhs() {
            painter.rect_filled(
                huelle.shrink(tw),
                p.innenradius_mm as f32 * faktor,
                hintergrund,
            );
        }
    }
    painter.line_segment(
        [pos2(z.x - w / 2. - 12., z.y), pos2(z.x + w / 2. + 12., z.y)],
        linie,
    );
    painter.line_segment([pos2(z.x, a.top() + 3.), pos2(z.x, a.bottom() - 3.)], linie);
    if breite > 245. {
        painter.text(
            pos2(z.x + w / 2. + 18., z.y),
            egui::Align2::LEFT_CENTER,
            "y",
            egui::FontId::proportional(13.),
            linie.color,
        );
        painter.text(
            pos2(z.x + 5., a.top() + 4.),
            egui::Align2::LEFT_TOP,
            "z",
            egui::FontId::proportional(13.),
            linie.color,
        );
        painter.text(
            a.left_top() + vec2(9., 8.),
            egui::Align2::LEFT_TOP,
            "Schnitt",
            egui::FontId::proportional(12.),
            linie.color,
        );
    }
    ui.small(format!(
        "b × h = {} × {} mm · A = {} cm² · Iᵧ = {} cm⁴ · I_z = {} cm⁴",
        fmt(q.b_mm),
        fmt(q.h_mm),
        fmt(q.a_mm2 * 1e-2),
        fmt(q.iy_mm4 * 1e-4),
        fmt(q.iz_mm4 * 1e-4)
    ));
}

fn grundlagen(ui: &mut Ui, v: &mut Eingabe, t: &Körper) {
    if let Some(p) = &t.stahlprofil {
        if let Ok(q) = p.werte(t.b, t.h) {
            zeichnung(ui, p, &q);
        }
    }
    ui.horizontal_wrapped(|ui| {
        ui.label("Geltungsbereich");
        for (code, land) in [("DE", "Deutschland"), ("AT", "Österreich")] {
            if ui.selectable_label(v.land == code, land).clicked() && v.land != code {
                v.land = code.into();
                v.region.clear();
                v.norm.clear();
                v.anwendung.clear();
                v.quelle.clear();
                v.regeln = false;
                v.national = NationaleWerte::default();
            }
        }
    });
    text(ui, "Bundesland", &mut v.region);
    if v.land == "DE" {
        if ui.button("DIN-Hochbauprofil mit NA 2015 übernehmen").on_hover_text("Übernimmt Ausgaben, Abschnittsbeleg und Beiwerte. Die Anwendbarkeit ist für das Projekt zu prüfen.").clicked() {
            v.national=NationaleWerte::din();
            v.norm="DIN EN 1993-1-1:2010-12 + A1:2014-07 + NA:2015-08".into();
            v.quelle="DIN EN 1993-1-1/NA:2015-08 zu 6.1(1), 6.3.2.2 und 6.3.3, DIN EN 1993-1-5/NA:2010-12 zu 5.1(2), Hochbau".into();
            v.regeln=false;
        }
        if v.national.de_2015 {
            ui.small(
                "Gebundenes Referenzprofil. Den Geltungsstand im Bundesland gesondert klären.",
            );
            if ui.button("Eigene nationale Eingabe").clicked() {
                v.national = NationaleWerte::default();
                v.norm.clear();
                v.quelle.clear();
                v.regeln = false;
            }
        }
    } else if v.land == "AT" {
        ui.small("ÖNORM EN 1993 mit den geltenden nationalen Ergänzungen, Ausgaben und Belegen erfassen.");
    }
    if v.land == "AT" {
        if ui
            .button("ÖNORM 2014 und B 1993-1-1 von 2017 eintragen")
            .clicked()
        {
            v.norm = "ÖNORM EN 1993-1-1:2014-10-15 + ÖNORM B 1993-1-1:2017-11-01".into();
            v.regeln = false;
        }
    } else if v.land == "DE" && !v.national.de_2015 {
        ui.horizontal_wrapped(|ui| {
            for na in ["2018-12", "2022-10"] {
                if ui.button(format!("DIN mit NA {na} eintragen")).clicked() {
                    v.norm = format!("DIN EN 1993-1-1:2010-12 + A1:2014-07 + NA:{na}");
                    v.regeln = false;
                }
            }
        });
    }
    ui.add_enabled_ui(!v.national.de_2015, |ui| {
        text(ui, "EC3 und nationale Ergänzungen mit Ausgabe", &mut v.norm);
        text(
            ui,
            "Belege für Beiwerte und Methoden mit Abschnitt",
            &mut v.quelle,
        );
        ui.horizontal_wrapped(|ui| {
            zahl(ui, "γM0", &mut v.national.gamma_m0, 0.01);
            zahl(ui, "γM1", &mut v.national.gamma_m1, 0.01);
            zahl(ui, "η Schubbeulen", &mut v.national.eta_schub, 0.01);
        });
    });
    text(
        ui,
        "Anwendungsgrundlage, Baurechtsstand und Projektbezug",
        &mut v.anwendung,
    );
    ui.checkbox(&mut v.regeln,"Knicklinien nach Tabellen 6.2 und 6.4, allgemeiner Kippnachweis und Anhang B sind anwendbar.");
    ui.separator();
    ui.strong("Werkstoff und Produkt");
    let s = &mut v.stahl;
    text(ui, "Stahlsorte einschließlich Gütegruppe", &mut s.sorte);
    ui.horizontal_wrapped(|ui| {
        ui.label("Nennklasse");
        for n in [235, 275, 355, 420, 460] {
            ui.selectable_value(&mut s.nenn, n, format!("S{n}"));
        }
    });
    ui.horizontal_wrapped(|ui| {
        zahl(ui, "fᵧ · MPa", &mut s.fy_mpa, 1.);
        zahl(ui, "fᵤ · MPa", &mut s.fu_mpa, 1.);
        zahl(ui, "gültig bis mm", &mut s.abgedeckt_bis_mm, 0.5);
    });
    text(
        ui,
        "Beleg für Festigkeit, Dickengruppe, Duktilität und Temperatur",
        &mut s.produkt,
    );
    ui.checkbox(&mut v.ungeschwaecht,"Keine Schwächung durch Bohrungen, Öffnungen oder Ausklinkungen. Werkstoff für das Bauteil geeignet.");
}

fn kippdaten(ui: &mut Ui, d: &mut Kippen, form: Form) {
    if !form.rhs() && !form.chs() {
        ui.horizontal_wrapped(|ui| {
            ui.selectable_value(&mut d.art, Haltung::Offen, "Offen");
            ui.selectable_value(&mut d.art, Haltung::Gehalten, "Druckgurt gehalten");
            ui.selectable_value(
                &mut d.art,
                Haltung::Gabel,
                "Seitlich und gegen Verdrehen gehaltene Enden",
            );
            ui.selectable_value(&mut d.art, Haltung::Extern, "Mcr vorgeben");
        });
        if d.art == Haltung::Gabel {
            ui.small("NCCI SN003a · seitlicher Halt an beiden Enden. k und kw unter 1 nur mit Beleg. z_g positiv bei Last in Richtung Schubmittelpunkt.");
            ui.horizontal_wrapped(|ui| {
                zahl(ui, "Halterungsabstand · m", &mut d.laenge_m, 0.01);
                zahl(ui, "k", &mut d.k, 0.01);
                zahl(ui, "kw", &mut d.kw, 0.01);
            });
            ui.horizontal_wrapped(|ui| {
                zahl(ui, "C₁", &mut d.c1, 0.01);
                zahl(ui, "C₂", &mut d.c2, 0.01);
                zahl(ui, "z_g · mm", &mut d.zg_mm, 1.);
            });
        }
        if d.art == Haltung::Extern {
            zahl(ui, "Mcr · kNm", &mut d.mcr_knm, 1.);
        }
    } else {
        ui.small("Rechteck- und Rundrohre werden nach 6.3.2.1(2) als kippsicher behandelt.");
    }
    if !form.i() && !form.rhs() {
        let mut aktiv = d.interaktion.is_some();
        if ui
            .checkbox(
                &mut aktiv,
                "Externe Interaktionsbeiwerte bei Druck mit Biegung",
            )
            .changed()
        {
            d.interaktion = aktiv.then_some([0.; 4]);
        }
        if let Some(k) = &mut d.interaktion {
            ui.horizontal_wrapped(|ui| {
                for (i, name) in ["kyy", "kyz", "kzy", "kzz"].into_iter().enumerate() {
                    zahl(ui, name, &mut k[i], 0.01);
                }
            });
        }
    }
    if (!form.rhs() && !form.chs()) || d.interaktion.is_some() {
        text(
            ui,
            "Beleg für Halterung, Momentenverlauf und Beiwerte",
            &mut d.beleg,
        );
    }
}
fn stabilitaet(ui: &mut Ui, v: &mut Eingabe, t: &Körper, s: &System, auswahl: &mut String) {
    ui.strong("Biegeknicken und Drillknicken");
    ui.horizontal_wrapped(|ui| {
        zahl(ui, "Lcr,y · m", &mut v.knicklaenge_m[0], 0.01);
        zahl(ui, "Lcr,z · m", &mut v.knicklaenge_m[1], 0.01);
        if t.stahlprofil.as_ref().is_some_and(|p| p.form.i()) {
            zahl(ui, "Lcr,T · m", &mut v.knicklaenge_m[2], 0.01);
        }
    });
    if let Some([a, b]) = t.punkte {
        let l = norm(minus(b, a));
        if ui
            .button(format!(
                "Stablänge {} m in die Knicklängen übernehmen",
                fmt(l)
            ))
            .clicked()
        {
            v.knicklaenge_m = [l; 3];
        }
    }
    text(
        ui,
        "Herkunft der Knicklängen, Lagerung und Systemstabilität",
        &mut v.stabilitaet,
    );
    ui.checkbox(&mut v.ausgesteift,"Ausgesteiftes System und Anwendbarkeit des Ersatzstabverfahrens einschließlich globaler Imperfektionen geprüft.");
    let Some(p) = &t.stahlprofil else {
        return;
    };
    if p.form.rhs() {
        return;
    }
    ui.separator();
    ui.strong("Biegedrillknicken und Interaktion");
    ui.small("Die gemeinsame Eingabe gilt für alle STR-Kombinationen ohne eigene Zuordnung. Bei veränderlichem Lastbild für jeden Fall getrennt prüfen.");
    ui.push_id("grundkippen", |ui| kippdaten(ui, &mut v.kippen, p.form));
    let faelle = if v.manuell {
        v.schnitte
            .iter()
            .map(|z| z.fall.trim().to_owned())
            .filter(|s| !s.is_empty())
            .collect::<BTreeSet<_>>()
    } else {
        s.norm
            .as_ref()
            .and_then(|b| b.bilden(s).ok())
            .unwrap_or_default()
            .into_iter()
            .filter(|f| f.kind == "ULS_STR")
            .map(|f| f.case)
            .collect()
    };
    if !faelle.is_empty() {
        if !faelle.contains(auswahl) {
            *auswahl = faelle.first().unwrap().clone();
        }
        ui.horizontal_wrapped(|ui| {
            ComboBox::from_id_salt("zuordnung")
                .selected_text(auswahl.as_str())
                .show_ui(ui, |ui| {
                    for k in &faelle {
                        ui.selectable_value(auswahl, k.clone(), k);
                    }
                });
            if !v.je_fall.contains_key(auswahl) && ui.button("Eigene Kippdaten anlegen").clicked() {
                v.je_fall.insert(auswahl.clone(), v.kippen.clone());
            }
        });
    }
    let mut loeschen = None;
    for (name, k) in &mut v.je_fall {
        ui.push_id(name, |ui| {
            ui.collapsing(format!("Eigene Kippdaten · {name}"), |ui| {
                if !faelle.contains(name) {
                    hinweis(ui, "Der Lastfall ist im aktuellen Modell nicht vorhanden.");
                }
                kippdaten(ui, k, p.form);
                if ui.button("Wieder gemeinsame Kippdaten verwenden").clicked() {
                    loeschen = Some(name.clone());
                }
            })
        });
    }
    if let Some(name) = loeschen {
        v.je_fall.remove(&name);
    }
}

fn verformung(ui: &mut Ui, v: &mut Eingabe) {
    if v.manuell {
        ui.label("Die Durchbiegung wird aus dem gemeinsamen FEM-Lauf bestimmt. In der manuellen Schnittauswahl bleibt sie offen.");
        return;
    }
    ui.small("Die Grenzwerte gelten getrennt nach Kombination und lokaler Richtung. Für Kragarme den Bezug zum festen Ende oder zur unverformten Achse wählen.");
    text(
        ui,
        "Quelle und Zweck der Verformungsgrenzen",
        &mut v.gzg_beleg,
    );
    for (i, d) in v.gzg.iter_mut().enumerate() {
        ui.push_id(i, |ui| {
            ui.separator();
            ui.strong(format!(
                "{} · {}",
                GZG[i],
                ["Charakteristisch", "Häufig", "Quasi-ständig"][i]
            ));
            ui.horizontal_wrapped(|ui| {
                for a in [Bezug::Sehne, Bezug::Absolut, Bezug::EndeA, Bezug::EndeB] {
                    ui.selectable_value(&mut d.bezug, a, a.titel());
                }
            });
            ui.checkbox(&mut d.aktiv, "Grenzwerte vergleichen");
            if d.aktiv {
                crate::querweg::eingabe(ui, "Zusätzlich", &mut d.quer);
                ui.horizontal_wrapped(|ui| {
                    if ui.selectable_label(!d.relativ, "Direkt in mm").clicked() && d.relativ {
                        d.relativ = false;
                        d.y = 0.;
                        d.z = 0.;
                    }
                    if ui
                        .selectable_label(d.relativ, "Verhältnis zur Stablänge")
                        .clicked()
                        && !d.relativ
                    {
                        d.relativ = true;
                        d.y = 0.;
                        d.z = 0.;
                    }
                });
                ui.horizontal_wrapped(|ui| {
                    zahl(
                        ui,
                        if d.relativ { "y ≤ L /" } else { "y · mm" },
                        &mut d.y,
                        0.1,
                    );
                    zahl(
                        ui,
                        if d.relativ { "z ≤ L /" } else { "z · mm" },
                        &mut d.z,
                        0.1,
                    );
                });
                let mut aktiv = d.drill_mrad.is_some();
                if ui
                    .checkbox(&mut aktiv, "Verdrehung um x begrenzen")
                    .changed()
                {
                    d.drill_mrad = aktiv.then_some(0.);
                }
                if let Some(dreh) = &mut d.drill_mrad {
                    zahl(ui, "Verdrehung · mrad", dreh, 0.01);
                    if d.bezug == Bezug::Sehne {
                        ui.small("Bei Sehnenbezug gilt für die Verdrehung die Rotation ab A.");
                    }
                }
            }
        });
    }
}

fn schnitte(ui: &mut Ui, v: &mut Eingabe, s: &System) {
    ui.horizontal_wrapped(|ui| {
        ui.selectable_value(&mut v.manuell, false, "Gesamtmodell");
        ui.selectable_value(&mut v.manuell, true, "Manuelle STR-Schnitte");
    });
    if !v.manuell {
        ui.label("Der Nachweis verwendet die STR-Kombinationen und drei GZG-Familien aus dem bestätigten, linearen Gesamtmodell.");
        if let Some(b) = &s.norm {
            ui.small(format!("{} · {} · {}", b.country, b.region, b.basis));
            match b.bilden(s) {
                Ok(faelle) => {
                    let mut str_n = 0;
                    let mut sls = 0;
                    for fall in &faelle {
                        if fall.kind == "ULS_STR" {
                            str_n += 1;
                        }
                        if GZG.contains(&fall.kind) {
                            sls += 1;
                        }
                    }
                    ui.label(format!("{str_n} STR-Kombinationen · {sls} Kombinationen für die Gebrauchstauglichkeit"));
                }
                Err(e) => hinweis(ui, e),
            }
        } else {
            hinweis(
                ui,
                "Unter Lasten die Bemessungsgrundlage und Einwirkungskombinationen anlegen.",
            );
        }
        return;
    }
    ui.label("Je Zeile die sechs gleichzeitig wirkenden, bereits gewichteten STR-Schnittgrößen im lokalen Achsensystem eingeben. Zug ist positiv. Gleiche Lastfallnamen bilden eine Stabhülle.");
    ui.small("Bei einem Lastsprung die beiden Ufer als getrennte Zeilen eingeben. Zwischen manuell eingegebenen Stationen erfolgt keine Interpolation.");
    let mut entf = None;
    for (i, reihe) in v.schnitte.iter_mut().enumerate() {
        ui.push_id(i, |ui| {
            ui.separator();
            ui.horizontal_wrapped(|ui| {
                ui.strong(format!("Schnitt {}", i + 1));
                ui.add(
                    egui::TextEdit::singleline(&mut reihe.fall)
                        .hint_text("Fall und Herkunft")
                        .desired_width(170.)
                        .char_limit(120),
                );
                zahl(ui, "x · m", &mut reihe.station_m, 0.01);
                if ui.button("Entfernen").clicked() {
                    entf = Some(i);
                }
            });
            for j in 0..2 {
                ui.horizontal_wrapped(|ui| {
                    for k in 3 * j..3 * j + 3 {
                        zahl(
                            ui,
                            [
                                "N · kN",
                                "Vy · kN",
                                "Vz · kN",
                                "Mt · kNm",
                                "My · kNm",
                                "Mz · kNm",
                            ][k],
                            &mut reihe.werte[k],
                            0.1,
                        );
                    }
                });
            }
        });
    }
    if let Some(i) = entf {
        v.schnitte.remove(i);
    }
    if v.schnitte.len() < 512 && ui.button("Schnitt hinzufügen").clicked() {
        v.schnitte.push(Handwert::default());
    }
}

fn kennwert(ui: &mut Ui, name: &str, a: f64) {
    let von = ui.visuals().widgets.active.bg_fill;
    let farbe = if a > 1. {
        ui.visuals().error_fg_color
    } else {
        von
    };
    let text = format!("{name} · {} %", fmt(100. * a));
    ui.add(
        egui::ProgressBar::new(a.clamp(0., 1.) as f32)
            .fill(farbe)
            .text(text),
    );
}
fn tragfaehigkeit(ui: &mut Ui, z: &Tragfaehigkeit) {
    let q = &z.schnitt;
    let s = &q.massgebend;
    let [n, vy, vz, t, my, mz] = s.schnittgroessen;
    for o in &z.offen {
        hinweis(ui, o);
    }
    ui.label(format!(
        "{} · Querschnitt bei x = {} m · {}",
        z.fall,
        fmt(s.station_m),
        s.ufer
    ));
    ui.small(format!(
        "N {} kN · Vy {} kN · Vz {} kN · Mt {} kNm · My {} kNm · Mz {} kNm",
        fmt(n),
        fmt(vy),
        fmt(vz),
        fmt(t),
        fmt(my),
        fmt(mz)
    ));
    ui.label(format!(
        "|σ| ≤ {} MPa · |τ| ≤ {} MPa · σᵥ ≤ {} MPa",
        fmt(s.sigma_mpa),
        fmt(s.tau_mpa),
        fmt(s.sigma_v_mpa)
    ));
    kennwert(
        ui,
        if q.nur_brutto {
            "Nur Bruttospannungen"
        } else {
            "Elastische Querschnittshülle"
        },
        q.obere_grenze,
    );
    ui.small(format!(
        "N_Rd Druck {} kN · Zug {} kN · My,Rd {} kNm · Mz,Rd {} kNm",
        fmt(q.nrd_kn),
        fmt(q.ntrd_kn),
        fmt(q.myrd_knm),
        fmt(q.mzrd_knm)
    ));
    ui.small(format!(
        "Vy,Rd {} kN · Vz,Rd {} kN · Mt,Rd {} kNm · einzeln bei freier Verwölbung",
        fmt(q.vy_rd_kn),
        fmt(q.vz_rd_kn),
        fmt(q.mt_rd_knm)
    ));
    let Some(stab) = &z.stab else {
        return;
    };
    if stab.y.is_some() || stab.kippen.is_some() {
        ui.separator();
        ui.strong("Stabilität des ganzen Stabs");
        ui.small(format!(
            "Hülle aus {} · N Druck {} kN · |My| {} kNm · |Mz| {} kNm",
            z.fall,
            fmt(q.n_druck_kn),
            fmt(q.max_abs[4]),
            fmt(q.max_abs[5])
        ));
        for (titel, k) in [
            ("Knicken um y", &stab.y),
            ("Knicken um z", &stab.z),
            ("Drillknicken", &stab.drill),
        ] {
            if let Some(k) = k {
                ui.label(format!(
                    "{titel} · Linie {} · λ̄ {} · χ {}",
                    k.linie,
                    fmt(k.lambda),
                    fmt(k.chi)
                ));
                ui.small(format!(
                    "Ncr {} kN · Nb,Rd {} kN · {} %",
                    fmt(k.n_cr_kn),
                    fmt(k.n_b_rd_kn),
                    fmt(k.ausnutzung * 100.)
                ));
            }
        }
        if let Some(lt) = &stab.kippen {
            ui.label(format!(
                "Biegedrillknicken · Linie {} · λ̄LT {} · χLT {}",
                lt.linie,
                fmt(lt.lambda),
                fmt(lt.chi)
            ));
            ui.small(format!(
                "Mcr {} kNm · Mb,Rd {} kNm · {} %",
                fmt(lt.m_cr_knm),
                fmt(lt.m_b_rd_knm),
                fmt(lt.ausnutzung * 100.)
            ));
        }
        if let Some(a) = &stab.interaktion {
            ui.label(a.verfahren);
            ui.small(format!(
                "kyy {} · kyz {} · kzy {} · kzz {}",
                fmt(a.k_yy),
                fmt(a.k_yz),
                fmt(a.k_zy),
                fmt(a.k_zz)
            ));
            ui.label(format!(
                "Gl. 6.61 · {} %     Gl. 6.62 · {} %",
                fmt(100. * a.gl_661),
                fmt(100. * a.gl_662)
            ));
        }
        kennwert(ui, "Stabilität", stab.ausnutzung);
    }
}
fn ergebnis(ui: &mut Ui, e: &Ergebnis, filter: &mut String) {
    ui.strong(&e.bewertung);
    for o in &e.offen {
        hinweis(ui, o);
    }
    let d = &e.druckteile;
    let q = &e.geometrie;
    ui.label(format!(
        "Querschnittsklassen · Druck {} · My {} · Mz {}",
        d.klasse_druck, d.klasse_my, d.klasse_mz
    ));
    ui.small(&d.detail);
    ui.collapsing("Querschnittswerte und Klassifizierung", |ui| {
        ui.label(format!(
            "A {} mm² · Iᵧ {} cm⁴ · I_z {} cm⁴",
            fmt(q.a_mm2),
            fmt(q.iy_mm4 * 1e-4),
            fmt(q.iz_mm4 * 1e-4)
        ));
        ui.label(format!(
            "J {} cm⁴ · Iω {} cm⁶ · Wt {} cm³",
            fmt(q.j_mm4 * 1e-4),
            fmt(q.iw_mm6 * 1e-6),
            fmt(q.wt_mm3 * 1e-3)
        ));
        ui.small(&q.torsion);
        ui.label(format!(
            "Wel,y {} cm³ · Wel,z {} cm³",
            fmt(q.wy_mm3 * 1e-3),
            fmt(q.wz_mm3 * 1e-3)
        ));
        ui.label(format!(
            "Wpl,y {} cm³ · Wpl,z {} cm³",
            fmt(q.wpl_y_mm3 * 1e-3),
            fmt(q.wpl_z_mm3 * 1e-3)
        ));
        ui.label(format!(
            "ε {} · Schlankheit Steg/Rohr {} · Gurt {}",
            fmt(d.epsilon),
            fmt(d.schlankheit_steg),
            fmt(d.schlankheit_gurt)
        ));
        if d.klasse4_berechnet {
            ui.label(format!(
                "ρ {} · Aeff {} mm² · Weff,z {} cm³",
                fmt(d.rho_steg),
                fmt(d.a_eff_mm2),
                fmt(d.wz_eff_mm3 * 1e-3)
            ));
        }
    });
    let offen = e
        .tragfaehigkeit
        .iter()
        .filter(|z| !z.offen.is_empty())
        .count();
    let kritisch = e
        .tragfaehigkeit
        .iter()
        .max_by(|a, b| a.ausnutzung.total_cmp(&b.ausnutzung));
    if let Some(z) = kritisch {
        ui.separator();
        ui.strong(format!("Größter berechneter GZT-Wert · {}", z.fall));
        tragfaehigkeit(ui, z);
    }
    ui.separator();
    ui.horizontal_wrapped(|ui| {
        ui.strong(format!(
            "{} STR-Fälle · {offen} mit offenen Punkten",
            e.tragfaehigkeit.len()
        ));
        ui.add(
            egui::TextEdit::singleline(filter)
                .hint_text("Lastfälle filtern")
                .desired_width(165.),
        );
    });
    let suche = filter.trim().to_lowercase();
    for z in e
        .tragfaehigkeit
        .iter()
        .filter(|z| z.fall.to_lowercase().contains(&suche))
    {
        let hinweis = if z.offen.is_empty() { "" } else { " · offen" };
        ui.push_id(&z.fall, |ui| {
            ui.collapsing(
                format!("{} · {} %{hinweis}", z.fall, fmt(z.ausnutzung * 100.)),
                |ui| tragfaehigkeit(ui, z),
            );
        });
    }
    if !e.gebrauch.is_empty() {
        ui.separator();
        ui.strong("Gebrauchstauglichkeit");
        ui.small("Verformung aus Knotenwerten und Krümmung im Stabinneren. Vorzeichen beziehen sich auf die lokalen Achsen.");
        for z in e
            .gebrauch
            .iter()
            .filter(|z| z.fall.to_lowercase().contains(&suche))
        {
            let wert = z.ausnutzung.map_or_else(
                || "Grenzen offen".into(),
                |x| format!("{} %", fmt(100. * x)),
            );
            ui.push_id(&z.fall, |ui| {
                ui.collapsing(
                    format!("{} · {} · {}", z.fall, z.bezug.titel(), wert),
                    |ui| {
                        z.quer.zeigen(ui);
                        for (achse, w, einheit) in [
                            ("y", &z.y_mm, "mm"),
                            ("z", &z.z_mm, "mm"),
                            ("Drillung", &z.verdrehung_mrad, "mrad"),
                        ] {
                            let grenze = w.grenze.map_or_else(String::new, |g| {
                                format!(" · Grenze {} {einheit}", fmt(g))
                            });
                            ui.label(format!(
                                "{achse} · {} {einheit} bei {} m{grenze}",
                                fmt(w.wert),
                                fmt(w.ort_m)
                            ));
                        }
                    },
                );
            });
        }
    }
}

#[derive(Default)]
pub struct Sicht {
    auswahl: String,
    letzte_wahl: String,
    reiter: usize,
    fall: String,
    filter: String,
    cache: Option<(String, R<Ergebnis>)>,
}

impl Sicht {
    pub(crate) fn waehlen(&mut self, id: &str) {
        self.auswahl = id.into();
        self.letzte_wahl = id.into();
        self.cache = None;
        self.fall.clear();
    }
    pub fn zeigen(
        &mut self,
        ui: &mut Ui,
        s: &System,
        liste: &mut Liste,
        alu: &std::collections::BTreeSet<&str>,
        verbund: &std::collections::BTreeSet<&str>,
        wahl: Option<&str>,
        run: &str,
        fem: Option<(&Netz, &Lauf)>,
    ) {
        ui.heading("Stahlbau");
        ui.label("EC3 · Generation 1 · Querschnitt, Stabilität und Verformung");
        ui.small("Gerade, doppelt symmetrische Stäbe bei Normaltemperatur. Anschlüsse, Krafteinleitungen, Ermüdung und Brand separat prüfen.");
        let ids = s
            .teile
            .iter()
            .filter(|t| !t.flaeche && t.rolle == Rolle::Tragend && !alu.contains(t.id.as_str()))
            .map(|t| t.id.as_str())
            .collect::<Vec<_>>();
        let mut weg = None;
        for id in liste.keys().filter(|k| !ids.contains(&k.as_str())) {
            if ui
                .button(format!("{id} · verwaisten Stahlnachweis entfernen"))
                .clicked()
            {
                weg = Some(id.clone());
            }
        }
        if let Some(id) = weg {
            liste.remove(&id);
        }
        if ids.is_empty() {
            ui.label("Zuerst eine tragende Stabachse unter Bauteile anlegen.");
            return;
        }
        let profile = s
            .teile
            .iter()
            .filter(|t| {
                t.rolle == Rolle::Tragend
                    && !t.flaeche
                    && t.stahlprofil.is_some()
                    && !alu.contains(t.id.as_str())
                    && (!verbund.contains(t.id.as_str()) || liste.contains_key(&t.id))
            })
            .collect::<Vec<_>>();
        let offen = profile
            .iter()
            .filter(|t| !liste.contains_key(&t.id))
            .collect::<Vec<_>>();
        if !profile.is_empty() {
            ui.small(format!(
                "{} tragende Stahlprofile · {} ohne Bemessungseingaben",
                profile.len(),
                offen.len()
            ));
        }
        let alt = self.auswahl.clone();
        let aktuell = wahl.unwrap_or("");
        if aktuell != self.letzte_wahl && ids.contains(&aktuell) {
            self.auswahl = aktuell.into();
        }
        self.letzte_wahl = aktuell.into();
        if let Some(t) = offen.first() {
            if ui
                .button(format!("Nächsten offenen Stab wählen · {}", t.id))
                .clicked()
            {
                self.auswahl = t.id.clone();
            }
        }
        if !ids.contains(&self.auswahl.as_str()) {
            self.auswahl = ids
                .iter()
                .copied()
                .find(|&id| liste.contains_key(id))
                .or_else(|| {
                    s.teile
                        .iter()
                        .find(|t| t.stahlprofil.is_some() && ids.contains(&t.id.as_str()))
                        .map(|t| t.id.as_str())
                })
                .unwrap_or(ids[0])
                .to_owned();
        }
        ComboBox::from_id_salt("ec3_stab")
            .selected_text(&self.auswahl)
            .show_ui(ui, |ui| {
                for &id in &ids {
                    ui.selectable_value(&mut self.auswahl, id.into(), id);
                }
            });
        if verbund.contains(self.auswahl.as_str()) {
            ui.label("Verbundträger. Bauphase und Nutzung unter Verbundbau prüfen. Der zusätzliche EC3-Nachweis hier belastet den Stahlquerschnitt mit allen ausgewählten Fällen ohne mitwirkende Betonplatte.");
        }
        if alt != self.auswahl {
            self.filter.clear();
            self.fall.clear();
            self.reiter = 0;
            self.cache = None;
        }
        let id = self.auswahl.clone();
        let Some(t) = s.teile.iter().find(|t| t.id == id) else {
            return;
        };
        let typ = t
            .stahlprofil
            .as_ref()
            .map_or("Profil offen", |p| p.form.titel());
        ui.label(format!("{id} · {typ} · {}", t.material));
        if liste.contains_key(&id) && ui.button("Stahlnachweis entfernen").clicked() {
            liste.remove(&id);
            self.cache = None;
            return;
        }
        if t.stahlprofil.is_none() {
            hinweis(ui,"Unter Bauteile das Stahlprofil wählen und die Abmessungen sowie den Werkstoff eintragen.");
            return;
        }
        if !liste.contains_key(&id) {
            if ui.button("Stab bemessen").clicked() {
                let mut v = Eingabe::default();
                if let Some(a) = &s.norm {
                    v.land = a.country.clone();
                    v.region = a.region.clone();
                }
                liste.insert(id.clone(), v);
            } else {
                let mut kopie = None;
                for (name, k) in liste.iter() {
                    if ui
                        .button(format!("Grundlagen von {name} kopieren"))
                        .clicked()
                    {
                        let mut v = k.clone();
                        v.bestaetigt.clear();
                        v.schnitte.clear();
                        v.je_fall.clear();
                        v.ungeschwaecht = false;
                        v.ausgesteift = false;
                        v.stabilitaet.clear();
                        v.knicklaenge_m = [0.; 3];
                        v.kippen = Kippen::default();
                        kopie = Some(v);
                    }
                }
                if let Some(v) = kopie {
                    liste.insert(id.clone(), v);
                } else {
                    return;
                }
            }
        }
        let v = liste.get_mut(&id).unwrap();
        ui.horizontal_wrapped(|ui| {
            for (i, name) in [
                "Grundlagen",
                "Stabilität",
                "Gebrauch",
                "Schnittgrößen",
                "Auswertung",
            ]
            .iter()
            .enumerate()
            {
                ui.selectable_value(&mut self.reiter, i, *name);
            }
        });
        ui.separator();
        ui.push_id(&id, |ui| match self.reiter {
            0 => grundlagen(ui, v, t),
            1 => stabilitaet(ui, v, t, s, &mut self.fall),
            2 => verformung(ui, v),
            3 => schnitte(ui, v, s),
            _ => {}
        });
        let key = v.schluessel(run, &id);
        if key != v.bestaetigt {
            if let Err(e) = v.modell(s, t) {
                hinweis(ui, e);
                return;
            }
            if ui
                .button("Eingaben für diesen Modellstand bestätigen")
                .clicked()
            {
                v.bestaetigt = key.clone();
                self.reiter = 4;
            } else {
                return;
            }
        }
        if self.reiter != 4 {
            ui.separator();
            if ui.button("Zur Auswertung").clicked() {
                self.reiter = 4;
            }
            return;
        }
        if !v.manuell && fem.is_none() {
            ui.label("Unter Netz und Lauf das gesamte Gebäude berechnen. Danach die Auswertung im Stahlbau öffnen.");
            return;
        }
        if self.cache.as_ref().is_none_or(|(k, _)| k != &key) {
            self.cache = Some((key, rechnen(v, t, run, s, fem)));
        }
        match &self.cache.as_ref().unwrap().1 {
            Ok(e) => ergebnis(ui, e, &mut self.filter),
            Err(e) => hinweis(ui, e),
        }
        ui.small("Der Bericht unter Ergebnis enthält die Eingaben, Einzelwerte und offenen Punkte. Es erfolgt keine Freigabe.");
    }
}
