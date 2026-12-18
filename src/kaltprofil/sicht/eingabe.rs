use super::*;
pub(super) fn national(ui: &mut Ui, n: &mut National, land: &str) {
    if !matches!(land, "DE" | "AT") {
        hinweis(
            ui,
            "Zuerst Deutschland oder Österreich in den Einwirkungen festlegen.",
        );
        return;
    }
    if n.land != land || n.ausgabe != if land == "DE" { DE } else { AT } {
        if ui
            .button(format!(
                "{land} aus den Einwirkungen übernehmen und nationale Angaben zurücksetzen"
            ))
            .clicked()
        {
            *n = National::land(land)
        } else {
            return;
        }
    }
    ui.strong(&n.ausgabe);
    if land == "AT" {
        hinweis(ui,"Österreichische Werte und zulässige Dicken aus den projektgültigen Volltexten eintragen. Das Normenverzeichnis belegt nur die Ausgaben.");
    } else {
        ui.small("Vorbelegung nach dem deutschen Anhang der ersten Generation. Gültigkeit für das Bauvorhaben und Änderungen im anwendbaren Anhang prüfen.");
    }
    text(
        ui,
        "Bauvorhaben, Region und anwendbare Regelung",
        &mut n.geltung,
    );
    text(
        ui,
        "Fundstellen zu Sicherheitsbeiwerten, Werkstoff und Dicken",
        &mut n.fundstelle,
    );
    ui.horizontal_wrapped(|ui| {
        zahl(ui, "γM0", &mut n.gamma_m0, 0.01);
        zahl(ui, "γM1", &mut n.gamma_m1, 0.01);
        zahl(ui, "γM2", &mut n.gamma_m2, 0.01);
        zahl(ui, "γM,ser", &mut n.gamma_ser, 0.01);
    });
    ui.small(
        "γM2 wird dokumentiert. Hier werden weder Verbindungsmittel noch Lochabzüge nachgewiesen.",
    );
    zahl(ui, "Kleinste Kerndicke [mm]", &mut n.t_min_mm, 0.01);
    zahl(ui, "Größte Kerndicke [mm]", &mut n.t_max_mm, 0.05);
    ui.checkbox(
        &mut n.regelabgleich,
        "Ausgaben, nationale Festlegungen und Anwendbarkeit am Projekt geprüft",
    );
    ui.collapsing("Quellen und Rechenhilfen", |ui| {
        if let Value::Object(map) = quellen() {
            for (titel, url) in map {
                if let Some(s) = url.as_str() {
                    ui.hyperlink_to(titel, s);
                }
            }
        }
    });
}
fn auswahl<T: PartialEq + Copy>(ui: &mut Ui, titel: &str, x: &mut T, optionen: &[(T, &str)]) {
    ui.label(titel);
    ui.horizontal_wrapped(|ui| {
        for &(wert, name) in optionen {
            ui.selectable_value(x, wert, name);
        }
    });
}
fn stabilitaet(ui: &mut Ui, h: &mut Halt, t: &Körper) {
    if let Some([a, b]) = t.punkte {
        let l = fem::norm(crate::system::minus(b, a));
        if ui
            .button(format!(
                "Stablänge {} m als Ausgangswert für alle vier Längen",
                fmt(l)
            ))
            .on_hover_text("Ersetzt Ly, Lz, LT und LLT. Lager und Haltepunkte prüfen.")
            .clicked()
        {
            (h.ly_m, h.lz_m, h.lt_m, h.ll_m) = (l, l, l, l);
        }
    }
    zahl(ui, "Biegeknicken Ly [m]", &mut h.ly_m, 0.05);
    zahl(ui, "Biegeknicken Lz [m]", &mut h.lz_m, 0.05);
    zahl(ui, "Drillknicken LT [m]", &mut h.lt_m, 0.05);
    text(
        ui,
        "Herleitung der Knicklängen, wirksame Haltepunkte",
        &mut h.knicken,
    );
    if (h.ly_m - h.lt_m).abs() > 1e-8 {
        hinweis(ui,"Ly und LT unterscheiden sich. Für das Biegedrillknicken unter Druck ist eine gekoppelte Eigenwertberechnung erforderlich.");
        zahl(ui, "Ncr,TF [kN]", &mut h.n_tf_kn, 0.1);
        text(
            ui,
            "Quelle des Eigenwerts mit Wölbfreiheitsgrad",
            &mut h.beleg_tf,
        );
    }
    auswahl(
        ui,
        "Biegedrillknicken unter Biegung",
        &mut h.kippen,
        &[
            (Kippen::Offen, "Offen"),
            (Kippen::Gehalten, "Beide Gurte gehalten"),
            (Kippen::Gabel, "Gabelmodell"),
            (Kippen::Extern, "Externes Mcr"),
        ],
    );
    match h.kippen {
        Kippen::Gabel => {
            ui.small("Last im Schubmittelpunkt, Gabeln an beiden Enden, freie Verwölbung und keine zusätzliche Torsion.");
            zahl(ui, "Kipplänge LLT [m]", &mut h.ll_m, 0.05);
            zahl(ui, "Beiwert C1 für den Momentenverlauf", &mut h.c1, 0.01);
        }
        Kippen::Extern => zahl(
            ui,
            "Kleinstes Mcr aller maßgebenden Fälle [kNm]",
            &mut h.mcr_knm,
            0.01,
        ),
        _ => {}
    }
    text(ui, "Halterung und Nachweis von Mcr oder C1", &mut h.beleg);
    ui.checkbox(
        &mut h.gegenverformung,
        "Seitliches Ausweichen beider Gurte und Lastumkehr beurteilt",
    );
    if h.kippen != Kippen::Gehalten {
        ui.checkbox(
            &mut h.hauptachsen,
            "Starke Achse und geringe Hauptachsendrehung nach 6.2.4 geprüft",
        );
    }
    ui.checkbox(
        &mut h.schwache_achse,
        "Halterung bei Biegung um z einschließlich eNz nachgewiesen",
    );
    if h.schwache_achse {
        text(
            ui,
            "Beleg zur schwachen Achse und Überlagerung",
            &mut h.interaktion,
        );
    }
}
fn torsion(ui: &mut Ui, v: &mut Wölbung) {
    ui.small("Einheitliche Lastlinie aller Querlasten einschließlich Eigengewicht. Der Zusatz Mt = ey Vz − ez Vy darf im Gebäudemodell nicht doppelt enthalten sein.");
    auswahl(
        ui,
        "Ort des Lastangriffs",
        &mut v.angriff,
        &[
            (Angriff::Offen, "Offen"),
            (Angriff::Schubmittelpunkt, "Schubmittelpunkt"),
            (Angriff::Schwerpunkt, "Schwerpunkt"),
            (Angriff::Exzentrisch, "Eigene Lastlinie"),
        ],
    );
    if v.angriff == Angriff::Exzentrisch {
        zahl(ui, "y ab Bruttoschwerpunkt [mm]", &mut v.y_mm, 0.1);
        zahl(ui, "z ab Bruttoschwerpunkt [mm]", &mut v.z_mm, 0.1);
    }
    auswahl(
        ui,
        "Gegen Verdrehen gehalten",
        &mut v.drill,
        &[
            (Drill::Offen, "Offen"),
            (Drill::Beide, "A und B"),
            (Drill::EndeA, "Nur A"),
            (Drill::EndeB, "Nur B"),
        ],
    );
    ui.checkbox(&mut v.woelbfix[0], "Verwölbung am Anfang A verhindert");
    ui.checkbox(&mut v.woelbfix[1], "Verwölbung am Ende B verhindert");
    ui.small("An freien Wölbrändern gilt B = 0. Die geforderten Gabellager werden mit den FEM-Knotendrehungen abgeglichen.");
    text(
        ui,
        "Lagerdetails und Lastlinie einschließlich Eigenlast",
        &mut v.beleg,
    );
    ui.checkbox(
        &mut v.entkoppelt,
        "Ergänzender Wölbstab ohne Rückwirkung auf das Gesamtmodell zulässig",
    );
}
fn lager(ui: &mut Ui, v: &mut Stab, t: &Körper, fem: Option<(&Netz, &Lauf)>) {
    if let Some((m, l)) = fem {
        match modell::lastorte(t, m, l) {
            Ok(orte) => {
                if orte.is_empty() {
                    ui.small("Keine örtlichen Vz-Sprünge im STR-Lauf erkannt.");
                } else {
                    for (x, kraft) in &orte {
                        ui.label(format!("x = {} m · max |Fz| = {} kN", fmt(*x), fmt(*kraft)));
                    }
                    if ui.button("Fehlende Lastorte ergänzen").clicked() {
                        for (x, _) in orte {
                            if !v.lager.iter().any(|a| (a.x_m - x).abs() < 1e-6) {
                                v.lager.push(Einleitung {
                                    x_m: x,
                                    ..Default::default()
                                });
                            }
                        }
                        v.lager.sort_by(|a, b| a.x_m.total_cmp(&b.x_m));
                    }
                }
            }
            Err(x) => hinweis(ui, x),
        }
    }
    ui.small("Lasten aus vertikalen Querkraftsprüngen. Gleichzeitige, am selben Ort gegenläufige Kräfte und indirekte Einleitungen gesondert untersuchen.");
    ui.checkbox(
        &mut v.steifer_steg,
        "Steg an den Auflagern gegen Verformung ausgesteift · Tabelle 6.1",
    );
    if ui.button("Einleitungsstelle hinzufügen").clicked() {
        v.lager.push(Einleitung::default())
    }
    let mut loeschen = None;
    for (i, l) in v.lager.iter_mut().enumerate() {
        ui.push_id(i, |ui| {
            ui.separator();
            ui.horizontal_wrapped(|ui| {
                ui.strong(format!("Ort {}", i + 1));
                if ui.small_button("Entfernen").clicked() {
                    loeschen = Some(i)
                }
            });
            zahl(ui, "x ab A [m]", &mut l.x_m, 0.005);
            auswahl(
                ui,
                "Kraftübertragung",
                &mut l.art,
                &[
                    (Halter::Offen, "Offen"),
                    (Halter::Direkt, "Steg"),
                    (Halter::Steife, "Bemessene Steife"),
                ],
            );
            zahl(ui, "Wirksame Aufstandslänge ss [mm]", &mut l.ss_mm, 0.5);
            zahl(
                ui,
                "Abstand c zum nächsten freien Ende [mm]",
                &mut l.c_mm,
                0.5,
            );
            if l.art == Halter::Steife {
                zahl(
                    ui,
                    "Gesondert nachgewiesener Widerstand [kN]",
                    &mut l.kraft_kn,
                    0.1,
                );
            }
            text(ui, "Auflagerdetail, Lastrichtung und Beleg", &mut l.beleg);
        });
    }
    if let Some(i) = loeschen {
        v.lager.remove(i);
    }
}
fn gebrauchstauglichkeit(ui: &mut Ui, v: &mut Stab) {
    ui.small("Relativ zur Sehne der Endknoten. L/n verwendet die Stablänge in mm und den eingegebenen Nenner n.");
    for (i, z) in v.gzg.iter_mut().enumerate() {
        ui.push_id(i, |ui| {
            ui.checkbox(&mut z.aktiv, gebrauch::TITEL_FALL[i]);
            if z.aktiv {
                ui.checkbox(&mut z.relativ, "Grenzwerte als L/n");
                zahl(
                    ui,
                    if z.relativ { "n für y" } else { "uy [mm]" },
                    &mut z.y,
                    if z.relativ { 1. } else { 0.05 },
                );
                zahl(
                    ui,
                    if z.relativ { "n für z" } else { "uz [mm]" },
                    &mut z.z,
                    if z.relativ { 1. } else { 0.05 },
                );
                zahl(ui, "Verdrehung [mrad]", &mut z.drill_mrad, 0.05);
            }
        });
    }
    text(ui, "Nutzung und Beleg der Grenzwerte", &mut v.nutzung);
}
pub(super) fn stab(ui: &mut Ui, v: &mut Stab, t: &Körper, fem: Option<(&Netz, &Lauf)>) {
    egui::CollapsingHeader::new("Werkstoff und Ausführung")
        .default_open(v.stahl.is_empty())
        .show(ui, |ui| {
            if ui.small_button("Bezeichnung vom Bauteil").clicked() {
                v.stahl = t.material.clone()
            }
            text(ui, "Stahlsorte und Lieferzustand", &mut v.stahl);
            zahl(ui, "Grundstreckgrenze fyb [MPa]", &mut v.fy_mpa, 1.);
            zahl(ui, "Zugfestigkeit fu [MPa]", &mut v.fu_mpa, 1.);
            text(
                ui,
                "Werkstoffnorm, Dickenbereich und Duktilität",
                &mut v.werkstoff,
            );
            ui.checkbox(
                &mut v.unverstaerkt,
                "Keine Zwischensteifen oder Festigkeitserhöhung durch Kaltumformung",
            );
            ui.checkbox(&mut v.ohne_loch, "Voller, ungelochter Querschnitt");
            text(
                ui,
                "Ausführung, Toleranzen und Korrosionsschutz",
                &mut v.ausfuehrung,
            );
            text(
                ui,
                "Lastweg und Achsbezug des Gesamtmodells",
                &mut v.lastweg,
            );
            text(
                ui,
                "Anschlüsse, Lager und Randbedingungen",
                &mut v.schnittstelle,
            );
        });
    ui.collapsing("Knicken und Kippen", |ui| stabilitaet(ui, &mut v.halt, t));
    ui.collapsing("Lastangriff und Wölbtorsion", |ui| {
        torsion(ui, &mut v.torsion)
    });
    ui.collapsing("Auflager und örtliche Querlasten", |ui| {
        lager(ui, v, t, fem)
    });
    ui.collapsing("Gebrauchstauglichkeit", |ui| gebrauchstauglichkeit(ui, v));
}
