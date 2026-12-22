//! Eingaben, Zwischenwerte und Auswertung am ausgewählten Stab.
use super::*;
use eframe::egui::{self, DragValue, Ui};
use tragfaehigkeit::Spitze;

fn de(v: f64) -> String {
    format!("{:.3}", if v.abs() < 0.0005 { 0. } else { v }).replace('.', ",")
}
fn text(ui: &mut Ui, name: &str, v: &mut String) {
    ui.label(name);
    ui.add(
        egui::TextEdit::singleline(v)
            .char_limit(360)
            .desired_width(ui.available_width()),
    );
}
fn zahl(ui: &mut Ui, name: &str, v: &mut f64, schritt: f64) {
    ui.horizontal_wrapped(|ui| {
        ui.label(name);
        ui.add(DragValue::new(v).speed(schritt).max_decimals(7));
    });
}
fn auswahl<T: Copy + PartialEq>(ui: &mut Ui, name: &str, v: &mut T, optionen: &[(T, &str)]) {
    ui.horizontal_wrapped(|ui| {
        ui.label(name);
        let text = optionen
            .iter()
            .find(|(k, _)| *k == *v)
            .map_or("Offen", |(_, t)| *t);
        egui::ComboBox::from_id_salt(ui.next_auto_id())
            .selected_text(text)
            .show_ui(ui, |ui| {
                for &(k, t) in optionen {
                    ui.selectable_value(v, k, t);
                }
            });
    });
}

fn stoff(ui: &mut Ui, v: &mut Eingabe, t: &Körper) {
    ui.label(format!(
        "Tragwerk · {} · E = {} GPa · G = {} GPa",
        t.material,
        de(t.e_gpa),
        t.g_gpa.map_or_else(|| "offen".into(), de)
    ));
    ui.horizontal_wrapped(|ui| {
        ui.label("Kennwerte übernehmen");
        if ui.button("C24").clicked() {
            v.holz = Stoff::c24();
            if v.land == "AT" {
                v.holz.g05 = 0.;
                v.holz.beleg = "EN 338:2016 · C24, G05 ergänzen".into()
            }
        }
        if ui.button("GL24h").clicked() {
            v.holz = Stoff::gl24h();
            v.nass = false
        }
    });
    let h = &mut v.holz;
    auswahl(
        ui,
        "Nadelholz",
        &mut h.art,
        &[
            (Bauart::Offen, "Offen"),
            (Bauart::Vollholz, "Vollholz"),
            (Bauart::Brettschichtholz, "Brettschichtholz"),
        ],
    );
    text(ui, "Festigkeitsklasse oder Produkt", &mut h.klasse);
    text(
        ui,
        "Leistungserklärung oder Quelle mit Ausgabe",
        &mut h.beleg,
    );
    ui.label("Charakteristische Festigkeiten in N/mm². Biegefestigkeit je lokaler Achse ohne Größenerhöhung.");
    ui.horizontal_wrapped(|ui| {
        zahl(ui, "fm,y,k", &mut h.fm[0], 0.1);
        zahl(ui, "fm,z,k", &mut h.fm[1], 0.1);
        zahl(ui, "ft,0,k", &mut h.ft, 0.1);
        zahl(ui, "fc,0,k", &mut h.fc, 0.1);
        zahl(ui, "fc,90,k", &mut h.quer, 0.05);
        zahl(ui, "fv,k", &mut h.fv, 0.05);
    });
    ui.label("Steifigkeiten in N/mm²");
    ui.horizontal_wrapped(|ui| {
        zahl(ui, "E0,mean", &mut h.e, 10.);
        zahl(ui, "E0,05", &mut h.e05, 10.);
        zahl(ui, "Gmean", &mut h.g, 1.);
        zahl(ui, "G05", &mut h.g05, 1.);
    });
    auswahl(
        ui,
        "Nutzungsklasse",
        &mut v.nk,
        &[(0, "Offen"), (1, "1"), (2, "2"), (3, "3")],
    );
    if h.art == Bauart::Vollholz || v.nass {
        ui.checkbox(
            &mut v.nass,
            "Vollholz nahe Fasersättigung eingebaut, Trocknung unter Last",
        );
    }
    if h.art == Bauart::Vollholz || h.keilgezinkt {
        ui.checkbox(&mut h.keilgezinkt, "Keilgezinktes Vollholz");
    }
    if v.land == "DE" {
        auswahl(
            ui,
            "Rissfaktor anwenden auf",
            &mut v.risse,
            &[
                (Risse::Beide, "Vy und Vz"),
                (Risse::Vy, "Nur Vy"),
                (Risse::Vz, "Nur Vz"),
            ],
        );
        if v.risse != Risse::Beide {
            text(
                ui,
                "Orientierung der möglichen Rissebenen und Beleg",
                &mut v.quelle_risse,
            )
        }
    }
    if let Err(e) = h.pruefen(t) {
        ui.colored_label(ui.visuals().warn_fg_color, e);
    }
}

fn oesterreich(ui: &mut Ui, v: &mut Eingabe) {
    let Some(p) = v.oesterreich.as_mut() else {
        return;
    };
    ui.label("ÖNORM B 1995-1-1 · Projektwerte nach der anwendbaren Ausgabe prüfen und mit Abschnitt belegen.");
    if (1..=3).contains(&v.nk)
        && ui
            .button("EN-Grundwerte für kmod und kdef einsetzen und prüfen")
            .clicked()
    {
        (p.kmod, p.kdef) = en_kriechen(v.nk, v.nass);
        p.materialbeleg.clear();
    }
    ui.horizontal_wrapped(|ui| {
        zahl(ui, "γM", &mut p.gamma, 0.01);
        zahl(ui, "kdef inkl. Feuchteeinbau", &mut p.kdef, 0.01);
    });
    ui.label("kmod je Lasteinwirkungsdauer");
    ui.horizontal_wrapped(|ui| {
        for (x, t) in p
            .kmod
            .iter_mut()
            .zip(["Ständig", "Lang", "Mittel", "Kurz", "Sehr kurz"])
        {
            zahl(ui, t, x, 0.01);
        }
        if v.dauer.values().any(|d| d.kled == Kled::Wind) {
            zahl(ui, "Wind", &mut p.wind, 0.01)
        }
    });
    text(
        ui,
        "Quelle für Materialbeiwerte und Dauerklassen",
        &mut p.materialbeleg,
    );
    ui.horizontal_wrapped(|ui| {
        for (x, t) in p
            .kcr
            .iter_mut()
            .zip(["kcr für Vy", "kcr für Vz", "kcr für Mt"])
        {
            zahl(ui, t, x, 0.01)
        }
    });
    auswahl(
        ui,
        "Interaktion Vy, Vz und Mt",
        &mut p.schub,
        &[
            (Schubregel::Offen, "Offen"),
            (Schubregel::TorsionLinear, "Vy² + Vz² + Mt"),
            (Schubregel::AlleQuadratisch, "Vy² + Vz² + Mt²"),
            (Schubregel::AlleLinear, "Vy + Vz + Mt"),
        ],
    );
    ui.small("Alle Summanden sind Beträge der dimensionslosen Spannungsverhältnisse.");
    text(
        ui,
        "Belege für Schub, Torsion und Querdruck",
        &mut p.schubbeleg,
    );
    ui.checkbox(
        &mut p.kriechen_stabilitaet,
        "Bei Druck E05 und G05 durch 1 + kdef teilen",
    );
    auswahl(
        ui,
        "Stabilität bei Doppelbiegung",
        &mut p.zweiachsig,
        &[
            (Zweiachsig::Offen, "Offen"),
            (Zweiachsig::NurGehalten, "Nur bei Kipphalterung"),
            (Zweiachsig::Linear, "Lineare Summe mit kc,min"),
            (Zweiachsig::Doppelt, "Zwei Interaktionen bis h/b = 4"),
        ],
    );
    ui.small("Für die doppelte Interaktion wird in der ersten Gleichung der schwache, in der zweiten der starke Biegeanteil quadriert. Der starke Anteil enthält kcrit.");
    text(
        ui,
        "Beleg für Kriechen und Stabilität",
        &mut p.stabilitaetsbeleg,
    );
    auswahl(
        ui,
        "Nettoverformung vor Vorform",
        &mut p.netto,
        &[
            (Netto::Offen, "Offen"),
            (Netto::Quasi, "Quasi-ständig + Kriechen"),
            (Netto::Charakteristisch, "Anfang + Kriechen"),
        ],
    );
    text(
        ui,
        "Quelle für die Verformungskombination",
        &mut p.verformungsbeleg,
    );
}

fn einwirkungen(ui: &mut Ui, v: &mut Eingabe, n: &Ansatz) {
    ui.label("Je Grundlast die Dauerklasse festlegen. Pro Kombination gilt die kürzeste tatsächlich enthaltene Einwirkung.");
    if ui
        .button("Grundlasten mit dem Tragwerk abgleichen")
        .clicked()
    {
        v.zuteilen(&n.aktionen)
    }
    for (name, a) in &n.aktionen {
        if a.art == Art::Ad {
            ui.label(format!("{name} · außergewöhnlich, separat prüfen"));
            continue;
        }
        ui.push_id(name, |ui| {
            ui.strong(format!("{name} · {}", a.kategorie));
            let Some(d) = v.dauer.get_mut(name) else {
                ui.colored_label(
                    ui.visuals().warn_fg_color,
                    "Zuordnung fehlt. Grundlasten abgleichen.",
                );
                return;
            };
            if a.art == Art::G {
                ui.label("Ständige Einwirkung");
            } else {
                let vorher = d.kled;
                auswahl(
                    ui,
                    "Dauer",
                    &mut d.kled,
                    &[
                        (Kled::Offen, "Offen"),
                        (Kled::Lang, "Lang"),
                        (Kled::Mittel, "Mittel"),
                        (Kled::Kurz, "Kurz"),
                        (Kled::Wind, "Wind"),
                        (Kled::SehrKurz, "Sehr kurz"),
                    ],
                );
                if vorher != d.kled {
                    d.quelle.clear()
                }
                if v.land == "DE" {
                    ui.horizontal_wrapped(|ui| {
                        for (text, k) in [
                            ("Nutzung A, B oder D", Kled::Mittel),
                            ("Nutzung C", Kled::Kurz),
                            ("Lager E1", Kled::Lang),
                            ("Schnee bis 1.000 m", Kled::Kurz),
                            ("Schnee über 1.000 m", Kled::Mittel),
                            ("Wind", Kled::Wind),
                        ] {
                            if ui.small_button(text).clicked() {
                                d.kled = k;
                                d.quelle = format!("DIN-NA Tabelle NA.1 · {text}");
                            }
                        }
                    });
                }
            }
            text(ui, "Herleitung der Dauerklasse", &mut d.quelle);
        });
    }
    if let Ok(p) = v.parameter() {
        ui.label(format!(
            "γM {} · kdef {} · kcr für Vy / Vz / Mt {} / {} / {}",
            de(p.gamma),
            de(p.kdef),
            de(p.kcr[0]),
            de(p.kcr[1]),
            de(p.kcr[2])
        ));
        ui.horizontal_wrapped(|ui| {
            for d in [
                Kled::Staendig,
                Kled::Lang,
                Kled::Mittel,
                Kled::Kurz,
                Kled::Wind,
                Kled::SehrKurz,
            ] {
                if d != Kled::Wind || p.wind > 0. {
                    ui.label(format!(
                        "{} · kmod {}",
                        d.text(),
                        de(d.kmod(p.kmod, p.wind))
                    ));
                }
            }
        });
    }
}

fn stabilitaet(ui: &mut Ui, v: &mut Eingabe, t: &Körper) {
    ui.label("Längen am ausgesteiften Gesamtsystem einschließlich seitlicher Halterungen und ungünstigem Lastangriff bestimmen.");
    let a = &mut v.stabil;
    ui.horizontal_wrapped(|ui| {
        zahl(ui, "Knicklänge um y in m", &mut a.knicklaenge_m[0], 0.01);
        zahl(ui, "Knicklänge um z in m", &mut a.knicklaenge_m[1], 0.01);
    });
    if ui
        .button("Für beidseitige Gelenke die Stablänge in beiden Richtungen ansetzen")
        .clicked()
    {
        a.knicklaenge_m = [laenge(t); 2]
    }
    auswahl(
        ui,
        "Kippsicherung",
        &mut a.kippen,
        &[
            (Kippform::Offen, "Offen"),
            (Kippform::Gehalten, "Durchgehend gehalten"),
            (Kippform::Laenge, "Wirksame Länge"),
        ],
    );
    if a.kippen == Kippform::Gehalten {
        ui.label("Die Druckseite muss für beide Momentenvorzeichen durchgehend seitlich gehalten sein. An den Lagern ist eine Gabellagerung erforderlich.");
    } else if a.kippen == Kippform::Laenge {
        zahl(ui, "Wirksame Kipplänge in m", &mut a.kipp_laenge_m, 0.02);
        ui.small("Bei Gabellagerung und Lasteinleitung in der Schwerpunktachse können die Werte aus Tabelle 6.1 eingesetzt werden. Für Lasten am Druckrand 2 h addieren.");
        ui.horizontal_wrapped(|ui| {
            for (name, f) in [
                ("Konstantes Moment", 1.),
                ("Gleichlast", 0.9),
                ("Einzellast in Feldmitte", 0.8),
            ] {
                if ui.small_button(name).clicked() {
                    a.kipp_laenge_m = f * laenge(t)
                }
            }
            if ui.small_button("2 h addieren").clicked() {
                a.kipp_laenge_m += 2. * t.h.max(t.b)
            }
        });
    }
    if v.land == "DE" && v.nk >= 2 {
        ui.small("Bei Druck wird die Steifigkeit für den Stabilitätsnachweis auch unterhalb der Schwelle nach DIN-NA NA.5.9 abgemindert.");
    }
    text(
        ui,
        "System, Aussteifung, Gabellager, Lastangriff und Längen",
        &mut a.beleg,
    );
}

fn auflager(ui: &mut Ui, v: &mut Eingabe, t: &Körper) {
    ui.label("Die Richtung bezeichnet die Kraft auf das Holz. Ein direktes Lager verwendet die zugehörige FEM-Reaktion. Bei einer konzentrierten Krafteinleitung wird der Querkraftsprung am Knoten verwendet.");
    text(
        ui,
        "Lagerungsnachweis und gegebenenfalls Grund für fehlenden Querdruck",
        &mut v.auflagerbeleg,
    );
    let mut loeschen = None;
    for (i, k) in v.kontakte.iter_mut().enumerate() {
        ui.push_id(i,|ui|{
            ui.separator();
            text(ui,"Bezeichnung des Kontakts",&mut k.name);
            zahl(ui,"Station ab A in m",&mut k.station_m,0.01);
            auswahl(ui,"Kraft aus",&mut k.kraft,&[(Lagerart::Offen,"Offen"),(Lagerart::Direkt,"Einzelnem FEM-Lager"),(Lagerart::Sprung,"Querkraftsprung")]);
            let achsen=[Achse::PlusY,Achse::MinusY,Achse::PlusZ,Achse::MinusZ];
            auswahl(ui,"Lokale Richtung",&mut k.richtung,&achsen.map(|a|(a,a.text())));
            ui.horizontal_wrapped(|ui|{
                zahl(ui,"Kontaktbreite in mm",&mut k.breite_mm,1.);
                zahl(ui,"Kontaktlänge in mm",&mut k.laenge_mm,1.);
            });
            ui.label("Freie Ausbreitung bis zum Holzende oder zur halben lichten Entfernung zum nächsten Kontakt. Null unterdrückt die Verlängerung.");
            ui.horizontal_wrapped(|ui|{
                zahl(ui,"Links in mm",&mut k.rand_mm[0],1.);
                zahl(ui,"Rechts in mm",&mut k.rand_mm[1],1.);
                zahl(ui,"Lichtes Maß l₁ in mm",&mut k.l1_mm,1.);
            });
            if v.land=="DE"{
                auswahl(ui,"Querdruck",&mut k.fall_de,&[
                    (Kc90::Grundwert,"Grundwert 1"),(Kc90::Schwelle,"Schwelle mit l₁ ≥ 2 h"),
                    (Kc90::Einzellager,"Einzellager mit l₁ > 2 h")]);
            }else{
                zahl(ui,"Beiwert kc,90",&mut k.kc_at,0.01);
            }
            text(ui,"Beleg für Kraftpfad, Abstände und Pressfläche",&mut k.beleg);
            match k.geometrie(&Profil::neu(t),v.holz.art,v.land=="DE"){
                Ok(g)=>{ ui.label(format!("Wirksame Länge {} mm · Fläche {} mm² · kc,90 {}",de(g.laenge_eff_mm),de(g.flaeche_eff_mm2),de(g.kc90))); }
                Err(e)=>{ui.colored_label(ui.visuals().warn_fg_color,e);}
            }
            if ui.button("Kontakt entfernen").clicked(){loeschen=Some(i)}
        });
    }
    if let Some(i) = loeschen {
        v.kontakte.remove(i);
    }
    if v.kontakte.len() < 256 {
        ui.horizontal_wrapped(|ui| {
            for (name, x) in [("A", 0.), ("B", laenge(t)), ("Knoten", 0.)] {
                if ui.button(format!("Kontakt {name} ergänzen")).clicked() {
                    v.kontakte.push(Kontakt {
                        name: if name == "Knoten" {
                            String::new()
                        } else {
                            name.into()
                        },
                        station_m: x,
                        ..Default::default()
                    })
                }
            }
        });
    }
}

fn verformungen(ui: &mut Ui, v: &mut Eingabe, t: &Körper) {
    ui.checkbox(
        &mut v.gleiches_kriechen,
        "Die wirksamen Bauteile und Verbindungen haben dasselbe Kriechverhalten.",
    );
    text(
        ui,
        "Beleg für Verformungsgrenzen, Feldaufteilung und Kriechmodell",
        &mut v.feldbeleg,
    );
    ui.label("Felder lückenlos von A nach B angeben. Grenzen liegen an FEM-Knoten. Bezugsgröße ist die Sehne oder die Tangente an der Einspannung.");
    let mut loeschen = None;
    for (i, f) in v.felder.iter_mut().enumerate() {
        ui.push_id(i, |ui| {
            ui.separator();
            ui.strong(format!("Feld {}", i + 1));
            ui.horizontal_wrapped(|ui| {
                zahl(ui, "Von A in m", &mut f.anfang_m, 0.01);
                zahl(ui, "Bis in m", &mut f.ende_m, 0.01);
            });
            auswahl(
                ui,
                "System",
                &mut f.system,
                &[
                    (Systemart::Sehne, "Zwischen zwei Knoten"),
                    (Systemart::KragarmA, "Links eingespannt"),
                    (Systemart::KragarmB, "Rechts eingespannt"),
                ],
            );
            if v.land == "DE" {
                ui.horizontal_wrapped(|ui| {
                    ui.label("DIN-NA Tabelle NA.13");
                    for (name, werte) in [
                        ("Zeile 1", [300., 200., 300.]),
                        ("Zeile 2", [200., 150., 250.]),
                    ] {
                        if ui.button(name).clicked() {
                            let faktor = if f.system == Systemart::Sehne {
                                1.
                            } else {
                                0.5
                            };
                            f.grenzen = [werte.map(|x| x * faktor); 2];
                        }
                    }
                });
            }
            ui.small(
                "Vorform mit Vorzeichen der lokalen Achse, danach Grenzwerte als Nenner n in L/n.",
            );
            for j in 0..2 {
                ui.horizontal_wrapped(|ui| {
                    ui.strong(["y", "z"][j]);
                    zahl(ui, "Vorform in mm", &mut f.ueberhoehung_mm[j], 0.1);
                    for (x, name) in f.grenzen[j].iter_mut().zip(["Anfang", "Ende", "Netto"]) {
                        zahl(ui, name, x, 1.)
                    }
                });
            }
            let mut quer = f.quer.take().unwrap_or_default();
            for (j, text) in ["Anfang", "Ende", "Netto"].into_iter().enumerate() {
                ui.push_id(("Querweg", j), |ui| {
                    crate::querweg::eingabe(ui, text, &mut quer[j])
                });
            }
            if quer.iter().any(Option::is_some) {
                f.quer = Some(quer);
            }
            if ui.button("Feld entfernen").clicked() {
                loeschen = Some(i)
            }
        });
    }
    if let Some(i) = loeschen {
        v.felder.remove(i);
    }
    if v.felder.len() < 64 && ui.button("Feld bis B ergänzen").clicked() {
        v.felder.push(Feld {
            anfang_m: v.felder.last().map_or(0., |f| f.ende_m),
            ende_m: laenge(t),
            ..Default::default()
        });
    }
}

fn eingabe(ui: &mut Ui, v: &mut Eingabe, s: &System, t: &Körper) {
    let Some(n) = &s.norm else {
        ui.colored_label(
            ui.visuals().warn_fg_color,
            "Bitte zuerst die Kombinationen nach EN 1990 unter Lasten einrichten.",
        );
        return;
    };
    if v.land != n.country || v.region != n.region || v.regelwerk.is_empty() {
        ui.colored_label(ui.visuals().warn_fg_color,"Der Geltungsbereich hat sich geändert. Eine neue Zuordnung setzt die Holzannahmen dieses Stabs zurück.");
        if ui
            .button("Eingaben für den aktuellen Geltungsbereich neu anlegen")
            .clicked()
        {
            *v = Eingabe::neu(s, t);
        }
        return;
    }
    ui.label(format!("{} · {} · {}", v.land, v.region, v.regelwerk));
    if n.probe {
        ui.colored_label(
            ui.visuals().warn_fg_color,
            "Synthetische Einwirkungen · kein Projektstand",
        );
    }
    text(
        ui,
        "Baurechtsstand, Anwendung und Quelle für diesen Stab",
        &mut v.geltung,
    );
    let auf = v.bestaetigt.is_empty();
    egui::CollapsingHeader::new("Holz und Nutzungsklasse")
        .default_open(auf)
        .show(ui, |ui| stoff(ui, v, t));
    if v.land == "AT" {
        egui::CollapsingHeader::new("Nationale Ergänzungen für Österreich")
            .default_open(auf)
            .show(ui, |ui| oesterreich(ui, v));
    }
    egui::CollapsingHeader::new("Dauer der Einwirkungen")
        .default_open(auf)
        .show(ui, |ui| einwirkungen(ui, v, n));
    egui::CollapsingHeader::new("Knicken und Kippen")
        .default_open(auf)
        .show(ui, |ui| stabilitaet(ui, v, t));
    egui::CollapsingHeader::new("Querdruck und Lagerkräfte")
        .default_open(auf)
        .show(ui, |ui| auflager(ui, v, t));
    egui::CollapsingHeader::new("Durchbiegung und Kriechen")
        .default_open(auf)
        .show(ui, |ui| verformungen(ui, v, t));
    ui.checkbox(&mut v.voraussetzungen,"Geprüft sind Materialzuordnung, ungeschwächter Querschnitt, Geradheit, Aussteifung und Zulässigkeit der linearen Berechnung für den ständigen oder vorübergehenden GZT.");
}

fn spitze(ui: &mut Ui, g: &Profil, p: &Spitze) {
    ui.label(format!(
        "x = {} m · {} · Element {}",
        de(p.station_m),
        p.ufer,
        p.element
    ));
    let [n, vy, vz, t, my, mz] = p.werte;
    ui.label(format!("N {} · Vy {} · Vz {} kN", de(n), de(vy), de(vz)));
    ui.label(format!("Mt {} · My {} · Mz {} kNm", de(t), de(my), de(mz)));
    ui.label(format!(
        "Normalspannung {} · Biegung y / z {} / {} N/mm²",
        de(p.normal_mpa),
        de(p.biegung_mpa[0]),
        de(p.biegung_mpa[1])
    ));
    ui.label(format!(
        "Schub y / z {} / {} · Torsion {} N/mm²",
        de(p.querschub_mpa[0]),
        de(p.querschub_mpa[1]),
        de(p.torsion_mpa)
    ));
    // Spannung am positiven Schnittufer. Zug ist positiv.
    let w = ui.available_width().min(500.);
    if w < 235. {
        return;
    }
    let (antwort, zeichner) = ui.allocate_painter(egui::vec2(w, 192.), egui::Sense::hover());
    let massstab = ((w - 146.) / g.b_mm as f32).min(134. / g.h_mm as f32);
    let b = g.b_mm as f32 * massstab;
    let h = g.h_mm as f32 * massstab;
    let m = antwort.rect.center();
    let farbe = ui.visuals().text_color();
    let linie = egui::Stroke::new(1.2_f32, farbe);
    let r = egui::Rect::from_center_size(m, egui::vec2(b, h));
    zeichner.rect_filled(r, 0., ui.visuals().faint_bg_color);
    zeichner.rect_stroke(r, 0., linie, egui::StrokeKind::Inside);
    zeichner.line_segment(
        [
            m - egui::vec2(b * 0.5, 0.),
            m + egui::vec2(b * 0.5 + 8., 0.),
        ],
        linie,
    );
    zeichner.line_segment(
        [
            m + egui::vec2(0., h * 0.5),
            m - egui::vec2(0., h * 0.5 + 8.),
        ],
        linie,
    );
    let schrift = egui::FontId::proportional(12.);
    zeichner.text(
        m + egui::vec2(b * 0.5 + 10., 0.),
        egui::Align2::LEFT_CENTER,
        "+y",
        schrift.clone(),
        farbe,
    );
    zeichner.text(
        m - egui::vec2(0., h * 0.5 + 10.),
        egui::Align2::CENTER_BOTTOM,
        "+z",
        schrift.clone(),
        farbe,
    );
    for y in [-1., 1.] {
        for z in [-1., 1.] {
            let wert = p.normal_mpa + z * p.biegung_mpa[0] - y * p.biegung_mpa[1];
            let ecke = m + egui::vec2(y as f32 * b * 0.5, -z as f32 * h * 0.5);
            let xy = m + egui::vec2(y as f32 * (b * 0.5 + 4.), -z as f32 * (h * 0.5).max(23.));
            zeichner.circle_filled(ecke, 2.4, farbe);
            zeichner.text(
                xy,
                if y < 0. {
                    egui::Align2::RIGHT_CENTER
                } else {
                    egui::Align2::LEFT_CENTER
                },
                de(wert),
                schrift.clone(),
                farbe,
            );
        }
    }
    ui.small("Normalspannungen an den vier Ecken in N/mm² · Zug positiv");
}

fn vergleich(ui: &mut Ui, name: &str, eta: f64) {
    let label = format!("{} · {}", de(eta), name);
    if eta > 1. {
        ui.colored_label(ui.visuals().error_fg_color, label);
    } else {
        ui.label(label);
    }
}

fn gzt(ui: &mut Ui, g: &Profil, z: &Gzt) {
    ui.label(format!(
        "Dauer {} · maßgebende Grundlasten {} · kmod {}",
        z.dauer.text(),
        z.bestimmend.join(", "),
        de(z.kmod)
    ));
    let f = z.festigkeiten;
    ui.label(format!("Bemessungsfestigkeiten in N/mm² · fm,y {} · fm,z {} · ft,0 {} · fc,0 {} · fc,90 {} · fv {}",
        de(f.fm_mpa[0]),de(f.fm_mpa[1]),de(f.ft_mpa),de(f.fc_mpa),de(f.quer_mpa),de(f.fv_mpa)));
    let s = &z.stabilitaet;
    ui.label(format!(
        "Steifigkeitsfaktor {} · βc {} · kcrit {}",
        de(s.steifigkeitsfaktor),
        de(s.beta_c),
        de(s.kcrit)
    ));
    for j in 0..2 {
        ui.label(format!(
            "Um {} · λ {} · λrel {} · kc {}",
            ["y", "z"][j],
            de(s.lambda[j]),
            de(s.lambda_rel[j]),
            de(s.kc[j])
        ));
    }
    if let (Some(k), Some(l)) = (s.sigma_crit_mpa, s.lambda_rel_m) {
        ui.label(format!("σm,crit {} N/mm² · λrel,m {}", de(k), de(l)));
    }
    for (name, p) in &z.vergleiche {
        egui::CollapsingHeader::new(format!("{} · {name}", de(p.eta)))
            .id_salt(name)
            .default_open(*name == z.massgebend)
            .show(ui, |ui| spitze(ui, g, p));
    }
    for d in &z.querdruck {
        vergleich(
            ui,
            &format!("Querdruck {} · Knoten {}", d.name, d.knoten),
            d.eta,
        );
        ui.label(format!(
            "{} kN · Lef {} mm · Aef {} mm² · kc,90 {} · σc,90 {} N/mm²",
            de(d.kraft_kn),
            de(d.geo.laenge_eff_mm),
            de(d.geo.flaeche_eff_mm2),
            de(d.geo.kc90),
            de(d.sigma_mpa)
        ));
    }
}
fn gzg(ui: &mut Ui, z: &Gzg) {
    for (q, name) in z.quer.iter().zip(["Anfang", "Ende", "Netto"]) {
        ui.strong(name);
        q.zeigen(ui);
    }
    ui.label(format!(
        "Quasi-ständiger Anteil aus {}",
        z.qp.as_deref().unwrap_or("keiner wirksamen Dauerlast")
    ));
    for (j, werte) in z.richtungen.iter().enumerate() {
        for (k, d) in werte.iter().enumerate() {
            vergleich(
                ui,
                &format!(
                    "{} · {} bei x = {} m · {} mm bei {} mm Grenze",
                    ["y", "z"][j],
                    ["Anfang", "Ende", "Netto"][k],
                    de(d.ort_m),
                    de(d.wert_mm),
                    de(d.grenze_mm)
                ),
                d.eta,
            );
            ui.small(format!(
                "Anfang {} inkl. Schub {} · quasi-ständig {} · Kriechen {} · Vorform {} mm",
                de(d.anfang_mm),
                de(d.schubanteil_anfang_mm),
                de(d.quasi_mm),
                de(d.kriechen_mm),
                de(d.vorform_mm)
            ));
        }
    }
}
fn ergebnisse(ui: &mut Ui, e: &Ergebnis) {
    ui.separator();
    ui.heading("Schnitt- und Feldnachweise");
    if e.ueberschritten.is_empty() {
        ui.label("Die berechneten Vergleiche liegen innerhalb der Grenzwerte.");
    } else {
        for a in &e.ueberschritten {
            ui.colored_label(ui.visuals().error_fg_color, format!("Überschritten · {a}"));
        }
    }
    for a in &e.offen {
        ui.colored_label(ui.visuals().warn_fg_color, a);
    }
    ui.label(UMFANG);
    let g = &e.querschnitt;
    ui.label(format!(
        "A {} mm² · Wy / Wz {} / {} mm³ · Wt {} mm³ · kshape {}",
        de(g.flaeche_mm2),
        de(g.w_mm3[0]),
        de(g.w_mm3[1]),
        de(g.wt_mm3),
        de(g.kshape)
    ));
    let mut trag = e.gzt.iter().collect::<Vec<_>>();
    trag.sort_by(|a, b| b.maximal.total_cmp(&a.maximal));
    let mut gebrauch = e.gzg.iter().collect::<Vec<_>>();
    gebrauch.sort_by(|a, b| b.maximal.total_cmp(&a.maximal));
    if let (Some(t), Some(d)) = (trag.first(), gebrauch.first()) {
        vergleich(
            ui,
            &format!("GZT · {} · {}", t.fall, t.massgebend),
            t.maximal,
        );
        vergleich(
            ui,
            &format!("GZG · {} · {}", d.fall, d.massgebend),
            d.maximal,
        );
    }
    ui.strong("Tragfähigkeit");
    for (i, z) in trag.iter().enumerate() {
        egui::CollapsingHeader::new(format!("{} · {} · {}", de(z.maximal), z.fall, z.massgebend))
            .id_salt(&z.fall)
            .default_open(i == 0)
            .show(ui, |ui| gzt(ui, g, z));
    }
    ui.strong("Gebrauchstauglichkeit");
    for (i, z) in gebrauch.iter().enumerate() {
        egui::CollapsingHeader::new(format!("{} · {} · {}", de(z.maximal), z.fall, z.massgebend))
            .id_salt((&z.fall, z.feld_m[0].to_bits()))
            .default_open(i == 0)
            .show(ui, |ui| gzg(ui, z));
    }
}

#[derive(Default)]
pub struct Sicht {
    id: String,
    letzte_wahl: Option<String>,
    cache: Option<(String, R<Ergebnis>)>,
}
impl Sicht {
    pub(crate) fn waehlen(&mut self, id: &str) {
        self.id = id.into();
        self.letzte_wahl = Some(id.into());
        self.cache = None;
    }
    pub fn zeigen(
        &mut self,
        ui: &mut Ui,
        s: &System,
        liste: &mut Liste,
        wahl: Option<&str>,
        run: &str,
        fem: Option<(&Netz, &Lauf)>,
    ) {
        ui.heading("Holzbau");
        ui.label("EC5 · Tragfähigkeit und Durchbiegung gerader Rechteckstäbe aus Nadelholz im Gesamtmodell");
        let ids = s
            .teile
            .iter()
            .filter(|t| {
                !t.flaeche
                    && t.rolle == Rolle::Tragend
                    && t.stahlprofil.is_none()
                    && t.kaltprofil.is_none()
                    && t.beton_gurt.is_none()
            })
            .map(|t| t.id.as_str())
            .collect::<Vec<_>>();
        let mut weg = None;
        for id in liste.keys().filter(|id| !ids.contains(&id.as_str())) {
            if ui
                .button(format!("{id} · verwaiste Holzzuteilung entfernen"))
                .clicked()
            {
                weg = Some(id.clone())
            }
        }
        if let Some(id) = weg {
            liste.remove(&id);
            self.cache = None;
        }
        if ids.is_empty() {
            ui.label("Zuerst eine tragende Stabachse mit Holzquerschnitt im Tragwerk anlegen.");
            return;
        }
        if wahl != self.letzte_wahl.as_deref() {
            self.letzte_wahl = wahl.map(str::to_string);
            if let Some(neu) = wahl.filter(|id| ids.contains(id)) {
                self.id = neu.into()
            }
        }
        if !ids.contains(&self.id.as_str()) {
            self.id = ids
                .iter()
                .find(|k| liste.contains_key(**k))
                .copied()
                .unwrap_or(ids[0])
                .into()
        }
        egui::ComboBox::from_id_salt("ec5-stab")
            .selected_text(&self.id)
            .show_ui(ui, |ui| {
                for &id in &ids {
                    ui.selectable_value(&mut self.id, id.into(), id);
                }
            });
        let Some(t) = s.teile.iter().find(|t| t.id == self.id) else {
            return;
        };
        ui.label(format!(
            "{} · {} · b × h = {} × {} mm · {} m · {}",
            t.id,
            t.geschoss,
            de(t.b * 1000.),
            de(t.h * 1000.),
            de(laenge(t)),
            t.material
        ));
        if !liste.contains_key(&self.id) {
            if s.norm.is_none() {
                ui.label("Zuerst unter Lasten die Einwirkungskombinationen nach EN 1990 für DE oder AT einrichten.");
                return;
            }
            if ui.button("Holzbemessung für diesen Stab anlegen").clicked() {
                liste.insert(self.id.clone(), Eingabe::neu(s, t));
            }
            let mut kopie = None;
            for (id, v) in liste.iter() {
                if ui
                    .button(format!("Material und Dauerklassen von {id} übernehmen"))
                    .clicked()
                {
                    let mut neu = Eingabe::neu(s, t);
                    neu.holz = v.holz.clone();
                    neu.nk = v.nk;
                    neu.nass = v.nass;
                    if v.land == neu.land {
                        neu.dauer = v.dauer.clone();
                        if let Some(n) = &s.norm {
                            neu.zuteilen(&n.aktionen)
                        }
                    }
                    kopie = Some(neu);
                }
            }
            if let Some(v) = kopie {
                liste.insert(self.id.clone(), v);
            }
            return;
        }
        if ui.button("Holzbemessung entfernen").clicked() {
            liste.remove(&self.id);
            self.cache = None;
            return;
        }
        let Some(v) = liste.get_mut(&self.id) else {
            return;
        };
        ui.push_id(("holz", &self.id), |ui| eingabe(ui, v, s, t));
        let key = v.schluessel(run, &self.id);
        if key != v.bestaetigt {
            self.cache = None;
            v.bestaetigt.clear();
            if let Err(e) = v.pruefen(t, s) {
                ui.colored_label(ui.visuals().warn_fg_color, e);
                return;
            }
            if s.bestaetigt != run || run.is_empty() {
                ui.label("Zuerst unter Netz und Lauf das Gesamtmodell bestätigen.");
                return;
            }
            if ui
                .button("Holzannahmen für diesen Systemstand bestätigen")
                .clicked()
            {
                v.bestaetigt = key.clone()
            }
        }
        if key != v.bestaetigt {
            return;
        }
        let Some((m, l)) = fem else {
            self.cache = None;
            ui.label("Unter Netz und Lauf das gesamte Modell rechnen.");
            return;
        };
        let (_, res) = if self.cache.as_ref().is_some_and(|(k, _)| k == &key) {
            self.cache.as_ref().unwrap()
        } else {
            self.cache.insert((key, rechnen(v, t, run, s, m, l)))
        };
        match res {
            Err(e) => {
                ui.colored_label(ui.visuals().warn_fg_color, e);
            }
            Ok(e) => {
                ui.push_id(("holz-ergebnis", &self.id), |ui| ergebnisse(ui, e));
            }
        }
    }
}
