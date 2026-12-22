use super::{
    naht::Linie,
    schrauben::{Kategorie, Klasse, Reibung},
    stummel::{Ansatz, Stummel},
    zeichnung::{self, Wahl},
    *,
};
use eframe::egui::{self, ComboBox, DragValue, Ui};

pub(super) fn fmt(x: f64) -> String {
    format!("{:.3}", if x.abs() < 0.0005 { 0. } else { x }).replace('.', ",")
}
fn text(ui: &mut Ui, n: &str, x: &mut String) {
    ui.label(n);
    ui.add(
        egui::TextEdit::singleline(x)
            .desired_width(f32::INFINITY)
            .char_limit(950),
    );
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
fn warnung(ui: &mut Ui, m: impl Into<String>) {
    ui.colored_label(ui.visuals().warn_fg_color, m.into());
}
fn stahl(ui: &mut Ui, k: &mut Stahl) {
    text(ui, "Werkstoff, Lieferzustand und Produktnorm", &mut k.sorte);
    ui.horizontal_wrapped(|ui| {
        for n in [235, 275, 355, 460] {
            ui.selectable_value(&mut k.nenn, n, format!("S{n}"));
        }
        zahl(ui, "fy in MPa", &mut k.fy_mpa, 1.);
        zahl(ui, "fu in MPa", &mut k.fu_mpa, 1.);
        zahl(ui, "Gilt bis mm", &mut k.bis_mm, 1.);
    });
    text(ui, "Beleg für die Materialkennwerte", &mut k.quelle);
}

fn grundlagen(ui: &mut Ui, v: &mut Eingabe, t: &Körper) {
    ui.horizontal_wrapped(|ui| {
        ui.selectable_value(&mut v.art, Art::Schrauben, "Schrauben");
        ui.selectable_value(&mut v.art, Art::Kehlnaehte, "Kehlnähte");
        ui.selectable_value(
            &mut v.art,
            Art::Stirnplatte,
            "Geschraubte Stirnplatte mit Nähten",
        );
    });
    ui.small(match v.art{
        Art::Schrauben=>"Eine Scherfuge oder zwei symmetrische Scherfugen mit gleichen Außenlaschen.",
        Art::Kehlnaehte=>"Geradlinige Kehlnähte mit gleich langen Schenkeln am rechtwinkligen Stoß.",
        Art::Stirnplatte=>"Die Nahtgruppe am Profil und die Schrauben zwischen den Platten übertragen jeweils die volle Wirkung.",
    });
    ui.separator();
    ui.strong("Geltungsbereich");
    ui.horizontal_wrapped(|ui| {
        for (code, k) in [
            (DE10, "DIN mit NA 2010"),
            (DE20, "DIN mit NA 2020"),
            (AT15, "ÖNORM mit B 2015"),
        ] {
            if ui.selectable_label(v.basis.norm == code, k).clicked() && v.basis.norm != code {
                v.basis.setzen(code);
                v.naehte.beta_w = 0.;
                v.naehte.a_min_mm = 0.;
                v.schrauben.geprueft = false;
                v.naehte.bestaetigt = false;
            }
        }
    });
    let b = &mut v.basis;
    ui.small(&b.norm);
    ui.small(
        "Erste Generation. Nur mit belegter Anwendbarkeit für dieses Bauvorhaben und Bundesland.",
    );
    text(ui, "Bundesland", &mut b.region);
    text(
        ui,
        "Landesrecht, Ausgabe und Anwendungsgrundlage",
        &mut b.geltung,
    );
    ui.add_enabled_ui(!b.din_alt(), |ui| {
        text(
            ui,
            "Nationale Regeln und Abschnittsbelege einschließlich Querschnittsnachweis",
            &mut b.quelle,
        );
        ui.horizontal_wrapped(|ui| {
            zahl(ui, "γM2 Verbindung", &mut b.gamma2, 0.01);
            if v.art.schrauben() {
                zahl(ui, "γM0 Blech", &mut b.gamma0, 0.01);
                zahl(ui, "γM2 Netto", &mut b.gamma_netto, 0.01);
                if v.schrauben.kategorie == Kategorie::B {
                    zahl(ui, "γM3,ser", &mut b.gamma3_ser, 0.01);
                }
                if v.schrauben.kategorie == Kategorie::C {
                    zahl(ui, "γM3", &mut b.gamma3, 0.01);
                }
            }
        });
    });
    if !b.din_alt() {
        ui.small("Nationale Detailwerte mit der im Projekt geltenden Ausgabe abgleichen und ausdrücklich eintragen.");
    }
    ui.checkbox(
        &mut b.bestaetigt,
        "Normausgaben, Werkstoffe, Ausführung und Verfahren sind im Projekt zulässig",
    );
    ui.separator();
    ui.strong("Stab im Gesamtmodell");
    ui.label(format!("{} · {}", t.id, t.material));
    stahl(ui, &mut v.stahl);
    if let Ok(q) = Profil::lesen(t, v.stahl.fy_mpa) {
        ui.small(format!(
            "{} · {} × {} mm · maßgebende Dicke {} mm",
            q.form,
            fmt(q.b_mm),
            fmt(q.h_mm),
            fmt(q.dicke_mm)
        ));
    }
    text(
        ui,
        "Kraftübertragung, angeschlossenes Bauteil und Ausführung",
        &mut v.lastpfad,
    );
    text(
        ui,
        "Anschlusssteifigkeit, Duktilität und Abgleich mit der Lagerung im Gesamtmodell",
        &mut v.anschlusswirkung,
    );
    ui.checkbox(&mut v.grenzen,"Vorwiegend ruhende Belastung, zulässige elastische Verteilung, Montage, Schlupf und Verformungsvermögen geprüft. Keine Ermüdungs- oder Erdbebenbemessung");
}

fn bleche(ui: &mut Ui, v: &mut Eingabe) {
    ui.horizontal_wrapped(|ui| {
        ui.label("Stabende");
        ui.selectable_value(&mut v.ende, Ende::A, "A");
        ui.selectable_value(&mut v.ende, Ende::B, "B");
        ui.label("Anschlussebene");
        ui.selectable_value(&mut v.ebene, Ebene::YZ, "yz");
        if v.art != Art::Stirnplatte {
            ui.selectable_value(&mut v.ebene, Ebene::XZ, "xz");
            ui.selectable_value(&mut v.ebene, Ebene::XY, "xy");
        }
    });
    if v.ebene != Ebene::YZ {
        ui.checkbox(
            &mut v.seite_plus,
            "Stab liegt auf der positiven Seite der Normalachse",
        );
    }
    let [u, w, n] = v.achsen();
    ui.label(format!(
        "u = {u} · v = {w} · w = {n} · positive Normalkraft w zieht den Anschluss auf"
    ));
    ui.small("Hebelarm vom Ursprung zum FEM-Stabende in Anschlussachsen. Der Ursprung liegt in der Scherfuge im Mittelpunkt der Schraubengruppe, bei reiner Schweißverbindung in der Nahtebene.");
    ui.horizontal_wrapped(|ui| {
        for (name, x) in ["u in mm", "v in mm", "w in mm"]
            .into_iter()
            .zip(&mut v.hebel_mm)
        {
            zahl(ui, name, x, 1.);
        }
        if v.art == Art::Stirnplatte && ui.button("w = Dicke Blech 1").clicked() {
            v.hebel_mm[2] = v.bleche[0].t_mm;
        }
    });
    for i in 0..if v.art.schrauben() { 2 } else { 1 } {
        ui.push_id(i, |ui| {
            ui.separator();
            ui.strong(match (i, v.schrauben.zwei && v.art.schrauben()) {
                (0, true) => "Blech 1 · mittleres Blech",
                (1, true) => "Blech 2 · je Außenlasche",
                (0, false) => "Blech 1 · stabseitig",
                _ => "Blech 2 · Gegenseite",
            });
            ui.horizontal_wrapped(|ui| {
                if i == 1 && ui.button("Blech 1 kopieren").clicked() {
                    v.bleche[1] = v.bleche[0].clone();
                }
                if ui.button("Werkstoff vom Stab übernehmen").clicked() {
                    v.bleche[i].stahl = v.stahl.clone();
                }
            });
            let b = &mut v.bleche[i];
            ui.horizontal_wrapped(|ui| {
                zahl(ui, "Breite u in mm", &mut b.b_mm, 1.);
                zahl(ui, "Höhe v in mm", &mut b.h_mm, 1.);
                zahl(ui, "Dicke in mm", &mut b.t_mm, 0.5);
            });
            ui.horizontal_wrapped(|ui| {
                zahl(ui, "Mitte u in mm", &mut b.versatz_mm[0], 1.);
                zahl(ui, "Mitte v in mm", &mut b.versatz_mm[1], 1.);
            });
            stahl(ui, &mut b.stahl);
        });
    }
}
fn schrauben(ui: &mut Ui, d: &mut Schraubendaten) {
    ui.strong("Scherung und Gleiten");
    ui.horizontal_wrapped(|ui| {
        ui.selectable_value(&mut d.kategorie, Kategorie::A, "A · Lochleibung");
        ui.selectable_value(&mut d.kategorie, Kategorie::B, "B · Gleiten im GZG");
        ui.selectable_value(&mut d.kategorie, Kategorie::C, "C · Gleiten im GZT");
    });
    ui.checkbox(
        &mut d.vorgespannt,
        "Kontrolliert voll vorgespannt · Zugkategorie E",
    );
    if !d.vorgespannt {
        ui.small("Zugkategorie D. Eignung für die tatsächlichen Lastwechsel prüfen.");
    }
    ui.horizontal_wrapped(|ui| {
        ui.label("Festigkeitsklasse");
        for (k, name) in [
            (Klasse::K46, "4.6"),
            (Klasse::K56, "5.6"),
            (Klasse::K88, "8.8"),
            (Klasse::K109, "10.9"),
        ] {
            ui.selectable_value(&mut d.klasse, k, name);
        }
    });
    ui.horizontal_wrapped(|ui| {
        zahl(ui, "d in mm", &mut d.d_mm, 1.);
        zahl(ui, "d₀ in mm", &mut d.d0_mm, 1.);
        zahl(ui, "As in mm²", &mut d.as_mm2, 1.);
    });
    ui.checkbox(
        &mut d.gewinde,
        "Gewinde in der Scherfuge · bei zwei Fugen für beide ansetzen",
    );
    ui.checkbox(
        &mut d.zwei,
        "Zwei gleiche Außenlaschen mit mittiger Krafteinleitung in der Ebene",
    );
    zahl(ui, "Dickeres Futterblech in mm", &mut d.futter_mm, 0.5);
    for (name, x) in [("Kopf", &mut d.kopf_mm), ("Mutter", &mut d.mutter_mm)] {
        ui.horizontal_wrapped(|ui| {
            ui.label(name);
            zahl(ui, "Schlüsselweite in mm", &mut x[0], 0.5);
            zahl(ui, "Eckmaß in mm", &mut x[1], 0.1);
        });
    }
    zahl(
        ui,
        "Erforderlicher freier Montagekreis Ø in mm",
        &mut d.montage_mm,
        0.5,
    );
    ui.small(format!(
        "Maßgebender mittlerer Durchmesser dm = {} mm",
        fmt(d.dm())
    ));
    ui.separator();
    ui.strong("Unversetztes Rechteckraster");
    for i in 0..2 {
        ui.horizontal_wrapped(|ui| {
            ui.label(["Spalten in u", "Reihen in v"][i]);
            ui.add(DragValue::new(&mut d.anzahl[i]).range(0..=16));
            if d.anzahl[i] > 1 {
                zahl(ui, "Teilung in mm", &mut d.teilung_mm[i], 1.);
            }
        });
    }
    ui.checkbox(
        &mut d.bewittert,
        "Bewitterung oder vergleichbar korrosive Einflüsse",
    );
    ui.checkbox(
        &mut d.druck,
        "Druckbeanspruchung oder Druckübertragung über Kontakt",
    );
    ui.checkbox(
        &mut d.scheiben,
        "Beidseitige Scheiben, bei hochfesten Schrauben gehärtet",
    );
    if d.vorgespannt {
        text(
            ui,
            "Nachweis für Vorspannverfahren und Montage",
            &mut d.vorspannbeleg,
        );
    }
    if d.kategorie != Kategorie::A {
        ui.horizontal_wrapped(|ui| {
            ui.label("Gleitflächen");
            for (art, name) in [
                (Reibung::A, "A"),
                (Reibung::B, "B"),
                (Reibung::C, "C"),
                (Reibung::D, "D"),
                (Reibung::Versuch, "Prüfwert"),
            ] {
                ui.selectable_value(&mut d.reibung, art, name);
            }
            if d.reibung == Reibung::Versuch {
                zahl(ui, "μ", &mut d.mu, 0.01);
            } else {
                ui.label(format!("μ = {}", fmt(d.reibung.wert(d.mu))));
            }
        });
        text(
            ui,
            "Oberflächenbehandlung und Beleg für den Reibwert",
            &mut d.reibbeleg,
        );
    }
    text(
        ui,
        "Garnitur, Norm, Gewinde, normales Rundloch und Montage",
        &mut d.ausfuehrung,
    );
    ui.checkbox(&mut d.geprueft,"Zulässige Garnitur und Lochmaße, freie Montage, gleich steife Verbindungsmittel und Ausführungsbedingungen geprüft");
}
fn stummel(ui: &mut Ui, t: &mut Stummel, n: usize) {
    ui.horizontal_wrapped(|ui| {
        for (art, name) in [
            (Ansatz::Offen, "Offen"),
            (Ansatz::Flansch, "Stützenflansch 6.4"),
            (Ansatz::Vorgabe, "Wirksame Längen"),
            (Ansatz::Extern, "Extern"),
        ] {
            ui.selectable_value(&mut t.ansatz, art, name);
        }
    });
    if matches!(t.ansatz, Ansatz::Flansch | Ansatz::Vorgabe) {
        ui.small("T-Stummel mit zwei Schrauben je Reihe, Verfahren 1 ohne Verstärkungsblech. m und emin nach Bild 6.2 beziehungsweise 6.8.");
        ui.horizontal_wrapped(|ui| {
            zahl(ui, "m in mm", &mut t.m_mm, 0.5);
            zahl(ui, "emin in mm", &mut t.e_min_mm, 0.5);
        });
    }
    if t.ansatz == Ansatz::Vorgabe {
        ui.small("Je Kombination benachbarter Reihen die Summen der wirksamen Längen angeben. Neue Zeilen übernehmen m und emin aus den gemeinsamen Eingaben.");
        if ui.button("Einzelreihen und Gruppen abgleichen").clicked() {
            t.gruppen_vorbereiten(n);
        }
        for (i, g) in t.gruppen.iter_mut().enumerate() {
            ui.push_id(i, |ui| {
                ui.horizontal_wrapped(|ui| {
                    ui.label(format!("Reihen {} bis {}", g.von, g.bis));
                    zahl(ui, "m", &mut g.m_mm, 0.5);
                    zahl(ui, "emin", &mut g.e_min_mm, 0.5);
                    zahl(ui, "Σℓeff,1", &mut g.leff_mm[0], 0.5);
                    zahl(ui, "Σℓeff,2", &mut g.leff_mm[1], 0.5);
                });
            });
        }
    }
    if t.ansatz != Ansatz::Offen {
        text(ui, "Ansatz und Beleg der Grundkomponente", &mut t.beleg);
    }
}
fn zug(ui: &mut Ui, d: &mut Schraubendaten) {
    ui.small("Bei Zug den Faktor für die gesamte Schraubenkraft aus äußerer Kraft und Abstützkraft Q belegen. 1 ist nur bei belegtem Ausschluss von Q anwendbar.");
    ui.horizontal_wrapped(|ui| {
        zahl(ui, "Zugfaktor", &mut d.zugfaktor, 0.01);
        zahl(ui, "Dehnlänge Lb in mm", &mut d.dehnlaenge_mm, 0.5);
    });
    ui.small("Lb enthält die Klemmlänge einschließlich Scheiben und die halbe Summe von Kopf- und Mutternhöhe.");
    text(
        ui,
        "Beleg für die Verteilung und die Berücksichtigung von Q",
        &mut d.zugbeleg,
    );
    if d.druck {
        zahl(
            ui,
            "Widerstand je Kontaktzone in kN",
            &mut d.druck_rd_kn,
            1.,
        );
        text(
            ui,
            "Lage, Ebenheit, Druckwiderstand und zugehörige Kontaktfläche",
            &mut d.druckbeleg,
        );
    }
    for i in 0..2 {
        ui.separator();
        ui.strong(format!("Blech {} · Biegung unter Zug", i + 1));
        ui.push_id(i, |ui| stummel(ui, &mut d.stummel[i], d.anzahl[1]));
    }
}

fn naehte(ui: &mut Ui, v: &mut Eingabe, q: Option<&Profil>, a: &mut f64, fehler: &mut String) {
    let n = &mut v.naehte;
    ui.horizontal_wrapped(|ui| {
        ui.selectable_value(&mut n.vereinfacht, false, "Richtungsbezogen 4.1");
        ui.selectable_value(&mut n.vereinfacht, true, "Vereinfacht 4.2");
    });
    if v.basis.din_alt() {
        ui.small("βw und Mindestnahtdicke nach DIN EN 1993-1-8/NA 2010. Keine Ausnahme von der deutschen Mindestdicke.");
    } else {
        ui.horizontal_wrapped(|ui| {
            zahl(ui, "βw", &mut n.beta_w, 0.01);
            zahl(ui, "Nationale Mindestdicke a in mm", &mut n.a_min_mm, 0.1);
        });
    }
    ui.checkbox(&mut n.ueberlappt, "Überlappter Stoß");
    if n.ueberlappt {
        zahl(
            ui,
            "Überlappung in Kraftrichtung in mm",
            &mut n.ueberlappung_mm,
            1.,
        );
    }
    if v.ebene == Ebene::YZ {
        if let Some(q) = q {
            ui.horizontal_wrapped(|ui| {
                zahl(ui, "a in mm für den Vorschlag", a, 0.5);
                if ui.button("Linien durch Profilkanten ersetzen").clicked() {
                    *fehler = n
                        .vorschlag(q, [v.hebel_mm[0], v.hebel_mm[1]], *a)
                        .err()
                        .unwrap_or_default();
                }
            });
        } else {
            ui.small("Für die automatische Profilkontur die Streckgrenze bei 20 °C eingeben.");
        }
        if !fehler.is_empty() {
            warnung(ui, fehler.clone());
        }
    }
    ui.small("Nahtwurzeln in u/v ab Ursprung. Die Seite links bezieht sich auf den Weg vom Start zum Ende. Bei nicht voll ausgebildeten Enden werden auf jeder Seite a mm abgezogen.");
    let mut weg = None;
    let mut kopie = None;
    for (i, p) in n.linien.iter_mut().enumerate() {
        ui.push_id(i, |ui| {
            ui.separator();
            ui.horizontal_wrapped(|ui| {
                ui.strong(format!("N{}", i + 1));
                for (name, x) in [("Start", &mut p.von), ("Ende", &mut p.bis)] {
                    ui.label(name);
                    zahl(ui, "u", &mut x[0], 0.5);
                    zahl(ui, "v", &mut x[1], 0.5);
                }
            });
            ui.horizontal_wrapped(|ui| {
                zahl(ui, "a in mm", &mut p.a_mm, 0.1);
                zahl(ui, "Teilblech in mm", &mut p.teil_mm, 0.1);
                zahl(ui, "Freier Schenkel in mm", &mut p.platz_mm, 0.5);
            });
            ui.horizontal_wrapped(|ui| {
                ui.checkbox(&mut p.links, "Naht links");
                ui.checkbox(&mut p.volle_enden, "Beide Enden voll ausgebildet");
                if ui.button("Kopieren").clicked() {
                    kopie = Some(p.clone());
                }
                if ui.button("Entfernen").clicked() {
                    weg = Some(i);
                }
            });
        });
    }
    if let Some(i) = weg {
        n.linien.remove(i);
    }
    if n.linien.len() < 64 {
        if let Some(p) = kopie {
            n.linien.push(p);
        } else if ui.button("Naht ergänzen").clicked() {
            n.linien.push(Linie::default());
        }
    }
    text(
        ui,
        "Ausführung, Zusatzwerkstoff, Werkstoffzuordnung und Nahtdicken",
        &mut n.ausfuehrung,
    );
    ui.checkbox(&mut n.bestaetigt,"Rechtwinklige, gleichschenklige Kehlnähte ohne angerechneten tiefen Einbrand. Schweißbarkeit, Enden und freie Schenkel geprüft");
}
fn lasten(ui: &mut Ui, v: &mut Eingabe, m: Option<&Netz>) {
    ui.horizontal_wrapped(|ui| {
        ui.selectable_value(&mut v.manuell, false, "Gesamtmodell");
        ui.selectable_value(&mut v.manuell, true, "Manuelle Stabendschnitte");
    });
    if v.manuell {
        ui.small("Je Kombination sechs gleichzeitige lokale Werte am positiven x-Schnittufer. N positiv bei Zug. Gewichtete Werte vor der Umrechnung in die Anschlussachsen eingeben.");
        let mut weg = None;
        let mut kopie = None;
        for (i, z) in v.hand.iter_mut().enumerate() {
            ui.push_id(i, |ui| {
                ui.separator();
                text(ui, "Kombination", &mut z.fall);
                ui.horizontal_wrapped(|ui| {
                    ui.selectable_value(&mut z.gzg, false, "GZT · STR");
                    ui.selectable_value(&mut z.gzg, true, "GZG · charakteristisch für B");
                });
                ui.horizontal_wrapped(|ui| {
                    for (n, x) in ["N kN", "Vy kN", "Vz kN", "Mt kNm", "My kNm", "Mz kNm"]
                        .into_iter()
                        .zip(&mut z.werte)
                    {
                        zahl(ui, n, x, 0.1);
                    }
                });
                text(ui, "Herkunft und Kombinationsregel", &mut z.beleg);
                ui.horizontal_wrapped(|ui| {
                    if ui.button("Satz kopieren").clicked() {
                        kopie = Some(z.clone());
                    }
                    if ui.button("Satz entfernen").clicked() {
                        weg = Some(i);
                    }
                });
            });
        }
        if let Some(i) = weg {
            v.hand.remove(i);
        }
        if let Some(z) = kopie {
            v.hand.push(z);
        }
        if ui.button("Satz ergänzen").clicked() {
            v.hand.push(Handwert::default());
        }
    } else if let Some(m) = m {
        let gzg = v.art.schrauben() && v.schrauben.kategorie == Kategorie::B;
        ui.label("Automatische Fallauswahl für das gewählte Ende");
        for f in &m.design {
            if f.kind == "ULS_STR" || gzg && f.kind == "SLS_CHAR" {
                ui.small(f.text());
            }
        }
    } else {
        ui.label("Zuerst das klassifizierte Gesamtmodell berechnen.");
    }
}
fn grad(ui: &mut Ui, name: &str, g: f64) {
    let text = format!("{name} · {} %", fmt(g * 100.));
    if g > 1. {
        ui.colored_label(ui.visuals().error_fg_color, text);
    } else {
        ui.label(text);
    }
}
fn schraubenwert(ui: &mut Ui, f: &Schraubenfall, gzg: bool, wahl: &mut Wahl) {
    ui.strong(if gzg {
        "Gleiten im GZG"
    } else {
        "Schraubengruppe im GZT"
    });
    grad(ui, "Größter Einzelwert", f.grad_schrauben);
    let mut i = match *wahl {
        Wahl::Schraube(i) if i < f.punkte.len() => i,
        _ => f
            .punkte
            .iter()
            .enumerate()
            .max_by(|a, b| a.1.ausnutzung.total_cmp(&b.1.ausnutzung))
            .map_or(0, |(i, _)| i),
    };
    let alt = i;
    ComboBox::from_id_salt("stahlanschluss-punkt")
        .selected_text(format!("Schraube {}", i + 1))
        .show_ui(ui, |ui| {
            for (j, p) in f.punkte.iter().enumerate() {
                ui.selectable_value(
                    &mut i,
                    j,
                    format!("{} · {} %", j + 1, fmt(100. * p.ausnutzung)),
                );
            }
        });
    if i != alt {
        *wahl = Wahl::Schraube(i);
    }
    let p = &f.punkte[i];
    let [u, v, w] = p.kraft_kn.map(fmt);
    ui.label(format!("Fu {u} · Fv {v} · Fw {w} kN"));
    ui.small(format!(
        "Scherkraft {} kN · Zug mit Q {} kN · davon Abstützkraft {} kN",
        fmt(p.abscherung_kn),
        fmt(p.zug_kn),
        fmt(p.abstuetzkraft_kn)
    ));
    if let (Some(rd), Some(g)) = (p.gleitwiderstand_kn, p.grad_gleiten) {
        grad(ui, &format!("Gleiten gegen {} kN", fmt(rd)), g);
    }
    if gzg {
        return;
    }
    ui.small(format!(
        "Länge Lj {} mm · βLf {} · Fv,Rd {} kN",
        fmt(f.lj_mm),
        fmt(f.beta_lf),
        fmt(f.fv_rd_kn)
    ));
    for (name, g) in [
        ("Abscheren", p.grad_schub),
        ("Zug", p.grad_zug),
        ("Scherung und Zug", p.grad_kombiniert),
        ("Druck über Kontakt", p.grad_kontakt),
    ] {
        grad(ui, name, g);
    }
    for (j, blech) in f.platten.iter().enumerate() {
        ui.separator();
        grad(
            ui,
            &format!("Blech {} · maßgebender Wert", j + 1),
            blech.ausnutzung,
        );
        grad(ui, "Durchstanzen an gewählter Schraube", p.stanzgrad[j]);
        for (k, name) in ["u", "v"].into_iter().enumerate() {
            let l = p.loch[j][k];
            ui.small(format!(
                "Lochleibung {name} · αb {} · k₁ {} · Fb,Rd {} kN · {} %",
                fmt(l.alpha_b),
                fmt(l.k1),
                fmt(l.fb_rd_kn),
                fmt(100. * l.grad)
            ));
        }
        grad(ui, "Lochleibung der Gruppe", blech.grad_gruppe);
        grad(ui, "Blechquerschnitt", blech.grad_profil);
        grad(ui, "Blockversagen", blech.grad_block);
        for r in &blech.richtungen {
            let k = r.block;
            ui.collapsing(
                format!("Blech {} · Richtung {}", j + 1, ["u", "v"][r.achse]),
                |ui| {
                    ui.label(format!(
                        "Kraftsumme {} kN · Anet {} mm²",
                        fmt(r.kraft_kn),
                        fmt(r.netto_mm2)
                    ));
                    ui.label(format!(
                        "Npl,Rd {} · Nu,Rd {} · Nnet,Rd {} kN",
                        fmt(r.npl_rd_kn),
                        fmt(r.nu_rd_kn),
                        fmt(r.nnet_rd_kn)
                    ));
                    ui.label(format!(
                        "Block an {} · Tiefe {} Reihen · quer von {} bis {}",
                        if k.rand == 0 {
                            "Minusseite"
                        } else {
                            "Plusseite"
                        },
                        k.tiefe,
                        k.erste_reihe,
                        k.letzte_reihe
                    ));
                    ui.label(format!(
                        "Ant {} · Anv {} mm² · VEd {} · Veff,Rd {} kN",
                        fmt(k.ant_mm2),
                        fmt(k.anv_mm2),
                        fmt(k.kraft_kn),
                        fmt(k.veff_rd_kn)
                    ));
                },
            );
        }
    }
    if !f.stummel.is_empty() {
        ui.separator();
        grad(ui, "T-Stummel", f.grad_stummel);
        for g in &f.stummel {
            ui.collapsing(
                format!(
                    "Blech {} · Reihen {} bis {} · {} %",
                    g.blech,
                    g.von,
                    g.bis,
                    fmt(100. * g.grad)
                ),
                |ui| {
                    ui.label(format!(
                        "T-Stummel · m {} · n {} · Lb* {} mm · {}",
                        fmt(g.m_mm),
                        fmt(g.n_mm),
                        fmt(g.lb_grenz_mm),
                        if g.abstuetzung {
                            "mit Abstützung"
                        } else {
                            "ohne Abstützung"
                        }
                    ));
                    ui.small(format!(
                        "Σℓeff {} und {} mm · Mpl {} und {} kNm",
                        fmt(g.leff_mm[0]),
                        fmt(g.leff_mm[1]),
                        fmt(g.m_pl_knm[0]),
                        fmt(g.m_pl_knm[1])
                    ));
                    ui.label(format!(
                        "Modus {} · {} · {} kN",
                        fmt(g.ft1_kn),
                        g.ft2_kn.map_or_else(|| "–".into(), fmt),
                        fmt(g.ft3_kn)
                    ));
                    ui.label(format!(
                        "Zug {} kN · FT,Rd {} kN",
                        fmt(g.zug_kn),
                        fmt(g.ft_rd_kn)
                    ));
                },
            );
        }
    }
}
fn nahtwert(ui: &mut Ui, n: &Nahtgruppe, f: &Nahtfall, wahl: &mut Wahl) {
    ui.separator();
    ui.strong("Kehlnahtgruppe");
    grad(ui, "Maßgebender Nahtwert", f.ausnutzung);
    ui.label(format!(
        "Aw {} mm² · βw {} · fu {} MPa",
        fmt(n.flaeche_mm2),
        fmt(n.beta_w),
        fmt(n.fu_mpa)
    ));
    let [u, v, w] = n.mitte_mm.map(fmt);
    ui.small(format!(
        "Schwerpunkt ({u}, {v}, {w}) mm · Iu {} · Iv {} · Iuv {} mm⁴",
        fmt(n.iu_mm4),
        fmt(n.iv_mm4),
        fmt(n.iuv_mm4)
    ));
    let [u, v, w] = f.last.moment_knm.map(fmt);
    ui.small(format!(
        "Moment im Nahtschwerpunkt · Mu {u} · Mv {v} · Mw {w} kNm"
    ));
    let mut i = match *wahl {
        Wahl::Naht(i) if i < n.linien.len() => i,
        _ => f.massgebend.nummer - 1,
    };
    let alt = i;
    ComboBox::from_id_salt("anschluss-naht")
        .selected_text(format!("Naht N{}", i + 1))
        .show_ui(ui, |ui| {
            for (j, paare) in f.endpunkte.chunks_exact(2).enumerate() {
                ui.selectable_value(
                    &mut i,
                    j,
                    format!(
                        "N{} · {} %",
                        j + 1,
                        fmt(100. * paare[0].ausnutzung.max(paare[1].ausnutzung))
                    ),
                );
            }
        });
    if alt != i {
        *wahl = Wahl::Naht(i);
    }
    let l = n.linien[i];
    ui.label(format!(
        "a {} mm · ℓeff {} mm · βLw {}",
        fmt(l.a_mm),
        fmt(l.l_eff_mm),
        fmt(l.beta_lw)
    ));
    for (name, x) in ["Anfang", "Ende"]
        .into_iter()
        .zip(&f.endpunkte[i * 2..i * 2 + 2])
    {
        grad(ui, name, x.ausnutzung);
        ui.small(format!(
            "σ⊥ {} · τ⊥ {} · τ∥ {} · σv {} MPa",
            fmt(x.normal_mpa),
            fmt(x.quer_mpa),
            fmt(x.parallel_mpa),
            fmt(x.vergleich_mpa)
        ));
        ui.small(format!(
            "Vergleich {} % · Normalspannung {} % · vereinfacht {} %",
            fmt(x.grad_vergleich * 100.),
            fmt(x.grad_normal * 100.),
            fmt(x.grad_vereinfacht * 100.)
        ));
    }
}
fn ergebnis(ui: &mut Ui, e: &Ergebnis, v: &Eingabe, filter: &mut String, wahl: &mut Wahl) {
    ui.strong(e.bewertung);
    grad(ui, &format!("Maßgebend {}", e.massgebend), e.ausnutzung);
    for o in &e.offen {
        warnung(ui, o);
    }
    if !e.faelle.iter().any(|f| f.satz.fall == *filter) {
        *filter = e.massgebend.clone();
    }
    let alt = filter.clone();
    ComboBox::from_id_salt("stahlanschluss-fall")
        .selected_text(filter.as_str())
        .show_ui(ui, |ui| {
            for f in &e.faelle {
                ui.selectable_value(
                    filter,
                    f.satz.fall.clone(),
                    format!("{} · {} %", f.satz.fall, fmt(f.ausnutzung * 100.)),
                );
            }
        });
    if alt != *filter {
        *wahl = Wahl::Automatisch;
    }
    let Some(f) = e.faelle.iter().find(|f| f.satz.fall == *filter) else {
        return;
    };
    let s = &f.satz;
    ui.small(&s.beleg);
    for o in &f.offen {
        warnung(ui, o);
    }
    let [n, vy, vz, t, my, mz] = s.am_schnitt.map(fmt);
    ui.label(format!(
        "Stabschnitt · N {n} · Vy {vy} · Vz {vz} kN · Mt {t} · My {my} · Mz {mz} kNm"
    ));
    let [fu, fv, fw] = s.am_ursprung.kraft_kn.map(fmt);
    let [mu, mv, mw] = s.am_ursprung.moment_knm.map(fmt);
    ui.label(format!(
        "Anschluss · Fu {fu} · Fv {fv} · Fw {fw} kN · Mu {mu} · Mv {mv} · Mw {mw} kNm"
    ));
    zeichnung::zeichnen(ui, v, Some(&e.geometrie.profil), Some(f), wahl);
    if ui.button("Maßgebende Stelle der Kombination").clicked() {
        *wahl = Wahl::Automatisch;
    }
    if let (Some(r), Some(fall)) = (&e.geometrie.schrauben, &f.schrauben) {
        ui.small(format!(
            "αv {} · βp {} · Ft,Rd {} kN · Bp,Rd {} und {} kN",
            fmt(r.alpha_v),
            fmt(r.beta_p),
            fmt(r.ft_rd_kn),
            fmt(r.bp_rd_kn[0]),
            fmt(r.bp_rd_kn[1])
        ));
        if r.fp_c_kn > 0. {
            ui.small(format!("Fp,C {} kN · μ {}", fmt(r.fp_c_kn), fmt(r.mu)));
        }
        schraubenwert(ui, fall, s.gzg, wahl);
    }
    if let (Some(n), Some(fall)) = (&e.geometrie.naehte, &f.naht) {
        nahtwert(ui, n, fall, wahl);
    }
    ui.small("Der Bericht enthält die Endkräfte und alle Einzelwerte. Keine Bemessungsfreigabe.");
}

#[derive(Default)]
pub struct Sicht {
    stab: String,
    letzte_wahl: String,
    id: String,
    neu: String,
    reiter: usize,
    filter: String,
    wahl: Wahl,
    a: f64,
    fehler: String,
    cache: Option<(String, R<Ergebnis>)>,
}
impl Sicht {
    fn wechseln(&mut self) {
        self.reiter = 0;
        self.cache = None;
        self.filter.clear();
        self.fehler.clear();
        self.wahl = Wahl::Automatisch;
        self.a = 4.;
    }
    pub fn zeigen(
        &mut self,
        ui: &mut Ui,
        s: &System,
        liste: &mut Liste,
        alu: &std::collections::BTreeSet<&str>,
        wahl: Option<&str>,
        run: &str,
        fem: Option<(&Netz, &Lauf)>,
    ) {
        ui.heading("Stahlanschlüsse");
        ui.label("EC3 · Generation 1 · Schraubengruppen, Platten und Kehlnähte");
        ui.small("Der Anschluss erhält die gesamte Wirkung am gewählten Stabende. Gelenke, Federsteifigkeiten und die Aufteilung auf mehrere Verbindungen im Gesamtmodell gesondert untersuchen.");
        let ids = s
            .teile
            .iter()
            .filter(|t| {
                !t.flaeche
                    && t.rolle == Rolle::Tragend
                    && t.stahlprofil.is_some()
                    && !alu.contains(t.id.as_str())
            })
            .map(|t| t.id.as_str())
            .collect::<Vec<_>>();
        let mut weg = None;
        for (id, v) in liste
            .iter()
            .filter(|(_, v)| !ids.contains(&v.bauteil.as_str()))
        {
            if ui
                .button(format!(
                    "{id} · verwaisten Anschluss an {} entfernen",
                    v.bauteil
                ))
                .clicked()
            {
                weg = Some(id.clone());
            }
        }
        if let Some(id) = weg.take() {
            liste.remove(&id);
            self.wechseln();
        }
        if ids.is_empty() {
            ui.label("Unter Bauteile zuerst einer tragenden Achse ein Stahlprofil zuordnen.");
            return;
        }
        let alt = self.stab.clone();
        let aktuell = wahl.unwrap_or("");
        if aktuell != self.letzte_wahl && ids.contains(&aktuell) {
            self.stab = aktuell.into();
        }
        self.letzte_wahl = aktuell.into();
        if !ids.contains(&self.stab.as_str()) {
            self.stab = ids[0].into();
        }
        ComboBox::from_id_salt("stahlverbindung-stab")
            .selected_text(&self.stab)
            .show_ui(ui, |ui| {
                for id in ids {
                    ui.selectable_value(&mut self.stab, id.into(), id);
                }
            });
        if alt != self.stab {
            self.id.clear();
            self.neu.clear();
            self.wechseln();
        }
        let Some(t) = s.teile.iter().find(|t| t.id == self.stab) else {
            return;
        };
        let alt = self.id.clone();
        if !liste.get(&self.id).is_some_and(|v| v.bauteil == self.stab) {
            self.id = liste
                .iter()
                .find(|(_, v)| v.bauteil == self.stab)
                .map_or_else(String::new, |(id, _)| id.clone());
        }
        if !self.id.is_empty() {
            ComboBox::from_id_salt("stahlverbindung-id")
                .selected_text(&self.id)
                .show_ui(ui, |ui| {
                    for (id, v) in liste.iter().filter(|(_, v)| v.bauteil == self.stab) {
                        ui.selectable_value(
                            &mut self.id,
                            id.clone(),
                            format!("{id} · Ende {:?}", v.ende),
                        );
                    }
                });
        }
        let mut neu = None;
        ui.horizontal_wrapped(|ui| {
            ui.add(
                egui::TextEdit::singleline(&mut self.neu)
                    .desired_width(160.)
                    .char_limit(90)
                    .hint_text("Neue Anschlusskennung"),
            );
            let id = self.neu.trim();
            let frei = !id.is_empty() && id.len() <= 240 && !liste.contains_key(id);
            if ui.add_enabled(frei, egui::Button::new("Anlegen")).clicked() {
                let mut v = Eingabe {
                    bauteil: self.stab.clone(),
                    ..Default::default()
                };
                if let Some(b) = &s.norm {
                    v.basis.land = b.country.clone();
                    v.basis.region = b.region.clone();
                }
                v.stahl.sorte = t.material.clone();
                neu = Some(v);
            }
            if let Some(v) = liste.get(&self.id) {
                if ui
                    .add_enabled(frei, egui::Button::new("Kopie anlegen"))
                    .clicked()
                {
                    let mut kopie = v.clone();
                    kopie.bestaetigt.clear();
                    kopie.grenzen = false;
                    kopie.hand.clear();
                    kopie.lastpfad.clear();
                    kopie.anschlusswirkung.clear();
                    kopie.schrauben.geprueft = false;
                    kopie.naehte.bestaetigt = false;
                    neu = Some(kopie);
                }
                if ui.button("Gewählten Anschluss entfernen").clicked() {
                    weg = Some(self.id.clone());
                }
            }
        });
        if let Some(id) = weg {
            liste.remove(&id);
            self.id.clear();
            self.wechseln();
            return;
        }
        if let Some(v) = neu {
            self.id = self.neu.trim().into();
            liste.insert(self.id.clone(), v);
            self.neu.clear();
        }
        if self.id != alt {
            self.wechseln();
        }
        let id = self.id.clone();
        let Some(e) = liste.get(&id) else {
            ui.label("Neue Kennung für den ersten Anschluss dieses Stabs eingeben.");
            return;
        };
        if liste
            .values()
            .filter(|v| v.bauteil == e.bauteil && v.ende == e.ende)
            .count()
            > 1
        {
            warnung(
                ui,
                "Mehrere Anschlüsse am selben Ende. Jeder Ansatz enthält die volle Endkraft.",
            );
        }
        let v = liste.get_mut(&id).unwrap();
        ui.horizontal_wrapped(|ui| {
            for (i, n) in [
                "Grundlagen",
                "Lage und Bleche",
                "Schrauben",
                "Zug und Kontakt",
                "Kehlnähte",
                "Endkräfte",
                "Auswertung",
            ]
            .iter()
            .enumerate()
            {
                if (i == 2 || i == 3) && !v.art.schrauben() || i == 4 && !v.art.naehte() {
                    continue;
                }
                ui.selectable_value(&mut self.reiter, i, *n);
            }
        });
        ui.separator();
        let q = Profil::lesen(t, v.stahl.fy_mpa).ok();
        ui.push_id(&id, |ui| match self.reiter {
            0 => grundlagen(ui, v, t),
            1 => bleche(ui, v),
            2 => schrauben(ui, &mut v.schrauben),
            3 => zug(ui, &mut v.schrauben),
            4 => naehte(ui, v, q.as_ref(), &mut self.a, &mut self.fehler),
            5 => lasten(ui, v, fem.map(|(m, _)| m)),
            _ => {}
        });
        if (1..=4).contains(&self.reiter) {
            zeichnung::zeichnen(ui, v, q.as_ref(), None, &mut self.wahl);
        }
        ui.separator();
        let key = v.schluessel(&id, run);
        if key != v.bestaetigt {
            self.cache = None;
            if let Err(e) = v.geometrie(s, t) {
                warnung(ui, e);
                return;
            }
            if ui
                .button("Anschluss für diesen Modellstand bestätigen")
                .clicked()
            {
                v.bestaetigt = key.clone();
                self.reiter = 6;
                self.wahl = Wahl::Automatisch;
                self.filter.clear();
            } else {
                return;
            }
        }
        if self.reiter != 6 {
            if ui.button("Zur Auswertung").clicked() {
                self.reiter = 6;
                self.wahl = Wahl::Automatisch;
            }
            return;
        }
        if !v.manuell && fem.is_none() {
            ui.label("Den Gesamtmodelllauf unter Netz und Lauf durchführen.");
            return;
        }
        if self.cache.as_ref().is_none_or(|(k, _)| k != &key) {
            self.cache = Some((key, rechnen(&id, v, t, s, run, fem)));
        }
        match &self.cache.as_ref().unwrap().1 {
            Ok(e) => ergebnis(ui, e, v, &mut self.filter, &mut self.wahl),
            Err(e) => warnung(ui, e),
        }
    }
}

impl Sicht {
    pub(crate) fn sprung(&mut self, id: &str) {
        self.id = id.into();
        self.filter.clear()
    }
}
