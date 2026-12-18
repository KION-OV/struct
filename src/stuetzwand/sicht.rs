use super::*;
use eframe::egui::{self, Ui};
#[derive(Default)]
pub struct Sicht {
    pub(super) dicke: [f64; 2],
    pub(super) wichte: f64,
    pub(super) ks: f64,
    pub(super) e: f64,
    pub(super) nu: f64,
    pub(super) material: String,
    pub(super) meldung: String,
    pub(super) entfernen: bool,
    pub(super) cache: Option<(String, Value)>,
}
fn feld(ui: &mut Ui, name: &str, x: &mut String) {
    ui.horizontal_wrapped(|ui| {
        ui.label(name);
        ui.text_edit_singleline(x);
    });
}
fn zahl(ui: &mut Ui, name: &str, x: &mut f64) {
    ui.horizontal_wrapped(|ui| {
        ui.label(name);
        ui.add(egui::DragValue::new(x).speed(0.01).max_decimals(6));
    });
}
impl Sicht {
    pub(super) fn anlegen(&self, v: &Eingabe, s: &mut System) -> R<()> {
        if self.material.trim().is_empty()
            || self.e <= 0.
            || self.ks <= 0.
            || !(0. ..0.5).contains(&self.nu)
            || [&v.wand, &v.sohle]
                .iter()
                .any(|id| id.trim().is_empty() || s.teile.iter().any(|t| &t.id == *id))
        {
            return Err("Zwei freie Kennungen, Material, E, ν und Bettung eingeben.".into());
        }
        let mut neu = s.clone();
        for (i, id) in [&v.wand, &v.sohle].into_iter().enumerate() {
            let (a, b, z) = if i == 0 {
                (0., 0., v.h() + self.dicke[1] / 2.)
            } else {
                (-v.vorn, v.hinten, 0.)
            };
            neu.teile.push(crate::system::Körper {
                id: id.clone(),
                rolle: crate::bilanz::Rolle::Tragend,
                flaeche: true,
                kontur: vec![
                    v.ort(0., a, 0.),
                    v.ort(v.laenge, a, 0.),
                    v.ort(v.laenge, b, z),
                    v.ort(0., b, z),
                ],
                versatz: Some([0.; 3]),
                gelenke: Some([false; 2]),
                b: self.dicke[i],
                wichte: Some(self.wichte),
                nu: Some(self.nu),
                e_gpa: self.e,
                material: self.material.clone(),
                bettung: (i == 1).then(|| crate::bettung::Bettung {
                    ks: self.ks,
                    quelle: v.gutachten.clone(),
                    ..Default::default()
                }),
                ..Default::default()
            });
        }
        v.bänder(&neu)?;
        *s = neu;
        Ok(())
    }
    pub fn zeigen(&mut self, ui: &mut Ui, s: &mut System, run: &str, fem: Option<(&Netz, &Lauf)>) {
        ui.heading("Winkelstützwand · EC7 und EC2");
        if s.stuetzwand.is_none() {
            if ui.button("Stützwand einrichten").clicked() {
                s.stuetzwand = Some(Eingabe {
                    faelle: [
                        "SW-Beton",
                        "SW-Erde",
                        "SW-Auflast",
                        "SW-Wasser",
                        "SW-Passiv",
                    ]
                    .map(String::from),
                    profil: vec![Schicht::default()],
                    ..Default::default()
                });
                s.bestaetigt.clear();
            }
            return;
        }
        let old = s.stuetzwand.clone().unwrap();
        let mut v = old.clone();
        ui.label("Eine Situation je Stand. +Y lokal weist zur Hinterfüllung. Horizontale Schichten, glatte Wand, kein Zusammenhalt. Eigenlasten entstehen automatisch.");
        feld(ui, "Wand-ID", &mut v.wand);
        feld(ui, "Sohlen-ID", &mut v.sohle);
        ui.horizontal_wrapped(|ui| {
            for t in s.teile.iter().filter(|t| t.flaeche) {
                ui.label(format!("{} · {:.0} mm", t.id, t.b * 1000.));
            }
        });
        feld(ui, "Land DE / AT", &mut v.land);
        feld(ui, "Bundesland", &mut v.region);
        feld(
            ui,
            "EC7 und NA · Ausgabe, Abschnitt, Faktoren",
            &mut v.regel,
        );
        feld(
            ui,
            "Gutachten · Stand, Boden, qRd und Bettung",
            &mut v.gutachten,
        );
        feld(
            ui,
            "Situation · Wasserweg, Stände, Auflast",
            &mut v.situation,
        );
        feld(ui, "Beweglichkeit und Mobilisierung", &mut v.mobilisierung);
        for (x, n) in v
            .ursprung
            .iter_mut()
            .zip(["Achsenanfang X", "Y", "Z Mitte Sohle in m"])
        {
            zahl(ui, n, x)
        }
        zahl(ui, "Wandachse ° ab +X gegen Uhrzeiger", &mut v.winkel);
        zahl(ui, "Länge m", &mut v.laenge);
        zahl(ui, "Achse bis Zehe m", &mut v.vorn);
        zahl(ui, "Achse bis Fersenrand m", &mut v.hinten);
        ui.label("Profil ab Hinterfüllung bis OK Sohle. Unterste Schicht gilt bis UK. Vorland folgt denselben Horizonten.");
        ui.horizontal(|ui| {
            ui.selectable_value(&mut v.aktiv, false, "Ruhedruck");
            ui.selectable_value(&mut v.aktiv, true, "Aktiv");
        });
        let mut weg = None;
        for (i, l) in v.profil.iter_mut().enumerate() {
            ui.push_id(i, |ui| {
                ui.group(|ui| {
                    feld(ui, "Schicht und Beleg", &mut l.quelle);
                    zahl(ui, "Dicke m", &mut l.d);
                    zahl(ui, "γ feucht kN/m³", &mut l.feucht);
                    zahl(ui, "γ satt kN/m³", &mut l.satt);
                    zahl(ui, "φ′ Grad", &mut l.phi);
                    if !v.aktiv {
                        zahl(ui, "K₀", &mut l.k0)
                    }
                    if ui.button("Schicht entfernen").clicked() {
                        weg = Some(i)
                    }
                });
            });
        }
        if let Some(i) = weg {
            v.profil.remove(i);
        }
        if ui.button("+ Schicht unten").clicked() {
            v.profil.push(Default::default())
        }
        zahl(ui, "Vorland ab OK Sohle m", &mut v.front);
        zahl(ui, "Anteil Kp vorn 0…1", &mut v.passiv);
        zahl(ui, "Auflast hinten kPa", &mut v.q);
        zahl(ui, "γ Wasser kN/m³", &mut v.gw);
        zahl(ui, "Wasser vorn ab UK m", &mut v.wasser[0]);
        zahl(ui, "Wasser hinten ab UK m", &mut v.wasser[1]);
        for (x, name) in
            v.faelle
                .iter_mut()
                .zip(["Beton G", "Erde G", "Auflast Q", "Wasser G", "Passiv G"])
        {
            feld(ui, name, x)
        }
        ui.collapsing("Neue Schalen für ein eigenes Modell",|ui|{
zahl(ui,"Wand m",&mut self.dicke[0]);zahl(ui,"Sohle m",&mut self.dicke[1]);feld(ui,"Beton C…/…",&mut self.material);zahl(ui,"E GPa",&mut self.e);zahl(ui,"ν",&mut self.nu);zahl(ui,"Wichte kN/m³",&mut self.wichte);zahl(ui,"Bettung MN/m³",&mut self.ks);
ui.label("Erzeugt zwei neue Schalen mit vertikaler linearer Bettung. Horizontale Lager und Lastkombinationen im System ergänzen.");
if ui.button("Schalen anlegen").clicked(){self.meldung=self.anlegen(&v,s).err().unwrap_or_else(||"Schalen ergänzt".into());s.bestaetigt.clear();}
ui.label(&self.meldung);
});
        match v.bänder(s) {
            Err(e) => {
                ui.label(e);
            }
            Ok(bands) => {
                let (rect, p) = ui
                    .allocate_painter(egui::vec2(ui.available_width(), 185.), egui::Sense::hover());
                let h = v.h();
                let d = v.teile(s).unwrap()[1].b / 2.;
                let scale = (155. / (h + 2. * d))
                    .min(rect.rect.width() as f64 * 0.52 / (v.vorn + v.hinten));
                let at = |y: f64, z: f64| {
                    rect.rect.left_bottom()
                        + egui::vec2(
                            (10. + (v.vorn + y) * scale) as f32,
                            (-10. - (z + d) * scale) as f32,
                        )
                };
                let ink = ui.visuals().text_color();
                p.line_segment(
                    [at(-v.vorn, 0.), at(v.hinten, 0.)],
                    egui::Stroke::new((2. * d * scale) as f32, ink),
                );
                p.line_segment(
                    [at(0., 0.), at(0., h + d)],
                    egui::Stroke::new((v.teile(s).unwrap()[0].b * scale) as f32, ink),
                );
                for (i, w) in v.wasser.iter().enumerate() {
                    p.line_segment(
                        [
                            at(0., w - d),
                            at(if i == 0 { -v.vorn } else { v.hinten }, w - d),
                        ],
                        egui::Stroke::new(2_f32, egui::Color32::LIGHT_BLUE),
                    );
                }
                let max = bands
                    .iter()
                    .filter(|x| x.wand)
                    .flat_map(|x| x.p)
                    .fold(1., f64::max);
                let origin = rect.rect.right() - 10.;
                for x in &bands {
                    if x.wand && x.art != "Wandgewicht" {
                        p.line_segment(
                            [0, 1].map(|i| {
                                egui::pos2(
                                    origin - (x.p[i] / max) as f32 * rect.rect.width() * 0.32,
                                    at(0., x.grenzen[i]).y,
                                )
                            }),
                            egui::Stroke::new(
                                2_f32,
                                if x.art.contains("Wasser") {
                                    egui::Color32::LIGHT_BLUE
                                } else {
                                    ink
                                },
                            ),
                        );
                    }
                }
                ui.label(format!(
                    "H = {h:.3} m · rechts Einzelordinaten bis {max:.2} kPa · Wasser blau"
                ));
                ui.collapsing("Lastbänder in m und kPa", |ui| {
                    for x in bands {
                        ui.label(format!(
                            "{} · {} · {} {:.3?} → {:.3?}",
                            x.fall,
                            x.art,
                            if x.wand { "z" } else { "y" },
                            x.grenzen,
                            x.p
                        ));
                    }
                });
            }
        }
        ui.label(
            "Manuelle Kombinationen unter Lasten anlegen. Jeden Faktor auch bei Null angeben.",
        );
        for (list, title) in [(&mut v.geo, "GEO"), (&mut v.upl, "UPL")] {
            list.retain(|name| {
                let mut on = true;
                ui.checkbox(&mut on, format!("{title} · {name}"));
                on
            });
            for k in &s.kombinationen {
                if !list.contains(&k.name)
                    && ui
                        .button(format!("+ {title} · {} {:?}", k.name, k.faktoren))
                        .clicked()
                {
                    list.push(k.name.clone());
                }
            }
        }
        ui.collapsing("HYD · kritische Säulen aus Strömungsmodell", |ui| {
            v.hyd.retain_mut(|c| {
                feld(ui, "Säule, Lage und Berechnungsbeleg", &mut c.beleg);
                zahl(ui, "Höhe m", &mut c.hoehe);
                zahl(ui, "Mittlere gesättigte Wichte kN/m³", &mut c.satt);
                zahl(ui, "Potentialabbau aufwärts m", &mut c.differenz);
                zahl(ui, "γ destabilisierend", &mut c.dest);
                zahl(ui, "γ stabilisierend", &mut c.stb);
                !ui.button("Säule entfernen").clicked()
            });
            if ui.button("+ Kritische Säule").clicked() {
                v.hyd.push(Default::default())
            }
        });
        zahl(ui, "δ Sohle Grad", &mut v.delta);
        zahl(ui, "γ R Gleiten", &mut v.gamma_r);
        zahl(ui, "qRd Gutachten kPa", &mut v.qr);
        zahl(ui, "Vertikalgrenze mm", &mut v.s_max);
        zahl(ui, "Seitengrenze mm", &mut v.u_max);
        feld(
            ui,
            "EC2 + NA · Ausgabe, Material, VRd und GZG-Beleg",
            &mut v.beton,
        );
        zahl(ui, "fck MPa", &mut v.fck);
        zahl(ui, "fcd MPa", &mut v.fcd);
        zahl(ui, "fyd MPa", &mut v.fyd);
        zahl(ui, "Grenze Stahl MPa", &mut v.sigma[0]);
        zahl(ui, "Grenze Betondruck MPa", &mut v.sigma[1]);
        for i in 0..2 {
            ui.push_id(("zug", i), |ui| {
                ui.strong(if i == 0 {
                    "Wand vertikal"
                } else {
                    "Sohle quer"
                });
                zahl(ui, "Achsenrand mm", &mut v.rand[i]);
                zahl(ui, "As −Normale mm²/m", &mut v.stahl[i][0]);
                zahl(ui, "As +Normale mm²/m", &mut v.stahl[i][1]);
                zahl(ui, "VRd kN/m", &mut v.vrd[i]);
            });
        }
        if old != v {
            s.bestaetigt.clear();
            s.stuetzwand = Some(v.clone());
        }
        if let Err(msg) = v.pruefen(s) {
            ui.label(msg);
        } else if let Some((m, l)) = fem.filter(|_| run == s.bestaetigt && !run.is_empty()) {
            if self.cache.as_ref().is_none_or(|(key, _)| key != run) {
                self.cache = Some((run.to_owned(), ausgabe(&v, s, run, m, l)));
            }
            let out = &self.cache.as_ref().unwrap().1;
            let r = &out["walls"][0];
            if let Some(msg) = r["block"].as_str() {
                ui.label(msg);
            } else {
                ui.label(format!("Offen {} {}", r["missing"], r["open"]));
                if let Some(cols) = r["hyd"].as_array() {
                    for c in cols {
                        ui.label(format!(
                            "HYD · {} · Einwirkung {} / Widerstand {} kPa · η {:.3}",
                            c["column"]["beleg"],
                            c["Sdst"],
                            c["Gstb"],
                            c["ratio"].as_f64().unwrap_or_default()
                        ));
                    }
                }
                for row in r["cases"].as_array().unwrap() {
                    ui.collapsing(format!("{} · {} · {} ",row["case"],row["kind"],row["issues"]),|ui|{ui.label(format!("Reaktion kN {} · Randreserven kNm {} · Bettungsdruck kPa {}",row["reaction"],row["edgeMarginsKNm"],row["pressureRange"]));
if let Some(g)=row["geo"].as_object(){ui.label(format!("Gleiten {:.3} · Grundbruch {:.3}",g["slidingRatio"].as_f64().unwrap_or_default(),g["bearingRatio"].as_f64().unwrap_or_default()));}
if let Some(parts)=row["sections"].as_array(){for t in parts{ui.label(format!("{} · Element {} · N {} kN/m · M {} kNm/m · V {} kN/m · η {}",t["id"],t["element"],t["N"],t["M"],t["V"],t["ratio"]));}}
ui.collapsing("Alle Rechenwerte",|ui|{ui.monospace(serde_json::to_string_pretty(row).unwrap());});});
                }
            }
        } else {
            ui.label("Gesamtmodell bestätigen und rechnen.");
        }
        ui.checkbox(
            &mut self.entfernen,
            "Lastgenerator entfernen, Schalen behalten",
        );
        if self.entfernen && ui.button("Entfernen bestätigen").clicked() {
            s.stuetzwand = None;
            s.bestaetigt.clear();
            self.entfernen = false;
        }
    }
}
