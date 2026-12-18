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
fn skizze(ui: &mut Ui, t: &Traeger, p: Stahl, l: f64) {
    if ![p.h, t.links, t.rechts, t.h, l].into_iter().all(positiv) {
        return;
    }
    let width = ui.available_width().min(660.);
    if width < 120. {
        return;
    }
    let (platz, _) = ui.allocate_exact_size(vec2(width, 272.), Sense::hover());
    let stift = ui.painter().with_clip_rect(platz);
    let fg = ui.visuals().text_color();
    let mark = ui.visuals().selection.stroke.color;
    let pens = Stroke::new(1.0_f32, fg);
    let b = t.links + t.rechts + t.abstand;
    let k = ((width - 12.) / b as f32).min(155. / (p.h + t.h) as f32);
    if !k.is_finite() || k <= 0. {
        return;
    }
    let left = platz.center().x - b as f32 * k / 2.;
    let top = platz.top() + 20.;
    let centre = left + (t.links + t.abstand / 2.) as f32 * k;
    let xy = |x: f64, y: f64| pos2(centre + x as f32 * k, top + y as f32 * k);
    let rect = |x: f64, y: f64, w: f64, h: f64, color: Color32| {
        let r = Rect::from_min_size(xy(x, y), vec2(w as f32 * k, h as f32 * k));
        stift.rect_filled(r, 0., color);
        stift.rect_stroke(r, 0., pens, StrokeKind::Inside);
    };
    let a = t.abstand / 2.;
    rect(-t.links - a, 0., b, t.h, ui.visuals().faint_bg_color);
    let bl = t.links.min(l * 125.);
    let br = t.rechts.min(l * 125.);
    rect(
        -bl - a,
        0.,
        bl + br + 2. * a,
        t.h,
        mark.gamma_multiply(0.20),
    );
    rect(-p.b / 2., t.h, p.b, p.tf, fg);
    rect(-p.tw / 2., t.h + p.tf, p.tw, p.h - 2. * p.tf, fg);
    rect(-p.b / 2., t.h + p.h - p.tf, p.b, p.tf, fg);
    if t.d > 0. && t.hoehe > 0. && t.kopf > 0. && t.dicke > 0. {
        for j in 0..t.reihen.min(2) {
            let x = if j == 0 { -a } else { a };
            stift.line_segment(
                [xy(x, t.h), xy(x, t.h - t.hoehe)],
                Stroke::new((t.d as f32 * k).max(1.), mark),
            );
            stift.line_segment(
                [
                    xy(x - t.kopf / 2., t.h - t.hoehe),
                    xy(x + t.kopf / 2., t.h - t.hoehe),
                ],
                Stroke::new((t.dicke as f32 * k).max(1.), mark),
            );
        }
    }
    let label = |y: f32, s: String| {
        stift.text(
            pos2(platz.left(), platz.top() + y),
            Align2::LEFT_CENTER,
            s,
            FontId::proportional(11.),
            fg,
        );
    };
    label(
        8.,
        format!(
            "Mittragend {:.1} mm · Platte {:.1} mm",
            bl + br + 2. * a,
            t.h
        ),
    );
    label(
        190.,
        format!(
            "Draufsicht · L {l:.3} m · {} Dübel pro Hälfte",
            u64::from(t.reihen) * u64::from(t.je_haelfte)
        ),
    );
    let r = Rect::from_min_size(platz.left_top() + vec2(4., 205.), vec2(width - 8., 40.));
    stift.rect_stroke(r, 0., pens, StrokeKind::Inside);
    let n = t.je_haelfte.min(1000) * 2;
    if n >= 2 {
        let s = (l * 1000. - 2. * t.rand) / (n - 1) as f64;
        for i in 0..n {
            for j in 0..t.reihen.min(2) {
                let x = r.left() + r.width() * ((t.rand + s * i as f64) / (l * 1000.)) as f32;
                let y = r.center().y
                    + if t.reihen == 1 {
                        0.
                    } else if j == 0 {
                        -9.
                    } else {
                        9.
                    };
                stift.circle_filled(pos2(x, y), 2.5, mark);
            }
        }
        label(
            258.,
            format!(
                "Teilung {s:.1} mm · erster und letzter Dübel {:.1} mm vom Ende",
                t.rand
            ),
        );
    }
}
fn bearbeiten(ui: &mut Ui, t: &mut Traeger, s: &System, de: bool) {
    ComboBox::from_label("FEM-Stab")
        .selected_text(if t.id.is_empty() {
            "Auswählen"
        } else {
            t.id.as_str()
        })
        .show_ui(ui, |ui| {
            for a in &s.teile {
                if a.rolle == Rolle::Tragend
                    && !a.flaeche
                    && a.stahlprofil.is_some()
                    && ui
                        .selectable_value(&mut t.id, a.id.clone(), &a.id)
                        .changed()
                {
                    t.anteile.clear();
                    t.gehalten = false;
                    t.details = false;
                    t.nutzung = false;
                }
            }
        });
    if let Some(a) = s.teile.iter().find(|a| a.id == t.id) {
        match Stahl::lesen(a) {
            Ok(p) => {
                ui.label(format!(
                    "{} · b/h {}/{} mm · A {:.1} mm² · Iy {:.1} cm⁴",
                    a.material,
                    p.b,
                    p.h,
                    p.a,
                    p.iy / 1e4
                ));
                if let Some([u, v]) = a.punkte {
                    skizze(ui, t, p, norm(minus(v, u)))
                }
                ui.label(format!(
                    "Soll-Eigenlasten · Stahl {:.6} kN/m · Beton {:.6} kN/m",
                    p.a * t.stahlwichte / 1e6,
                    t.h * t.betonwichte * t.lastbreite / 1000.
                ));
            }
            Err(x) => {
                ui.label(x);
            }
        }
    }
    ui.strong("Vollbetonplatte · Maße in mm");
    ui.label("Teilgurtbreiten ab äußerer Dübelreihe. Einzugsbreite für Eigengewicht separat in m.");
    zahlen(
        ui,
        &mut [
            ("Dicke", &mut t.h),
            ("links", &mut t.links),
            ("rechts", &mut t.rechts),
            ("Einzug m", &mut t.lastbreite),
        ],
    );
    text(
        ui,
        "Plattenplan, Randabstände und Querbiegung",
        &mut t.platte,
    );
    ui.strong("Material und Teilbeiwerte · MPa");
    text(
        ui,
        "Baustahl mit Dickenbereich, Beton, Betonstahl und Fundstellen",
        &mut t.material,
    );
    zahlen(
        ui,
        &mut [
            ("fy", &mut t.fy),
            ("fck", &mut t.fck),
            ("Ecm", &mut t.ecm),
            ("fyk", &mut t.fyk),
        ],
    );
    if de
        && ui
            .button("DE · γM0 1,0 · γV Stahl 1,25 und Beton 1,50 · cot θ 1,2")
            .clicked()
    {
        t.gm = 1.;
        t.gv_stahl = 1.25;
        t.gv_beton = 1.5;
        t.cot = 1.2
    }
    zahlen(
        ui,
        &mut [
            ("γM0", &mut t.gm),
            ("γC", &mut t.gc),
            ("αcc", &mut t.acc),
            ("γS", &mut t.gs),
            ("γV Stahl", &mut t.gv_stahl),
            ("γV Beton", &mut t.gv_beton),
        ],
    );
    ui.checkbox(
        &mut t.national,
        "Nationale Werte und Anwendungsbereich belegt",
    );
    ui.strong("Bauzustand · Wichten kN/m³ und Linienlasten kN/m");
    zahlen(
        ui,
        &mut [
            ("Stahl", &mut t.stahlwichte),
            ("Beton", &mut t.betonwichte),
            ("Frischbeton", &mut t.frisch),
            ("γG Bau", &mut t.gamma_g),
            ("γQ Bau", &mut t.gamma_q),
        ],
    );
    opt(
        ui,
        "Schalung und weitere ständige Baulasten",
        &mut t.schalung,
    );
    opt(ui, "Veränderliche Montagelast", &mut t.montage);
    ui.checkbox(
        &mut t.gestuetzt,
        "Vollständig unterstützt bis Verbund · Hilfsstützen separat nachgewiesen",
    );
    text(
        ui,
        "Betonierfolge, Lastansatz mit Faktoren, Überhöhung und Halterung",
        &mut t.bau,
    );
    ui.checkbox(
        &mut t.gehalten,
        "Stabilität in beiden Phasen, Auflagerpressung und lokale Lasteinleitung belegt",
    );
    ui.strong("Lastzuordnung am Stahlstab");
    ui.label("Stahlgewicht und Plattengewicht jeweils als eigene Zeile. Ausbau wirkt dauerhaft im Verbund. Für Nutzlasten den zeitlich wirksamen Anteil der jeweiligen Kombination von 0 bis 1 belegen.");
    if ui.button("Lastzeilen abgleichen").clicked() {
        t.anteile.retain(|i, a| {
            s.lasten
                .get(*i)
                .is_some_and(|p| p.id == t.id && hash(p) == a.zeile)
        });
        for (i, p) in s.lasten.iter().enumerate().filter(|(_, p)| p.id == t.id) {
            t.anteile.entry(i).or_insert_with(|| Anteil {
                zeile: hash(p),
                ..Default::default()
            });
        }
        t.nutzung = false;
    }
    for (i, p) in s.lasten.iter().enumerate().filter(|(_, p)| p.id == t.id) {
        ui.push_id(i, |ui| {
            ui.label(format!(
                "{} · {} · {}",
                i + 1,
                p.fall,
                if p.eigengewicht {
                    "automatisches Eigengewicht".to_string()
                } else {
                    format!("z = {:.6} kN/m", p.v[2])
                }
            ));
            if let Some(v) = t.anteile.get_mut(&i).filter(|v| v.zeile == hash(p)) {
                ui.horizontal_wrapped(|ui| {
                    for (k, name) in [
                        (Art::Stahl, "Stahl"),
                        (Art::Platte, "Platte"),
                        (Art::Ausbau, "Ausbau"),
                        (Art::Nutzlast, "Nutzlast"),
                    ] {
                        ui.selectable_value(&mut v.art, k, name);
                    }
                });
                if v.art == Art::Nutzlast {
                    opt(ui, "Langzeitanteil", &mut v.lang)
                }
            } else {
                ui.label("Neu abgleichen");
            }
        });
    }
    text(
        ui,
        "Eigenlastabgrenzung, Basisfälle, Langzeitanteile und Quellen",
        &mut t.lasten,
    );
    ui.strong("Kopfbolzen · automatische Schweißung, Maße in mm");
    zahlen(
        ui,
        &mut [
            ("d", &mut t.d),
            ("h nach Schweißen", &mut t.hoehe),
            ("Kopf Ø", &mut t.kopf),
            ("Kopfhöhe", &mut t.dicke),
            ("fu MPa", &mut t.fu),
        ],
    );
    ui.horizontal_wrapped(|ui| {
        ui.label("Reihen");
        ui.add(DragValue::new(&mut t.reihen));
        ui.label("Je Reihe und Hälfte");
        ui.add(DragValue::new(&mut t.je_haelfte));
    });
    zahlen(
        ui,
        &mut [
            ("Reihenabstand", &mut t.abstand),
            ("Endabstand", &mut t.rand),
            ("Deckung", &mut t.deckung),
        ],
    );
    ui.strong("Querbewehrung · Flächen in mm²/m");
    zahlen(
        ui,
        &mut [
            ("Achse unten", &mut t.unten),
            ("Ø unten", &mut t.quer_d),
            ("Teilung", &mut t.quer_s),
            ("As oben", &mut t.as_oben),
            ("cot θ", &mut t.cot),
            ("ν", &mut t.nu),
            ("ρmin als Verhältnis", &mut t.rho_min),
        ],
    );
    opt(ui, "As für Querbiegung", &mut t.as_biegung);
    opt(
        ui,
        "Ausnutzung der Druckstrebe quer zur Scheibe",
        &mut t.v_anteil,
    );
    text(
        ui,
        "Bolzenzulassung, Quertragwirkung, Mindestbewehrung und Verankerung",
        &mut t.duebel,
    );
    ui.checkbox(&mut t.details,"Duktil, voll verschweißt, keine planmäßige Zugkraft oder Spaltzuggefahr, Randabstände und Details geprüft");
    ui.strong("Gebrauchstauglichkeit · zulässige Durchbiegung in mm");
    for (n, v) in ["Bau", "Charakteristisch", "Häufig", "Quasi-ständig"]
        .into_iter()
        .zip(&mut t.zulaessig)
    {
        zahlen(ui, &mut [(n, v)])
    }
    opt(ui, "Kriechzahl", &mut t.kriechen);
    opt(
        ui,
        "Schwindverkürzung als positiver Betrag in ‰",
        &mut t.schwinden,
    );
    opt(ui, "Überhöhung mm", &mut t.ueberhoehung);
    zahlen(
        ui,
        &mut [
            ("Stahlgrenze MPa", &mut t.stahl_limit),
            ("Betondruck MPa", &mut t.beton_limit),
            ("Rissgrenze MPa", &mut t.fct),
        ],
    );
    text(
        ui,
        "Alter, Kriechen, Schwinden, Spannungs- und Verformungsgrenzen",
        &mut t.gzg,
    );
    ui.checkbox(
        &mut t.nutzung,
        "Lastabgrenzung, Gebrauch, Risse, Schwingungen und Bauabfolge geprüft",
    );
}

fn nr(v: &Value) -> String {
    v.as_f64()
        .map(|x| format!("{x:.3}"))
        .unwrap_or_else(|| "–".into())
}
fn ergebnis(ui: &mut Ui, r: &Value, fall: &mut usize) {
    ui.separator();
    ui.strong("Gleichlastfeld · Schnittgrößen aus der Gesamt-FEM");
    ui.label(format!(
        "EI in kNm² · FEM Stahl {} · Verbund sofort {} · lang {}",
        nr(&r["model"]["EIsteelKNm2"]),
        nr(&r["immediate"]["ei_knm2"]),
        nr(&r["permanent"]["ei_knm2"])
    ));
    ui.label("Die globale FEM-Verformung des Stahlstabs ist keine Verbundverformung.");
    let z = &r["construction"];
    ui.label(format!(
        "{} · MEd {} / Mel {} kNm · VEd {} kN · w {} mm",
        if z["propped"] == true {
            "Freier Bauzustand nur zum Vergleich"
        } else {
            "Bauzustand"
        },
        nr(&z["MEd"]),
        nr(&z["Mel"]),
        nr(&z["VEd"]),
        nr(&z["w"])
    ));
    let p = &r["plastic"];
    let d = &r["studs"];
    ui.label(format!(
        "Druckblock bei Vollverbund {} mm · Nc,f {} kN · MRd {} kNm · VRd {} kN",
        nr(&p["xFull"]),
        nr(&p["NcFull"]),
        nr(&p["MRd"]),
        nr(&r["steelChecks"]["VRd"])
    ));
    ui.label(format!(
        "Bolzen · Stahl {} kN · Beton {} kN · PRd {} kN · η {} · erforderlich ≥ {}",
        nr(&d["steel"]),
        nr(&d["concrete"]),
        nr(&d["PRd"]),
        nr(&d["degree"]),
        nr(&d["minimum"])
    ));
    ui.label(format!("Längsschub {} N/mm", nr(&d["flowNmm"])));
    for v in r["slabShear"].as_array().unwrap() {
        ui.label(format!(
            "{} · Druckstrebenausnutzung {} · As erforderlich {} / vorhanden {} mm²/m",
            v["cut"].as_str().unwrap(),
            nr(&v["strutRatio"]),
            nr(&v["AsRequired"]),
            nr(&v["AsProvided"])
        ));
    }
    let rows = r["cases"].as_array().unwrap();
    *fall = (*fall).min(rows.len() - 1);
    if ui.button("Größte Fallausnutzung zeigen").clicked() {
        *fall = rows
            .iter()
            .position(|v| v["case"] == r["governingServiceOrULS"]["case"])
            .unwrap_or(0)
    }
    ComboBox::from_label("Fall")
        .selected_text(rows[*fall]["case"].as_str().unwrap())
        .show_ui(ui, |ui| {
            for (j, a) in rows.iter().enumerate() {
                ui.selectable_value(
                    fall,
                    j,
                    format!("{} · {}", a["case"].as_str().unwrap(), nr(&a["ratio"])),
                );
            }
        });
    let a = &rows[*fall];
    ui.label(format!(
        "M {} kNm · V {} kN · Ausnutzung {}",
        nr(&a["MEd"]),
        nr(&a["VEd"]),
        nr(&a["ratio"])
    ));
    if let Some(states) = a["sls"].as_array() {
        for v in states {
            ui.label(format!(
                "{} · w netto {} / {} mm · Stahl {} · Beton {} · Rissgrenze {}",
                if v["longTerm"] == true {
                    "Endwert"
                } else {
                    "Sofort"
                },
                nr(&v["net"]),
                nr(&v["limitMM"]),
                nr(&v["steelRatio"]),
                nr(&v["concreteRatio"]),
                nr(&v["crackRatio"])
            ));
        }
    }
    ui.collapsing("Lasten, Querschnitt und Rechenwerte", |ui| {
        for q in [&r["model"], &r["width"], &r["plastic"], &r["studs"], a] {
            ui.monospace(serde_json::to_string_pretty(q).unwrap());
        }
    });
    for x in r["issues"].as_array().unwrap() {
        ui.label(format!("Offen · {}", x.as_str().unwrap()));
    }
    if r["criteriaMet"] == true {
        ui.label("Erfasste Kriterien am bestätigten Stand eingehalten.");
    }
}
impl Sicht {
    pub fn zeigen(&mut self, ui: &mut Ui, s: &System, v: &mut Option<Eingabe>, run: &str, f: Fem) {
        ui.heading("Stahl-Beton-Verbundträger");
        ui.label(
            "EC4 · Generation 1 · Einfeldträger mit Vollbetonplatte. Keine Bemessungsfreigabe.",
        );
        if v.is_none() && ui.button("Verbundbemessung anlegen").clicked() {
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
                    for t in &mut e.traeger {
                        t.national = false;
                        t.stand.clear();
                        t.gv_stahl = 0.;
                        t.gv_beton = 0.;
                        t.gc = 0.;
                        t.gs = 0.;
                        t.gm = 0.;
                        t.acc = 0.;
                        t.cot = 0.;
                        t.nu = 0.;
                        t.rho_min = 0.;
                        t.gamma_g = 0.;
                        t.gamma_q = 0.;
                    }
                }
            }
            ui.checkbox(&mut e.probe, "Synthetische Rechenprobe");
        });
        ui.label(&e.norm);
        text(ui, "Bundesland wie EN 1990", &mut e.region);
        text(ui, "Bauaufsichtliche Geltung und Stichtag", &mut e.geltung);
        text(
            ui,
            "Anwendbare EC2-, EC3- und EC4-Ausgaben, NA und Abschnitte der Beiwerte",
            &mut e.parameter,
        );
        ui.horizontal_wrapped(|ui| {
            for (j, t) in e.traeger.iter().enumerate() {
                if ui
                    .selectable_value(&mut self.wahl, j, format!("{} · {}", j + 1, t.id))
                    .changed()
                {
                    self.fall = 0
                }
            }
            if ui.button("+ Träger").clicked() {
                self.wahl = e.traeger.len();
                e.traeger.push(Traeger::default())
            }
            if let Some(t) = e.traeger.get(self.wahl) {
                if ui.button("Kopie").clicked() {
                    let mut t = t.clone();
                    t.id.clear();
                    t.anteile.clear();
                    t.stand.clear();
                    t.gehalten = false;
                    t.details = false;
                    t.nutzung = false;
                    self.wahl = e.traeger.len();
                    e.traeger.push(t)
                }
            }
        });
        self.wahl = self.wahl.min(e.traeger.len().saturating_sub(1));
        let i = self.wahl;
        let Some(t) = e.traeger.get_mut(i) else {
            return;
        };
        let key = hash(&(i, &t, run));
        if self.weg.as_ref() == Some(&key) {
            if ui.button("Trägernachweis endgültig entfernen").clicked() {
                e.traeger.remove(i);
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
        ui.push_id(("verbund", i), |ui| bearbeiten(ui, t, s, e.land == "DE"));
        if before != *t {
            t.stand.clear()
        }
        let t = &e.traeger[i];
        match t.rechnen(e, s, run, f) {
            Err(x) => {
                ui.label(format!("Gesperrt · {x}"));
            }
            Ok(r) => {
                ergebnis(ui, &r, &mut self.fall);
                if r["reviewCurrent"] == false {
                    ui.label("Prüfstand offen oder veraltet.");
                    if ui
                        .button("Ansatz und Lastzuordnung für diesen Lauf bestätigen")
                        .clicked()
                    {
                        e.traeger[i].stand = t.key(e, run)
                    }
                }
            }
        }
    }
}
