use super::*;
fn feld(ui: &mut egui::Ui, k: &str, s: &mut String) {
    ui.horizontal_wrapped(|ui| {
        ui.label(k);
        ui.add(
            egui::TextEdit::singleline(s)
                .desired_width(168.)
                .hint_text("offen")
                .char_limit(512),
        );
    });
}
fn wahl(ui: &mut egui::Ui, s: &mut String, optionen: &[&str]) {
    ui.horizontal_wrapped(|ui| {
        for &t in optionen {
            ui.selectable_value(s, t.into(), t);
        }
    });
}
fn skizze(ui: &mut egui::Ui, f: &Feld, z: &Layout, q: &Zone) {
    let Ok((a, b)) = q.grenzen(f) else { return };
    let [w, h] = f.quelle.schnitt(a).map(|d| d as f32);
    let Ok(y) = n(&q.oben, "Aufbeton", 1., h as f64 - 1.) else {
        return;
    };
    let (r, _) = ui.allocate_exact_size(
        egui::vec2(ui.available_width().max(40.), 200.),
        egui::Sense::hover(),
    );
    let p = ui.painter_at(r);
    let s = (175. / h).min(0.38 * r.width() / w);
    let pos = |x: f32, y: f32| r.left_top() + egui::vec2(4. + x * s, 10. + y * s);
    let orange = egui::Color32::from_rgb(218, 128, 40);
    let gruen = egui::Color32::from_rgb(35, 158, 153);
    let ink = ui.visuals().text_color();
    let x0 = r.left() + 0.46 * r.width();
    let achse = |x: i32, dy: f32| {
        egui::pos2(
            x0 + (r.right() - x0 - 4.) * (x - a) as f32 / (b - a) as f32,
            pos(0., dy).y,
        )
    };
    for [l, o, re, u] in [
        [pos(0., 0.), pos(w, 0.), pos(w, h), pos(0., h)],
        [achse(a, 0.), achse(b, 0.), achse(b, h), achse(a, h)],
    ] {
        p.rect_filled(
            egui::Rect::from_min_max(l, egui::pos2(o.x, pos(0., y as f32).y)),
            0.,
            gruen.gamma_multiply(0.18),
        );
        p.add(egui::Shape::line(vec![l, o, re, u, l], (1., ink)));
    }
    let mut station = None;
    for (&x, &(i, r)) in z.stellen.range(a..b) {
        let v = f.bereich(&f.entwurf, i).2;
        p.line_segment([achse(x, r[1]), achse(x, r[3])], (1., ink));
        if station.is_none() {
            if let Ok(k) = v.kurve(r) {
                station = Some(x);
                p.add(egui::Shape::line(
                    k.punkte()
                        .iter()
                        .map(|&[a, b]| pos(a as f32, b as f32))
                        .collect(),
                    (2., gruen),
                ));
                if laengen(v, r, y, false).is_ok() {
                    for x in [r[0], r[2]] {
                        p.circle_filled(pos(x, y as f32), 4., orange);
                    }
                }
            }
        }
    }
    let yy = y as f32;
    for line in [[pos(0., yy), pos(w, yy)], [achse(a, yy), achse(b, yy)]] {
        p.line_segment(line, (2., orange));
    }
    ui.label(format!("{} · Fuge in {y} mm Tiefe · Längsansicht {a}–{b} mm separat skaliert · Punkte zeigen geometrische Schnitte",station.map_or("Kein Bügel".into(),|x|format!("Schnitt x = {x} mm"))));
}
fn abschnitt(
    ui: &mut egui::Ui,
    q: &mut Zone,
    de: bool,
    f: &Feld,
    z: Option<&Layout>,
    namen: &[String],
) {
    feld(ui, "Abschnitt", &mut q.name);
    feld(ui, "Von A [mm]", &mut q.von);
    feld(ui, "Bis [mm]", &mut q.bis);
    feld(ui, "Aufbeton ab OK im Gesamtquerschnitt [mm]", &mut q.oben);
    feld(ui, "Betonklasse Aufbeton", &mut q.beton);
    if let Some(z) = z {
        skizze(ui, f, z, q);
    }
    wahl(ui, &mut q.art, &ART);
    feld(
        ui,
        "Herstellung, Rauigkeitsmessung und Fundstelle",
        &mut q.beleg,
    );
    if de {
        ui.horizontal_wrapped(|ui| {
            ui.label("Unbehandelt und ≥ F5?");
            ui.selectable_value(&mut q.f5, Some(true), "Ja");
            ui.selectable_value(&mut q.f5, Some(false), "Nein");
        });
        if q.art == ART[2] || q.art == ART[3] {
            feld(
                ui,
                "Mittlere Rautiefe nach Sandflächenverfahren [mm]",
                &mut q.sand,
            );
        }
        if q.art == ART[3] {
            feld(ui, "Größtkorn [mm]", &mut q.korn);
        }
    } else {
        feld(ui, "c", &mut q.c);
        feld(ui, "μ", &mut q.mu);
        feld(ui, "ν", &mut q.nu);
    }
    ui.strong("Anschluss über vorhandene Bügel");
    wahl(ui, &mut q.anker, &ANKER);
    if q.anker != ANKER[2] {
        feld(ui, "Erforderlich oben [mm]", &mut q.lo);
        feld(ui, "Erforderlich unten [mm]", &mut q.lu);
        feld(
            ui,
            "Freier Anteil nach sonstiger Nutzung [%]",
            &mut q.anteil,
        );
        feld(ui, "Max. Achsabstand längs [mm]", &mut q.sx);
        feld(ui, "Max. Achsabstand quer [mm]", &mut q.sy);
    }
    feld(ui, "Projektminimum [mm²/m], ggf. 0", &mut q.minimum);
    feld(ui, "Beleg für Anker, Abstände und Reserve", &mut q.detail);
    let grenzen = q.grenzen(f);
    ui.strong("ULS_STR · ungünstige Hülle über ganzen Abschnitt");
    if !namen.is_empty() && ui.button("Fehlende STRUCT-Fälle ergänzen").clicked() {
        for name in namen {
            if !q.faelle.iter().any(|l| &l.name == name) {
                q.faelle.push(Last {
                    lauf: f.lauf.as_ref().map(|r| r.run.clone()),
                    name: name.clone(),
                    ..Last::default()
                })
            }
        }
    }
    let mut del = None;
    for (i, l) in q.faelle.iter_mut().enumerate() {
        ui.push_id(i, |ui| {
            ui.separator();
            if namen.is_empty() {
                feld(ui, "Externe Kombination", &mut l.name);
            } else {
                ui.strong(&l.name);
                if let Ok((a, b)) = grenzen {
                    match referenz(f, &l.name, a, b) {
                        Ok((v, t)) => {
                            ui.label(format!("{t} · |Vz| mindestens {v:.6} kN"));
                        }
                        Err(m) => {
                            ui.label(m);
                        }
                    }
                }
            }
            wahl(ui, &mut l.art, &LAST);
            feld(ui, "Max. |Vz| [kN]", &mut l.v);
            feld(ui, "β · Kraftanteil im Aufbeton", &mut l.beta);
            feld(ui, "Innerer Hebelarm z [mm]", &mut l.z);
            feld(
                ui,
                "Kleinste gleichzeitige σn [MPa] · Druck positiv",
                &mut l.sigma,
            );
            feld(ui, "Zusatzschub [MPa], ggf. 0", &mut l.zuschlag);
            feld(ui, "Quelle für Hülle, Kraftanteil und z", &mut l.quelle);
            if ui.button("Fall entfernen").clicked() {
                del = Some(i)
            }
        });
    }
    if let Some(i) = del {
        q.faelle.remove(i);
    }
    if namen.is_empty() && ui.button("Externen Fall ergänzen").clicked() {
        q.faelle.push(Last::default());
    }
}
pub(crate) fn zeigen(ui: &mut egui::Ui, e: &mut Option<Eingabe>, bl: &Blatt, f: &Feld) {
    ui.push_id("schubfuge",|ui|{
let Some(x)=e.as_mut() else{
if ui.button("Schubfuge mit Aufbeton prüfen").clicked(){*e=Some(Eingabe{zonen:vec![Zone::default()],..Default::default()});}
return
};
ui.strong("EC2 · 6.2.5 · Längsfuge über volle Trägerbreite");
ui.label(format!("{} · {} · Grundbeton {} · Bügel {} · keine Querfugen, Vorspannung, Torsion oder zweiachsige Querkraft",bl.land,bl.bundesland,bl.beton,f.entwurf.steel));
wahl(ui,&mut x.profil,&[DE,AT]);
feld(ui,"Nationale Ausgabe, Abschnitte und Materialbeleg",&mut x.quelle);
feld(ui,"Stahlsorte wie verlegt",&mut x.stahl);
feld(ui,"fyk [MPa]",&mut x.fyk);feld(ui,"γs",&mut x.gs);feld(ui,"γc",&mut x.gc);
if x.profil==AT{feld(ui,"αcc",&mut x.acc);feld(ui,"αct",&mut x.act);}
let layout=f.layout(&f.entwurf);
let namen=kombis(f,bl).unwrap_or_else(|m|{ui.label(m);vec![]});
let mut del=None;
for (i,q) in x.zonen.iter_mut().enumerate(){ui.push_id(("fuge",i),|ui|{
ui.separator();ui.strong(format!("Fuge {}",i+1));
abschnitt(ui,q,x.profil==DE,f,layout.as_ref().ok(),&namen);
if ui.button("Abschnitt entfernen").clicked(){del=Some(i)}
});}
if let Some(i)=del{x.zonen.remove(i);}
if ui.button("Abschnitt ergänzen").clicked(){x.zonen.push(Zone::default())}
match layout{
Ok(z)=>{
let mut b=Bericht::default();
if let Err(m)=rechnen(&System{e:x,bl,f,v:&f.entwurf,z:&z},&mut b){b.fehler(m)}
let hash=stand(x,bl,f,&f.entwurf);
if x.stand!=hash{
ui.strong("Vorschau · Zuordnung offen");
if ui.add_enabled(b.fehler.is_empty(),egui::Button::new("Hüllen, Belege und Verlegung diesem Stand zuordnen")).clicked(){x.stand=hash;}
}else if ui.button("Zuordnung zurücknehmen").clicked(){x.stand.clear();}
for t in b.zeilen(){ui.label(t);}
},Err(m)=>{ui.label(m);}
}
if ui.button("Schubfugenprüfung entfernen").clicked(){*e=None;}
});
}
