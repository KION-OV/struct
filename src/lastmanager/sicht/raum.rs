use super::super::feld::{Gebiet, Platte};
use super::*;
use eframe::egui::{vec2, Color32, Pos2, Sense, Stroke};

fn kontur(ui: &mut Ui, p: &mut Vec<XY>) {
    let mut neu = None;
    let mut weg = None;
    for (i, q) in p.iter_mut().enumerate() {
        ui.push_id(i, |ui| {
            ui.horizontal_wrapped(|ui| {
                ui.label(format!("{}", i + 1));
                for (j, a) in q.iter_mut().enumerate() {
                    ui.add(
                        DragValue::new(a)
                            .prefix(if j == 0 { "x " } else { "y " })
                            .max_decimals(6)
                            .speed(0.01),
                    );
                }
                if ui
                    .small_button("+")
                    .on_hover_text("Ecke dahinter einfügen")
                    .clicked()
                {
                    neu = Some(i)
                }
                if ui
                    .small_button("×")
                    .on_hover_text("Ecke entfernen")
                    .clicked()
                {
                    weg = Some(i)
                }
            });
        });
    }
    if let Some(i) = weg {
        p.remove(i);
    } else if let Some(i) = neu {
        let q = p[i];
        let b = p[(i + 1) % p.len()];
        p.insert(i + 1, [(q[0] + b[0]) / 2., (q[1] + b[1]) / 2.]);
    }
    if ui.button("+ Ecke in m").clicked() {
        p.push(p.last().copied().unwrap_or_default())
    }
    pruefwert(ui, Gebiet::neu(p).map(|g| g.flaeche), "m² vor Öffnungen");
}
pub(in crate::lastmanager) fn grundriss(
    ui: &mut Ui,
    raum: &Raum,
    s: &System,
    plan_y: bool,
    extras: &[Extra],
) -> Option<XY> {
    let ringe = raum
        .traeger
        .iter()
        .filter_map(|id| s.teile.iter().find(|t| t.id == *id))
        .filter_map(|t| crate::polygon::ringe(t).ok())
        .collect::<Vec<_>>();
    let mut lo = [f64::INFINITY; 2];
    let mut hi = [f64::NEG_INFINITY; 2];
    let mut punkte = raum.rand.clone();
    if punkte.len() < 3 {
        punkte.extend(ringe.iter().flatten().flatten().map(|q| [q[0], q[1]]))
    }
    for p in &punkte {
        for j in 0..2 {
            lo[j] = lo[j].min(p[j]);
            hi[j] = hi[j].max(p[j])
        }
    }
    if !lo.iter().chain(&hi).all(|x| x.is_finite()) || hi == lo {
        return None;
    }
    let (antwort, zeichner) =
        ui.allocate_painter(vec2(ui.available_width().max(80.), 170.), Sense::click());
    let r = antwort.rect;
    let farbe = Color32::from_rgb(0, 116, 129);
    let richtung_y = if plan_y { 1. } else { -1. };
    let m = f64::min(
        (r.width() as f64 - 24.) / (hi[0] - lo[0]).max(0.0001),
        (r.height() as f64 - 24.) / (hi[1] - lo[1]).max(0.0001),
    );
    let mitte = [(lo[0] + hi[0]) / 2., (lo[1] + hi[1]) / 2.];
    let ort = |p: XY| {
        r.center()
            + vec2(
                ((p[0] - mitte[0]) * m) as f32,
                ((p[1] - mitte[1]) * m * richtung_y) as f32,
            )
    };
    let welt = |p: Pos2| {
        [
            mitte[0] + (p.x - r.center().x) as f64 / m,
            mitte[1] + (p.y - r.center().y) as f64 / m * richtung_y,
        ]
    };
    zeichner.rect_filled(r, 5., ui.visuals().faint_bg_color);
    let rand = |q: Vec<Pos2>, s: Stroke| {
        if q.len() >= 2 {
            zeichner.add(egui::Shape::closed_line(q, s));
        }
    };
    for platte in &ringe {
        for (i, v) in platte.iter().enumerate() {
            rand(
                v.iter().map(|p| ort([p[0], p[1]])).collect(),
                Stroke::new(1.3_f32, if i == 0 { Color32::GRAY } else { WARNUNG }),
            );
        }
    }
    rand(
        raum.rand.iter().copied().map(ort).collect(),
        Stroke::new(2_f32, farbe),
    );
    for &p in &raum.rand {
        zeichner.circle_filled(ort(p), 2.6, farbe);
    }
    for a in extras {
        match a.form {
            Form::Einzelkraft | Form::Rechteck | Form::Kategorie => {
                zeichner.circle_stroke(ort(a.ort), 4., Stroke::new(2_f32, WARNUNG));
                if a.form != Form::Einzelkraft {
                    if let Ok(v) = a.rechteck() {
                        rand(
                            v.into_iter().map(ort).collect(),
                            Stroke::new(1.5_f32, WARNUNG),
                        )
                    }
                }
            }
            Form::Teilflaeche => rand(
                a.rand.iter().copied().map(ort).collect(),
                Stroke::new(2_f32, WARNUNG),
            ),
            Form::Raum => {}
        }
    }
    if let Some(p) = antwort.hover_pos() {
        let [x, y] = welt(p);
        antwort
            .clone()
            .on_hover_text(format!("x {x:.3} m · y {y:.3} m"));
    }
    antwort
        .clicked()
        .then(|| antwort.interact_pointer_pos().map(welt))
        .flatten()
}
fn zusatz(
    ui: &mut Ui,
    r: &mut Raum,
    s: &System,
    plan_y: bool,
    land: &str,
    klasse: Option<&Nutzung>,
    aus: &mut usize,
) {
    ui.strong("Weitere Lasten und örtliche Stellungen");
    ui.horizontal_wrapped(|ui| {
        for (form, name) in [
            (Form::Raum, "+ Flächenlast"),
            (Form::Teilflaeche, "+ Teilfläche"),
            (Form::Einzelkraft, "+ Punktlast"),
            (Form::Rechteck, "+ Aufstandsfläche"),
            (Form::Kategorie, "+ Qk-Stellung"),
        ] {
            if ui
                .add_enabled(
                    form != Form::Kategorie || klasse.is_some_and(|k| k.einzelkn.is_some()),
                    egui::Button::new(name),
                )
                .clicked()
            {
                *aus = r.ergaenzung.len();
                let mut e = Extra {
                    form,
                    ..Default::default()
                };
                if form == Form::Kategorie {
                    e.art = Art::Q;
                    if land == "DE" && klasse.is_some_and(|k| !k.tabelle.is_empty()) {
                        e.abmessung = [0.05; 2];
                    }
                }
                r.ergaenzung.push(e);
            }
        }
    });
    if r.ergaenzung.is_empty() {
        return;
    }
    auswahl(
        ui,
        "Zusatz",
        aus,
        r.ergaenzung
            .iter()
            .map(|z| format!("{} · {}", z.fall, z.name))
            .collect(),
    );
    let form = r.ergaenzung[*aus].form;
    let punkt = if form != Form::Raum {
        ui.small(if form == Form::Teilflaeche {
            "In die Skizze klicken, um eine Ecke hinzuzufügen."
        } else {
            "In die Skizze klicken, um den Angriffspunkt zu setzen."
        });
        grundriss(ui, r, s, plan_y, std::slice::from_ref(&r.ergaenzung[*aus]))
    } else {
        None
    };
    let z = &mut r.ergaenzung[*aus];
    if let Some(q) = punkt {
        if form == Form::Teilflaeche {
            z.rand.push(q)
        } else {
            z.ort = q
        }
    }
    text(ui, "Bezeichnung", &mut z.name);
    fall(ui, "Fall", &mut z.fall, s);
    if form != Form::Kategorie {
        ui.horizontal_wrapped(|ui| {
            ui.selectable_value(&mut z.art, Art::G, "G · ständig");
            ui.selectable_value(&mut z.art, Art::Q, "Q · veränderlich");
        });
        if matches!(form, Form::Raum | Form::Teilflaeche) {
            zahl(ui, "Vertikallast nach unten", &mut z.wert, " kN/m²")
        } else {
            zahl(ui, "Kraft nach unten", &mut z.wert, " kN")
        }
    } else {
        if let Some(q) = klasse.and_then(|k| k.einzelkn) {
            ui.label(format!("Qk {q:.3} kN · eigene Alternative zur Flächenlast"));
        } else {
            warnung(ui, "In der Nutzungskategorie fehlt Qk.")
        }
    }
    if form == Form::Teilflaeche {
        ui.push_id("teil", |ui| kontur(ui, &mut z.rand));
    }
    if matches!(form, Form::Einzelkraft | Form::Kategorie | Form::Rechteck) {
        zahl(ui, "X", &mut z.ort[0], " m");
        zahl(ui, "Y", &mut z.ort[1], " m");
        ui.small("Z folgt der Mittelfläche der empfangenden Platte.");
        if form != Form::Einzelkraft {
            zahl(ui, "Breite", &mut z.abmessung[0], " m");
            zahl(ui, "Länge", &mut z.abmessung[1], " m");
            zahl(ui, "Drehung von +X nach +Y", &mut z.winkel, "°");
        } else {
            ui.small("Einzelkraft am FE-Knoten. Örtliche Spitzen sind vom Netz abhängig.");
        }
    }
    belegfeld(ui, "Quelle und Laststellung", &mut z.quelle);
    ui.horizontal_wrapped(|ui| {
        if ui.button("Stellung kopieren").clicked() {
            let mut k = r.ergaenzung[*aus].clone();
            k.fall.clear();
            k.name.clear();
            *aus = r.ergaenzung.len();
            r.ergaenzung.push(k)
        }
        if ui.button("Zusatz entfernen").clicked() {
            r.ergaenzung.remove(*aus);
        }
    });
}
impl Sicht {
    fn planbuch(&mut self, ui: &mut Ui, b: &mut Buch, s: &System, p: &Plan) {
        if p.raeume.is_empty() {
            ui.small("Keine geschlossenen PLAN-Räume erkannt. Eine Lastfläche manuell anlegen oder die ausgewählte Decke als Vorlage nehmen.");
            return;
        }
        let frei: Vec<_> = p
            .raeume
            .iter()
            .filter(|q| {
                !b.raeume
                    .iter()
                    .any(|r| r.plan.as_ref().is_some_and(|a| a.key == q.key))
            })
            .collect();
        if frei.is_empty() {
            ui.small("Alle PLAN-Raumbezüge sind im Lastbuch.");
            return;
        }
        let eindeutig = frei.iter().filter(|q| q.offen.is_empty()).count();
        if ui
            .add_enabled(
                eindeutig > 0,
                egui::Button::new(format!("{eindeutig} eindeutige PLAN-Räume ergänzen")),
            )
            .clicked()
        {
            self.raum = b.raeume.len();
            for q in frei.iter().filter(|q| q.offen.is_empty()) {
                b.raeume.push(Raum::aus_plan(p, q, s));
            }
            self.vielfach.clear();
            self.meldung = Some(Ok(
                "Räume übernommen. Decken, Öffnungen und Nutzung jeder Fläche prüfen.".into(),
            ));
        }
        ui.collapsing(
            format!("PLAN-Raumbuch · {} weitere Einträge", frei.len()),
            |ui| {
                for (i, q) in frei.iter().enumerate() {
                    ui.push_id(i, |ui| {
                        let geschoss = p.ebenen.get(q.geschoss).map_or("offen", String::as_str);
                        ui.label(format!(
                            "{geschoss} · {} · {} · {:.3} m²",
                            q.titel(),
                            q.nutzung,
                            q.flaeche
                        ));
                        if !q.offen.is_empty() {
                            warnung(ui, &q.offen)
                        }
                        if !q.hinweis.is_empty() {
                            ui.small(&q.hinweis);
                        }
                        if !q.key.is_empty()
                            && ui.button("Im Lastbuch zuordnen").clicked()
                            && !b
                                .raeume
                                .iter()
                                .any(|r| r.plan.as_ref().is_some_and(|x| x.key == q.key))
                        {
                            self.raum = b.raeume.len();
                            b.raeume.push(Raum::aus_plan(p, q, s))
                        }
                    });
                }
            },
        );
    }
    fn liste(&mut self, ui: &mut Ui, b: &mut Buch) {
        self.raum = self.raum.min(b.raeume.len() - 1);
        let bisher = self.raum;
        ui.horizontal_wrapped(|ui| {
            if ui.button("Vorheriger").clicked() {
                self.raum = self.raum.saturating_sub(1)
            }
            ui.label(format!("{} / {}", self.raum + 1, b.raeume.len()));
            if ui.button("Nächster").clicked() {
                self.raum = (self.raum + 1).min(b.raeume.len() - 1)
            }
        });
        let ebenen: BTreeSet<_> = b.raeume.iter().map(|r| r.geschoss.as_str()).collect();
        aussuchen(
            ui,
            "Geschoss",
            &mut self.geschoss,
            ebenen.into_iter(),
            "Alle",
        );
        ui.add(
            TextEdit::singleline(&mut self.filter)
                .desired_width(f32::INFINITY)
                .hint_text("Nummer, Name oder Nutzung"),
        );
        let passende: Vec<_> = b
            .raeume
            .iter()
            .enumerate()
            .filter(|(_, r)| {
                (self.geschoss.is_empty() || r.geschoss == self.geschoss)
                    && format!("{} {} {}", r.titel(), r.nutzung, r.klasse)
                        .to_lowercase()
                        .contains(&self.filter.to_lowercase())
            })
            .map(|(i, _)| i)
            .collect();
        egui::ScrollArea::vertical()
            .id_salt("raumauswahl")
            .max_height(155.)
            .show(ui, |ui| {
                for &j in &passende {
                    let r = &b.raeume[j];
                    ui.push_id(j, |ui| {
                        ui.horizontal_wrapped(|ui| {
                            let mut v = self.vielfach.contains(&j);
                            if ui
                                .checkbox(&mut v, "")
                                .on_hover_text("Für die gemeinsame Zuweisung markieren")
                                .changed()
                            {
                                if v {
                                    self.vielfach.insert(j);
                                } else {
                                    self.vielfach.remove(&j);
                                }
                            }
                            let last = if r.ausgenommen {
                                "ausgenommen"
                            } else if r.klasse.is_empty() {
                                "ohne Nutzung"
                            } else {
                                &r.klasse
                            };
                            if ui
                                .selectable_label(self.raum == j, format!("{} · {last}", r.titel()))
                                .clicked()
                            {
                                self.raum = j
                            }
                        });
                    });
                }
            });
        ui.horizontal_wrapped(|ui| {
            if ui
                .small_button(format!("{} markieren", passende.len()))
                .clicked()
            {
                self.vielfach.extend(passende)
            }
            if ui.small_button("Auswahl aufheben").clicked() {
                self.vielfach.clear()
            }
        });
        self.vielfach.retain(|i| *i < b.raeume.len());
        if !self.vielfach.is_empty() {
            let quelle = &b.raeume[self.raum];
            let a = quelle.aufbau.clone();
            let k = quelle.klasse.clone();
            ui.menu_button(format!("{} markierten Räumen zuweisen …",self.vielfach.len()),|ui|{
                ui.set_width(245.);
                ui.label("Die markierten Räume erhalten die gewählte Zuordnung des aktuellen Raums. Abweichende Laststellungen und Empfänger bleiben unverändert.");
                for (text,aufbau,klasse) in [(format!("Aufbau · {a}"),true,false),(format!("Nutzung · {k}"),false,true),("Beides anwenden".into(),true,true)]{
                    if ui.add_enabled((!aufbau||!a.is_empty())&&(!klasse||!k.is_empty()),egui::Button::new(text)).clicked(){
                        for &j in &self.vielfach {
                            if !b.raeume[j].ausgenommen {
                                if aufbau {b.raeume[j].aufbau=a.clone();}
                                if klasse {b.raeume[j].klasse=k.clone();}
                            }
                        }
                        self.vielfach.clear();ui.close_menu();
                    }
                }
            });
        }
        if self.raum != bisher {
            self.zusatz = 0
        }
    }
    pub(super) fn raum(
        &mut self,
        ui: &mut Ui,
        b: &mut Buch,
        s: &mut System,
        p: &Plan,
        wahl: &mut Option<String>,
    ) {
        ui.strong("Raumbuch und Lastflächen");
        self.planbuch(ui, b, s, p);
        let ausgewaehlt = wahl
            .as_ref()
            .and_then(|id| s.teile.iter().find(|t| t.id == *id))
            .and_then(|t| Platte::neu(t).ok().map(|q| (t, q)));
        ui.horizontal_wrapped(|ui| {
            if ui.button("+ Eigene Fläche").clicked() {
                self.raum = b.raeume.len();
                let mut r = Raum::default();
                if let Some((t, _)) = &ausgewaehlt {
                    r.geschoss = t.geschoss.clone();
                    r.traeger.insert(t.id.clone());
                }
                b.raeume.push(r);
            }
            if let Some((t, q)) = &ausgewaehlt {
                if ui.button("+ Aus gewählter Platte").clicked() {
                    self.raum = b.raeume.len();
                    b.raeume.push(Raum {
                        geschoss: t.geschoss.clone(),
                        traeger: BTreeSet::from([t.id.clone()]),
                        rand: q.grundriss(),
                        ..Default::default()
                    })
                }
            }
        });
        if b.raeume.is_empty() {
            return;
        }
        self.liste(ui, b);
        self.serien.stellungen(ui, b, s, p, self.raum);
        let r = &mut b.raeume[self.raum];
        ui.separator();
        ui.strong(r.titel());
        if let Some(alt) = r.plan.clone() {
            let q = p.raeume.iter().find(|q| q.key == alt.key);
            ui.label(format!(
                "PLAN · {} · Belag {} · {:.3} m²",
                alt.revision, alt.belag, alt.flaeche
            ));
            ui.collapsing("Quellbezug", |ui| {
                ui.small(format!("{} · {}\n{}", alt.key, alt.slot, alt.digest));
            });
            if let Some(q) = q {
                if !q.hinweis.is_empty() {
                    ui.small(&q.hinweis);
                }
                if !q.offen.is_empty() {
                    warnung(ui, &q.offen)
                }
                let neu = Ursprung::neu(p, q);
                if alt != neu || r.rand != q.punkte {
                    ui.label(format!(
                        "Aktuell · {} · {} · {:.3} m²",
                        q.titel(),
                        q.nutzung,
                        q.flaeche
                    ));
                    ui.small("Lastansätze und bisherige Empfänger bleiben erhalten.");
                    if q.offen.is_empty()
                        && ui
                            .button("Innenrand und Raumangaben aktualisieren")
                            .clicked()
                    {
                        r.plan = Some(neu.clone());
                        r.rand = q.punkte.clone();
                        r.nummer = q.nummer.clone();
                        r.name = q.name.clone();
                        r.nutzung = q.nutzung.clone();
                        r.lokal.clear();
                        r.geschoss = p.ebenen.get(q.geschoss).cloned().unwrap_or_default()
                    }
                    if alt != neu
                        && ui
                            .button("Lokale Kontur mit aktueller Revision verknüpfen")
                            .clicked()
                    {
                        r.plan = Some(neu);
                        r.lokal.clear()
                    }
                }
            } else {
                warnung(ui, "Raumbezug fehlt im aktuellen PLAN-Stand.")
            }
            belegfeld(
                ui,
                "Abweichung vom PLAN-Innenrand, falls erforderlich",
                &mut r.lokal,
            );
            if ui
                .add_enabled(
                    beleg(&r.lokal),
                    egui::Button::new("PLAN-Bezug begründet lösen"),
                )
                .clicked()
            {
                r.lokal = format!("Bisher {} · {} · {}", alt.key, alt.revision, r.lokal);
                r.plan = None;
            }
        }
        text(ui, "Raumnummer oder Flächenkennung", &mut r.nummer);
        text(ui, "Raumname", &mut r.name);
        text(ui, "Geschoss des Raums", &mut r.geschoss);
        text(ui, "Tatsächliche Nutzung", &mut r.nutzung);
        ui.checkbox(
            &mut r.ausgenommen,
            "Raum in der Lastbilanz begründet ausnehmen",
        );
        belegfeld(
            ui,
            "Besonderheiten, Abzüge oder Ausschluss",
            &mut r.begruendung,
        );
        if !r.ausgenommen {
            aussuchen(
                ui,
                "Aufbau G",
                &mut r.aufbau,
                b.aufbauten.iter().map(|g| g.name.as_str()),
                "Kein Aufbau",
            );
            if let Some(g) = b
                .aufbauten
                .iter()
                .find(|g| g.name == r.aufbau && !g.name.is_empty())
            {
                pruefwert(ui, g.berechnen(), "kN/m² · gk");
            }
            aussuchen(
                ui,
                "Nutzung Q",
                &mut r.klasse,
                b.klassen.iter().map(|k| k.name.as_str()),
                "Keine Nutzung",
            );
            let klasse = b
                .klassen
                .iter()
                .find(|k| k.name == r.klasse && !k.name.is_empty());
            if let Some(k) = klasse {
                ui.label(format!(
                    "{} · qk {} · Fall {}",
                    k.kategorie,
                    k.qk.map_or("offen".into(), |x| format!("{x:.3} kN/m²")),
                    k.fall
                ));
                fall(ui, "Abweichende Stellung", &mut r.stellung, s);
            }
            let plan_y = p.pfad.is_some();
            ui.small("Grün zeigt den Raum, grau den Plattenrand und orange die Aussparungen.");
            if let Some(punkt) = grundriss(ui, r, s, plan_y, &r.ergaenzung) {
                if r.plan.is_none() {
                    r.rand.push(punkt)
                }
            }
            if r.plan.is_none() {
                ui.small("Klicke in die Skizze, um die Kontur zu ergänzen.");
            }
            ui.collapsing("Grundriss in m bearbeiten", |ui| kontur(ui, &mut r.rand));
            ui.label(format!(
                "{} Empfänger · auf die Mittelflächen projiziert",
                r.traeger.len()
            ));
            for id in r.traeger.clone() {
                ui.horizontal_wrapped(|ui| {
                    if ui
                        .selectable_label(wahl.as_deref() == Some(&id), &id)
                        .clicked()
                    {
                        *wahl = Some(id.clone())
                    }
                    if ui.small_button("Lösen").clicked() {
                        r.traeger.remove(&id);
                    }
                });
            }
            ui.menu_button("Tragende Platte hinzufügen", |ui| {
                for t in s
                    .teile
                    .iter()
                    .filter(|t| t.flaeche && t.rolle == Rolle::Tragend)
                {
                    if Platte::neu(t).is_err() {
                        continue;
                    }
                    if ui.button(format!("{} · {}", t.geschoss, t.id)).clicked() {
                        r.traeger.insert(t.id.clone());
                        *wahl = Some(t.id.clone());
                        ui.close_menu()
                    }
                }
            });
            if let Some((t, _)) = ausgewaehlt {
                if !r.traeger.contains(&t.id)
                    && ui.button("Ausgewählte 3D-Platte zuordnen").clicked()
                {
                    r.traeger.insert(t.id.clone());
                }
            }
            if r.traeger.is_empty() && r.plan.is_some() {
                ui.collapsing("Keine passende Platte vorhanden?",|ui|{
                    ui.small("Bei einem Anbau ohne PLAN-Platte kannst du den geschlossenen Wandzug als Vorlage für eine neue lokale Platte prüfen.");
                    match r.platte_vorschlagen(s,p){
                        Err(e)=>warnung(ui,&e),
                        Ok(t)=>{
                            let kontur=t.kontur.iter().map(|[x,y,_]|format!("({x:.3} / {y:.3})")).collect::<Vec<_>>().join(" → ");
                            ui.label(format!("{} · Höhe {:.3} m · Dicke {:.3} m · {}\n{kontur}",t.id,t.kontur[0][2],t.b,t.material));
                            ui.small(&t.grund);
                            warnung(ui,&t.offen);
                            if ui.button("Lokale Platte zur Prüfung anlegen").clicked(){
                                r.traeger.insert(t.id.clone());
                                *wahl=Some(t.id.clone());
                                s.teile.push(t);
                                self.meldung=Some(Ok("Platte im lokalen Entwurf. Unter Bauteile prüfen und Eigengewicht gesondert ansetzen.".into()));
                            }
                        }
                    }
                });
            }
            if let Some(id) = r.traeger.first() {
                if ui.button("Raum in 3D zeigen").clicked() {
                    *wahl = Some(id.clone());
                    let f = if !r.stellung.is_empty() {
                        r.stellung.clone()
                    } else {
                        klasse.map(|k| k.fall.clone()).unwrap_or_default()
                    };
                    self.sprung = Some((self.raum, f));
                }
            }
            ui.separator();
            zusatz(ui, r, s, plan_y, &b.land, klasse, &mut self.zusatz);
        }
        let mut weg = false;
        ui.menu_button("Raum aus Lastbuch entfernen …", |ui| {
            ui.label("Alle Zuweisungen dieses Raums aus dem Entwurf entfernen?");
            if ui.button("Raum entfernen").clicked() {
                weg = true;
                ui.close_menu()
            }
        });
        if weg {
            b.raeume.remove(self.raum);
            self.vielfach.clear();
            self.zusatz = 0
        }
    }
}
