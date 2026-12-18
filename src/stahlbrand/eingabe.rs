//! Eingaben, fachliche Bestätigung und Auswertung im STRUCT-Arbeitsbereich.
use super::{
    schnitt::Handwert,
    temperatur::{Bekleidung, Kurve, Schutz, Stoff},
    tragfaehigkeit::Haltung,
    *,
};
use crate::norm::Art;
use eframe::egui::{self, pos2, vec2, ComboBox, DragValue, Sense, Stroke, Ui};

fn fmt(x: f64) -> String {
    format!("{:.3}", if x.abs() < 0.0005 { 0. } else { x }).replace('.', ",")
}
fn zeit(s: u32) -> String {
    format!("{} min {:02} s", s / 60, s % 60)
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

fn grundlagen(ui: &mut Ui, v: &mut Eingabe, t: &Körper) {
    ui.horizontal_wrapped(|ui| {
        for (code, name) in [("DE", "Deutschland"), ("AT", "Österreich")] {
            if ui.selectable_label(v.land == code, name).clicked() && v.land != code {
                v.land_setzen(code);
            }
        }
    });
    text(ui, "Bundesland", &mut v.region);
    ui.small(&v.norm);
    ui.small("Nur bei nachgewiesener Anwendbarkeit der ersten Generation. Keine Mischung mit neuen Ausgaben.");
    text(
        ui,
        "Landesrecht, Ausgabe und projektspezifische Geltung",
        &mut v.geltung,
    );
    ui.add_enabled_ui(v.land != "DE", |ui| {
        ui.horizontal_wrapped(|ui| {
            zahl(ui, "γM,fi mechanisch", &mut v.gamma_mech, 0.01);
            zahl(ui, "γM,fi thermisch", &mut v.gamma_therm, 0.01);
            zahl(ui, "θcrit Klasse 4 in °C", &mut v.theta4_c, 1.);
        });
        text(
            ui,
            "Nationale Werte und Methoden mit Abschnitt",
            &mut v.parameter_beleg,
        );
        text(
            ui,
            "Regeln für ψ im Brandfall mit Abschnitt",
            &mut v.begleit_beleg,
        );
    });
    if v.land == "AT" {
        ui.small("Österreichische Werte aus dem geltenden Normtext belegen. Bei ungenutzter Klasse 4 kann θcrit offen bleiben.");
    }
    ui.checkbox(
        &mut v.national,
        "Ausgaben, Parameter und zulässiges Verfahren für dieses Projekt geprüft",
    );
    ui.separator();
    ui.strong("Baustahl bei 20 °C");
    ui.small(format!("Bauteil im Rechenmodell · {}", t.material));
    text(ui, "Stahlsorte und Lieferzustand", &mut v.stahl);
    ui.horizontal_wrapped(|ui| {
        for n in [235, 275, 355, 420, 460] {
            ui.selectable_value(&mut v.klasse, n, format!("S{n}"));
        }
    });
    ui.horizontal_wrapped(|ui| {
        zahl(ui, "fᵧ in MPa", &mut v.fy_mpa, 1.);
        zahl(ui, "Gilt bis Dicke in mm", &mut v.bis_mm, 1.);
    });
    if let Some(q) = t
        .stahlprofil
        .as_ref()
        .and_then(|p| p.brandwerte(t.b, t.h, v.fy_mpa).ok())
    {
        ui.label(format!(
            "{} · {} × {} mm · A = {} cm² · tmax = {} mm",
            q.form,
            fmt(q.b_mm),
            fmt(q.h_mm),
            fmt(q.a_mm2 * 0.01),
            fmt(q.dicke_mm)
        ));
        ui.small(format!(
            "εfi = {} · Klasse bei Druck {} · My {} · Mz {}",
            fmt(q.epsilon_fi),
            q.klasse_druck,
            q.klasse_my,
            q.klasse_mz
        ));
    }
    text(
        ui,
        "Werkstoffnachweis für das Profil und seine Dicke",
        &mut v.materialbeleg,
    );
    text(
        ui,
        "Bezug zur Kaltbemessung und Prüfung des Tragwerks im Brand",
        &mut v.kaltbeleg,
    );
    ui.checkbox(&mut v.grenzen,"Baustahl nach Tabelle 3.1, ungeschwächter Stab und anwendbares Einzelbauteilverfahren. Aussteifung, Anschlusswirkung und mögliche Drillinstabilität geprüft");
}

fn kombination(ui: &mut Ui, k: &mut Kombination, s: &System, de: bool, m: Option<&Netz>) {
    ui.horizontal_wrapped(|ui| {
        let alt = k.manuell;
        ui.selectable_value(&mut k.manuell, false, "Gesamtmodell");
        ui.selectable_value(&mut k.manuell, true, "Manuelle Schnitte");
        if k.manuell != alt {
            k.brand = false;
        }
    });
    if k.manuell {
        text(ui, "Eindeutige Kennung des Brandereignisses", &mut k.ad);
    } else {
        let mut vorhanden = false;
        if let Some(n) = &s.norm {
            for (id, a) in n.aktionen.iter().filter(|(_, a)| a.art == Art::Ad) {
                vorhanden = true;
                if ui
                    .selectable_label(&k.ad == id, format!("{id} · {}", a.kategorie))
                    .clicked()
                    && &k.ad != id
                {
                    k.ad = id.clone();
                    k.brand = false;
                    k.haeufig = None;
                }
                if &k.ad == id {
                    ui.small(format!(
                        "{} · {}",
                        a.quelle,
                        match a.unfall {
                            Some(true) => "ψ₁ / ψ₂",
                            Some(false) => "ψ₂",
                            None => "Regel offen",
                        }
                    ));
                }
            }
        }
        if !vorhanden {
            hinweis(
                ui,
                "Unter Einwirkungen ein Brandereignis als Ad klassifizieren.",
            );
        }
    }
    ui.horizontal_wrapped(|ui| {
        ui.label("Begleitregel");
        ui.selectable_value(&mut k.haeufig, Some(false), "ψ₂ für alle Q");
        ui.selectable_value(&mut k.haeufig, Some(true), "ψ₁ für führendes Q, sonst ψ₂");
    });
    if de {
        ui.horizontal_wrapped(|ui| {
            ui.label("Wind als Leiteinwirkung für diesen Stab");
            ui.selectable_value(&mut k.wind_fuehrt, Some(true), "Ja");
            ui.selectable_value(&mut k.wind_fuehrt, Some(false), "Nein");
        });
        if k.wind_fuehrt == Some(true) {
            text(ui, "Führende Windkennung mit ψ₁", &mut k.windkennung);
        }
    }
    text(
        ui,
        "Brandabschnitt, Zuordnung der Einwirkungen und Behandlung thermischen Zwangs",
        &mut k.beleg,
    );
    ui.checkbox(&mut k.brand,"Dieses Ad-Ereignis ist Brand. Alle maßgebenden Einwirkungen, die Begleitregel und die Verwendung konstanter Schnittgrößen sind geprüft");
    if k.manuell {
        text(
            ui,
            "Ursprung der bereits kombinierten ULS_ACC-Schnitte und Vollständigkeit",
            &mut k.handbeleg,
        );
        ui.small("Zug positiv. Pro Zeile sechs gleichzeitige lokale Werte. Die Stabhülle umfasst nur Stationen mit gleichem Kombinationsnamen.");
        let mut weg = None;
        let mut kopie = None;
        for (i, p) in k.schnitte.iter_mut().enumerate() {
            ui.push_id(i, |ui| {
                ui.separator();
                text(ui, "Kombination", &mut p.fall);
                ui.horizontal_wrapped(|ui| {
                    zahl(ui, "x in m", &mut p.station_m, 0.01);
                    for (n, x) in ["N kN", "Vy kN", "Vz kN", "Mt kNm", "My kNm", "Mz kNm"]
                        .into_iter()
                        .zip(&mut p.werte)
                    {
                        zahl(ui, n, x, 0.1);
                    }
                });
                ui.horizontal_wrapped(|ui| {
                    if ui.button("Station kopieren").clicked() {
                        kopie = Some(p.clone());
                    }
                    if ui.button("Station entfernen").clicked() {
                        weg = Some(i);
                    }
                });
            });
        }
        if let Some(i) = weg {
            k.schnitte.remove(i);
        }
        if let Some(p) = kopie {
            k.schnitte.push(p);
        }
        if ui.button("Station ergänzen").clicked() {
            k.schnitte.push(Handwert::default());
        }
    } else if let Some(m) = m {
        ui.collapsing("Zugeordnete Modellkombinationen ansehen", |ui| {
            let mut anzahl = 0;
            for f in m
                .design
                .iter()
                .filter(|f| f.kind == "ULS_ACC" && f.factors.get(&k.ad) == Some(&1.))
            {
                ui.label(f.text());
                anzahl += 1;
            }
            if anzahl == 0 {
                ui.label("Keine zugehörige Kombination im Modelllauf.");
            }
        });
    }
}
fn schutz(ui: &mut Ui, p: &mut Schutz, de: bool, etk: bool) {
    let alt = p.aufbau;
    ui.horizontal_wrapped(|ui| {
        for (wert, name) in [
            (Bekleidung::Ohne, "Ungeschützt"),
            (Bekleidung::Profil, "Profilfolgend"),
            (Bekleidung::Kasten, "Kastenförmig"),
        ] {
            ui.selectable_value(&mut p.aufbau, wert, name);
        }
    });
    if p.aufbau != alt {
        *p = Schutz {
            aufbau: p.aufbau,
            ..Default::default()
        };
    }
    if p.aufbau == Bekleidung::Ohne {
        return;
    }
    ui.small("Passive, durchgehende Bekleidung mit zulässigen konstanten Kennwerten. Reaktive Beschichtungen und Feuchteplateaus sind ausgeschlossen.");
    let alt = p.stoff;
    ui.horizontal_wrapped(|ui| {
        ui.selectable_value(&mut p.stoff, Stoff::Produkt, "Produktwerte");
        if de && etk {
            if p.aufbau == Bekleidung::Profil {
                ui.selectable_value(&mut p.stoff, Stoff::PutzAA1, "Putz nach AA.1");
            }
            ui.selectable_value(&mut p.stoff, Stoff::GipsAA1, "Gips nach AA.1");
        }
    });
    if alt != p.stoff {
        [p.lambda_w_mk, p.c_j_kgk, p.rho_kg_m3] = p.stoff.werte().unwrap_or([0.; 3]);
        p.stahl_bis_c = if p.stoff == Stoff::Produkt { 0. } else { 700. };
        p.geprueft = false;
        p.beleg.clear();
    }
    if p.stoff != Stoff::Produkt {
        ui.small("AA.1 setzt die belegte Übereinstimmung mit der genannten Bauart nach DIN 4102-4:1994-03 voraus. Die Stahltemperatur ist auf 700 °C begrenzt.");
    }
    ui.add_enabled_ui(p.stoff == Stoff::Produkt, |ui| {
        ui.horizontal_wrapped(|ui| {
            zahl(ui, "λ in W/(m K)", &mut p.lambda_w_mk, 0.001);
            zahl(ui, "cp in J/(kg K)", &mut p.c_j_kgk, 5.);
            zahl(ui, "ρ in kg/m³", &mut p.rho_kg_m3, 5.);
        });
    });
    ui.horizontal_wrapped(|ui| {
        zahl(ui, "Dicke in mm", &mut p.dicke_mm, 0.5);
        zahl(ui, "Zulässig ab mm", &mut p.dicke_zulaessig_mm[0], 0.5);
        zahl(ui, "bis mm", &mut p.dicke_zulaessig_mm[1], 0.5);
    });
    ui.horizontal_wrapped(|ui| {
        zahl(ui, "Ap/V ab m⁻¹", &mut p.faktor_zulaessig_m_inv[0], 1.);
        zahl(ui, "bis m⁻¹", &mut p.faktor_zulaessig_m_inv[1], 1.);
        zahl(ui, "Stahl bis °C", &mut p.stahl_bis_c, 1.);
        ui.label("Dauer bis min");
        ui.add(DragValue::new(&mut p.dauer_bis_min));
    });
    text(
        ui,
        "Produkt, Bauart, Montage, Prüfbericht und Anwendungsbereich",
        &mut p.beleg,
    );
    ui.checkbox(&mut p.geprueft,"Haftung, Befestigung, Kennwerte, Brandkurve und Bereich der passiven Bekleidung sind nachgewiesen");
}

fn waerme(ui: &mut Ui, z: &mut Szenario, de: bool, t: &Körper, fy: f64) {
    let w = &mut z.waerme;
    ui.horizontal_wrapped(|ui| {
        let alt = w.kurve;
        ui.selectable_value(&mut w.kurve, Kurve::Einheit, "Einheitstemperaturkurve");
        ui.selectable_value(&mut w.kurve, Kurve::Kohlenwasserstoff, "Kohlenwasserstoff");
        if alt != w.kurve {
            w.schutz.geprueft = false;
            w.temperaturmodell = false;
        }
        ui.label("Dauer in min");
        ui.add(DragValue::new(&mut w.dauer_min).range(0..=240));
    });
    if w.kurve == Kurve::Kohlenwasserstoff {
        text(
            ui,
            "Sonderbrandlast und belegte Zulässigkeit der Brandkurve",
            &mut w.sonderbrand,
        );
    }
    ui.horizontal_wrapped(|ui| {
        ui.selectable_value(&mut w.dreiseitig, false, "Vierseitig");
        ui.selectable_value(
            &mut w.dreiseitig,
            true,
            "Obere Kontaktfläche vollständig verdeckt",
        );
    });
    text(
        ui,
        "Brandschutzkonzept, erforderliche Dauer und beflammte Seiten",
        &mut w.beleg,
    );
    ui.checkbox(
        &mut w.innenbrand,
        "Innenbrand mit voller Einstrahlung und ausschließlich äußerer Beflammung des Profils",
    );
    ui.checkbox(&mut w.temperaturmodell,"Einheitliche Stahltemperatur für die gesamte Bauteillänge einschließlich Druckgurt ist anwendbar");
    ui.separator();
    schutz(ui, &mut w.schutz, de, w.kurve == Kurve::Einheit);
    if w.schutz.aufbau == Bekleidung::Ohne {
        ui.checkbox(
            &mut w.abschattung,
            "Abschattung nach 4.26 für ungeschützte I- und H-Profile anrechnen",
        );
        ui.small("Ohne Anrechnung gilt ksh = 1. Emissionsgrade 0,7 für Baustahl und 1 für den Brand. Konfigurationsfaktor 1.");
    } else {
        w.abschattung = false;
    }
    if let Some(q) = t
        .stahlprofil
        .as_ref()
        .and_then(|p| p.brandwerte(t.b, t.h, fy).ok())
    {
        let u = match (w.schutz.aufbau == Bekleidung::Kasten, w.dreiseitig) {
            (true, true) => Some(q.kasten_drei_mm),
            (true, false) => Some(q.kasten_mm),
            (false, true) => q.umfang_drei_mm,
            (false, false) => Some(q.umfang_mm),
        };
        if let Some(u) = u {
            ui.label(format!(
                "Beheizter Umfang {} mm · Profilfaktor {} m⁻¹",
                fmt(u),
                fmt(1000. * u / q.a_mm2)
            ));
        }
        if q.klasse_druck == 4 || q.klasse_my == 4 || q.klasse_mz == 4 {
            text(
                ui,
                "Für Klasse 4 den örtlichen Höchstwert im gesamten Querschnitt belegen",
                &mut w.maximum_belegt,
            );
        }
    }
    text(
        ui,
        "Bei Bedarf Beurteilung abweichender Erwärmungsraten nach 3.2.1",
        &mut z.heizrate_beleg,
    );
}

fn lagerung(ui: &mut Ui, a: &mut Lagerung, t: &Körper) {
    ui.small("Lagerung im Brandfall mit erhaltener Aussteifung. Die Knicklängen werden bei Druck, die seitliche Haltung bei My benötigt.");
    ui.horizontal_wrapped(|ui| {
        zahl(ui, "Lfi,y in m", &mut a.knicklaenge_m[0], 0.01);
        zahl(ui, "Lfi,z in m", &mut a.knicklaenge_m[1], 0.01);
        if ui.button("Beide gleich Stablänge").clicked() {
            if let Some([p, q]) = t.punkte {
                a.knicklaenge_m = [norm(minus(q, p)); 2];
            }
        }
    });
    ui.horizontal_wrapped(|ui| {
        for (art, name) in [
            (Haltung::Offen, "Offen"),
            (Haltung::Gehalten, "Kippen ausgeschlossen"),
            (Haltung::Gabel, "Mcr nach SN003a"),
            (Haltung::Extern, "Mcr extern"),
        ] {
            ui.selectable_value(&mut a.kippen, art, name);
        }
    });
    match a.kippen {
        Haltung::Gabel => {
            ui.small("Doppelt symmetrisches I-Profil. z_g positiv bei destabilisierender Last. Mcr wird mit E und G bei 20 °C ermittelt.");
            if ui
                .button("Gabelauflager und Gleichlast im Schubmittelpunkt")
                .clicked()
            {
                if let Some([p, q]) = t.punkte {
                    a.laenge_lt_m = norm(minus(q, p));
                }
                a.k = 1.;
                a.kw = 1.;
                a.c1 = 1.127;
                a.c2 = 0.454;
                a.zg_mm = 0.;
            }
            ui.horizontal_wrapped(|ui| {
                zahl(ui, "Lw in m", &mut a.laenge_lt_m, 0.01);
                zahl(ui, "k", &mut a.k, 0.01);
                zahl(ui, "kw", &mut a.kw, 0.01);
                zahl(ui, "C₁", &mut a.c1, 0.01);
                zahl(ui, "C₂", &mut a.c2, 0.01);
                zahl(ui, "zg in mm", &mut a.zg_mm, 1.);
            });
        }
        Haltung::Extern => zahl(ui, "Mcr bei 20 °C in kNm", &mut a.mcr_knm, 1.),
        Haltung::Gehalten => {
            ui.small("Die seitliche Haltung des jeweiligen Druckgurts oder der Ausschluss einer Kippgefährdung muss bis zum Brandende belegt sein.");
        }
        Haltung::Offen => {}
    }
    ui.small("Nur bei Druck und Biegung. βM nach Bild 4.2 beträgt für Gleichlast 1,3, bei mittiger Einzellast 1,4 und für reine Endmomente 1,8 − 0,7 ψ.");
    ui.horizontal_wrapped(|ui| {
        for (n, x) in ["βM,y", "βM,z", "βM,LT"].into_iter().zip(&mut a.beta) {
            zahl(ui, n, x, 0.01);
        }
    });
    text(
        ui,
        "Nachweis für Lagerung, Momentenverlauf, Stabilität und Mcr",
        &mut a.beleg,
    );
}
fn stabilitaet(ui: &mut Ui, z: &mut Szenario, t: &Körper, m: Option<&Netz>, wahl: &mut String) {
    ui.strong("Gemeinsamer Ansatz");
    lagerung(ui, &mut z.lagerung, t);
    ui.separator();
    ui.strong("Abweichende Lagerungsdaten je Kombination");
    let namen = if z.kombination.manuell {
        z.kombination
            .schnitte
            .iter()
            .map(|p| p.fall.trim())
            .filter(|k| !k.is_empty())
            .collect::<BTreeSet<_>>()
    } else {
        m.into_iter()
            .flat_map(|m| &m.design)
            .filter(|f| f.kind == "ULS_ACC" && f.factors.get(&z.kombination.ad) == Some(&1.))
            .map(|f| f.case.as_str())
            .collect()
    };
    if !namen.contains(wahl.as_str()) {
        *wahl = namen.first().copied().unwrap_or("").into();
    }
    if !wahl.is_empty() {
        ComboBox::from_id_salt("lagersatz")
            .selected_text(wahl.as_str())
            .show_ui(ui, |ui| {
                for n in namen {
                    ui.selectable_value(wahl, n.into(), n);
                }
            });
        if !z.je_fall.contains_key(wahl)
            && ui
                .button("Eigenen Ansatz aus gemeinsamen Werten erstellen")
                .clicked()
        {
            z.je_fall.insert(wahl.clone(), z.lagerung.clone());
        }
    }
    let mut weg = None;
    for (name, w) in &mut z.je_fall {
        ui.push_id(name, |ui| {
            ui.collapsing(name, |ui| {
                lagerung(ui, w, t);
                if ui.button("Gemeinsamen Ansatz verwenden").clicked() {
                    weg = Some(name.clone());
                }
            });
        });
    }
    if let Some(name) = weg {
        z.je_fall.remove(&name);
    }
}
fn diagramm(ui: &mut Ui, v: &Verlauf) {
    let Some(ende) = v.minuten.last() else {
        return;
    };
    let (a, antwort) =
        ui.allocate_exact_size(vec2(ui.available_width().max(80.), 154.), Sense::hover());
    let rect = egui::Rect::from_min_max(a.min + vec2(33., 8.), a.max - vec2(6., 20.));
    let paint = ui.painter_at(a);
    let farbe = ui.visuals().text_color();
    let gas = egui::Color32::from_rgb(220, 120, 47);
    let stahl = ui.visuals().hyperlink_color;
    let x = |t: u32| rect.left() + rect.width() * t as f32 / v.dauer_s as f32;
    let y = |c: f64| rect.bottom() - rect.height() * (c / 1200.) as f32;
    let font = egui::FontId::proportional(11.);
    for grad in [0, 300, 600, 900, 1200] {
        let h = y(grad as f64);
        paint.line_segment(
            [pos2(rect.left(), h), pos2(rect.right(), h)],
            ui.visuals().widgets.noninteractive.bg_stroke,
        );
        paint.text(
            pos2(rect.left() - 4., h),
            egui::Align2::RIGHT_CENTER,
            grad.to_string(),
            font.clone(),
            farbe,
        );
    }
    if let Some(zeit) = v.erste_ueberschreitung_s {
        paint.rect_filled(
            egui::Rect::from_min_max(pos2(x(zeit), rect.top()), rect.max),
            0.,
            ui.visuals().error_fg_color.gamma_multiply(0.13),
        );
    }
    for w in v.minuten.windows(2) {
        let (p, q) = (w[0], w[1]);
        for (a, b, f) in [(p.gas_c, q.gas_c, gas), (p.stahl_c, q.stahl_c, stahl)] {
            paint.line_segment(
                [pos2(x(p.zeit_s), y(a)), pos2(x(q.zeit_s), y(b))],
                Stroke::new(1.7_f32, f),
            );
        }
    }
    paint.text(
        rect.left_bottom() + vec2(0., 3.),
        egui::Align2::LEFT_TOP,
        "0 min",
        font.clone(),
        farbe,
    );
    paint.text(
        rect.right_bottom() + vec2(0., 3.),
        egui::Align2::RIGHT_TOP,
        format!("{} min", v.dauer_s / 60),
        font,
        farbe,
    );
    let mut punkt = ende;
    if let Some(pos) = antwort.hover_pos() {
        let t = ((pos.x - rect.left()) / rect.width()).clamp(0., 1.);
        let sekunde = (v.dauer_s as f32 * t).round() as u32;
        punkt = v
            .minuten
            .iter()
            .min_by_key(|p| p.zeit_s.abs_diff(sekunde))
            .unwrap_or(ende);
        let h = x(punkt.zeit_s);
        paint.line_segment(
            [pos2(h, rect.top()), pos2(h, rect.bottom())],
            Stroke::new(1.0_f32, farbe),
        );
    }
    ui.horizontal_wrapped(|ui| {
        ui.label(zeit(punkt.zeit_s));
        ui.colored_label(gas, format!("Gas {:.1} °C", punkt.gas_c));
        ui.colored_label(stahl, format!("Stahl {:.1} °C", punkt.stahl_c));
        ui.label(format!(
            "Freie Dehnung {} mm/m",
            fmt(punkt.stoff.verlaengerung_mm_m)
        ));
    });
}
fn fallanzeige(ui: &mut Ui, f: &Nachweis) {
    let s = &f.schnitt;
    ui.label(format!("{} · {}", s.fall, f.methode));
    if !s.faktoren.is_empty() {
        ui.small(format!(
            "Führendes Q {} · {}",
            s.leitet.as_deref().unwrap_or("–"),
            s.faktoren
                .iter()
                .map(|(k, f)| format!("{} × {k}", fmt(*f)))
                .collect::<Vec<_>>()
                .join(" + ")
        ));
    }
    if let Some(g) = f.erste_grenze {
        ui.colored_label(
            ui.visuals().error_fg_color,
            format!(
                "Erstes verletztes Kriterium bei {} und {:.1} °C · {}",
                zeit(g.zeit_s),
                g.stahl_c,
                g.kriterium
            ),
        );
    }
    if let Some(grenze) = f.klasse4_grenze_c {
        ui.label(format!(
            "Klasse 4 · an jeder Stelle ist θa < {} °C erforderlich.",
            fmt(grenze)
        ));
        ui.small("Bruttospannungen sind hier nur Vergleichswerte. Ein Traglastverhältnis wird daraus nicht berechnet.");
    }
    for o in &f.offen {
        hinweis(ui, o);
    }
    let [n, vy, vz, t, my, mz] = s.massgebend.values.map(fmt);
    ui.label(format!(
        "Größte Vergleichsspannung bei x = {} m · {}",
        fmt(s.massgebend.x_m),
        match s.massgebend.side {
            "left" => "links",
            "right" => "rechts",
            "manuell" => "manuell",
            _ => "innen",
        }
    ));
    ui.small(format!(
        "N {n} · Vy {vy} · Vz {vz} kN · Mt {t} · My {my} · Mz {mz} kNm"
    ));
    ui.small(format!(
        "σv = {} MPa · obere Grenze {} MPa · τmax = {} MPa",
        fmt(s.sigma_v_mpa),
        fmt(s.obere_grenze_mpa),
        fmt(s.tau_max_mpa)
    ));
    if let Some(a) = f.massgebend {
        ui.strong(format!(
            "Maßgebend {} % · {} · {}",
            fmt(a.grenze.ausnutzung * 100.),
            a.grenze.kriterium,
            zeit(a.grenze.zeit_s)
        ));
        ui.label(format!(
            "Klasse {} · ky,θ = {} · kE,θ = {} · fyd,fi = {} MPa",
            if f.klasse == 0 {
                "ohne Druck".into()
            } else {
                f.klasse.to_string()
            },
            fmt(a.k_y),
            fmt(a.k_e),
            fmt(a.f_yd_mpa)
        ));
        ui.small(format!(
            "Nzug,Rd {} kN · Vy,Rd {} kN · Vz,Rd {} kN · My,Rd {} kNm · Mz,Rd {} kNm",
            fmt(a.n_zug_rd_kn),
            fmt(a.v_el_rd_kn[0]),
            fmt(a.v_el_rd_kn[1]),
            fmt(a.m_rd_knm[0]),
            fmt(a.m_rd_knm[1])
        ));
        if let Some(ncr) = f.ncr_kn {
            ui.small(format!(
                "Druckhülle {} kN · |My| {} kNm · |Mz| {} kNm",
                fmt(s.druck_kn),
                fmt(s.max_abs[4]),
                fmt(s.max_abs[5])
            ));
            for (i, n) in ["y", "z"].into_iter().enumerate() {
                ui.label(format!(
                    "Knicken {n} · Ncr {} kN · λθ {} · χ {} · Nb,Rd {} kN",
                    fmt(ncr[i]),
                    fmt(a.lambda_theta[i]),
                    fmt(a.chi[i]),
                    fmt(a.n_b_rd_kn[i].unwrap_or_default())
                ));
            }
            ui.label(format!(
                "Interaktion 4.21 · in der Ebene {} · aus der Ebene {}",
                fmt(a.interaktion[0]),
                fmt(a.interaktion[1])
            ));
            ui.small(format!(
                "ky {} · kz {} · kLT {}",
                fmt(a.k[0]),
                fmt(a.k[1]),
                fmt(a.k[2])
            ));
        }
        if let (Some(mcr), Some(mb)) = (f.mcr_knm, a.m_b_rd_knm) {
            ui.label(format!(
                "Kippen · Mcr {} kNm · λLT,θ {} · χLT {} · Mb,Rd {} kNm",
                fmt(mcr),
                fmt(a.lambda_theta[2]),
                fmt(a.chi[2]),
                fmt(mb)
            ));
        }
        if let Some(ende) = f.ende {
            ui.small(format!(
                "Letzter auswertbarer Zeitpunkt {} · Ausnutzung {} %",
                zeit(ende.grenze.zeit_s),
                fmt(100. * ende.grenze.ausnutzung)
            ));
        }
    }
}
fn ergebnis(ui: &mut Ui, e: &Ergebnis, index: usize, wahl: &mut String) {
    ui.strong(e.bewertung);
    for o in &e.offen {
        hinweis(ui, o);
    }
    for (i, z) in e.ereignisse.iter().enumerate() {
        let first = z
            .faelle
            .iter()
            .filter_map(|f| f.erste_grenze)
            .min_by_key(|g| g.zeit_s);
        let offene = z.offen.len() + z.faelle.iter().map(|f| f.offen.len()).sum::<usize>();
        ui.small(format!(
            "{} · {} Kombinationen · {} offene Punkte · {}",
            z.ad,
            z.faelle.len(),
            offene,
            first.map_or_else(
                || "keine Verletzung im auswertbaren Zeitraum".into(),
                |g| format!("erstes verletztes Kriterium nach {}", zeit(g.zeit_s))
            )
        ));
        if i != index {
            continue;
        }
        for o in &z.offen {
            hinweis(ui, o);
        }
        let v = &z.temperatur;
        ui.label(format!(
            "Profilfaktor {} m⁻¹ · beheizter Umfang {} mm · ksh {}",
            fmt(v.faktor_m_inv),
            fmt(v.umfang_mm),
            v.k_sh.map_or_else(|| "–".into(), fmt)
        ));
        diagramm(ui, v);
        if let Some([min, max]) = v.spanne_k_min {
            ui.small(format!(
                "Erwärmung {} bis {} K/min · gleitende Minute",
                fmt(min),
                fmt(max)
            ));
        }
        ui.collapsing("Temperaturverlauf je Minute", |ui| {
            for p in &v.minuten {
                ui.small(format!(
                    "{} · Gas {:.1} °C · Stahl {:.1} °C · ky {} · kE {} · c {} J/(kg K)",
                    zeit(p.zeit_s),
                    p.gas_c,
                    p.stahl_c,
                    fmt(p.stoff.k_y),
                    fmt(p.stoff.k_e),
                    fmt(p.stoff.c_j_kgk)
                ));
            }
        });
        ui.separator();
        if !z.faelle.iter().any(|f| f.schnitt.fall == *wahl) {
            if let Some(f) = z.faelle.iter().max_by(|a, b| {
                let grad = |f: &Nachweis| {
                    f.massgebend.map_or_else(
                        || if f.erste_grenze.is_some() { 1. } else { 0. },
                        |a| a.grenze.ausnutzung,
                    )
                };
                grad(a).total_cmp(&grad(b))
            }) {
                *wahl = f.schnitt.fall.clone();
            }
        }
        ComboBox::from_id_salt("brandteilfall")
            .selected_text(wahl.as_str())
            .show_ui(ui, |ui| {
                for f in &z.faelle {
                    let name = &f.schnitt.fall;
                    ui.selectable_value(
                        wahl,
                        name.clone(),
                        format!(
                            "{} · {}{}",
                            name,
                            f.massgebend.map_or_else(
                                || "Temperatur".into(),
                                |a| format!("{} %", fmt(100. * a.grenze.ausnutzung))
                            ),
                            if f.offen.is_empty() { "" } else { " · offen" }
                        ),
                    );
                }
            });
        if let Some(f) = z.faelle.iter().find(|f| f.schnitt.fall == *wahl) {
            fallanzeige(ui, f);
        }
    }
}

#[derive(Default)]
pub struct Sicht {
    auswahl: String,
    letzte_wahl: String,
    vorlage: String,
    reiter: usize,
    ereignis: usize,
    fall: String,
    filter: String,
    cache: Option<(String, R<Ergebnis>)>,
}
impl Sicht {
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
        ui.heading("Stahl im Brandfall");
        ui.label("EC3 · Generation 1 · Erwärmung, Querschnitt und Stabilität");
        ui.small("Stabverfahren für Innenbrände. Zwangskräfte müssen mit dem Tragwerksmodell oder separat ermittelt werden. Keine Freigabe.");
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
        for id in liste.keys().filter(|k| !ids.contains(&k.as_str())) {
            if ui
                .button(format!("{id} · verwaiste Brandbemessung entfernen"))
                .clicked()
            {
                weg = Some(id.clone());
            }
        }
        if let Some(id) = weg {
            liste.remove(&id);
            self.cache = None;
        }
        if ids.is_empty() {
            ui.label("Unter Bauteile zuerst einer tragenden Stabachse ein Stahlprofil zuordnen.");
            return;
        }
        let alt = self.auswahl.clone();
        let aktuell = wahl.unwrap_or("");
        if aktuell != self.letzte_wahl && ids.contains(&aktuell) {
            self.auswahl = aktuell.into();
        }
        self.letzte_wahl = aktuell.into();
        if !ids.contains(&self.auswahl.as_str()) {
            self.auswahl = ids[0].into();
        }
        let offen = ids
            .iter()
            .copied()
            .filter(|k| !liste.contains_key(*k))
            .collect::<Vec<_>>();
        ui.small(format!(
            "{} Stahlprofile · {} ohne Brandbemessung",
            ids.len(),
            offen.len()
        ));
        if let Some(id) = offen.first() {
            if ui
                .button(format!("Nächsten offenen Stab wählen · {id}"))
                .clicked()
            {
                self.auswahl = (*id).into();
            }
        }
        ComboBox::from_id_salt("stahlbrand-stab")
            .selected_text(&self.auswahl)
            .show_ui(ui, |ui| {
                for id in ids {
                    ui.selectable_value(&mut self.auswahl, id.into(), id);
                }
            });
        if alt != self.auswahl {
            self.filter.clear();
            self.fall.clear();
            self.reiter = 0;
            self.ereignis = 0;
            self.cache = None;
        }
        let id = self.auswahl.clone();
        let Some(t) = s.teile.iter().find(|t| t.id == id) else {
            return;
        };
        if liste.contains_key(&id)
            && ui
                .button("Brandbemessung für diesen Stab entfernen")
                .clicked()
        {
            liste.remove(&id);
            self.cache = None;
            self.reiter = 0;
            return;
        }
        if !liste.contains_key(&id) {
            let mut start = None;
            if ui.button("Brandbemessung anlegen").clicked() {
                let mut v = Eingabe {
                    stahl: t.material.clone(),
                    ..Default::default()
                };
                if let Some(b) = &s.norm {
                    if matches!(b.country.as_str(), "DE" | "AT") {
                        v.land_setzen(&b.country);
                        v.region = b.region.clone();
                    }
                }
                v.szenarien.push(Szenario::default());
                start = Some(v);
            }
            if !liste.is_empty() {
                if !liste.contains_key(&self.vorlage) {
                    self.vorlage = liste.keys().next().cloned().unwrap_or_default();
                }
                ComboBox::from_id_salt("stahlbrand-vorlage")
                    .selected_text(&self.vorlage)
                    .show_ui(ui, |ui| {
                        for key in liste.keys() {
                            ui.selectable_value(&mut self.vorlage, key.clone(), key);
                        }
                    });
                if ui.button("Grundlagen und Brandszenarien übernehmen").on_hover_text("Kopiert die Exposition. Material, Lagerung, manuelle Schnittgrößen und Bestätigungen werden neu eingegeben.").clicked(){
                    if let Some(v)=liste.get(&self.vorlage){
                        let mut kopie=Eingabe{land:v.land.clone(),region:v.region.clone(),norm:v.norm.clone(),geltung:v.geltung.clone(),parameter_beleg:v.parameter_beleg.clone(),begleit_beleg:v.begleit_beleg.clone(),gamma_mech:v.gamma_mech,gamma_therm:v.gamma_therm,theta4_c:v.theta4_c,stahl:t.material.clone(),..Default::default()};
                        for z in &v.szenarien {
                            let mut w=z.waerme.clone();
                            w.temperaturmodell=false;w.innenbrand=false;w.maximum_belegt.clear();w.schutz.geprueft=false;
                            kopie.szenarien.push(Szenario{waerme:w,kombination:Kombination{ad:z.kombination.ad.clone(),manuell:z.kombination.manuell,..Default::default()},..Default::default()});
                        }
                        start=Some(kopie);
                    }
                }
            }
            let Some(v) = start else {
                return;
            };
            liste.insert(id.clone(), v);
        }
        let v = liste.get_mut(&id).unwrap();
        ui.horizontal_wrapped(|ui| {
            for (i, n) in [
                "Grundlagen",
                "Brandfall",
                "Erwärmung",
                "Stabilität",
                "Auswertung",
            ]
            .iter()
            .enumerate()
            {
                ui.selectable_value(&mut self.reiter, i, *n);
            }
        });
        ui.separator();
        if self.reiter == 0 {
            ui.push_id(&id, |ui| grundlagen(ui, v, t));
        } else {
            let vorher = self.ereignis;
            ui.horizontal_wrapped(|ui| {
                for (i, z) in v.szenarien.iter().enumerate() {
                    ui.selectable_value(
                        &mut self.ereignis,
                        i,
                        format!(
                            "{} · {}",
                            i + 1,
                            if z.kombination.ad.is_empty() {
                                "Brand wählen"
                            } else {
                                &z.kombination.ad
                            }
                        ),
                    );
                }
                if v.szenarien.len() < 16 && ui.button("+ Brandfall").clicked() {
                    self.ereignis = v.szenarien.len();
                    v.szenarien.push(Szenario::default());
                    self.reiter = 1;
                }
                if v.szenarien.len() > 1
                    && self.ereignis < v.szenarien.len()
                    && ui.button("Gewählten Brandfall entfernen").clicked()
                {
                    v.szenarien.remove(self.ereignis);
                    self.ereignis = 0;
                    self.reiter = 1;
                }
            });
            if self.ereignis >= v.szenarien.len() {
                self.ereignis = 0;
            }
            if vorher != self.ereignis {
                self.filter.clear();
                self.fall.clear();
            }
            let de = v.land == "DE";
            let fy = v.fy_mpa;
            let netz = fem.map(|(m, _)| m);
            if let Some(z) = v.szenarien.get_mut(self.ereignis) {
                ui.push_id((&id, self.ereignis), |ui| match self.reiter {
                    1 => kombination(ui, &mut z.kombination, s, de, netz),
                    2 => waerme(ui, z, de, t, fy),
                    3 => stabilitaet(ui, z, t, netz, &mut self.fall),
                    _ => {}
                });
            }
        }
        ui.separator();
        let key = v.schluessel(run, &id);
        if key != v.bestaetigt {
            self.cache = None;
            if let Err(e) = v.modell(s, t) {
                hinweis(ui, e);
                return;
            }
            if ui
                .button("Eingaben aller Brandfälle für diesen Modellstand bestätigen")
                .clicked()
            {
                v.bestaetigt = key.clone();
                self.reiter = 4;
            } else {
                return;
            }
        }
        if self.reiter != 4 {
            if ui.button("Zur Auswertung").clicked() {
                self.reiter = 4;
            }
            return;
        }
        if v.szenarien.iter().any(|z| !z.kombination.manuell) && fem.is_none() {
            hinweis(
                ui,
                "Das Gesamtmodell mit klassifizierten Brandkombinationen berechnen.",
            );
            return;
        }
        if self.cache.as_ref().is_none_or(|(k, _)| k != &key) {
            self.cache = Some((key, rechnen(v, t, run, s, fem)));
        }
        match &self.cache.as_ref().unwrap().1 {
            Ok(e) => ergebnis(ui, e, self.ereignis, &mut self.filter),
            Err(e) => hinweis(ui, e),
        }
        ui.small("Der Bericht enthält die Eingangsdaten, Temperaturverläufe, Rechenwerte und offenen Punkte. Es erfolgt keine Freigabe.");
    }
}
