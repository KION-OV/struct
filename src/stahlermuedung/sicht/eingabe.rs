use super::*;
use detail::Fall;

fn paar(ui: &mut Ui, name: &str, x: &mut Spannung) {
    ui.label(name);
    ui.horizontal_wrapped(|ui| {
        for (i, k) in x.iter_mut().enumerate() {
            ui.small(["σ", "τ"][i]);
            ui.add(DragValue::new(k).max_decimals(8).speed(0.01));
        }
    });
}
fn ort(ui: &mut Ui, d: &mut Detail, s: &System) {
    text(ui, "Detailkennung", &mut d.id);
    let mut ids = s
        .teile
        .iter()
        .filter(|t| !t.flaeche && t.stahlprofil.is_some() && t.punkte.is_some())
        .map(|t| t.id.clone())
        .collect::<Vec<_>>();
    ids.sort();
    ComboBox::from_id_salt("m_stab")
        .selected_text(if d.stab.is_empty() {
            "Stahlstab wählen"
        } else {
            &d.stab
        })
        .show_ui(ui, |ui| {
            for k in ids {
                ui.selectable_value(&mut d.stab, k.clone(), k);
            }
        });
    let t = s.teile.iter().find(|t| t.id == d.stab);
    if let Some(t) = t {
        ui.small(format!(
            "{} · {:.1} × {:.1} mm",
            t.material,
            t.b * 1000.,
            t.h * 1000.
        ));
        if let Some([a, b]) = t.punkte {
            let l = (0..3).map(|k| (b[k] - a[k]).powi(2)).sum::<f64>().sqrt();
            ui.horizontal_wrapped(|ui| {
                for (i, title) in ["A", "Mitte", "B"].iter().enumerate() {
                    if ui.small_button(*title).clicked() {
                        d.x_m = l * i as f64 / 2.;
                    }
                }
                ui.small(format!("L = {l:.4} m"));
            });
        }
    }
    zahl(ui, "Station ab A [m]", &mut d.x_m, 0.01);
    ui.horizontal_wrapped(|ui| {
        ui.selectable_value(&mut d.ufer, Ufer::Beide, "Beide Ufer");
        ui.selectable_value(&mut d.ufer, Ufer::Links, "Links");
        ui.selectable_value(&mut d.ufer, Ufer::Rechts, "Rechts");
    });
    ui.small(KONVENTION);
    if let Some(q) = t.and_then(|t| t.stahlprofil.as_ref()?.brandwerte(t.b, t.h, 235.).ok()) {
        zeichnung::profil(ui, &q, d);
        ui.horizontal_wrapped(|ui| {
            if q.i_profil {
                for (label, faktor) in [("Obere Halsnaht", 1.), ("Untere Halsnaht", -1.)] {
                    if ui.small_button(label).clicked() {
                        d.y_mm = 0.;
                        d.z_mm = faktor * (q.h_mm / 2. - q.gurt_mm);
                    }
                }
            }
            if ui.small_button("Oberkante").clicked() {
                d.y_mm = 0.;
                d.z_mm = q.h_mm / 2.;
            }
            if ui.small_button("Unterkante").clicked() {
                d.y_mm = 0.;
                d.z_mm = -q.h_mm / 2.;
            }
        });
    }
    zahl(ui, "y [mm]", &mut d.y_mm, 0.5);
    zahl(ui, "z [mm]", &mut d.z_mm, 0.5);
    zahl(ui, "fy [MPa]", &mut d.fy_mpa, 1.);
    zahl(ui, "Gültig bis [mm]", &mut d.bis_mm, 1.);
    text(
        ui,
        "Werkstoff, Normausgabe und Dickenbereich",
        &mut d.werkstoff,
    );
}

fn kerbe(ui: &mut Ui, k: &mut Kerbe) {
    ComboBox::from_id_salt("m_kerbe")
        .selected_text(k.fall.titel())
        .show_ui(ui, |ui| {
            for fall in Fall::ALLE {
                if ui
                    .selectable_value(&mut k.fall, fall, fall.titel())
                    .changed()
                {
                    k.wetterfest = false;
                    k.druck = false;
                    k.waerme.clear();
                    k.quelle.clear();
                    k.qualitaet.clear()
                }
            }
        });
    ui.small(k.fall.bedingung());
    match k.fall {
        Fall::Rippe => {
            zahl(ui, "Rippenlänge L [mm]", &mut k.laenge_mm, 1.);
            zahl(ui, "Rippenhöhe [mm]", &mut k.hoehe_mm, 1.);
            zahl(ui, "Rippendicke [mm]", &mut k.dicke_mm, 1.);
        }
        Fall::Hals => zahl(ui, "Wirksame Nahtdicke je Seite a [mm]", &mut k.a_mm, 0.1),
        Fall::SchraubeZug => zahl(ui, "Gewindedurchmesser [mm]", &mut k.d_mm, 1.),
        Fall::SchraubenSchaft => {
            ui.checkbox(&mut k.pass, "Passschraube mit belegter Passung");
        }
        Fall::Belegt => {
            for (i, optionen) in [detail::SIGMA.as_slice(), detail::TAU.as_slice()]
                .into_iter()
                .enumerate()
            {
                ui.horizontal_wrapped(|ui| {
                    ui.label(["ΔσC", "ΔτC"][i]);
                    ComboBox::from_id_salt(("klasse", i))
                        .selected_text(if k.klasse[i] == 0 {
                            "Entfällt".into()
                        } else {
                            k.klasse[i].to_string()
                        })
                        .show_ui(ui, |ui| {
                            ui.selectable_value(&mut k.klasse[i], 0, "Entfällt");
                            for &v in optionen {
                                ui.selectable_value(&mut k.klasse[i], v, v.to_string());
                            }
                        });
                    ui.label("MPa");
                });
            }
            paar(ui, "Größenbeiwert kₛ", &mut k.ks);
        }
        _ => {}
    }
    if k.fall.ungeschweisst() {
        ui.checkbox(
            &mut k.wetterfest,
            "Wetterfester Stahl · eine Normalklasse tiefer",
        );
    }
    text(
        ui,
        "Detailzeichnung, Rissort und Tabellenzeile",
        &mut k.quelle,
    );
    text(ui, "Fertigung, Toleranzen und Prüfbeleg", &mut k.qualitaet);
    paar(ui, "Zusätzliche Spannungskonzentration kf", &mut k.kf);
    text(
        ui,
        "Nachweis für kf oder unveränderte Normgeometrie",
        &mut k.konzentration,
    );
    if !matches!(
        k.fall,
        Fall::Hals | Fall::Belegt | Fall::SchraubeZug | Fall::SchraubenSchaft
    ) {
        ui.checkbox(&mut k.druck, "60 % des Druckanteils nach 7.2.1");
        if k.druck {
            text(
                ui,
                "Beleg für ungeschweißte oder spannungsarm geglühte Konstruktion",
                &mut k.waerme,
            )
        }
    }
    if !k.fall.lokal() {
        ui.checkbox(
            &mut k.projekt,
            "Örtliche Einflusszahlen für das Detail verwenden",
        );
    }
    if !k.fall.lokal() && !k.projekt {
        ui.checkbox(
            &mut k.schub_y,
            "Nur am Vollrechteck · Schub aus Vy anstelle von Vz",
        );
    }
    if k.fall.lokal() || k.projekt {
        ui.small("Vorzeichenbehaftete Änderungen je +1 kN oder +1 kNm der zugehörigen Schnittkraft am Stab. Keine Sicherheits- oder kf-Faktoren einrechnen. Zeilen ohne zugehörigen Kerbfall bleiben null.");
        egui::Grid::new("m_einfluss").striped(true).show(ui, |ui| {
            ui.label("Last");
            ui.label("σ [MPa]");
            ui.label("τ [MPa]");
            ui.end_row();
            for (i, kraft) in ["N", "Vy", "Vz", "Mt", "My", "Mz"].into_iter().enumerate() {
                ui.label(kraft);
                for zeile in &mut k.matrix {
                    ui.add(DragValue::new(&mut zeile[i]).max_decimals(12).speed(0.0001));
                }
                ui.end_row();
            }
        });
        text(
            ui,
            "Herleitung, Bezugsfläche, Vorzeichen und Gültigkeit",
            &mut k.modell,
        );
        text(
            ui,
            "Bei möglicher Klasse 4 · EN 1993-1-5 und Blechatmen",
            &mut k.schlank,
        );
    }
}

fn konzept(ui: &mut Ui, d: &mut Detail, land: &str) {
    ui.horizontal_wrapped(|ui| {
        ui.selectable_value(
            &mut d.konzept,
            Konzept::Schadenstoleranz,
            "Schadenstoleranz",
        );
        ui.selectable_value(
            &mut d.konzept,
            Konzept::OhneVorankuendigung,
            "Sicherheit ohne Vorankündigung",
        );
    });
    ui.horizontal_wrapped(|ui| {
        ui.label("Schadensfolgen");
        ui.selectable_value(&mut d.folge, Folge::Niedrig, "Niedrig");
        ui.selectable_value(&mut d.folge, Folge::Hoch, "Hoch");
    });
    if d.konzept == Konzept::Schadenstoleranz {
        ui.checkbox(
            &mut d.lastumlagerung,
            "Alternativer Lastpfad im Schadensfall nachgewiesen",
        );
    } else if land == "DE" {
        text(
            ui,
            "Warum regelmäßige Inspektionen unzumutbar oder unmöglich sind",
            &mut d.sonderfall,
        )
    }
    text(
        ui,
        "Inspektionsprogramm, Wartung und Zugänglichkeit",
        &mut d.inspektion,
    );
    ui.small(format!(
        "EN 1993-1-9 · Tabelle 3.1 · γMf = {:.2}. Nationale und bauteilspezifische Regeln prüfen.",
        d.empfehlung()
    ));
    if land == "DE" && ui.small_button("γMf nach Tabelle 3.1 übernehmen").clicked() {
        d.gamma_mf = d.empfehlung()
    }
    zahl(ui, "γMf", &mut d.gamma_mf, 0.01);
    text(
        ui,
        "Nationale Festlegung, Anwendungsnorm und Fundstelle für γMf",
        &mut d.zuverlaessigkeit,
    );
    paar(ui, "Bisherige Schadensanteile", &mut d.vorbelastung);
    text(
        ui,
        "Vorgeschichte, Vorschadensnachweis oder Neubau",
        &mut d.vorschaden,
    );
}
pub(super) fn zeigen(ui: &mut Ui, d: &mut Detail, s: &System, land: &str) {
    egui::CollapsingHeader::new("Prüfort und Stahl")
        .default_open(true)
        .show(ui, |ui| ort(ui, d, s));
    egui::CollapsingHeader::new("Kerbfall und Spannungen")
        .default_open(true)
        .show(ui, |ui| kerbe(ui, &mut d.kerbe));
    egui::CollapsingHeader::new("Sicherheitskonzept und Vorschaden")
        .default_open(true)
        .show(ui, |ui| konzept(ui, d, land));
}
