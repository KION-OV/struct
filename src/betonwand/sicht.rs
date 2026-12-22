use super::*;
use eframe::egui::*;
#[derive(Default)]
pub struct Sicht {
    mitte: bool,
    wahl: usize,
    fall: usize,
    feld: usize,
    cache: Option<(String, R<Value>)>,
    weg: Option<String>,
}
fn text(ui: &mut Ui, name: &str, x: &mut String) {
    ui.label(name);
    ui.add(TextEdit::singleline(x).desired_width(ui.available_width()));
}
fn zahl(ui: &mut Ui, name: &str, x: &mut f64) {
    ui.label(name);
    ui.add(DragValue::new(x).speed(0.01).max_decimals(6));
}
fn opt(ui: &mut Ui, name: &str, x: &mut Option<f64>) {
    ui.horizontal_wrapped(|ui| {
        let mut da = x.is_some();
        if ui.checkbox(&mut da, name).changed() {
            *x = da.then_some(0.)
        }
        if let Some(q) = x {
            zahl(ui, "Wert", q)
        }
    });
}

fn zahlen(ui: &mut Ui, a: &mut [(&str, &mut f64)]) {
    ui.horizontal_wrapped(|ui| {
        for (k, v) in a {
            zahl(ui, k, v)
        }
    });
}
fn regeln(ui: &mut Ui, e: &mut Eingabe) {
    ui.horizontal_wrapped(|ui| {
        for land in ["DE", "AT"] {
            if ui
                .selectable_value(&mut e.land, land.to_owned(), land)
                .changed()
            {
                e.norm = if land == "DE" { DE } else { AT }.into();
                e.region.clear();
                e.geltung.clear();
                e.quelle.clear();
                e.regeln = Regeln::default();
                for w in &mut e.waende {
                    w.fachlich = false;
                    w.stand.clear();
                    w.theta = 0.;
                    w.lambda_at = 0.;
                    w.dicke_min = 0.;
                    w.risse.clear();
                    w.details.clear();
                }
            }
        }
        ui.checkbox(&mut e.probe, "Synthetische Prüfannahmen");
    });
    ui.label(&e.norm);
    text(ui, "Bundesland wie EN 1990", &mut e.region);
    text(
        ui,
        "Bauaufsichtliche Geltung, Stichtag und Änderungen",
        &mut e.geltung,
    );
    text(ui, "Nationale Quellen und Abschnitte", &mut e.quelle);
    let de = e.land == "DE";
    if de
        && ui
            .button("DE · Ortbeton, ständige / vorübergehende Situation übernehmen")
            .clicked()
    {
        e.regeln = Regeln::de()
    }
    if !de {
        ui.label("AT · Werte aus der gültigen ÖNORM und dem Projekt einzeln belegen. Keine deutschen Vorgaben.");
    }
    let r = &mut e.regeln;
    CollapsingHeader::new("Nationale Rechenwerte · Verhältnisse als Dezimalzahlen")
        .default_open(!de)
        .show(ui, |ui| {
            ui.add_enabled_ui(!de, |ui| {
                zahlen(
                    ui,
                    &mut [
                        ("γC", &mut r.gc),
                        ("γS", &mut r.gs),
                        ("αcc", &mut r.acc),
                        ("σStrebe/fcd", &mut r.strebe),
                    ],
                );
                zahlen(
                    ui,
                    &mut [
                        ("CRd,c", &mut r.crdc),
                        ("vmin / (k^1,5 √fck)", &mut r.vmin),
                        ("k1", &mut r.k1),
                    ],
                );
                zahlen(
                    ui,
                    &mut [
                        ("As,v/Ac min", &mut r.vert),
                        ("Faktor N/fyd", &mut r.kraft),
                        ("erhöht As,v/Ac", &mut r.hoch),
                        ("ab n", &mut r.n_lim),
                        ("As,v/Ac max", &mut r.vmax),
                    ],
                );
                zahlen(
                    ui,
                    &mut [
                        ("As,h/As,v", &mut r.horizontal),
                        ("erhöht", &mut r.hhoch),
                        ("As,h/Ac gesamt min", &mut r.hmin),
                        ("sV max mm", &mut r.sv),
                        ("sH max mm", &mut r.sh),
                        ("ØH/ØV min", &mut r.durchmesser),
                    ],
                );
                zahlen(
                    ui,
                    &mut [
                        ("σc/fck char.", &mut r.s_c),
                        ("quasi-ständig", &mut r.s_qp),
                        ("σs/fyk", &mut r.s_s),
                        ("sr · k3", &mut r.k3),
                        ("k1 k2 k4", &mut r.k4),
                    ],
                );
            });
        });
}
fn bearbeiten(ui: &mut Ui, w: &mut Wand, s: &System, de: bool) {
    text(ui, "Abschnittsname", &mut w.name);
    ComboBox::from_id_salt("wand")
        .selected_text(if w.id.is_empty() {
            "Schale wählen"
        } else {
            &w.id
        })
        .show_ui(ui, |ui| {
            for t in s
                .teile
                .iter()
                .filter(|t| t.flaeche && t.rolle == Rolle::Tragend)
            {
                if ui
                    .selectable_value(
                        &mut w.id,
                        t.id.clone(),
                        format!("{} · {} · {}", t.geschoss, t.id, t.material),
                    )
                    .changed()
                {
                    w.fachlich = false;
                    w.fenster = None;
                    w.schnitte.clear();
                    w.d_beleg.clear();
                }
            }
        });
    if let Some(t) = s.teile.iter().find(|t| t.id == w.id) {
        ui.label(format!(
            "{} · {} · {:.1} mm · E {:.2} GPa",
            t.geschoss,
            t.material,
            1000. * t.b,
            t.e_gpa
        ));
    }
    let mut an = w.fenster.is_some();
    if ui
        .checkbox(
            &mut an,
            "Ausschnitt ab linker unterer Begrenzung · h nach rechts, v aufwärts",
        )
        .changed()
    {
        w.fenster = an.then_some([0.; 4]);
    }
    if let Some([a, b, c, d]) = &mut w.fenster {
        zahlen(
            ui,
            &mut [("h von m", a), ("bis", b), ("v von m", c), ("bis", d)],
        );
    }
    zahlen(ui, &mut [("Randzone m ≥ Wanddicke", &mut w.rand)]);
    if ui.button("+ Lokaler Höhenschnitt in m").clicked() {
        w.schnitte.push(0.)
    }
    let mut k = 0;
    w.schnitte.retain_mut(|z| {
        k += 1;
        ui.push_id(k, |ui| {
            ui.horizontal_wrapped(|ui| {
                zahl(ui, "v ab Wandfuß", z);
                !ui.small_button("Entfernen").clicked()
            })
            .inner
        })
        .inner
    });
    ui.strong("Beton und Stahl · MPa, mm");
    zahlen(
        ui,
        &mut [
            ("fck", &mut w.fck),
            ("Ecm", &mut w.ecm),
            ("fct,eff", &mut w.fct),
            ("fyk", &mut w.fyk),
            ("Korn", &mut w.dg),
            ("erf. cnom", &mut w.cmin),
            ("Mind. Dicke", &mut w.dicke_min),
        ],
    );
    text(
        ui,
        "Normalbeton, Bewehrungsstahl, Exposition und Betondeckung",
        &mut w.material,
    );
    for i in 0..2 {
        ui.push_id(i, |ui| {
            ui.strong(["Minusfläche −n", "Plusfläche +n"][i]);
            zahlen(ui, &mut [("Betondeckung mm", &mut w.decke[i])]);
            ui.checkbox(&mut w.vert_aussen[i], "Vertikale Stäbe außen");
            for (j, a) in w.stahl[i].iter_mut().enumerate() {
                zahlen(
                    ui,
                    &mut [
                        (
                            if j == 0 {
                                "Horizontal Ø"
                            } else {
                                "Vertikal Ø"
                            },
                            &mut a.d,
                        ),
                        ("Abstand", &mut a.s),
                    ],
                );
                if a.s > 0. {
                    ui.label(format!("As {:.1} mm²/m", a.a()));
                }
            }
        });
    }
    if ui.button("Minusbewehrung auf Plusseite kopieren").clicked() {
        w.stahl[1] = w.stahl[0];
        w.decke[1] = w.decke[0];
        w.vert_aussen[1] = w.vert_aussen[0]
    }
    ui.strong("Aussteifung und Gebrauchstauglichkeit");
    zahlen(ui, &mut [("l₀ m", &mut w.l0), ("θ rad", &mut w.theta)]);
    if !de {
        zahlen(
            ui,
            &mut [("λlim untere Grenze aller Fälle", &mut w.lambda_at)],
        )
    }
    opt(ui, "Effektive Kriechzahl", &mut w.phi);
    text(
        ui,
        "Knicklänge, Imperfektion, Kriechen und Halterung",
        &mut w.lagerung,
    );
    let [h, v] = &mut w.riss_as;
    zahlen(
        ui,
        &mut [
            ("wlim mm", &mut w.wk),
            ("As,min Riss je Seite h mm²/m", h),
            ("v", v),
        ],
    );
    text(
        ui,
        "Rissklasse, Zwang und Herleitung der Mindestbewehrung",
        &mut w.risse,
    );
    text(
        ui,
        "Querbewehrung, Stöße, Verankerung und konstruktive Regeln",
        &mut w.details,
    );
    text(
        ui,
        "Gesonderter Nachweis für Ränder, Knoten und Lastangriff",
        &mut w.d_beleg,
    );
    ui.checkbox(
        &mut w.symmetrisch,
        "Symmetrische vertikale Bewehrung und Nennkrümmungsansatz geprüft",
    );
    ui.checkbox(
        &mut w.fachlich,
        "Ausgesteifte Ortbetonwand, Material, Achsen, Netz und Einsatzgrenzen geprüft",
    );
}
fn num(x: &Value) -> f64 {
    x.as_f64().unwrap_or_default()
}
fn grafik(ui: &mut Ui, m: &Value, wahl: &mut usize) {
    let b = &m["grenzen"];
    let (l, h) = (num(&b[1]) as f32, num(&b[3]) as f32);
    let (r, resp) = ui.allocate_exact_size(vec2(ui.available_width(), 208.), Sense::click());
    let g = ui.painter_at(r);
    let scale = ((r.width() - 12.).max(1.) / l).min(192. / h);
    let ort = |p: &Value| {
        r.center() + vec2(num(&p[0]) as f32 - l / 2., h / 2. - num(&p[1]) as f32) * scale
    };
    let fg = ui.visuals().text_color();
    for (i, t) in m["felder"].as_array().unwrap().iter().enumerate() {
        let pts = t["dreieck"]
            .as_array()
            .unwrap()
            .iter()
            .map(ort)
            .collect::<Vec<_>>();
        let mut col = if t["loch"] == true || t["rand"] == true {
            ui.visuals().warn_fg_color
        } else {
            ui.visuals().hyperlink_color
        };
        if i != *wahl {
            col = col.gamma_multiply(0.35)
        }
        if resp.clicked() {
            if let Some(p) = resp.interact_pointer_pos() {
                let a = [0, 1, 2].map(|j| {
                    let v = pts[(j + 1) % 3] - pts[j];
                    let q = p - pts[j];
                    v.x * q.y - v.y * q.x
                });
                if a.iter().all(|x| *x >= 0.) || a.iter().all(|x| *x <= 0.) {
                    *wahl = i
                }
            }
        }
        g.add(Shape::convex_polygon(pts, col, Stroke::new(0.6_f32, fg)));
    }
    for ring in m["ringe"].as_array().unwrap() {
        g.add(Shape::closed_line(
            ring.as_array().unwrap().iter().map(ort).collect(),
            Stroke::new(1.5_f32, fg),
        ));
    }
    ui.label(format!(
        "h {l:.3} m · v {h:.3} m · {:.3} m² netto im Ausschnitt · Orange = Rand / Störzone",
        num(&m["flaeche"])
    ));
    ui.label(format!(
        "+n XYZ {} · h XYZ {}",
        m["achsen"][2], m["achsen"][0]
    ));
}

impl Sicht {
    pub(crate) fn zeige_abschnitt(&mut self, index: usize) {
        *self = Self {
            wahl: index,
            ..Default::default()
        };
    }
    fn result(&mut self, ui: &mut Ui, r: &Value) {
        ui.horizontal_wrapped(|ui| {
            ui.selectable_value(&mut self.mitte, false, "Örtliche Auswertung");
            ui.selectable_value(&mut self.mitte, true, "Schwerpunkt zum Vergleich");
        });
        let u = if self.mitte { r } else { &r["fieldPeak"] };
        ui.strong(format!(
            "Größter berechneter Quotient {:.3} · {} offene oder überschrittene Elementfälle",
            num(&u["eta"]),
            u["failedCaseElement"].as_array().unwrap().len()
        ));
        if !self.mitte {
            ui.small(format!("{} Feldstellen an den tatsächlichen Wandflächen. Die Schnitte enthalten die integrierten Feldmomente.",u["stations"]));
        }
        for x in r["open"].as_array().unwrap() {
            ui.colored_label(ui.visuals().warn_fg_color, x.as_str().unwrap());
        }
        if ui.button("Größten Quotienten zeigen").clicked() {
            self.fall = num(&u["governingCaseRow"][0]) as usize;
            self.feld = num(&u["governingCaseRow"][1]) as usize;
        }
        let faelle = r["cases"].as_array().unwrap();
        let schub = &r["fieldShear"];
        ui.horizontal_wrapped(|ui| {
            let eta = schub["eta"]
                .as_f64()
                .map_or_else(|| "Widerstand offen".into(), |u| format!("η = {u:.3}"));
            ui.label(format!("Obergrenze Querkraft · {eta}"));
            if ui.button("Maßgebende Stelle").clicked() {
                self.fall = num(&schub["governingCaseRow"][0]) as usize;
                self.feld = num(&schub["governingCaseRow"][1]) as usize;
            }
        });
        self.fall = self.fall.min(faelle.len() - 1);
        ComboBox::from_id_salt("fall")
            .selected_text(faelle[self.fall]["combination"]["case"].as_str().unwrap())
            .show_ui(ui, |ui| {
                for (j, a) in faelle.iter().enumerate() {
                    if ui
                        .selectable_value(
                            &mut self.fall,
                            j,
                            format!(
                                "{} · {} · {:.3}",
                                a["combination"]["kind"],
                                a["combination"]["case"],
                                num(if self.mitte {
                                    &a["eta"]
                                } else {
                                    &a["fieldPeak"]["eta"]
                                })
                            ),
                        )
                        .changed()
                    {
                        self.feld = num(if self.mitte {
                            &a["governingRow"]
                        } else {
                            &a["fieldPeak"]["governingRow"]
                        }) as usize
                    }
                }
            });
        let f = &faelle[self.fall];
        ui.label(format!("Faktoren {}", f["combination"]["factors"]));
        let rows = f["rows"].as_array().unwrap();
        self.feld = self.feld.min(rows.len() - 1);
        grafik(ui, &r["mesh"], &mut self.feld);
        ui.horizontal_wrapped(|ui| {
            ui.label("Dreieck wählen oder anklicken");
            ui.add(DragValue::new(&mut self.feld).range(0..=rows.len() - 1));
            if ui.small_button("Nächste Überschreitung").clicked() {
                if let Some(i) = (1..=rows.len())
                    .map(|i| (self.feld + i) % rows.len())
                    .find(|&j| {
                        if self.mitte {
                            rows[j]["check"]["criteriaMet"] != true
                        } else {
                            rows[j]["fieldPeak"]["allSampleChecksAndShearBoundMet"] != true
                        }
                    })
                {
                    self.feld = i
                }
            }
        });
        let a = &rows[self.feld];
        let ort = if self.mitte { a } else { &a["fieldPeak"] };
        let q = &ort["check"];
        ui.label(format!(
            "Element {} · h/v {} m · lokale Schnittwerte",
            a["element"],
            if self.mitte {
                &r["mesh"]["felder"][self.feld]["punkt"]
            } else {
                &ort["hzM"]
            }
        ));
        if !self.mitte {
            ui.small(format!(
                "Feldspitze unter {} geprüften Stellen · η {:.3}",
                ort["stations"],
                num(&ort["eta"])
            ));
        }
        for (k, v) in ["Nh", "Nv", "Nhv", "Mh", "Mv", "Mhv", "Qh", "Qv"]
            .iter()
            .zip(ort["wall"].as_array().unwrap())
        {
            ui.label(format!(
                "{k}  {:.3} {}",
                num(v),
                if k.starts_with('M') { "kNm/m" } else { "kN/m" }
            ));
        }
        if let Some(x) = q["blocked"].as_str() {
            ui.label(x);
        } else {
            ui.label(format!(
                "Druckstrebe {:.3} / {:.3} MPa · η {:.3}",
                num(&q["diagonal"]["sigma"]),
                num(&q["diagonal"]["limit"]),
                num(&q["diagonal"]["eta"])
            ));
            for v in q["unresolved"].as_array().unwrap() {
                ui.label(v.as_str().unwrap());
            }
            let uls = q["stability"].is_object();
            if uls {
                let v = &q["stability"];
                ui.label(format!(
                    "λ {:.2} · Grenze {:.2} · e₂ {:.2} mm · Zusatzmoment ±{:.3} kNm/m",
                    num(&v["lambda"]),
                    num(&v["limit"]),
                    num(&v["e2"]),
                    num(&v["Madd"])
                ));
            }
            for (j, d) in q["directions"].as_array().unwrap().iter().enumerate() {
                ui.strong(["Horizontal", "Vertikal"][j]);
                if uls {
                    ui.label(format!(
                        "NEd {:.2} kN/m · MEd {} · MRd {} bis {} kNm/m",
                        num(&d["N"]),
                        d["M"],
                        d["limits"][0]["m"],
                        d["limits"][1]["m"]
                    ));
                    ui.label(format!(
                        "VEd {:.3} / VRd,c {:.3} kN/m",
                        num(&d["V"]),
                        num(&d["VRdc"])
                    ));
                } else {
                    ui.label(format!("Betondruck {:.2} MPa", num(&d["concreteMPa"])));
                    for (i, a) in d["faces"].as_array().unwrap().iter().enumerate() {
                        ui.label(format!(
                            "{} · σs {:.1} MPa · w oben abgeschätzt {:.3} mm",
                            ["−n", "+n"][i],
                            num(&a["steelMPa"]),
                            num(&a["wkUpperMm"])
                        ));
                    }
                }
            }
            if uls {
                ui.label(format!(
                    "Ausgewählte Stelle · Σ V/VRd,c {:.3}",
                    num(&q["etaShearSum"])
                ));
                let sp = &a["fieldShear"];
                let punkt = &sp["vertices"][num(&sp["governingVertex"]) as usize];
                ui.label(format!(
                    "Feldrand bei h/v {:.3} / {:.3} m · Qh {:.2} · Qv {:.2} kN/m · {}",
                    num(&punkt["hzM"][0]),
                    num(&punkt["hzM"][1]),
                    num(&punkt["QhQv"][0]),
                    num(&punkt["QhQv"][1]),
                    punkt["etaSum"].as_f64().map_or_else(
                        || "Widerstand offen".into(),
                        |u| format!("Σ V/VRd,c {u:.3}")
                    )
                ));
                ui.small(format!(
                    "Kleinste VRd,c je Richtung {} kN/m · Obergrenze im gesamten Zuschnitt {}",
                    sp["VRdc"],
                    sp["eta"]
                        .as_f64()
                        .map_or_else(|| "offen".into(), |u| format!("{u:.3}"))
                ));
                ui.collapsing("Konstruktive Grenzen · je Seite −n / +n", |ui| {
                    for a in q["detailing"].as_array().unwrap() {
                        ui.label(format!(
                            "{} · {:.2} / {:.2} · η {:.3}",
                            a[0],
                            num(&a[1]),
                            num(&a[2]),
                            num(&a[3])
                        ));
                    }
                });
            }
        }
        ui.collapsing("Höhenschnitte · Nettoabschnitte", |ui| {
            let mut j=0;
            for z in f["fieldCuts"].as_array().unwrap() {
                ui.strong(format!(
                    "Z {:.3} m · {}",
                    num(&z["globalZ"]),
                    if z["side"] == "above" {
                        "oberhalb"
                    } else {
                        "unterhalb"
                    }
                ));
                for a in z["segments"].as_array().unwrap() {
                    ui.label(format!(
                        "{:.3}–{:.3} m · Nv {:.2} kN · Vh {:.2} kN · Qv {:.2} kN · M Scheibe {:.2} kNm",
                        num(&a["from"]),
                        num(&a["to"]),
                        num(&a["Nv_Vh_Mv_Mhv_Qv_Mplane"][0]),
                        num(&a["Nv_Vh_Mv_Mhv_Qv_Mplane"][1]),
                        num(&a["Nv_Vh_Mv_Mhv_Qv_Mplane"][4]),
                        num(&a["Nv_Vh_Mv_Mhv_Qv_Mplane"][5])
                    ));
                    let q=&f["sectionControl"][j]["control"];
                    if let Some(t)=q["open"].as_str(){ui.colored_label(crate::design::RED,t);}
                    ui.push_id(j,|ui|ui.collapsing("Schnittbilanz anzeigen",|ui|{
                        crate::bauwerkslauf::schnitte::wandufer::zeigen(ui,q);
                    }));
                    j+=1;
                }
            }
        });
        ui.collapsing("Rechenwerte und Originalschnitt", |ui| {
            ui.monospace(serde_json::to_string_pretty(a).unwrap());
        });
    }
    pub fn zeigen(&mut self, ui: &mut Ui, s: &System, v: &mut Option<Eingabe>, run: &str, f: Fem) {
        ui.heading("Stahlbetonwände · EC2");
        ui.label("Lokale Prüfung der Dreiecksschalen im Gesamtmodell. Keine Bemessungsfreigabe.");
        if v.is_none() && ui.button("Wandbemessung anlegen").clicked() {
            let mut e = Eingabe::default();
            if let Some(n) = &s.norm {
                e.land = n.country.clone();
                e.region = n.region.clone();
                e.norm = if e.land == "DE" { DE } else { AT }.into();
                e.probe = n.probe;
            }
            *v = Some(e);
        }
        let Some(e) = v else {
            self.cache = None;
            return;
        };
        regeln(ui, e);
        ui.horizontal_wrapped(|ui| {
            for (j, w) in e.waende.iter().enumerate() {
                ui.selectable_value(&mut self.wahl, j, format!("{} · {}", j + 1, w.name));
            }
            if ui.button("+ Abschnitt").clicked() {
                self.wahl = e.waende.len();
                e.waende.push(Wand::default());
            }
            if ui.button("Kopieren").clicked() {
                if let Some(mut w) = e.waende.get(self.wahl).cloned() {
                    w.name.clear();
                    w.stand.clear();
                    w.fachlich = false;
                    self.wahl = e.waende.len();
                    e.waende.push(w)
                }
            }
        });
        self.wahl = self.wahl.min(e.waende.len().saturating_sub(1));
        let i = self.wahl;
        let Some(w) = e.waende.get_mut(i) else { return };
        let del = hash(&(i, &w, run));
        if self.weg.as_ref() == Some(&del) {
            if ui.button("Abschnitt endgültig entfernen").clicked() {
                self.weg = None;
                e.waende.remove(i);
                return;
            }
            if ui.button("Abbrechen").clicked() {
                self.weg = None
            }
        } else if ui.button("Entfernen …").clicked() {
            self.weg = Some(del)
        }
        let vorher = w.clone();
        ui.push_id(("ec2wand", i), |ui| bearbeiten(ui, w, s, e.land == "DE"));
        if vorher != *w {
            w.stand.clear()
        }
        let w = &e.waende[i];
        let key = w.key(e, run);
        let tag = hash(&(i, &*e, run, &s.bestaetigt, f.is_some()));
        if self.cache.as_ref().is_none_or(|(a, _)| a != &tag) {
            self.cache = Some((tag, w.rechnen(e, s, run, f)));
            self.fall = 0;
            self.feld = 0;
        }
        let (tag, res) = self.cache.take().unwrap();
        match &res {
            Err(x) => {
                ui.label(format!("Gesperrt · {x}"));
                if let (Some((m, _)), Some(t)) =
                    (f, s.teile.iter().find(|t| t.id == w.id && t.flaeche))
                {
                    if let Ok(g) = netz::Geometrie::neu(w, t, m) {
                        grafik(ui, &json!(g), &mut self.feld)
                    }
                }
            }
            Ok(r) => {
                self.result(ui, r);
                if w.stand != key
                    && ui
                        .button("Ansatz und offenen Prüfstand an diesen Lauf binden")
                        .clicked()
                {
                    e.waende[i].stand = key
                }
            }
        }
        self.cache = Some((tag, res));
    }
}
