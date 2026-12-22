use super::*;
fn zahl(ui: &mut egui::Ui, t: &str, x: &mut f64) {
    ui.horizontal_wrapped(|ui| {
        ui.label(t);
        ui.add(egui::DragValue::new(x).speed(0.1).max_decimals(4));
    });
}
fn text(ui: &mut egui::Ui, t: &str, x: &mut String) {
    ui.label(t);
    ui.add(egui::TextEdit::singleline(x).char_limit(1000));
}
fn kante(ui: &mut egui::Ui, r: &[Vec<Punkt>], ring: &mut usize, nr: &mut usize) {
    egui::ComboBox::from_id_salt("kante")
        .selected_text(name(*ring, *nr))
        .show_ui(ui, |ui| {
            for (j, q) in r.iter().enumerate() {
                for (i, (a, b)) in paar(q).enumerate() {
                    if ui
                        .selectable_label(
                            j == *ring && i == *nr,
                            format!(
                                "{} · {:.0}/{:.0} → {:.0}/{:.0}",
                                name(j, i),
                                a[0],
                                a[1],
                                b[0],
                                b[1]
                            ),
                        )
                        .clicked()
                    {
                        *ring = j;
                        *nr = i;
                    }
                }
            }
        });
    if let Ok(k) = basis(r, *ring, *nr) {
        ui.label(format!(
            "Länge {:.2} mm · Kantenbeginn {:.1} / {:.1} · Richtung {:.3} / {:.3}",
            k.len, k.a[0], k.a[1], k.t[0], k.t[1]
        ));
    }
}
pub(in crate::flaechen) fn zeigen(
    ui: &mut egui::Ui,
    v: &mut Option<Eingabe>,
    feld: &Feld,
    plan: &geometrie::Verlegung,
) {
    ui.strong("Rand- und Öffnungsbewehrung");
    if v.is_none() {
        if ui.button("Randdetails anlegen").clicked() {
            *v = Some(Eingabe::default());
        }
        return;
    }
    let q = v.as_mut().unwrap();
    let ringe = feld.grundriss();
    let grund = Ergebnis {
        ringe: ringe.clone(),
        ..Default::default()
    };
    bild(ui, &grund);
    ui.label("Verlegeachsen · alle Maße in mm. Kanten folgen der Kontur. Positiver Versatz führt in den Beton.");
    ui.horizontal_wrapped(|ui| {
        ui.selectable_value(&mut q.land, feld.land.clone(), &feld.land);
        ui.selectable_value(&mut q.generation, 1, "EC2 · Generation 1");
    });
    text(ui, "Ausgabe, nationale Abschnitte und Geltung", &mut q.norm);
    text(
        ui,
        "Belege für Umlenkung, Verbund, Rand- und Eckdetails",
        &mut q.quelle,
    );
    zahl(ui, "σsd für Verankerung [MPa]", &mut q.sigma);
    zahl(ui, "fbd [MPa]", &mut q.fbd);
    zahl(ui, "lbd · zusätzliche Projektuntergrenze", &mut q.lbd);
    zahl(ui, "Breite je Ersatzstreifen ab Rand", &mut q.streifen);
    if feld.land == "AT" {
        zahl(ui, "Mindestwert D/Ø laut ÖNORM", &mut q.rolle_faktor);
    }
    if ringe.len() > 1 && q.gruppen.is_empty() {
        let id = ui.id().with(("oeffnungen", &feld.id));
        if ui
            .button("Ersatzstäbe an rechteckigen Öffnungen anordnen")
            .clicked()
        {
            let m = match automatik::anordnen(q, feld, plan) {
                Ok(v) => {
                    *q = v;
                    String::new()
                }
                Err(m) => m,
            };
            ui.data_mut(|d| d.insert_temp(id, m));
        }
        if let Some(m) = ui
            .data(|d| d.get_temp::<String>(id))
            .filter(|m| !m.is_empty())
        {
            ui.colored_label(ui.visuals().warn_fg_color, m);
        }
        ui.label("Die Ersatzstäbe liegen zwischen vorhandenen Achsen derselben Lage. Jede offene Lastumlagerung und die Ankerstrecken bleiben gesondert zu prüfen.");
    }
    let mut weg = None;
    for (i, a) in q.kanten.iter_mut().enumerate() {
        egui::CollapsingHeader::new(format!(
            "Rand {} · {} · {}",
            i + 1,
            name(a.ring, a.nr),
            a.art
        ))
        .id_salt(("rk", i))
        .default_open(true)
        .show(ui, |ui| {
            kante(ui, &ringe, &mut a.ring, &mut a.nr);
            ui.horizontal_wrapped(|ui| {
                for t in [FREI, NAH, LAGER, ANDERS] {
                    ui.selectable_value(&mut a.art, t.into(), t);
                }
            });
            text(ui, "Lastpfad und Detailbeleg", &mut a.beleg);
            if matches!(a.art.as_str(), FREI | NAH) {
                zahl(ui, "Max. Abstand Steckbügel", &mut a.teilung);
                zahl(ui, "As längs je Seite [mm²]", &mut a.as_seite);
            }
            if ui.button("Randbedingung entfernen").clicked() {
                weg = Some(i);
            }
        });
    }
    if let Some(i) = weg {
        q.kanten.remove(i);
    }
    if ui.button("+ Randbedingung").clicked() {
        q.kanten.push(Kante::default());
    }
    let mut weg = None;
    let mut kopie = None;
    for (i, g) in q.gruppen.iter_mut().enumerate() {
        egui::CollapsingHeader::new(format!("Pos. {} · {} · {}",plan.positionen.len()+i+1,name(g.ring,g.nr),g.form)).id_salt(("rg",i)).default_open(true).show(ui,|ui|{
kante(ui,&ringe,&mut g.ring,&mut g.nr);
ui.horizontal_wrapped(|ui|{for t in [L,U,E]{ui.selectable_value(&mut g.form,t.into(),t);}});
zahl(ui,"Ø",&mut g.d);
ui.horizontal_wrapped(|ui|{ui.label("Stück");ui.add(egui::DragValue::new(&mut g.anzahl));});
zahl(ui,"Versatz zur Achse",&mut g.versatz);
zahl(ui,"Achstiefe ab −Z-Fläche",&mut g.unten);
if g.form==E{ui.label("Ecke am Kantenbeginn · Stab quer zur Winkelhalbierenden. Anfang negativ, Ende positiv.");}
if g.form==U{
zahl(ui,"Achstiefe ab +Z-Fläche",&mut g.oben);
zahl(ui,"Innerer Biegerollen-Ø",&mut g.rolle);
zahl(ui,"Gerade Länge je Schenkel",&mut g.schenkel);
ui.label("Gleichmäßig von der ersten bis zur letzten Achse.");
}else if g.anzahl>1{zahl(ui,"Teilung in den Beton",&mut g.raster);}
zahl(ui,"Anfang",&mut g.von);zahl(ui,"Ende",&mut g.bis);
if ui.button("Gruppe duplizieren").clicked(){kopie=Some(g.clone());}
if ui.button("Gruppe entfernen").clicked(){weg=Some(i);}
});
    }
    if let Some(i) = weg {
        q.gruppen.remove(i);
    }
    if let Some(g) = kopie {
        q.gruppen.push(g);
    }
    if ui.button("+ Positionsgruppe").clicked() {
        q.gruppen.push(Gruppe::default());
    }
    match berechnen(q, feld, plan) {
        Err(m) => {
            ui.colored_label(ui.visuals().error_fg_color, m);
        }
        Ok(e) => {
            bild(ui, &e);
            for m in &e.fehler {
                ui.colored_label(ui.visuals().error_fg_color, m);
            }
            let h = stand(q, feld, plan);
            if h != q.stand && ui.button("Eingaben für diesen Stand bestätigen").clicked() {
                q.stand = h;
            }
        }
    }
    ui.collapsing("Randdetails zurücksetzen", |ui| {
        if ui
            .button("Alle Randpositionen und Eingaben entfernen")
            .clicked()
        {
            *v = None;
        }
    });
}
fn bild(ui: &mut egui::Ui, e: &Ergebnis) {
    let Some(r) = e.ringe.first() else { return };
    if r.is_empty() {
        return;
    }
    let [lo, hi] = geometrie::grenzen(r);
    let n = ui.available_width().clamp(1., 640.);
    let (rect, _) = ui.allocate_exact_size(egui::vec2(n, n * 0.62), egui::Sense::hover());
    let p = ui.painter_at(rect);
    let f =
        (rect.width() as f64 / (hi[0] - lo[0])).min(rect.height() as f64 / (hi[1] - lo[1])) * 0.84;
    let pos = |a: Ort| {
        rect.center()
            + egui::vec2(
                ((a[0] - (lo[0] + hi[0]) / 2.) * f) as f32,
                (((lo[1] + hi[1]) / 2. - a[1]) * f) as f32,
            )
    };
    for (j, r) in e.ringe.iter().enumerate() {
        for (i, (a, b)) in paar(r).enumerate() {
            p.line_segment(
                [pos(a), pos(b)],
                egui::Stroke::new(1.3_f32, ui.visuals().text_color()),
            );
            p.text(
                pos(mal(plus(a, b), 0.5)),
                egui::Align2::CENTER_BOTTOM,
                format!("{j}.{}", i + 1),
                egui::FontId::proportional(11.),
                ui.visuals().text_color(),
            );
        }
    }
    for s in &e.staebe {
        p.add(egui::Shape::line(
            s.lokal_mm.iter().copied().map(pos).collect(),
            egui::Stroke::new(2_f32, egui::Color32::from_rgb(25, 150, 155)),
        ));
    }
    ui.small("Kontur.Kante · 0 = Außenrand · X rechts, Y oben");
}
pub(in crate::flaechen) fn anzeigen(ui: &mut egui::Ui, e: &Ergebnis) {
    ui.strong(format!("{} Zusatzstäbe · {:.3} kg", e.staebe.len(), e.kg));
    bild(ui, e);
    for m in &e.fehler {
        ui.colored_label(ui.visuals().error_fg_color, m);
    }
    for m in &e.offen {
        ui.colored_label(ui.visuals().warn_fg_color, m);
    }
    for m in &e.hinweise {
        ui.label(m);
    }
    for g in e.staebe.chunk_by(|a, b| a.pos == b.pos) {
        ui.label(zeile(g));
    }
}
fn zeile(g: &[Stab]) -> String {
    let a = &g[0];
    let mut text = format!(
        "Pos. {} · {} · {} · {} Ø{} · Länge je {:.2} mm · lbd {:.1} mm · {:.3} kg",
        a.pos,
        a.bezug,
        a.form,
        g.len(),
        a.d,
        a.mm,
        a.lbd_mm,
        a.kg * g.len() as f64
    );
    if let (Some(d), Some(l), Some(h)) = (a.rolle_mm, a.schenkel_mm, a.achshoehe_mm) {
        text += &format!(" · Rolle Ø{d} · Schenkel {l} · Achshöhe {h} mm");
    }
    text
}
fn esc(s: &str) -> String {
    s.replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
        .replace('"', "&quot;")
        .replace('\'', "&#39;")
}
pub(in crate::flaechen) fn bericht(e: &Ergebnis) -> String {
    let mut out = format!(
        "<section><h3>Rand- und Öffnungsbewehrung · {} Stäbe · {:.3} kg</h3>",
        e.staebe.len(),
        e.kg
    );
    for (typ, m) in [
        ("Abweichung · ", &e.fehler),
        ("Offen · ", &e.offen),
        ("", &e.hinweise),
    ] {
        for t in m {
            out += &format!("<p>{typ}{}</p>", esc(t));
        }
    }
    if let Some(r) = e.ringe.first() {
        let [lo, hi] = geometrie::grenzen(r);
        let s = 900. / (hi[0] - lo[0]).max(hi[1] - lo[1]);
        let punkt = |p: Ort| {
            format!(
                "{:.3},{:.3}",
                50. + (p[0] - lo[0]) * s,
                50. + (hi[1] - p[1]) * s
            )
        };
        out+=&format!("<figure><figcaption>Lageplan · Verlegeachsen in mm · Kontur.Kante · +Y oben</figcaption><svg viewBox='0 0 {} {}' xmlns='http://www.w3.org/2000/svg'>",100.+s*(hi[0]-lo[0]),100.+s*(hi[1]-lo[1]));
        for (j, q) in e.ringe.iter().enumerate() {
            for (i, (a, b)) in paar(q).enumerate() {
                let mitte = mal(plus(a, b), 0.5);
                out+=&format!("<polyline points='{} {}' stroke='#364c5c' stroke-width='2'/><text x='{}' y='{}' text-anchor='middle' font-size='14'>{j}.{}</text>",punkt(a),punkt(b),50.+s*(mitte[0]-lo[0]),46.+s*(hi[1]-mitte[1]),i+1);
            }
        }
        for a in &e.staebe {
            let weg = a
                .lokal_mm
                .iter()
                .map(|&x| punkt(x))
                .collect::<Vec<_>>()
                .join(" ");
            out += &format!(
                "<polyline points='{weg}' fill='none' stroke='#00787c' stroke-width='3'/>"
            );
        }
        out += "</svg></figure>";
    }
    for g in e.staebe.chunk_by(|a, b| a.pos == b.pos) {
        let a = &g[0];
        let anfang = a.lokal_mm[0];
        let ende = *a.lokal_mm.last().unwrap();
        out+=&format!("<figure><figcaption>{}</figcaption><p>Erster Stab · lokal XYZ ({:.2}, {:.2}, {:.2}) bis ({:.2}, {:.2}, {:.2}) mm</p>",esc(&zeile(g)),anfang[0],anfang[1],anfang[2],ende[0],ende[1],ende[2]);
        if let (Some(d), Some(l), Some(h)) = (a.rolle_mm, a.schenkel_mm, a.achshoehe_mm) {
            let r = (d + a.d) / 2.;
            out+=&format!("<svg viewBox='-10 -10 {} {}' style='max-height:28mm' xmlns='http://www.w3.org/2000/svg'><path d='M {} 0 H {r} A {r} {r} 0 0 0 0 {r} V {} A {r} {r} 0 0 0 {r} {h} H {}' fill='none' stroke='#00787c' stroke-width='{}'/></svg>",l+r+20.,h+20.,l+r,h-r,l+r,a.d.min(10.));
        }
        out += "</figure>";
    }
    out += "</section>";
    out
}
