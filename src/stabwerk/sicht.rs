use super::*;
use eframe::egui::*;
#[derive(Default)]
pub struct Sicht {
    wahl: usize,
    fall: usize,
    weg: Option<String>,
    a: f64,
    h: f64,
    cache: Option<(String, R<Value>)>,
}
fn text(ui: &mut Ui, k: &str, v: &mut String) {
    ui.label(k);
    ui.add(TextEdit::singleline(v).desired_width(ui.available_width()));
}
fn n(ui: &mut Ui, k: &str, x: &mut f64) {
    ui.label(k);
    ui.add(DragValue::new(x).speed(0.01).max_decimals(7));
}
fn zahl(ui: &mut Ui, k: &str, x: &mut usize) {
    ui.label(k);
    ui.add(DragValue::new(x));
}
fn p(ui: &mut Ui, k: &str, x: &mut [f64]) {
    ui.horizontal_wrapped(|ui| {
        ui.label(k);
        for a in x {
            ui.add(DragValue::new(a).speed(0.01).max_decimals(9));
        }
    });
}
fn punkt(ui: &mut Ui, k: &str, i: &mut usize, orte: &[Knoten]) {
    ui.label(k);
    ComboBox::from_id_salt(k)
        .selected_text(orte.get(*i).map_or("Knoten wählen", |a| &a.name))
        .show_ui(ui, |ui| {
            for (j, a) in orte.iter().enumerate() {
                ui.selectable_value(i, j, format!("{} · {}", j + 1, a.name));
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
                e.beleg.clear();
                e.regeln = Regeln::default();
                for m in &mut e.modelle {
                    m.stand.clear();
                    m.fachlich = false
                }
            }
        }
        ui.checkbox(&mut e.probe, "Synthetische Prüfannahmen");
    });
    ui.label(&e.norm);
    text(ui, "Bundesland", &mut e.region);
    text(
        ui,
        "Anwendung, Stichtag und Landesvorschrift",
        &mut e.geltung,
    );
    text(
        ui,
        "NA mit Ausgabe und Abschnitten zu 3, 6 und 8",
        &mut e.beleg,
    );
    let de = e.land == "DE";
    if de
        && ui
            .button("DE · Normalbeton, ständige / vorübergehende Situation")
            .clicked()
    {
        e.regeln = Regeln::de()
    }
    if !de {
        ui.label("AT · nationale und projektbezogene Werte mit Herkunft eintragen.");
    }
    let r = &mut e.regeln;
    ui.add_enabled_ui(!de, |ui| {
        ui.horizontal_wrapped(|ui| {
            n(ui, "γC", &mut r.gc);
            n(ui, "γS", &mut r.gs);
            n(ui, "αcc", &mut r.acc);
            n(ui, "αct Verbund", &mut r.act);
        });
        p(ui, "ν′ parallel / quer / stark", &mut r.nu);
        p(
            ui,
            "Effektive Faktoren CCC / CCT / CTT inkl. ν′",
            &mut r.knoten,
        );
        ui.horizontal_wrapped(|ui| {
            n(ui, "η1 mäßig", &mut r.verbund);
            n(ui, "α5 Querzug", &mut r.quer);
            n(
                ui,
                "fcd-Anteil ohne belegten Spaltzug (0 sperrt)",
                &mut r.ohne_spalt,
            );
        });
    });
}
fn druck(ui: &mut Ui, k: &mut Platte) {
    p(ui, "Druckrichtung x/y · Einheitsvektor", &mut k.normal);
    p(ui, "Platte und Tiefe quer zur Ebene mm", &mut k.breite);
    p(ui, "Ausmitten mm · Wirkungslinie im Knoten", &mut k.ex);
    p(ui, "Verfügbare Verteilmaße mm", &mut k.verteilung);
    n(ui, "Verteilungshöhe mm", &mut k.tiefe);
    p(
        ui,
        "Belegte Spaltzugkräfte in beiden Richtungen kN",
        &mut k.spaltbedarf,
    );
    p(ui, "Spaltbewehrung mm²", &mut k.spalt);
    text(
        ui,
        "Zentrische Projektion, Abstände und Gleichlast belegen",
        &mut k.beleg,
    );
}
fn geometrie(ui: &mut Ui, m: &mut Modell) {
    text(ui, "Abschnittsname", &mut m.name);
    text(ui, "Bauteilkennung / PLAN-Bezug", &mut m.bauteil);
    ui.checkbox(
        &mut m.konsole,
        "Konsole · volle Last ohne Querkraftabminderung",
    );
    text(
        ui,
        "Lastpfad, reale Abmessungen, Grenzen und Steifigkeitsansatz",
        &mut m.geometrie,
    );
    text(
        ui,
        "Stahl, Querbewehrung und Verankerungsplan",
        &mut m.bewehrung,
    );
    text(
        ui,
        "Knoten, Ränder, Öffnungen und Anschlussdetails",
        &mut m.details,
    );
    ui.horizontal_wrapped(|ui| {
        n(ui, "fck MPa", &mut m.fck);
        n(ui, "fctk,0.05", &mut m.fctk);
        n(ui, "fyk", &mut m.fyk);
        n(ui, "Ecm MPa", &mut m.ecm);
        n(ui, "Dicke mm", &mut m.dicke);
        n(ui, "Deckung mm", &mut m.deckung);
        n(ui, "Korn mm", &mut m.korn);
    });
    ui.strong("Knoten und Druckflächen");
    if ui.button("+ Knoten").clicked() {
        m.knoten.push(Knoten {
            name: format!("K{}", m.knoten.len() + 1),
            ..Default::default()
        })
    }
    let letzter = m.knoten.len().saturating_sub(1);
    let genutzt = m.staebe.iter().any(|a| a.a == letzter || a.b == letzter)
        || m.quellen
            .iter()
            .any(|q| q.ziel == letzter || q.paar == Some(letzter))
        || m.faelle
            .iter()
            .any(|f| f.lasten.iter().any(|l| l.ziel == letzter));
    if !genutzt
        && !m.knoten.is_empty()
        && ui
            .small_button("Letzten unbenutzten Knoten entfernen")
            .clicked()
    {
        m.knoten.pop();
    }
    for (i, k) in m.knoten.iter_mut().enumerate() {
        CollapsingHeader::new(format!(
            "{} · {} · {:.3} / {:.3} m",
            i + 1,
            k.name,
            k.p[0],
            k.p[1]
        ))
        .id_salt(("k", i))
        .show(ui, |ui| {
            text(ui, "Name", &mut k.name);
            p(ui, "x/y in m", &mut k.p);
            ui.horizontal_wrapped(|ui| {
                ui.checkbox(&mut k.fest[0], "x fest");
                ui.checkbox(&mut k.fest[1], "y fest");
            });
            text(ui, "Knotennachweis, Anschluss und Querzug", &mut k.beleg);
            ui.checkbox(&mut k.anker, "Reiner Zuganschluss");
            let mut aktiv = k.pressung.is_some();
            if ui
                .checkbox(&mut aktiv, "Druckfläche / Teilflächenpressung")
                .changed()
            {
                k.pressung = aktiv.then(Platte::default)
            }
            if let Some(p) = &mut k.pressung {
                druck(ui, p)
            }
        });
    }
    ui.strong("Streben und Zugbänder");
    ui.horizontal_wrapped(|ui| {
        for (k, zug) in [("+ Druckstrebe", false), ("+ Zugband", true)] {
            if ui.button(k).clicked() {
                m.staebe.push(Stab {
                    zug,
                    b: 1,
                    ..Default::default()
                })
            }
        }
    });
    let mut i = 0;
    m.staebe.retain_mut(|s| {
        i += 1;
        let mut weg = false;
        CollapsingHeader::new(format!(
            "{} · {} · {} → {}",
            i,
            if s.zug { "Zug" } else { "Druck" },
            s.a.saturating_add(1),
            s.b.saturating_add(1)
        ))
        .id_salt(("stab", i))
        .show(ui, |ui| {
            punkt(ui, "Anfang", &mut s.a, &m.knoten);
            punkt(ui, "Ende", &mut s.b, &m.knoten);
            ui.checkbox(&mut s.zug, "Zugband");
            if s.zug {
                ui.horizontal_wrapped(|ui| {
                    zahl(ui, "Stäbe", &mut s.anzahl);
                    n(ui, "Ø mm", &mut s.d);
                });
                p(ui, "Verankerung ab Knotenanfang A/B mm", &mut s.laenge);
                ui.checkbox(&mut s.gut, "Gute Verbundbedingungen nachgewiesen");
                ui.checkbox(&mut s.querzug, "Querzug im Verankerungsbereich");
            } else {
                ui.horizontal_wrapped(|ui| {
                    for (j, k) in ["Parallel zu Rissen", "Kreuzt Risse", "Stark gerissen"]
                        .iter()
                        .enumerate()
                    {
                        ui.selectable_value(&mut s.risse, j, *k);
                    }
                });
                p(ui, "Wirksame Breite A/B mm", &mut s.breite);
                n(ui, "Ausbreitungsbreite b mm", &mut s.ausbreitung);
                if s.breite.iter().any(|v| *v < s.ausbreitung) {
                    n(ui, "H nach Bild 6.25 mm", &mut s.hoehe);
                    if s.ausbreitung > s.hoehe / 2. {
                        n(ui, "h nach 6.59 mm · nur AT", &mut s.h_at);
                    }
                    p(ui, "Querbewehrung A/B mm²", &mut s.quer_as);
                }
            }
            text(
                ui,
                "Geometrie, Risszustand bzw. Verankerung belegen",
                &mut s.beleg,
            );
            weg = ui.small_button("Stab entfernen").clicked();
        });
        !weg
    });
    if ui.button("+ Rechtecköffnung").clicked() {
        m.oeffnungen.push([0.; 4]);
    }
    let mut i = 0;
    m.oeffnungen.retain_mut(|r| {
        i += 1;
        ui.push_id(("loch", i), |ui| {
            p(ui, "x min/max, y min/max in m", r);
            !ui.small_button("Öffnung entfernen").clicked()
        })
        .inner
    });
}

fn quellen(ui: &mut Ui, m: &mut Modell, s: &System, f: Fem) {
    ui.strong("Gleichzeitige Randlasten");
    ui.add_enabled_ui(m.quellen.is_empty() && m.faelle.is_empty(), |ui| {
        ui.checkbox(&mut m.fem, "Alle ULS_STR aus dem Gesamtmodell");
    });
    ui.label("Zum Wechseln die bisherigen Lasten entfernen oder ein weiteres Modell anlegen.");
    if m.fem {
        p(ui, "Ursprung XYZ m", &mut m.null);
        p(ui, "Einheitsachse x", &mut m.x);
        p(ui, "Einheitsachse y", &mut m.y);
        if ui.button("+ FEM-Quelle").clicked() {
            m.quellen.push(Quelle {
                lager: usize::MAX,
                ..Default::default()
            })
        }
        let mut i = 0;
        m.quellen.retain_mut(|q|{
 i+=1;ui.push_id(("quelle",i),|ui|{
 ui.separator();
 punkt(ui,"Ziel",&mut q.ziel,&m.knoten);
 let mut aktiv=q.paar.is_some();
 if ui.checkbox(&mut aktiv,"Moment durch Kräftepaar übertragen").changed(){q.paar=aktiv.then_some(0)}
 if let Some(j)=&mut q.paar{punkt(ui,"Zweiter Knoten",j,&m.knoten)}
 if ui.checkbox(&mut q.schnitt,"Stabschnitt statt Auflager").changed(){q.umkehren=false}
 if q.schnitt{
 ComboBox::from_id_salt("stab").selected_text(&q.id).show_ui(ui,|ui|{
 for t in s.teile.iter().filter(|a|!a.flaeche){ui.selectable_value(&mut q.id,t.id.clone(),&t.id);}
 });
 n(ui,"Station ab A in m",&mut q.station);
 ui.checkbox(&mut q.links,"Grenzwert x− statt x+ bei Sprung");
 ui.label("Schnittwirkung auf den linken Stabteil, lokale Achsen wie im Stabschnitt.");
 }else if let Some((netz,_))=f{
 ComboBox::from_id_salt("lager").selected_text(if q.lager==usize::MAX{"Auflager wählen".into()}else{format!("Knoten {} · {:?}",q.lager,q.ort)}).show_ui(ui,|ui|{
 for &j in &netz.lager{if ui.selectable_label(q.lager==j,format!("{j} · {:?}",netz.punkte[j])).clicked(){q.lager=j;q.ort=netz.punkte[j];}}
 });
 ui.label("Reaktion auf das Tragwerk. Für die Belastung des Auflagerkörpers umkehren.");
 }
 ui.checkbox(&mut q.umkehren,"Gegenwirkung verwenden");
 text(ui,"Freischnitt, Vorzeichen und Übertragung",&mut q.beleg);
 !ui.small_button("Quelle entfernen").clicked()
 }).inner
 });
    } else {
        if ui.button("+ Manueller STR-Fall").clicked() {
            m.faelle.push(Lastfall::default())
        }
        let mut i = 0;
        m.faelle.retain_mut(|a| {
            i += 1;
            ui.push_id(("fall", i), |ui| {
                text(ui, "Fallname", &mut a.name);
                text(ui, "Quelle und vollständige Kombination", &mut a.beleg);
                if ui.button("+ Knotenlast").clicked() {
                    a.lasten.push(Last::default())
                }
                let mut j = 0;
                a.lasten.retain_mut(|v| {
                    j += 1;
                    ui.push_id(j, |ui| {
                        punkt(ui, "Knoten", &mut v.ziel, &m.knoten);
                        p(ui, "Fx / Fy kN", &mut v.f);
                        !ui.small_button("Last entfernen").clicked()
                    })
                    .inner
                });
                !ui.small_button("Fall entfernen").clicked()
            })
            .inner
        });
    }
}
fn bild(ui: &mut Ui, m: &Modell, fall: &Value) {
    if m.knoten.len() < 2 {
        return;
    }
    let mut lo = [f64::INFINITY; 2];
    let mut hi = [f64::NEG_INFINITY; 2];
    for a in m.knoten.iter().map(|k| k.p).chain(
        m.oeffnungen
            .iter()
            .flat_map(|&[a, b, c, d]| [[a, c], [b, d]]),
    ) {
        for j in 0..2 {
            lo[j] = lo[j].min(a[j]);
            hi[j] = hi[j].max(a[j]);
        }
    }
    let (r, _) = ui.allocate_exact_size(vec2(ui.available_width(), 270.), Sense::hover());
    let g = ui.painter_at(r);
    let fg = ui.visuals().text_color();
    let dx = diff(hi, lo);
    let scale =
        ((r.width() - 72.).max(1.) / dx[0].max(0.01) as f32).min(202. / dx[1].max(0.01) as f32);
    let pos = |a: P| {
        r.center()
            + vec2(
                (a[0] - lo[0] - dx[0] / 2.) as f32,
                (hi[1] - a[1] - dx[1] / 2.) as f32,
            ) * scale
    };
    for &[x, y, z, t] in &m.oeffnungen {
        let r = Rect::from_two_pos(pos([x, z]), pos([y, t]));
        g.rect_filled(r, 0., ui.visuals().warn_fg_color.gamma_multiply(0.23));
        g.text(
            r.center(),
            Align2::CENTER_CENTER,
            "Öffnung",
            FontId::default(),
            fg,
        );
    }
    let sol = &fall["check"]["solution"];
    for (i, s) in m.staebe.iter().enumerate() {
        let (Some(a), Some(b)) = (m.knoten.get(s.a), m.knoten.get(s.b)) else {
            continue;
        };
        let (a, b) = (pos(a.p), pos(b.p));
        let n = (b - a).normalized().rot90();
        let farbe = if s.zug {
            ui.visuals().hyperlink_color
        } else {
            ui.visuals().warn_fg_color
        };
        if !s.zug && a != b {
            let [x, y] = s.breite.map(|q| n * scale * q as f32 / 2000.);
            g.add(Shape::convex_polygon(
                vec![a + x, b + y, b - y, a - x],
                farbe.gamma_multiply(0.25),
                Stroke::NONE,
            ));
        }
        g.line_segment([a, b], Stroke::new(2_f32, farbe));
        let label = sol["kraefte"][i]
            .as_f64()
            .map_or_else(|| format!("{}", i + 1), |f| format!("{} · {f:.1}", i + 1));
        g.text(
            a + (b - a) * 0.5,
            Align2::CENTER_BOTTOM,
            label,
            FontId::default(),
            fg,
        );
    }
    for (i, k) in m.knoten.iter().enumerate() {
        let a = pos(k.p);
        g.circle_filled(a, 3., fg);
        g.text(
            a + vec2(4., 4.),
            Align2::LEFT_TOP,
            format!(
                "{}{}",
                i + 1,
                if k.fest.contains(&true) { " △" } else { "" }
            ),
            FontId::default(),
            fg,
        );
        for (last, col) in [
            (&fall["loads"][i], ui.visuals().error_fg_color),
            (&sol["reaktionen"][i], fg),
        ] {
            if let (Some(x), Some(y)) = (last[0].as_f64(), last[1].as_f64()) {
                if x.hypot(y) > 1e-6 {
                    let v = vec2(x as f32, -y as f32).normalized() * 25.;
                    g.arrow(a - v, v, Stroke::new(1.5_f32, col));
                }
            }
        }
    }
    ui.label(format!(
        "{scale:.1} Bildpunkte/m · Blau Zug, Orange Druck · Kräfte kN · Pfeile zeigen die Richtung"
    ));
}
fn ergebnis(ui: &mut Ui, m: &Modell, r: &Value, fall: &mut usize) {
    let cases = r["cases"].as_array().unwrap();
    *fall = (*fall).min(cases.len() - 1);
    if ui.button("Größten Quotienten anzeigen").clicked() {
        *fall = r["governingIndex"].as_u64().unwrap() as usize;
    }
    ComboBox::from_id_salt("fallwahl")
        .selected_text(cases[*fall]["case"].as_str().unwrap())
        .show_ui(ui, |ui| {
            for (j, a) in cases.iter().enumerate() {
                ui.selectable_value(
                    fall,
                    j,
                    format!(
                        "{} · {} · η {}",
                        a["case"],
                        if a["check"]["criteriaMet"] == true {
                            "lokal erfüllt"
                        } else {
                            "offen"
                        },
                        a["check"]["eta"]
                    ),
                );
            }
        });
    let c = &cases[*fall];
    bild(ui, m, c);
    let q = &c["check"];
    if let Some(x) = q["blocked"].as_str() {
        ui.label(x);
        return;
    }
    ui.label(format!(
        "Redundanzgrad {} · Rest Fx / Fy / M {}",
        r["redundancy"], q["solution"]["bilanz"]
    ));
    for k in ["issues", "open"] {
        for x in q[k].as_array().unwrap() {
            ui.colored_label(ui.visuals().warn_fg_color, x.as_str().unwrap());
        }
    }
    for (i, s) in q["members"].as_array().unwrap().iter().enumerate() {
        ui.collapsing(
            format!(
                "Stab {} · {:.2} kN · {}",
                i + 1,
                s["N"].as_f64().unwrap(),
                if m.staebe[i].zug {
                    "Zugband"
                } else {
                    "Druckstrebe"
                }
            ),
            |ui| {
                if let Some(a) = s["lbd"].as_f64() {
                    ui.label(format!(
                        "As erforderlich {:.1} mm² · lbd {:.1} mm",
                        s["requiredAs"].as_f64().unwrap(),
                        a
                    ));
                } else {
                    ui.label(format!(
                        "Druck A/B {} · Grenze {} MPa",
                        s["stress"], s["limit"]
                    ));
                }
                ui.monospace(serde_json::to_string_pretty(s).unwrap());
            },
        );
    }
    for (i, a) in q["nodes"].as_array().unwrap().iter().enumerate() {
        ui.collapsing(
            format!(
                "Knoten {} · {} · {} MPa",
                m.knoten[i].name, a["type"], a["limit"]
            ),
            |ui| {
                ui.monospace(serde_json::to_string_pretty(a).unwrap());
            },
        );
    }
    ui.collapsing("Lastbezug und Gleichgewicht", |ui| {
        ui.monospace(
            serde_json::to_string_pretty(
                &json!({"source":c["source"],"loads":c["loads"],"solution":q["solution"]}),
            )
            .unwrap(),
        );
    });
}

impl Sicht {
    pub fn zeigen(&mut self, ui: &mut Ui, s: &System, v: &mut Option<Eingabe>, run: &str, f: Fem) {
        ui.heading("D-Bereiche · EC2");
        ui.label("2D-Stabwerk · lokale Gleichgewichtsprüfung im Hochbau. Keine Freigabe.");
        if v.is_none() && ui.button("Stabwerkbemessung anlegen").clicked() {
            let mut e = Eingabe::default();
            if let Some(n) = &s.norm {
                e.land = n.country.clone();
                e.region = n.region.clone();
                e.norm = if e.land == "DE" { DE } else { AT }.into();
                e.probe = n.probe;
            }
            *v = Some(e)
        }
        let Some(e) = v else {
            self.cache = None;
            return;
        };
        regeln(ui, e);
        ui.horizontal_wrapped(|ui| {
            for (j, m) in e.modelle.iter().enumerate() {
                ui.selectable_value(&mut self.wahl, j, format!("{} · {}", j + 1, m.name));
            }
            if ui.button("+ Modell").clicked() {
                self.wahl = e.modelle.len();
                e.modelle.push(Modell::default())
            }
            if ui.button("Kopie ohne Lasten").clicked() {
                if let Some(mut m) = e.modelle.get(self.wahl).cloned() {
                    m.name.clear();
                    m.stand.clear();
                    m.fachlich = false;
                    m.faelle.clear();
                    m.quellen.clear();
                    self.wahl = e.modelle.len();
                    e.modelle.push(m)
                }
            }
        });
        self.wahl = self.wahl.min(e.modelle.len().saturating_sub(1));
        let i = self.wahl;
        let Some(m) = e.modelle.get_mut(i) else {
            return;
        };
        let del = hash(&(i, &m, run));
        if self.weg.as_ref() == Some(&del) {
            if ui.button("Modell endgültig entfernen").clicked() {
                self.weg = None;
                e.modelle.remove(i);
                return;
            }
            if ui.button("Abbrechen").clicked() {
                self.weg = None
            }
        } else if ui.button("Entfernen …").clicked() {
            self.weg = Some(del)
        }
        let vorher = m.clone();
        ui.push_id(("stm", i), |ui| {
            if m.knoten.is_empty() && m.staebe.is_empty() {
                ui.label("Optional · Grundform aus eigenen Achsmaßen");
                ui.horizontal_wrapped(|ui| {
                    n(ui, "Länge m", &mut self.a);
                    n(ui, "Höhe m", &mut self.h);
                });
                ui.add_enabled_ui(ok(self.a) && ok(self.h), |ui| {
                    if ui.button("Konsole aufbauen").clicked() {
                        m.vorlage(self.a, self.h, true)
                    }
                    if ui.button("Sturz mit Zugband aufbauen").clicked() {
                        m.vorlage(self.a, self.h, false)
                    }
                });
            }
            geometrie(ui, m);
            quellen(ui, m, s, f);
            ui.checkbox(
                &mut m.fachlich,
                "Grenzen, Lastpfad, Vollständigkeit und Steifigkeitsverteilung geprüft",
            );
        });
        if vorher != *m {
            m.stand.clear()
        }
        let m = &e.modelle[i];
        let key = m.key(e, run);
        let tag = hash(&(i, &*e, run, &s.bestaetigt, f.is_some()));
        if self.cache.as_ref().is_none_or(|(a, _)| a != &tag) {
            self.cache = Some((tag, m.rechnen(e, s, run, f)));
            self.fall = 0;
        }
        let (tag, res) = self.cache.take().unwrap();
        match &res {
            Err(x) => {
                bild(ui, m, &Value::Null);
                ui.label(format!("Gesperrt · {x}"));
            }
            Ok(r) => {
                if r["reviewCurrent"] != true {
                    ui.strong("Vorschau · Stand noch nicht gebunden");
                }
                ergebnis(ui, m, r, &mut self.fall);
                if m.stand != key
                    && !leer(run)
                    && ui
                        .button("Ansatz und offene Prüfungen an diesen Stand binden")
                        .clicked()
                {
                    e.modelle[i].stand = key
                }
            }
        }
        self.cache = Some((tag, res));
    }
}
