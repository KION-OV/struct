use super::*;
use eframe::egui::*;
#[derive(Default)]
pub struct Sicht {
    index: usize,
    fall: usize,
    station: usize,
    vorschau: Option<(String, Value)>,
}
fn text(ui: &mut Ui, label: &str, x: &mut String) {
    ui.label(label);
    ui.add(TextEdit::singleline(x).desired_width(ui.available_width()));
}
fn zahl(ui: &mut Ui, label: &str, x: &mut f64) {
    ui.horizontal_wrapped(|ui| {
        ui.label(label);
        ui.add(DragValue::new(x).speed(0.01).max_decimals(12));
    });
}
fn optional(ui: &mut Ui, label: &str, x: &mut Option<f64>) {
    let mut aktiv = x.is_some();
    if ui.checkbox(&mut aktiv, label).changed() {
        *x = aktiv.then_some(0.)
    }
    if let Some(v) = x {
        zahl(ui, "Wert", v)
    }
}

fn paar(ui: &mut Ui, a: &mut [f64; 2], namen: [&str; 2]) {
    for (x, n) in a.iter_mut().zip(namen) {
        zahl(ui, n, x)
    }
}
fn regeln(ui: &mut Ui, r: &mut Regeln) {
    ComboBox::from_label("Grenze für mittlere Spannstahlspannung")
        .selected_text(&r.spannfall)
        .show_ui(ui, |ui| {
            for k in ["SLS_CHAR", "SLS_FREQ", "SLS_QP"] {
                ui.selectable_value(&mut r.spannfall, k.into(), k);
            }
        });
    paar(ui, &mut r.press, ["Presse · k1 fpk", "Presse · k2 fp0,1k"]);
    paar(
        ui,
        &mut r.sofort,
        ["Nach Verankern · k7 fpk", "Nach Verankern · k8 fp0,1k"],
    );
    paar(ui, &mut r.streu, ["r inf", "r sup"]);
    paar(
        ui,
        &mut r.druck,
        ["Betondruck charakteristisch / fck", "Kriechgrenze / fck"],
    );
    for (n, x) in [
        ("Spannstahl im gewählten GZG / fpk", &mut r.spann),
        ("Betonstahl / fyk", &mut r.passiv),
        ("Dekompressionsbereich mm", &mut r.deko),
        ("γc", &mut r.gc),
        ("γs", &mut r.gs),
        ("αcc", &mut r.acc),
    ] {
        zahl(ui, n, x)
    }
}
fn profil(ui: &mut Ui, t: &Träger, g: Geo) {
    let (r, _) = ui.allocate_exact_size(vec2(ui.available_width(), 138.), Sense::hover());
    if g.h <= 0. || g.b <= 0. || g.l <= 0. {
        return;
    }
    let p = ui.painter_at(r);
    let c = ui.visuals().text_color();
    let a = r.left() + 8.;
    let b = r.right() - 100.;
    let y = r.top() + 15.;
    let line = |x1, y1, x2, y2| {
        p.line_segment([pos2(x1, y1), pos2(x2, y2)], Stroke::new(1_f32, c));
    };
    for yy in [y, y + 96.] {
        line(a, yy, b, yy);
        line(b + 12., yy, b + 96., yy)
    }
    for x in [a, b, b + 12., b + 96.] {
        line(x, y, x, y + 96.)
    }
    let farbe = Color32::from_rgb(210, 133, 30);
    let punkt = |i: usize| {
        let u = i as f64 / 80.;
        let d = t.form(g, u * g.l).0;
        pos2(a + (b - a) * u as f32, y + 96. * (d / g.h) as f32)
    };
    for i in 0..80 {
        p.line_segment([punkt(i), punkt(i + 1)], Stroke::new(2_f32, farbe));
    }
    for q in &t.gruppen {
        for x in if q.paar {
            vec![q.seite, -q.seite]
        } else {
            vec![0.]
        } {
            p.circle_stroke(
                pos2(b + 54. + 84. * (x / g.b) as f32, punkt(40).y),
                (42. * (t.rohr / g.b) as f32).clamp(1., 45.),
                Stroke::new(2_f32, farbe),
            );
        }
    }
    p.text(
        pos2(a, y + 99.),
        Align2::LEFT_TOP,
        format!("A → B · {:.2} m · überhöht", g.l),
        FontId::proportional(11.),
        c,
    );
    p.text(
        pos2(b + 12., y + 99.),
        Align2::LEFT_TOP,
        "Feldmitte",
        FontId::proportional(11.),
        c,
    );
}
fn edit(ui: &mut Ui, t: &mut Träger, s: &System, m: Option<&Netz>) {
    ComboBox::from_label("Stab")
        .selected_text(&t.id)
        .show_ui(ui, |ui| {
            for a in s
                .teile
                .iter()
                .filter(|v| !v.flaeche && v.rolle == Rolle::Tragend)
            {
                ui.selectable_value(&mut t.id, a.id.clone(), &a.id);
            }
        });
    if let Some(k) = s.teile.iter().find(|k| k.id == t.id) {
        if let Some([a, b]) = k.punkte {
            ui.label(format!(
                "{} · {:.0} × {:.0} mm",
                k.material,
                k.b * 1000.,
                k.h * 1000.
            ));
            profil(
                ui,
                t,
                Geo {
                    l: norm(minus(b, a)),
                    b: k.b * 1000.,
                    h: k.h * 1000.,
                },
            );
        }
    }
    ComboBox::from_label("Übertragung G")
        .selected_text(&t.uebergabe)
        .show_ui(ui, |ui| {
            for p in s.lasten.iter().filter(|p| p.id == t.id && p.eigengewicht) {
                ui.selectable_value(&mut t.uebergabe, p.fall.clone(), &p.fall);
            }
        });
    ComboBox::from_label("Verlustbezug GZG")
        .selected_text(&t.dauer)
        .show_ui(ui, |ui| {
            if let Some(m) = m {
                for d in m.design.iter().filter(|d| d.kind == "SLS_QP") {
                    ui.selectable_value(
                        &mut t.dauer,
                        d.case.clone(),
                        format!("{} · {:?}", d.case, d.factors),
                    );
                }
            }
        });
    text(
        ui,
        "Bauzustände, Lastabgrenzung und Verbundzeitpunkt",
        &mut t.lastbeleg,
    );
    ui.checkbox(
        &mut t.frei,
        "Keine Vorspannkräfte oder Ersatzlasten im FEM-Lauf",
    );
    ui.collapsing("Beton und passive Bewehrung", |ui| {
        text(
            ui,
            "Betonprüfung, Alter, Material und Ankerfestigkeit",
            &mut t.beton,
        );
        for (n, x) in [
            ("fck MPa", &mut t.fck),
            (
                "Grenze Randzug bei Übertragung und Verlustbezug MPa",
                &mut t.fct,
            ),
            ("Ecm MPa", &mut t.ec),
            ("Ecm(t0) MPa", &mut t.ec0),
            ("fck(t0) MPa", &mut t.fc0),
            ("fcm(t0) MPa", &mut t.fcm0),
            ("Zulassung · min fcm(t0) MPa", &mut t.minimum),
            ("fyk MPa", &mut t.fyk),
        ] {
            zahl(ui, n, x)
        }
        paar(ui, &mut t.stahl, ["As oben mm²", "As unten mm²"]);
        paar(ui, &mut t.abstand, ["Achse ab OK mm", "Achse ab UK mm"]);
    });
    ui.collapsing("Zulassung, Anker und interne Litzen · Klasse 2", |ui| {
        text(
            ui,
            "Zulassung · System, Ausgabe, Abschnitte und Spannstahlzeugnis",
            &mut t.zulassung,
        );
        for (n, x) in [
            ("fpk MPa", &mut t.fpk),
            ("fp0,1k MPa", &mut t.fp01),
            ("Ep MPa", &mut t.ep),
            ("Ap je Kabel mm²", &mut t.ap),
            ("Hüllrohr außen mm", &mut t.rohr),
            ("Mindestrand Rohr mm", &mut t.rand),
            ("Lichter Abstand mm", &mut t.licht),
            ("Mindestradius m", &mut t.radius),
            ("Zulässige Spannkraft je Anker kN", &mut t.anker),
            ("Ankerachsabstand min mm", &mut t.achse),
            ("Ankerrand ab Achse min mm", &mut t.anker_rand),
            ("μ", &mut t.mu),
        ] {
            zahl(ui, n, x)
        }
        optional(ui, "Welligkeit k rad/m", &mut t.k);
    });
    ui.collapsing("Zeitabhängige Verluste und Exposition", |ui| {
        text(
            ui,
            "Kriechen, Schwinden, Relaxationszeugnis und Bezugszeit",
            &mut t.verlust,
        );
        text(
            ui,
            "Exposition und Dekompressionsanforderungen",
            &mut t.exposition,
        );
        for (n, x) in [
            ("φ", &mut t.phi),
            ("Schwindbetrag µm/m", &mut t.schwinden),
            ("Stunden ab Spannen bei 20 °C", &mut t.stunden),
            ("ρ1000 in %", &mut t.rho),
        ] {
            zahl(ui, n, x)
        }
    });
    ui.strong("Gemeinsames Kabelprofil · Achstiefe ab OK");
    for (x, n) in t.profil.iter_mut().zip(["A mm", "Mitte mm", "B mm"]) {
        zahl(ui, n, x)
    }
    ui.label("Spannfolge von oben nach unten. Paare gleichzeitig symmetrisch spannen.");
    let mut pos = None;
    let mut i = 0;
    t.gruppen.retain_mut(|a| {
        let j = i;
        i += 1;
        ui.push_id(j, |ui| {
            text(ui, &format!("Schritt {}", j + 1), &mut a.name);
            ui.checkbox(&mut a.von_b, "Von B spannen");
            ui.checkbox(&mut a.paar, "Symmetrisches Paar");
            zahl(ui, "Seitlicher Achsabstand zur Mitte mm", &mut a.seite);
            zahl(ui, "Pressenkraft pro Kabel kN", &mut a.kraft);
            optional(ui, "Schlupf am Spannende mm", &mut a.schlupf);
            if j > 0 && ui.button("Früher spannen").clicked() {
                pos = Some(j)
            }
            !ui.button("Schritt entfernen").clicked()
        })
        .inner
    });
    if let Some(j) = pos.filter(|&j| j < t.gruppen.len()) {
        t.gruppen.swap(j, j - 1)
    }
    if ui.button("+ Spannschritt").clicked() {
        t.gruppen.push(Default::default())
    }
}
impl Sicht {
    fn ergebnis(ui: &mut Ui, x: &Value, fall: &mut usize, station: &mut usize) {
        if let Some(b) = x["blocked"].as_str() {
            ui.colored_label(ui.visuals().error_fg_color, b);
            return;
        }
        ui.strong(format!(
            "η max {:.3} · {}",
            x["maxRatio"].as_f64().unwrap_or_default(),
            x["governing"]
        ));
        if x["exceeded"] == true {
            ui.colored_label(
                ui.visuals().error_fg_color,
                format!(
                    "Grenze überschritten · Dekompression verletzt {} · Festigkeit ausreichend {}",
                    x["decompressionViolation"], x["transferStrengthMet"]
                ),
            );
        }
        for a in x["open"].as_array().into_iter().flatten() {
            ui.label(a.as_str().unwrap_or_default());
        }
        let rows = x["stations"].as_array().unwrap();
        let cases = x["cases"].as_array().unwrap();
        let top = rows
            .iter()
            .filter_map(|a| a["calculation"]["P0KN"].as_f64())
            .fold(1., f64::max);
        let (r, _) = ui.allocate_exact_size(vec2(ui.available_width(), 112.), Sense::hover());
        let p = ui.painter_at(r);
        let max = x["lengthM"].as_f64().unwrap();
        for (key, col) in [
            ("P0KN", Color32::LIGHT_BLUE),
            ("PmtKN", Color32::from_rgb(208, 136, 35)),
        ] {
            let pt = |v: &Value| {
                pos2(
                    r.left() + r.width() * (v["xM"].as_f64().unwrap() / max) as f32,
                    r.bottom() - 105. * (v[key].as_f64().unwrap() / top) as f32,
                )
            };
            for a in rows.windows(2) {
                p.line_segment(
                    [pt(&a[0]["calculation"]), pt(&a[1]["calculation"])],
                    Stroke::new(2_f32, col),
                );
            }
        }
        ui.label(format!("0 bis {top:.1} kN · Blau P₀ · Orange P(t) · ab A"));
        *fall = (*fall).min(cases.len() - 1);
        *station = (*station).min(rows.len() - 1);
        ComboBox::from_label("Fall")
            .selected_text(cases[*fall]["combination"]["case"].as_str().unwrap())
            .show_ui(ui, |ui| {
                for (i, c) in cases.iter().enumerate() {
                    ui.selectable_value(fall, i, c["combination"]["case"].as_str().unwrap());
                }
            });
        ui.add(Slider::new(station, 0..=rows.len() - 1).text("Station"));
        let a = &rows[*station]["calculation"];
        ui.label(format!(
            "x {:.3} m · P₀ {:.2} kN · P(t) {:.2} kN",
            a["xM"].as_f64().unwrap(),
            a["P0KN"].as_f64().unwrap(),
            a["PmtKN"].as_f64().unwrap()
        ));
        for (label, v) in [
            ("Anker", &x["anchorage"]),
            ("Verluste", &rows[*station]),
            ("Kombination", &cases[*fall]["combination"]),
            ("Schnitt und Nachweise", &cases[*fall]["rows"][*station]),
        ] {
            ui.collapsing(label, |ui| {
                ui.monospace(serde_json::to_string_pretty(v).unwrap());
            });
        }
    }
    pub fn zeigen(
        &mut self,
        ui: &mut Ui,
        s: &System,
        v: &mut Option<Eingabe>,
        run: &str,
        fem: Option<(&Netz, &Lauf)>,
    ) {
        ui.heading("Spannbeton · nachträglicher Verbund");
        ui.label("Einfeldträger · keine Vorspannung im globalen Lastansatz · keine Freigabe");
        let Some(n) = &s.norm else {
            ui.label("Zuerst nationale Einwirkungen festlegen.");
            return;
        };
        if n.probe {
            ui.strong("Synthetische Prüfannahmen");
        }
        if v.is_none() && ui.button("Spannbeton anlegen").clicked() {
            *v = Some(Eingabe::default())
        }
        let Some(e) = v else { return };
        ui.label(format!("{} · {} · {}", e.land, e.region, e.norm));
        if ui
            .button("Land und Ausgabe aus Normkontext übernehmen")
            .clicked()
        {
            e.land = n.country.clone();
            e.region = n.region.clone();
            e.norm = if e.land == "DE" { DE } else { AT }.into();
            e.regeln = if e.land == "DE" {
                Regeln::de()
            } else {
                Regeln::default()
            };
            e.quelle.clear();
            e.geltung.clear();
        }
        text(ui, "Geltung · Landesrecht, Stichtag", &mut e.geltung);
        text(
            ui,
            "Belege für Grenzwerte und Faktoren mit Ausgabe und Abschnitt",
            &mut e.quelle,
        );
        ui.collapsing("Nationale Werte", |ui| {
            ui.add_enabled_ui(e.land == "AT", |ui| regeln(ui, &mut e.regeln));
        });
        if ui.button("+ Träger").clicked() {
            self.index = e.traeger.len();
            e.traeger.push(Default::default())
        }
        if e.traeger.is_empty() {
            return;
        }
        self.index = self.index.min(e.traeger.len() - 1);
        ui.horizontal_wrapped(|ui| {
            for (i, t) in e.traeger.iter().enumerate() {
                ui.selectable_value(&mut self.index, i, format!("{} · {}", i + 1, t.id));
            }
        });
        if ui.button("Trägernachweis entfernen").clicked() {
            e.traeger.remove(self.index);
            return;
        }
        edit(ui, &mut e.traeger[self.index], s, fem.map(|f| f.0));
        let Some((m, l)) = fem else {
            ui.label("Gesamtlauf laden");
            return;
        };
        let t = &e.traeger[self.index];
        let key = t.key(e, run);
        ui.label(if key == t.stand {
            "Eingabestand bestätigt"
        } else {
            "Eingabe offen oder geändert"
        });
        if ui.button("Vorschau rechnen").clicked() {
            self.vorschau = Some((
                key.clone(),
                t.rechnen(e, s, run, m, l)
                    .unwrap_or_else(|x| json!({"blocked":x})),
            ))
        }
        if let Some((_, x)) = self.vorschau.as_ref().filter(|(k, _)| *k == key) {
            Self::ergebnis(ui, x, &mut self.fall, &mut self.station);
            if x["blocked"].is_null()
                && ui
                    .button("Eingabestand bestätigen · keine Freigabe")
                    .clicked()
            {
                e.traeger[self.index].stand = key
            }
        }
    }
}
