use super::*;
use eframe::egui::*;
#[derive(Default)]
pub struct Sicht {
    index: usize,
    sprung_pfahl: Option<usize>,
    wahl: usize,
    fall: usize,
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

fn zahlen<const N: usize>(ui: &mut Ui, a: &mut [f64; N], namen: [&str; N]) {
    for (x, label) in a.iter_mut().zip(namen) {
        zahl(ui, label, x)
    }
}
fn bild(ui: &mut Ui, g: &Gruppe, werte: Option<&Value>) {
    let [x, y, _] = g.platte;
    if !pos(x) || !pos(y) {
        return;
    }
    let (r, _) = ui.allocate_exact_size(vec2(ui.available_width(), 245.), Sense::hover());
    let p = ui.painter_at(r);
    let farbe = ui.visuals().text_color();
    let k = ((r.width() - 16.).max(1.) / x as f32).min(212. / y as f32);
    let ort = |x: f64, y: f64| r.center() + vec2(x as f32 * k, -(y as f32) * k);
    let a = ort(-x / 2., y / 2.);
    let b = ort(x / 2., -y / 2.);
    p.rect_stroke(
        Rect::from_min_max(a, b),
        0.,
        Stroke::new(1_f32, farbe),
        StrokeKind::Inside,
    );
    for v in g.knoten.values() {
        let [x, y, _] = minus(*v, g.ort);
        p.circle_filled(ort(x, y), 3., Color32::LIGHT_BLUE);
    }
    for (i, q) in g.pfaehle.iter().enumerate() {
        let xy = ort(q.xy[0], q.xy[1]);
        let t = g.typen.iter().find(|t| t.name == q.typ);
        let n = werte.and_then(|v| v["piles"][i]["headCompression"].as_f64());
        let c = if n.is_some_and(|x| x < 0.) {
            Color32::from_rgb(220, 126, 37)
        } else {
            farbe
        };
        p.circle_stroke(
            xy,
            t.map_or(3., |v| (v.d as f32 * k * 0.5).max(2.)),
            Stroke::new(1.7_f32, c),
        );
        p.text(
            xy,
            Align2::CENTER_CENTER,
            &q.id,
            FontId::proportional(11.),
            c,
        );
        if let Some(n) = n {
            p.text(
                xy + vec2(0., 11.),
                Align2::CENTER_TOP,
                format!("{n:.1}"),
                FontId::proportional(11.),
                c,
            );
        }
    }
    ui.label("Grundriss · +Y oben · Blau FEM-Lager · Kopfkraft in kN, Zug orange");
}
fn typ(ui: &mut Ui, t: &mut Typ) {
    text(ui, "Typ · Bohrpfahl", &mut t.name);
    zahl(ui, "Durchmesser m", &mut t.d);
    zahl(ui, "Länge ab Kopf m", &mut t.l);
    zahl(ui, "Axiale Steifigkeit kN/m", &mut t.kz);
    zahl(ui, "Horizontale Steifigkeit je Richtung kN/m", &mut t.kh);
    text(
        ui,
        "Gutachten / statische Lastversuche · IDs, Interpretation, ξ und Widerstände",
        &mut t.quelle,
    );
    if t.versuche.is_empty() {
        zahl(ui, "Spitze Rb,k kN", &mut t.rb);
        zahl(ui, "Positiver Mantel Rs,k kN", &mut t.rs);
    } else {
        zahlen(ui, &mut t.xi, ["ξ1 Mittel", "ξ2 Minimum"]);
        let mut i = 0;
        t.versuche.retain_mut(|a| {
            i += 1;
            ui.push_id(i, |ui| {
                zahl(ui, "Druckversuch Rc,m kN", a);
                !ui.button("Versuch entfernen").clicked()
            })
            .inner
        });
    }
    if ui
        .add_enabled(
            t.rb == 0. && t.rs == 0.,
            Button::new("+ Druckversuch · alternativ zu Rb und Rs"),
        )
        .clicked()
    {
        t.versuche.push(0.)
    }
    zahl(ui, "Zug Rt,k kN", &mut t.rt);
    zahl(ui, "Quer Rh,k kN", &mut t.rh);
    text(
        ui,
        "Negative Mantelreibung · Neutralpunkt, Schichten oder Entfall",
        &mut t.schaft,
    );
    let mut i = 0;
    t.negativ.retain_mut(|a| {
        i += 1;
        ui.push_id(("zone", i), |ui| {
            zahl(ui, "Von Tiefe m", &mut a.oben);
            zahl(ui, "Bis Tiefe m", &mut a.unten);
            zahl(ui, "τ negativ als Betrag kPa", &mut a.tau);
            !ui.button("Zone entfernen").clicked()
        })
        .inner
    });
    if ui.button("+ negative Mantelreibung").clicked() {
        t.negativ.push(Default::default())
    }
    ui.label(format!("Mantelzug nach unten {:.2} kN", t.drag()));
    text(
        ui,
        "Material und Querschnittsnachweis · zulässige Interaktion, Bettungsbeleg",
        &mut t.beton,
    );
    zahlen(
        ui,
        &mut t.innen,
        ["Druck NRd kN", "Zug NRd kN", "VRd kN", "MRd kNm"],
    );
    zahl(
        ui,
        "Ersatzhebel Mmax/H aus Bettungsrechnung m",
        &mut t.hebel,
    );
}
fn faelle(ui: &mut Ui, g: &mut Gruppe, m: &Netz, s: &System, wahl: &mut usize) {
    if ui
        .button("Fehlende STR-, GZG- und GEO-Stellungen anlegen")
        .clicked()
    {
        for k in m.design.iter().filter(|d| familie(d.kind)) {
            for geo in [false, true] {
                if geo && k.kind != "ULS_STR"
                    || g.faelle.iter().any(|a| a.geo == geo && a.vorlage == k.case)
                {
                    continue;
                }
                g.faelle.push(Fall {
                    name: if geo {
                        format!("GEO · {}", k.case)
                    } else {
                        k.case.clone()
                    },
                    vorlage: k.case.clone(),
                    geo,
                    beton: if k.kind.starts_with("SLS") { 1. } else { 0. },
                    ..Default::default()
                });
            }
        }
    }
    if g.faelle.is_empty() {
        return;
    }
    *wahl = (*wahl).min(g.faelle.len() - 1);
    ComboBox::from_label("Situation")
        .selected_text(&g.faelle[*wahl].name)
        .show_ui(ui, |ui| {
            for (i, f) in g.faelle.iter().enumerate() {
                ui.selectable_value(wahl, i, &f.name);
            }
        });
    if ui.button("Weitere Situation aus Kopie").clicked() {
        let mut f = g.faelle[*wahl].clone();
        f.name.clear();
        f.beleg.clear();
        g.faelle.push(f);
        *wahl = g.faelle.len() - 1;
    }
    if ui.button("Situation entfernen").clicked() {
        g.faelle.remove(*wahl);
        return;
    }
    let f = &mut g.faelle[*wahl];
    text(ui, "Eindeutiger Name", &mut f.name);
    text(
        ui,
        "Bemessungssituation · Bauzustand, Dauer und Wasser",
        &mut f.situation,
    );
    text(
        ui,
        "Nachweis · Faktoren, Ausgabe, Abschnitte und Zusatzlast",
        &mut f.beleg,
    );
    ui.label(format!(
        "{} · Basis {}",
        if f.geo {
            "Eigene GEO-Faktoren"
        } else {
            "Direkte FEM-Reaktionen"
        },
        f.vorlage
    ));
    if let Some(k) = m.design.iter().find(|k| k.case == f.vorlage) {
        ui.label(format!("{} · {:?}", k.kind, k.factors));
    } else {
        ui.label("Fall fehlt · löschen und neu anlegen");
    }
    zahl(ui, "Faktor Kopfplatte", &mut f.beton);
    optional(
        ui,
        "Faktor negative Mantelreibung · 0 bei Entfall",
        &mut f.negativ,
    );
    optional(
        ui,
        "Zentrische Zusatzkraft im Endzustand kN · abwärts positiv",
        &mut f.zusatz,
    );
    if f.geo {
        ui.label("GEO · endgültige Multiplikatoren einschließlich ψ. Keine erneute Gewichtung der STR-Kombination.");
        for k in s.faelle() {
            let mut x = f.faktoren.get(&k).copied();
            optional(ui, &k, &mut x);
            if let Some(x) = x {
                f.faktoren.insert(k, x);
            } else {
                f.faktoren.remove(&k);
            }
        }
        if ui.button("GEO-Faktoren zurücksetzen").clicked() {
            f.faktoren.clear()
        }
        ui.label("Nur Faktoren der verwendeten Widerstandsanteile sind erforderlich.");
        zahlen(
            ui,
            &mut f.widerstand,
            ["γ Spitze", "γ Mantel", "γ Druck gesamt", "γ Zug", "γ Quer"],
        );
        zahlen(
            ui,
            &mut f.reduktion,
            [
                "Gruppenfaktor Druck",
                "Gruppenfaktor Zug",
                "Gruppenfaktor Quer",
            ],
        );
        zahlen(
            ui,
            &mut f.gruppe,
            ["Block Rd Druck kN", "Block Rd Zug kN", "Block Rd quer kN"],
        );
    }
}
fn eingabe(
    ui: &mut Ui,
    g: &mut Gruppe,
    s: &System,
    run: &str,
    m: Option<&Netz>,
    wahl: &mut usize,
    sprung_pfahl: &mut Option<usize>,
) {
    text(ui, "Gruppenkennung", &mut g.id);
    bild(ui, g, None);
    ui.collapsing("Gutachten und Modellgrenzen",|ui|{
text(ui,"Gutachten · Nummer, Ausgabe, Bohrungen, Wasser und Pfahlart",&mut g.gutachten);
text(ui,"Lastabgrenzung · Oberbau, Platte, Pfahlgewicht und Auftrieb",&mut g.lastbeleg);
text(ui,"Bettung, Gültigkeitsbereich, Interaktion und freie Setzungen",&mut g.steifigkeit);
text(ui,"Gruppe und Block · Beleg für Widerstände und Interaktionshülle",&mut g.block);
text(ui,"Verformungsgrenzen · Quelle und Nutzung",&mut g.toleranz);
ui.checkbox(&mut g.modell,"Starre Platte, gelenkige Köpfe, Oberbaureaktionen ohne Platte, keine doppelte Eigenlast oder Mantelreibung");
});
    ui.collapsing("Kopfplatte und FEM-Lager", |ui| {
        zahlen(ui, &mut g.ort, ["Mitte X m", "Mitte Y m", "Pfahlkopf Z m"]);
        zahlen(ui, &mut g.platte, ["Breite X m", "Länge Y m", "Dicke m"]);
        zahl(ui, "Wichte kN/m³", &mut g.wichte);
        zahl(ui, "Freier Rand m", &mut g.rand);
        zahl(ui, "Lichter Abstand m", &mut g.abstand);
        zahlen(
            ui,
            &mut g.grenzen,
            [
                "|s| mm",
                "Verschiebung horizontal mm",
                "|Δs| mm",
                "Neigung und β rad",
            ],
        );
        if let Some(m) = m {
            if g.bindung != run {
                ui.label("Lager für den aktuellen Stand neu zuordnen");
            }
            if ui.button("Auswahl leeren").clicked() {
                g.knoten.clear();
                g.bindung.clear()
            }
            if g.bindung == run || g.knoten.is_empty() {
                if crate::polster::gruppieren(ui, m, &mut g.knoten) {
                    g.bindung = run.into();
                }
                for k in &m.lager {
                    if crate::polster::einzelwert(m, *k).is_err() {
                        continue;
                    }
                    let p = m.punkte[*k];
                    let mut aktiv = g.knoten.contains_key(k);
                    if ui.checkbox(&mut aktiv, format!("K{k} · {p:?}")).changed() {
                        if aktiv {
                            g.knoten.insert(*k, p);
                            g.bindung = run.into()
                        } else {
                            g.knoten.remove(k);
                        }
                    }
                }
            }
        }
    });
    ui.collapsing("Pfahltypen und Widerstände", |ui| {
        let mut i = 0;
        g.typen.retain_mut(|t| {
            i += 1;
            ui.push_id(i, |ui| {
                typ(ui, t);
                !ui.button("Typ entfernen").clicked()
            })
            .inner
        });
        if ui.button("+ Typ").clicked() {
            g.typen.push(Default::default())
        }
    });
    CollapsingHeader::new("Pfahlköpfe relativ zur Plattenmitte")
        .open(sprung_pfahl.is_some().then_some(true))
        .show(ui, |ui| {
            let mut i = 0;
            g.pfaehle.retain_mut(|p| {
                i += 1;
                ui.push_id(i, |ui| {
                    if *sprung_pfahl == Some(i - 1) {
                        ui.scroll_to_cursor(Some(Align::Center));
                        *sprung_pfahl = None;
                    }
                    text(ui, "Pfahl-ID", &mut p.id);
                    ComboBox::from_label("Typ")
                        .selected_text(&p.typ)
                        .show_ui(ui, |ui| {
                            for t in &g.typen {
                                ui.selectable_value(&mut p.typ, t.name.clone(), &t.name);
                            }
                        });
                    zahlen(ui, &mut p.xy, ["X m", "Y m"]);
                    optional(
                        ui,
                        "Freie Setzung mm · abwärts positiv, ggf. 0",
                        &mut p.frei,
                    );
                    !ui.button("Pfahl entfernen").clicked()
                })
                .inner
            });
            if ui.button("+ Pfahl").clicked() {
                g.pfaehle.push(Default::default())
            }
        });
    ui.collapsing("Wechselseitige Nachgiebigkeit", |ui| {
        ui.label("Nicht eingetragene Paare sind entkoppelt. Annahme im Bettungsbeleg begründen.");
        let mut i = 0;
        g.paare.retain_mut(|p| {
            i += 1;
            ui.push_id(i, |ui| {
                for (id, x) in [("A", &mut p.a), ("B", &mut p.b)] {
                    ComboBox::from_label(id)
                        .selected_text(&*x)
                        .show_ui(ui, |ui| {
                            for q in &g.pfaehle {
                                ui.selectable_value(x, q.id.clone(), &q.id);
                            }
                        });
                }
                zahl(ui, "α vertikal", &mut p.az);
                zahl(ui, "α horizontal", &mut p.ah);
                !ui.button("Paar entfernen").clicked()
            })
            .inner
        });
        if ui.button("+ Paar").clicked() {
            g.paare.push(Default::default())
        }
    });
    if let Some(m) = m {
        ui.collapsing("Situationen und Einwirkungen", |ui| {
            faelle(ui, g, m, s, wahl)
        });
    }
}

fn ergebnis(ui: &mut Ui, g: &Gruppe, x: &Value, fall: &mut usize) {
    if let Some(b) = x["block"].as_str() {
        ui.colored_label(ui.visuals().error_fg_color, b);
        return;
    }
    for item in x["open"].as_array().into_iter().flatten() {
        ui.label(item.as_str().unwrap_or_default());
    }
    if x["exceeded"] == true {
        ui.colored_label(ui.visuals().error_fg_color, "Grenzen überschritten");
    }
    if x["blockedCases"] == true {
        ui.colored_label(ui.visuals().error_fg_color, "Gesperrte Situationen prüfen");
    }
    for item in x["missing"].as_array().into_iter().flatten() {
        ui.label(format!("Offen · {}", item.as_str().unwrap_or_default()));
    }
    for (art, a) in x["maxima"].as_object().into_iter().flatten() {
        ui.label(format!(
            "{art} · {} · η {:.3}",
            a[0],
            a[1].as_f64().unwrap_or_default()
        ));
    }
    let faelle = x["cases"].as_array().unwrap();
    *fall = (*fall).min(faelle.len() - 1);
    ComboBox::from_label("Ergebnis")
        .selected_text(faelle[*fall]["name"].as_str().unwrap_or_default())
        .show_ui(ui, |ui| {
            for (i, f) in faelle.iter().enumerate() {
                ui.selectable_value(fall, i, f["name"].as_str().unwrap_or_default());
            }
        });
    let f = &faelle[*fall];
    if let Some(b) = f["block"].as_str() {
        ui.colored_label(ui.visuals().error_fg_color, b);
        return;
    }
    bild(ui, g, Some(f));
    ui.label(format!(
        "{} · η {:.4}",
        f["kind"],
        f["ratio"].as_f64().unwrap_or_default()
    ));
    for p in f["piles"].as_array().into_iter().flatten() {
        let val = |k: &str| p[k].as_f64().unwrap_or_default();
        ui.label(format!(
            "{} · N {:.2} · H {:.2} · Mantelzug {:.2} kN",
            p["id"],
            val("headCompression"),
            val("transverse"),
            val("downdragKN")
        ));
    }
    ui.collapsing("Reaktionen, Gleichgewicht, Pfähle und Gruppe", |ui| {
        ui.monospace(serde_json::to_string_pretty(f).unwrap());
    });
}
impl Sicht {
    pub fn zeigen(
        &mut self,
        ui: &mut Ui,
        s: &System,
        v: &mut Option<Eingabe>,
        run: &str,
        fem: Option<(&Netz, &Lauf)>,
    ) {
        ui.heading("Pfahlgruppen · EC7");
        ui.label("Lotrechte Bohrpfähle · gelenkige Köpfe · starre Kopfplatte · keine Freigabe");
        let Some(n) = &s.norm else {
            ui.label("Normgrundlage im Gesamtmodell anlegen.");
            return;
        };
        if n.probe {
            ui.strong("Synthetische Prüfannahmen");
        }
        if v.is_none() && ui.button("Tiefgründung anlegen").clicked() {
            *v = Some(Default::default())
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
            e.geltung.clear();
        }
        text(
            ui,
            "Geltung · Landesrecht, Ausgaben, Abschnitte und Stichtag",
            &mut e.geltung,
        );
        if ui.button("+ Pfahlgruppe").clicked() {
            self.index = e.gruppen.len();
            e.gruppen.push(Default::default())
        }
        if e.gruppen.is_empty() {
            return;
        }
        self.index = self.index.min(e.gruppen.len() - 1);
        ui.horizontal_wrapped(|ui| {
            for (i, g) in e.gruppen.iter().enumerate() {
                ui.selectable_value(&mut self.index, i, format!("{} · {}", i + 1, g.id));
            }
        });
        if ui.button("Gruppe entfernen").clicked() {
            e.gruppen.remove(self.index);
            self.vorschau = None;
            return;
        }
        eingabe(
            ui,
            &mut e.gruppen[self.index],
            s,
            run,
            fem.map(|f| f.0),
            &mut self.wahl,
            &mut self.sprung_pfahl,
        );
        let Some((m, l)) = fem else {
            ui.label("Bestätigten FEM-Lauf laden.");
            return;
        };
        let g = &e.gruppen[self.index];
        let key = g.key(e, run);
        ui.label(if g.stand == key {
            "Eingabestand bestätigt"
        } else {
            "Eingabe oder Zuordnung offen"
        });
        if ui.button("Lastverteilung und Nachweise rechnen").clicked() {
            self.vorschau = Some((
                key.clone(),
                g.rechnen(e, s, run, m, l)
                    .unwrap_or_else(|x| json!({"block":x})),
            ))
        }
        if let Some((_, x)) = self.vorschau.as_ref().filter(|(k, _)| *k == key) {
            ergebnis(ui, g, x, &mut self.fall);
            if x["blockedCases"] == false
                && ui
                    .button("Eingabestand bestätigen · offene Punkte bleiben")
                    .clicked()
            {
                e.gruppen[self.index].stand = key
            }
        }
    }
}

impl Sicht {
    pub(crate) fn sprung(&mut self, i: usize, daten: Option<&Eingabe>) {
        let Some((index, pfahl)) = daten.and_then(|v| v.ziel(i)) else {
            return;
        };
        self.index = index;
        self.sprung_pfahl = pfahl;
        self.wahl = 0;
        self.fall = 0
    }
}
