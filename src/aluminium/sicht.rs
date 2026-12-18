use super::*;
use eframe::egui::*;
#[derive(Default)]
pub struct Sicht {
    wahl: usize,
    fall: usize,
    weg: Option<String>,
}
fn text(ui: &mut Ui, name: &str, v: &mut String) {
    ui.label(name);
    ui.add(TextEdit::singleline(v).desired_width(ui.available_width()));
}
fn zahlen(ui: &mut Ui, data: &mut [(&str, &mut f64)]) {
    ui.horizontal_wrapped(|ui| {
        for (k, x) in data {
            ui.label(*k);
            ui.add(DragValue::new(*x).speed(0.01).max_decimals(7));
        }
    });
}
fn opt(ui: &mut Ui, label: &str, x: &mut Option<f64>) {
    ui.horizontal_wrapped(|ui| {
        let mut aktiv = x.is_some();
        if ui.checkbox(&mut aktiv, label).changed() {
            *x = aktiv.then_some(0.)
        }
        if let Some(v) = x {
            ui.add(DragValue::new(v).speed(0.01).max_decimals(6));
        }
    });
}

fn bild(ui: &mut Ui, p: &Profil, t: &Stab) {
    let (r, _) = ui.allocate_exact_size(vec2(ui.available_width(), 165.), Sense::hover());
    let g = ui.painter_at(r);
    let c = r.center() - vec2(0., 22.);
    let scale = 106. / p.b.max(p.h) as f32;
    let (w, h, d, f) = (
        scale * p.b as f32,
        scale * p.h as f32,
        scale * p.t as f32,
        scale * p.tf as f32,
    );
    let fg = ui.visuals().strong_text_color();
    let blau = ui.visuals().hyperlink_color;
    let bg = ui.visuals().panel_fill;
    let rect = |x, y, l, b, col| {
        g.rect_filled(Rect::from_center_size(c + vec2(x, y), vec2(l, b)), 0., col);
    };
    match p.art {
        "CHS" => {
            g.circle_filled(c, w / 2., blau);
            g.circle_filled(c, w / 2. - d, bg);
        }
        "I" => {
            for a in [-1., 1.] {
                rect(0., a * (h - f) / 2., w, f, blau)
            }
            rect(0., 0., d, h, blau)
        }
        _ => {
            rect(0., 0., w, h, blau);
            if p.art == "RHS" {
                rect(0., 0., w - 2. * d, h - 2. * d, bg)
            }
        }
    }
    g.text(
        c + vec2(w / 2. + 5., 0.),
        Align2::LEFT_CENTER,
        format!("{:.1}", p.h),
        FontId::default(),
        fg,
    );
    g.text(
        c + vec2(0., h / 2. + 1.),
        Align2::CENTER_TOP,
        format!("{:.1} mm", p.b),
        FontId::default(),
        fg,
    );
    let a = pos2(r.left() + 6., r.bottom() - 17.);
    let x = |s: f64| a + vec2((r.width() - 12.) * (s / p.l) as f32, 0.);
    g.line_segment([a, x(p.l)], Stroke::new(5_f32, blau));
    if let Ok(z) = t.zonen(p) {
        for q in z {
            g.line_segment(
                [x(q.von), x(q.bis)],
                Stroke::new(8_f32, ui.visuals().warn_fg_color),
            );
        }
    }
    ui.label(format!(
        "A → B  {:.3} m · WEZ farbig bei vollständiger Nahteingabe. Skizze ohne Radien.",
        p.l
    ));
    ui.label(format!(
        "{} · A {:.1} mm² · Iy {:.1} / Iz {:.1} / J {:.1} cm⁴",
        p.art,
        p.a,
        p.iy / 1e4,
        p.iz / 1e4,
        p.j / 1e4
    ));
}
fn bearbeiten(ui: &mut Ui, t: &mut Stab, s: &System) {
    ComboBox::from_id_salt("ec9-id")
        .selected_text(if t.id.is_empty() {
            "Stab wählen"
        } else {
            &t.id
        })
        .show_ui(ui, |ui| {
            for k in s
                .teile
                .iter()
                .filter(|v| !v.flaeche && v.rolle == Rolle::Tragend)
            {
                if ui
                    .selectable_value(
                        &mut t.id,
                        k.id.clone(),
                        format!("{} · {}", k.id, k.material),
                    )
                    .changed()
                {
                    t.details = false;
                    t.stabil = false;
                    t.national = false;
                }
            }
        });
    ui.label("Geometrie am Modellstab bearbeiten. Freies Profil, E 70 und G 27 GPa. Profilform bezeichnet nur die Geometrie.");
    let profil = s.teile.iter().find(|k| k.id == t.id).and_then(|k| {
        ui.label(format!(
            "{} · E {} GPa · G {:?} GPa",
            k.material, k.e_gpa, k.g_gpa
        ));
        Profil::lesen(k).ok()
    });
    if let Some(p) = &profil {
        bild(ui, p, t)
    }
    ui.strong("Werkstoff · MPa");
    let w = &mut t.werkstoff;
    ComboBox::from_id_salt("material")
        .selected_text(if w.katalog.is_empty() {
            "Projektwerte"
        } else {
            &w.katalog
        })
        .show_ui(ui, |ui| {
            if ui.button("Als Projektwerte bearbeiten").clicked() {
                w.katalog.clear();
                t.national = false;
            }
            for a in katalog() {
                if ui.button(&a.katalog).clicked() {
                    *w = a;
                    t.national = false;
                }
            }
        });
    ui.add_enabled_ui(w.katalog.is_empty(), |ui| {
        text(ui, "EN AW-Nummer ohne Präfix", &mut w.aw);
        text(ui, "Zustand", &mut w.zustand);
        text(ui, "Produktform und Dickenbereich", &mut w.produkt);
        ui.horizontal_wrapped(|ui| {
            ui.label("Knickklasse");
            for k in ["A", "B"] {
                ui.selectable_value(&mut w.klasse, k.into(), k);
            }
        });
        zahlen(
            ui,
            &mut [
                ("bis mm", &mut w.bis),
                ("f₀", &mut w.f0),
                ("fu", &mut w.fu),
                ("f₀ WEZ MIG", &mut w.f0w),
                ("fu WEZ MIG", &mut w.fuw),
            ],
        );
    });
    text(
        ui,
        "Zeugnis, Produktnorm und Tabellenzeile für alle Dicken",
        &mut t.zeugnis,
    );
    if let Some(p) = &profil {
        if let Err(x) = w.pruefen(p) {
            ui.label(x);
        } else {
            let k = p.klasse(w, !t.naehte.is_empty());
            ui.label(format!(
                "Druckhülle · Klasse {} · ε {:.3} · ρ {:.3}",
                k.nummer, k.eps, k.rho
            ));
            for v in k.teile {
                ui.label(format!(
                    "{} · β/ε {:.3} · Klasse {}",
                    v["part"],
                    v["betaOverEpsilon"].as_f64().unwrap_or_default(),
                    v["class"]
                ));
            }
        }
    }
    ui.strong("Schweißnähte und Wärmeeinfluss");
    if ui.button("+ Schweißnaht").clicked() {
        t.naehte.push(Naht::default());
        t.details = false
    }
    if !t.naehte.is_empty() {
        text(ui, "Schweißanweisung und Härtebeleg", &mut t.schweissbeleg);
        opt(ui, "Tage über 10 °C nach Schweißen", &mut t.auslagerung);
        ui.checkbox(&mut t.temperatur_ok, "Temperatur und Auslagerung belegt");
        let mut j = 0;
        t.naehte.retain_mut(|a| {
            j += 1;
            ui.push_id(j, |ui| {
                ui.horizontal_wrapped(|ui| {
                    ui.label(format!("Naht {j}"));
                    ui.selectable_value(&mut a.wig, false, "MIG");
                    ui.selectable_value(&mut a.wig, true, "WIG");
                    ui.checkbox(&mut a.laengs, "Längs über ganze Länge");
                });
                if !a.laengs {
                    zahlen(ui, &mut [("Station ab A in m", &mut a.x)])
                }
                zahlen(ui, &mut [("Partnerdicke mm", &mut a.partner)]);
                opt(ui, "Zwischenlagen / Start °C", &mut a.zwischen);
                text(ui, "Nahtplan und Detailnachweis", &mut a.beleg);
                !ui.small_button("Naht entfernen").clicked()
            })
            .inner
        });
        if let Some(p) = &profil {
            match t.zonen(p) {
                Err(x) => {
                    ui.label(x);
                }
                Ok(z) => {
                    for q in z {
                        ui.label(format!(
                            "#{} · bWEZ {:.1} mm · {:.3} bis {:.3} m · ρ₀ {:.3} · ρu {:.3}",
                            q.index + 1,
                            q.breite,
                            q.von,
                            q.bis,
                            q.r0,
                            q.ru
                        ));
                    }
                }
            }
        }
    }
    ui.strong("Stabilität und Verformungen");
    let [y, z] = &mut t.knick;
    zahlen(ui, &mut [("Lcr,y m", y), ("Lcr,z m", z)]);
    ui.checkbox(
        &mut t.gehalten,
        "Biegedrillknicken durch Halterung ausgeschlossen",
    );
    if !t.gehalten && profil.as_ref().is_none_or(|p| p.art != "CHS") {
        zahlen(ui, &mut [("Kleinstes Mcr kNm", &mut t.mcr)])
    }
    text(
        ui,
        "Lagerungsnachweis, Knicklängen, Lastangriff und Mcr",
        &mut t.lagerung,
    );
    ui.checkbox(
        &mut t.absolut,
        "Absolute Werte statt Sehne A–B und Drillung ab A",
    );
    for (name, [y, z, d]) in GZG.iter().zip(&mut t.grenzen) {
        ui.label(*name);
        zahlen(ui, &mut [("y mm", y), ("z mm", z), ("Drillung mrad", d)])
    }
    text(ui, "Grenzwerte und Bezug belegen", &mut t.gzg);
    ui.checkbox(
        &mut t.national,
        "Nationale Werte, Geltung, Änderungen und Lieferzustand abgeglichen",
    );
    ui.checkbox(&mut t.details,"Ungelocht, Stumpf- oder T-Nähte mit ausreichender Wärmeableitung, alle Nähte erfasst, Eigenlast und Details geprüft");
    ui.checkbox(
        &mut t.stabil,
        "Unverschieblich, I. Ordnung zulässig, Halterung und Knickfälle geprüft",
    );
}

fn ergebnis(ui: &mut Ui, r: &Value, fall: &mut usize) {
    let cases = r["cases"].as_array().unwrap();
    let i = r["governingIndex"].as_u64().unwrap() as usize;
    ui.strong(format!(
        "Maßgebend {} · η {:.3}",
        cases[i]["combination"]["case"],
        r["eta"].as_f64().unwrap()
    ));
    if let Some(text) = r["additionalCheck"].as_str() {
        ui.colored_label(ui.visuals().warn_fg_color, text);
    }
    if ui.button("Maßgebenden Fall zeigen").clicked() {
        *fall = i
    }
    *fall = (*fall).min(cases.len() - 1);
    ComboBox::from_id_salt("ec9fall")
        .selected_text(cases[*fall]["combination"]["case"].as_str().unwrap())
        .show_ui(ui, |ui| {
            for (j, a) in cases.iter().enumerate() {
                ui.selectable_value(
                    fall,
                    j,
                    format!(
                        "{} · {} · η {:.3}",
                        a["combination"]["case"],
                        a["combination"]["kind"],
                        a["eta"].as_f64().unwrap()
                    ),
                );
            }
        });
    let c = &cases[*fall];
    ui.label(format!(
        "{} · Faktoren {}",
        c["combination"]["kind"], c["combination"]["factors"]
    ));
    let q = &c["check"];
    let val = |v: &Value| v.as_f64().unwrap_or_default();
    if q["station"].is_object() {
        let a = &q["station"];
        ui.label(format!(
            "Kritische Station {:.4} m · {} · Element {} · η {:.3}",
            val(&a["von"]),
            a["seite"],
            a["element"],
            val(&a["eta"])
        ));
        ui.label(format!(
            "N / Vy / Vz kN · Mt / My / Mz kNm · {:.3?}",
            a["werte"]
                .as_array()
                .unwrap()
                .iter()
                .map(val)
                .collect::<Vec<_>>()
        ));
        ui.label(format!(
            "NRd {:.2} kN · My,Rd {:.2} / Mz,Rd {:.2} kNm · ηV {:.3}",
            val(&a["nrd"]),
            val(&a["mrd"][0]),
            val(&a["mrd"][1]),
            val(&a["eta_v"])
        ));
        let b = &q["intervalBound"];
        ui.label(format!(
            "Obergrenze {:.3}–{:.3} m · η {:.3} · Stabilität ganzer Stab η {:.3}",
            val(&b["von"]),
            val(&b["bis"]),
            val(&b["eta"]),
            val(&q["stabilityBound"]["eta"])
        ));
        for (j, k) in ["y", "z"].iter().enumerate() {
            let v = &r["stability"]["achsen"][j];
            ui.label(format!(
                "Achse {k} · Ncr {:.1} kN · λ {:.3} · χ {:.3} · κ {:.3} · Nb,Rd {:.1} kN",
                val(&v["ncr"]),
                val(&v["lambda"]),
                val(&v["chi"]),
                val(&v["kappa"]),
                val(&v["nbrd"])
            ));
        }
    } else {
        for k in ["y_mm", "z_mm", "verdrehung_mrad"] {
            let a = &q[k];
            ui.label(format!(
                "{k} · {:.3} bei {:.3} m · Grenze {:.3}",
                val(&a["wert"]),
                val(&a["ort_m"]),
                val(&a["grenze"])
            ));
        }
    }
    ui.collapsing("Rechenweg und Einzelwerte", |ui| {
        for m in r["method"].as_array().unwrap() {
            ui.label(m.as_str().unwrap());
        }
        ui.monospace(
            serde_json::to_string_pretty(
                &json!({"stability":r["stability"],"class":r["class"],"case":c}),
            )
            .unwrap(),
        );
    });
}
impl Sicht {
    pub fn zeigen(&mut self, ui: &mut Ui, s: &System, v: &mut Option<Eingabe>, run: &str, f: Fem) {
        ui.heading("Aluminium · EC9");
        ui.label("Generation 1 · lineare Stäbe · keine Bemessungsfreigabe");
        if v.is_none() && ui.button("Aluminiumbemessung anlegen").clicked() {
            let mut e = Eingabe::default();
            if let Some(n) = &s.norm {
                e.land = n.country.clone();
                e.region = n.region.clone();
                e.probe = n.probe;
                e.norm = if e.land == "DE" { DE } else { AT }.into()
            }
            *v = Some(e)
        }
        let Some(e) = v else { return };
        ui.horizontal_wrapped(|ui| {
            for k in ["DE", "AT"] {
                if ui.selectable_value(&mut e.land, k.to_owned(), k).changed() {
                    e.norm = if k == "DE" { DE } else { AT }.into();
                    e.parameter.clear();
                    e.geltung.clear();
                    e.region.clear();
                    e.gamma1 = 0.;
                    e.gamma2 = 0.;
                    for t in &mut e.staebe {
                        t.national = false;
                        t.stand.clear()
                    }
                }
            }
            ui.checkbox(&mut e.probe, "Synthetische Rechenprobe");
        });
        ui.label(&e.norm);
        text(ui, "Bundesland wie EN 1990", &mut e.region);
        text(ui, "Geltung mit Stichtag", &mut e.geltung);
        text(
            ui,
            "Parameterquelle, Ausgabe und NA-Abschnitt",
            &mut e.parameter,
        );
        zahlen(ui, &mut [("γM1", &mut e.gamma1), ("γM2", &mut e.gamma2)]);
        ui.horizontal_wrapped(|ui| {
            for (j, t) in e.staebe.iter().enumerate() {
                if ui
                    .selectable_value(&mut self.wahl, j, format!("{} · {}", j + 1, t.id))
                    .changed()
                {
                    self.fall = 0
                }
            }
            if ui.button("+ Stab").clicked() {
                self.wahl = e.staebe.len();
                e.staebe.push(Stab::default())
            }
            if ui.button("Stab kopieren").clicked() {
                if let Some(mut t) = e.staebe.get(self.wahl).cloned() {
                    t.id.clear();
                    t.stand.clear();
                    t.stabil = false;
                    t.details = false;
                    t.national = false;
                    self.wahl = e.staebe.len();
                    e.staebe.push(t)
                }
            }
        });
        self.wahl = self.wahl.min(e.staebe.len().saturating_sub(1));
        let i = self.wahl;
        let Some(t) = e.staebe.get_mut(i) else { return };
        let key = hash(&(i, &t, run));
        if self.weg.as_ref() == Some(&key) {
            if ui.button("Stabnachweis endgültig entfernen").clicked() {
                e.staebe.remove(i);
                self.weg = None;
                return;
            }
            if ui.button("Abbrechen").clicked() {
                self.weg = None
            }
        } else if ui.button("Nachweis entfernen …").clicked() {
            self.weg = Some(key)
        }
        let before = t.clone();
        ui.push_id(("aluminium", i), |ui| bearbeiten(ui, t, s));
        if *t != before {
            t.stand.clear()
        }
        let mut probe = t.clone();
        probe.stand = probe.key(e, run);
        let neu = probe.stand != e.staebe[i].stand;
        match probe.rechnen(e, s, run, f) {
            Err(x) => {
                ui.label(format!("Gesperrt · {x}"));
            }
            Ok(r) => {
                if neu {
                    ui.strong("Vorschau · Eingabe oder FEM-Stand neu. Bericht bleibt gesperrt.");
                }
                ergebnis(ui, &r, &mut self.fall);
                if neu
                    && ui
                        .button("Geprüften Ansatz an diesen FEM-Lauf binden")
                        .clicked()
                {
                    e.staebe[i].stand = probe.stand
                }
            }
        }
    }
}
