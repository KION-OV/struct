use super::*;
use eframe::egui::{self, pos2, vec2, DragValue, Ui};
#[derive(Default)]
pub struct Sicht {
    index: usize,
    fall: usize,
    ort: usize,
    cache: Option<(String, Value)>,
    weg: bool,
}
fn feld(ui: &mut Ui, n: &str, v: &mut String) {
    ui.horizontal_wrapped(|ui| {
        ui.label(n);
        ui.text_edit_singleline(v);
    });
}
fn zahl(ui: &mut Ui, n: &str, v: &mut f64) {
    ui.horizontal_wrapped(|ui| {
        ui.label(n);
        ui.add(DragValue::new(v).speed(0.01).max_decimals(9));
    });
}
pub fn profil_ui(ui: &mut Ui, t: &mut Körper) {
    let mut ja = t.beton_gurt.is_some();
    if ui
        .checkbox(&mut ja, "EC2 · Plattenbalken mit oberem Gurt")
        .changed()
    {
        t.beton_gurt = ja.then(Gurt::default);
    }
    if let Some(g) = &mut t.beton_gurt {
        ui.label("b = mitwirkende Gesamtbreite, h = Gesamthöhe. Achse im Schwerpunkt anordnen. Gurtanteile in Plattenschalen und Eigengewicht ausschließen.");
        zahl(ui, "Steg m", &mut g.steg_m);
        zahl(ui, "Plattendicke m", &mut g.dicke_m);
        zahl(ui, "Saint-Venant J m⁴", &mut g.j_m4);
        feld(
            ui,
            "Nachweis Breite, J, Schwerpunkt und Lastabgrenzung",
            &mut g.beleg,
        );
        if let Ok([a, _, _, _]) = g.fem(t.b, t.h) {
            ui.label(format!(
                "Schwerpunkt {:.1} mm ab UK",
                500. * (g.steg_m * t.h * t.h
                    + (t.b - g.steg_m) * g.dicke_m * (2. * t.h - g.dicke_m))
                    / a
            ));
        }
    }
}
fn bild(ui: &mut Ui, q: &Q, r: &Balken) {
    let (rect, p) = ui.allocate_painter(vec2(ui.available_width(), 195.), egui::Sense::hover());
    let s = (175. / q.h).min((rect.rect.width() as f64 - 10.) / q.b);
    let at = |x: f64, y: f64| {
        pos2(
            rect.rect.center().x + (x * s) as f32,
            rect.rect.bottom() - 10. - (y * s) as f32,
        )
    };
    let ink = ui.visuals().text_color();
    let accent = ui.visuals().selection.bg_fill;
    let h = q.h - q.hf;
    let w = q.bw / 2.;
    let b = q.b / 2.;
    let path = [
        (-w, 0.),
        (w, 0.),
        (w, h),
        (b, h),
        (b, q.h),
        (-b, q.h),
        (-b, h),
        (-w, h),
        (-w, 0.),
    ];
    p.add(egui::Shape::line(
        path.map(|(x, y)| at(x, y)).to_vec(),
        egui::Stroke::new(1.5_f32, ink),
    ));
    p.line_segment([at(-b, q.y), at(b, q.y)], egui::Stroke::new(1_f32, accent));
    let x = w - r.deckung - r.buegel / 2.;
    let y = r.deckung + r.buegel / 2.;
    p.add(egui::Shape::line(
        [(-x, y), (x, y), (x, q.h - y), (-x, q.h - y), (-x, y)]
            .map(|(x, y)| at(x, y))
            .to_vec(),
        egui::Stroke::new((s * r.buegel).max(1.) as f32, accent),
    ));
    if let Some(detail) = &r.raum {
        if let Ok(staebe) = detail.staebe(r, q) {
            for bar in staebe {
                p.circle_filled(at(bar.y, bar.z), (s * bar.d / 2.).max(1.) as f32, ink);
            }
            if q.hf > 0. {
                let cut = r.deckung + detail.db / 2.;
                for sign in [-1., 1.] {
                    let lo = sign * (w + cut);
                    let hi = sign * (b - cut);
                    let bottom = h + cut;
                    let top = q.h - cut;
                    p.add(egui::Shape::line(
                        [
                            (lo, bottom),
                            (hi, bottom),
                            (hi, top),
                            (lo, top),
                            (lo, bottom),
                        ]
                        .map(|(x, y)| at(x, y))
                        .to_vec(),
                        egui::Stroke::new((s * detail.db).max(1.) as f32, accent),
                    ));
                }
                if detail.fugen.is_some() {
                    p.line_segment([at(-w, h), at(w, h)], egui::Stroke::new(2_f32, ink));
                }
            }
            ui.label("Lokale y-Achse nach rechts · z ab UK · tatsächliche Längsstäbe");
        } else {
            ui.label("Körbe und Grenzwerte vervollständigen.");
        }
    } else {
        for i in 0..2 {
            let n = r.anzahl[i].clamp(2, 100);
            for k in 0..n {
                p.circle_filled(
                    at(
                        (w - q.c[i]) * (2. * k as f64 / (n - 1) as f64 - 1.),
                        if i == 0 { q.c[i] } else { q.h - q.c[i] },
                    ),
                    (s * r.phi[i] / 2.).max(1.) as f32,
                    ink,
                );
            }
        }
        ui.label(format!("As unten / oben {:.0} / {:.0} mm² · Schwerpunkt {:.1} mm über UK · Schema ohne Seitenzulagen",q.bars[0],q.bars[1],q.y));
    }
}
fn edit(ui: &mut Ui, t: &mut Balken, s: &System, de: bool) {
    egui::ComboBox::from_label("FEM-Stab")
        .selected_text(&t.id)
        .show_ui(ui, |ui| {
            for a in s
                .teile
                .iter()
                .filter(|a| !a.flaeche && a.rolle == Rolle::Tragend)
            {
                ui.selectable_value(&mut t.id, a.id.clone(), &a.id);
            }
        });
    let mut aktiv = t.raum.is_some();
    if ui
        .checkbox(
            &mut aktiv,
            "Räumliches N–My–Mz, Torsionszellen und Gurtanschluss",
        )
        .changed()
    {
        t.raum = aktiv.then(Default::default);
    }
    let gurt = s
        .teile
        .iter()
        .any(|a| a.id == t.id && a.beton_gurt.is_some());
    if let Some(r) = &mut t.raum {
        ui.collapsing("Räumliche Bewehrung und Verbund", |ui| {
            raum_ui(ui, r, gurt)
        });
    }
    if let Some(a) = s
        .teile
        .iter()
        .find(|a| a.id == t.id && a.h > 0. && a.b > 0.)
    {
        bild(ui, &Q::neu(a, t), t)
    }
    ui.label("Querschnitt und T-Gurt im System ändern. My positiv bedeutet Zug oben. Werte in mm, MPa und mm².");
    ui.collapsing("Festigkeiten und Beiwerte", |ui| {
        feld(ui, "Baustoff, Alter, Quelle", &mut t.material);
        for (n, x) in [
            ("fck", &mut t.fck),
            ("fctm", &mut t.fctm),
            ("fct,eff", &mut t.fcteff),
            ("fctd", &mut t.fctd),
            ("αcc", &mut t.acc),
            ("γc", &mut t.gc),
            ("fyk", &mut t.fyk),
            ("γs", &mut t.gs),
        ] {
            zahl(ui, n, x)
        }
    });
    ui.collapsing("Längsstahl und Auflager", |ui| {
        feld(
            ui,
            "Deckung, Bewehrungsregeln, Verankerungsart",
            &mut t.detail,
        );
        zahl(ui, "Deckung bis Bügel", &mut t.deckung);
        zahl(ui, "Größtkorn", &mut t.korn);
        zahl(ui, "As,max / Ac", &mut t.rho_max);
        zahl(ui, "Mindestlänge in Ø (≥ 10)", &mut t.mind_l);
        for i in 0..2 {
            ui.push_id(i, |ui| {
                ui.strong(if i == 0 { "Unten" } else { "Oben" });
                ui.add(
                    DragValue::new(&mut t.anzahl[i])
                        .range(0..=100)
                        .suffix(" Stäbe"),
                );
                zahl(ui, "Ø", &mut t.phi[i]);
                zahl(ui, "As,min projektbezogen", &mut t.as_min[i]);
                zahl(ui, "η₁ Verbund", &mut t.verbund[i]);
                ui.strong(if i == 0 { "Auflager A" } else { "Auflager B" });
                zahl(ui, "Ab Rand bis Lagerlinie", &mut t.linie[i]);
                zahl(
                    ui,
                    "Vorhandene gerade Länge ab Rand, beide Lagen",
                    &mut t.anker[i],
                );
            });
        }
    });
    ui.collapsing("Schub, Torsion und Gurt", |ui| {
        if !de {
            for (x, n) in
                t.vr.iter_mut()
                    .zip(["CRd,c inkl. γ", "k₁ Schub", "vmin / (k^1,5 √fck)"])
            {
                zahl(ui, n, x)
            }
        }
        ui.label("Geschlossene zweischenklige Bügel. Torsionsseitenstahl zusätzlich je Stegseite.");
        for (n, x) in [
            ("Bügel Ø", &mut t.buegel),
            ("Bügelabstand", &mut t.abstand),
            ("Zulässiger Abstand", &mut t.achsgrenze),
            ("ρw,min", &mut t.rho_w),
            ("Hebelarm z", &mut t.z),
            ("cot θ", &mut t.cot),
            ("ν₁", &mut t.nu),
            ("tef", &mut t.tef),
            ("Seitenstahl mm²", &mut t.seiten_as),
            ("Gurtquerstahl mm²/m je Anschluss", &mut t.flansch_as),
            ("cot θf", &mut t.cot_f),
        ] {
            zahl(ui, n, x)
        }
    });
    ui.collapsing("Gebrauch und Zeitverlauf", |ui| {
        feld(
            ui,
            "Exposition, Lastalter, Zeit, Feuchte, Belege",
            &mut t.klima,
        );
        for (n, x) in [
            "Betondruck / fck kurz",
            "Betondruck / fck dauerhaft",
            "Stahl / fyk",
        ]
        .into_iter()
        .zip(&mut t.spann)
        {
            zahl(ui, n, x)
        }
        zahl(ui, "Rissgrenze mm", &mut t.wmax);
        zahl(ui, "kt", &mut t.kt);
        for (n, x) in ["k₁ k₂", "k₃", "k₄"].into_iter().zip(&mut t.riss) {
            zahl(ui, n, x)
        }
        zahl(ui, "Kriechzahl φ", &mut t.kriechen);
        zahl(ui, "Schwindverkürzung ‰", &mut t.schwinden);
        zahl(ui, "Grenze kurz mm", &mut t.grenze[0]);
        zahl(ui, "Grenze dauerhaft mm", &mut t.grenze[1]);
    });
    if de
        && ui
            .button("DE · vereinfachte NA-Werte für Schub und Riss einsetzen")
            .clicked()
    {
        t.nu = 0.75 * (1.1 - t.fck / 500.).min(1.);
        t.cot = 1.;
        t.cot_f = 1.;
        t.kt = 0.4;
        t.riss = [1., 0., 1. / 3.6];
        if t.fyk > 0. {
            t.rho_w = 0.16 * t.fctm / t.fyk;
        }
    }
}
impl Sicht {
    pub(crate) fn zeige_traeger(&mut self, index: usize) {
        *self = Self {
            index: index,
            ..Default::default()
        };
    }
    pub fn zeigen(
        &mut self,
        ui: &mut Ui,
        s: &System,
        v: &mut Option<Eingabe>,
        run: &str,
        fem: Option<(&Netz, &Lauf)>,
    ) {
        ui.heading("Stahlbetonträger · EC2");
        let Some(n) = &s.norm else {
            ui.label("Einwirkungen und Land festlegen.");
            return;
        };
        if n.probe {
            ui.strong("Synthetische Prüfannahmen · keine Projektgeltung");
        }
        if v.is_none() && ui.button("Trägerbemessung anlegen").clicked() {
            *v = Some(Default::default())
        }
        let Some(e) = v else { return };
        if e.land != n.country || e.region != n.region {
            ui.label("Bei Länderwechsel bisherigen Nachweis separat speichern. Nationale Werte werden zurückgesetzt.");
            if ui.button("Normkontext neu zuordnen").clicked() {
                if e.land != n.country {
                    for t in &mut e.traeger {
                        *t = Balken {
                            id: t.id.clone(),
                            ..Default::default()
                        };
                    }
                }
                e.land = n.country.clone();
                e.region = n.region.clone();
                e.norm = if e.land == "DE" { DE } else { AT }.into();
                e.geltung.clear();
                e.beleg.clear();
            }
        }
        ui.label(format!("{} · {} · {}", e.land, e.region, e.norm));
        feld(ui, "Geltung und Stichtag", &mut e.geltung);
        feld(
            ui,
            "Nationaler Anhang, Ausgabe und Abschnitte",
            &mut e.beleg,
        );
        if ui.button("+ Träger").clicked() {
            self.index = e.traeger.len();
            e.traeger.push(Default::default());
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
        ui.checkbox(&mut self.weg, "Nachweis entfernen");
        if self.weg && ui.button("Löschen bestätigen").clicked() {
            self.weg = false;
            e.traeger.remove(self.index);
            return;
        }
        let i = self.index;
        edit(ui, &mut e.traeger[i], s, e.land == "DE");
        let t = &e.traeger[i];
        if let Err(msg) = t.basis(e, s) {
            ui.label(msg);
            return;
        }
        let Some((m, l)) = fem.filter(|_| s.bestaetigt == run && !run.is_empty()) else {
            ui.label("Gesamtmodell bestätigen und rechnen.");
            return;
        };
        let key = t.key(e, run);
        if ui.button("Schnittgrößen auswerten").clicked()
            || t.stand == key && self.cache.as_ref().is_none_or(|(a, _)| a != &key)
        {
            self.cache = Some((
                key.clone(),
                t.rechnen(e, s, m, l).unwrap_or_else(|x| json!({"block":x})),
            ));
        }
        let Some((_, out)) = self.cache.as_ref().filter(|(k, _)| *k == key) else {
            ui.label("Geänderte Eingabe erneut auswerten.");
            return;
        };
        if let Some(x) = out["block"].as_str() {
            ui.label(x);
            return;
        }
        ui.label(format!(
            "Größtes berechnetes Verhältnis {:.3} · gesperrte Fälle {} · keine Freigabe",
            out["maxRatio"].as_f64().unwrap_or_default(),
            out["blockedCases"]
        ));
        ui.label(format!("Offen {}", out["open"]));
        if t.stand != key {
            if ui.button("Eingabestand für Bericht bestätigen").clicked() {
                e.traeger[i].stand = key;
            }
        } else if ui.button("Bestätigung zurücknehmen").clicked() {
            e.traeger[i].stand.clear();
        }
        let cases = out["cases"].as_array().unwrap();
        self.fall = self.fall.min(cases.len() - 1);
        egui::ComboBox::from_label("Fall")
            .selected_text(cases[self.fall]["case"].as_str().unwrap())
            .show_ui(ui, |ui| {
                for (i, c) in cases.iter().enumerate() {
                    if ui
                        .selectable_value(
                            &mut self.fall,
                            i,
                            format!("{} · {} · η {}", c["case"], c["kind"], c["peak"]),
                        )
                        .clicked()
                    {
                        self.ort = c["criticalSample"].as_u64().unwrap_or_default() as usize;
                    }
                }
            });
        let c = &cases[self.fall];
        ui.label(format!(
            "{} · Faktoren {} · Hinweise {}",
            c["kind"], c["factors"], c["issues"]
        ));
        let data = c["samples"].as_array().unwrap();
        self.ort = self.ort.min(data.len() - 1);
        if let Some(w) = c["deflection"]["chordMm"].as_array() {
            let max = c["deflection"]["maxAbsMm"].as_f64().unwrap();
            ui.label(format!(
                "Sehnendurchbiegung {max:.3} mm · Grenze {} mm",
                c["deflection"]["limitMm"]
            ));
            let (rect, p) =
                ui.allocate_painter(vec2(ui.available_width(), 84.), egui::Sense::hover());
            let pts = data
                .iter()
                .zip(w)
                .map(|(a, y)| {
                    pos2(
                        rect.rect.left()
                            + rect.rect.width()
                                * (a["xM"].as_f64().unwrap() / out["lengthM"].as_f64().unwrap())
                                    as f32,
                        rect.rect.center().y - 38. * (y.as_f64().unwrap() / max.max(1e-8)) as f32,
                    )
                })
                .collect();
            p.add(egui::Shape::line(
                pts,
                egui::Stroke::new(2_f32, ui.visuals().text_color()),
            ));
        }
        ui.add(egui::Slider::new(&mut self.ort, 0..=data.len() - 1).text("Station"));
        let a = &data[self.ort];
        ui.label(format!(
            "x {} m · {} · N, Vy, Vz, Mt, My, Mz {}",
            a["xM"], a["side"], a["values"]
        ));
        if let Some(x) = a["check"].get("positive") {
            ui.label(format!(
                "My zulässig {} bis {} kNm bei aktuellem N · VRd,max {} kN",
                a["check"]["negative"]["my"], x["my"], a["check"]["shear"]["VRdMax"]
            ));
        }
        if a["check"]["wk"].is_array() {
            ui.label(format!(
                "Rissbreite unten / oben {} mm · Stahl {} MPa",
                a["check"]["wk"], a["check"]["sigma"]
            ));
        }
        if let Some(zellen) = a["check"]["cells"].as_array() {
            ui.label(format!(
                "N / My / Mz · Soll {} · integriert {}",
                a["check"]["target"], a["check"]["resultant"]
            ));
            for x in zellen {
                ui.label(format!(
                    "Teil {} · Mt {:.3} kNm · Fluss {:.2} N/mm",
                    x["cell"],
                    x["MtKNm"].as_f64().unwrap_or_default(),
                    x["flowNmm"].as_f64().unwrap_or_default()
                ));
            }
            if let Some(sides) = a["connection"]["sides"].as_array() {
                for x in sides {
                    ui.label(format!(
                        "Gurt {} · ΔF {:.2} kN · As kombiniert {:.0} mm²/m · η {:.3}",
                        x["side"],
                        x["deltaKN"].as_f64().unwrap_or_default(),
                        x["AsCombined"].as_f64().unwrap_or_default(),
                        x["ratio"].as_f64().unwrap_or_default()
                    ));
                }
            }
            if a["connection"]["joint"].is_object() {
                ui.label(format!(
                    "Fuge vEd / vRd in MPa · {} / {}",
                    a["connection"]["joint"]["vEdi"], a["connection"]["joint"]["vRdi"]
                ));
            }
            if a["check"]["service"].is_object() {
                ui.label(format!(
                    "Rissabschätzung je Teil mm {} · seitlich max. {} mm",
                    a["check"]["service"]["wk"], c["deflection"]["horizontal"]["maxMm"]
                ));
            }
        }
        ui.collapsing("Detailwerte des Schnitts", |ui| {
            ui.monospace(serde_json::to_string_pretty(a).unwrap());
        });
    }
}

fn raum_ui(ui: &mut Ui, r: &mut raum::Raum, gurt: bool) {
    ui.label("Räumlich · geschlossene Körbe, cot θ = cot θf = 1. Stegseitenstäbe ersetzen den pauschalen Seitenstahl.");
    feld(
        ui,
        "EC2-Abschnitte, Beleg für Teilung und Grenzen",
        &mut r.quelle,
    );
    ui.add(
        DragValue::new(&mut r.seitlich)
            .range(0..=15)
            .suffix(" Stäbe je Stegseite zwischen den Ecken"),
    );
    for (n, x) in [
        ("Seitenstab Ø", &mut r.ds),
        ("Hebelarm quer mm", &mut r.zy),
        ("Max. Umfangsteilung mm", &mut r.pitch),
        ("Stahldehngrenze ‰", &mut r.eps_max),
        ("Grenze seitliche Verformung mm", &mut r.lateral),
        ("GZG Torsionsschub MPa", &mut r.sigma_t),
        ("GZG elastische Verwindung mrad/m", &mut r.twist),
    ] {
        zahl(ui, n, x)
    }
    if !gurt {
        return;
    }
    ui.label("Je Gurtüberstand ein eigener geschlossener Korb. Deckung ab Teilrand. Verbundstahl und Gurtquerstahl müssen zusätzlich verfügbar sein.");
    for (i, label) in ["unten", "oben"].into_iter().enumerate() {
        ui.add(
            DragValue::new(&mut r.lagen[i])
                .range(0..=40)
                .suffix(format!(" Längsstäbe {label} pro Überstand")),
        );
    }
    for (n, x) in [
        ("Gurtlängsstahl Ø", &mut r.df),
        ("Gurtbügel Ø", &mut r.db),
        ("Gurtbügelteilung mm", &mut r.sf),
        ("Gurt tef mm", &mut r.tf),
        ("Max. Δx nach 6.2.4 in m", &mut r.ausbreitung),
    ] {
        zahl(ui, n, x)
    }
    zahl(ui, "Querbiegestahl erforderlich −y mm²/m", &mut r.quer[0]);
    zahl(ui, "Querbiegestahl erforderlich +y mm²/m", &mut r.quer[1]);
    let mut on = r.fugen.is_some();
    if ui
        .checkbox(&mut on, "Betonierfuge unter Platte über Stegbreite · 6.2.5")
        .changed()
    {
        r.fugen = on.then(Default::default)
    }
    if let Some(j) = &mut r.fugen {
        feld(ui, "Rauigkeit und Herstellung", &mut j.art);
        feld(
            ui,
            "Beleg, Ausgabe, Verankerung und Gleichzeitigkeit",
            &mut j.beleg,
        );
        ui.checkbox(&mut j.glatt, "Sehr glatt · ohne Adhäsion");
        ui.checkbox(&mut j.riss, "Gerissen · ohne Adhäsion");
        for (n, x) in [
            ("c", &mut j.c),
            ("μ", &mut j.mu),
            ("σn MPa · Druck positiv", &mut j.normal),
            ("α Verbundstahl °", &mut j.alpha),
            ("Eigener Fugenstahl mm²/m", &mut j.stahl),
            ("ν Fuge", &mut j.nu),
            ("β oberer Kraftanteil", &mut j.beta),
        ] {
            zahl(ui, n, x)
        }
    } else {
        ui.label("Monolithische Ausführung ohne horizontale Arbeitsfuge.");
    }
}
