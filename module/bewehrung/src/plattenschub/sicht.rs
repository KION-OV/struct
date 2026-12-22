use super::*;
use eframe::egui::{self, Ui};
use std::fmt::Write;
fn text(ui: &mut Ui, l: &str, t: &mut String) {
    ui.horizontal_wrapped(|ui| {
        ui.label(l);
        ui.add(
            egui::TextEdit::singleline(t)
                .desired_width(315.)
                .char_limit(1800)
                .hint_text("offen"),
        );
    });
}
fn zahl(ui: &mut Ui, l: &str, x: &mut f64) {
    ui.label(l);
    ui.add(egui::DragValue::new(x).speed(0.1).max_decimals(7));
}
macro_rules! zahlen{($ui:expr,$v:ident,$($k:ident:$l:expr),+)=>{{$ui.horizontal_wrapped(|ui|{$(zahl(ui,$l,&mut $v.$k);)+});}}}
pub(in crate::flaechen) fn zeigen(ui: &mut Ui, f: &mut Feld) {
    if f.eingabe.wand {
        ui.label("Querkraft quer zur Plattenebene ist nur für Vollplatten verfügbar.");
        if f.plattenschub.is_some() && ui.button("Plattenschub lösen").clicked() {
            f.plattenschub = None
        }
        return;
    }
    if f.plattenschub.is_none() {
        if ui.button("Richtungsnachweis ergänzen").clicked() {
            f.plattenschub = Some(Eingabe::default())
        }
        return;
    }
    if ui.button("Schubdetail entfernen").clicked() {
        f.plattenschub = None;
        return;
    }
    let mut v = f.plattenschub.take().unwrap();
    let de = f.land == "DE";
    let ausgabe = if de { DE } else { AT };
    ui.strong(format!(
        "{} · {} · Platte h {:.1} mm",
        f.land, f.region, f.dicke_mm
    ));
    if ui.button(format!("Profil zuordnen · {ausgabe}")).clicked() {
        v.ausgabe = ausgabe.into();
        v.at = (!de).then(At::default);
        v.beleg.clear()
    }
    ui.label(&v.ausgabe);
    text(ui, "Ausgabe, Abschnitte und Geltung", &mut v.beleg);
    zahlen!(ui,v,breite:"Netto-Bauteilbreite mm",cot:"cot θ",lbd:"lbd mm · 0 ohne Anrechnung");
    text(ui, "Beleg für lbd und Weiterführung", &mut v.zugbeleg);
    text(ui, "Auflager, Lastpfad und Netzstudie", &mut v.auflager);
    if let Some(a) = &mut v.at {
        ui.label("AT · Werte einschließlich nationaler Anpassungen. Mindestgrade als Bruch. Abstandsgrenzen jeweils relativ zu d und absolut in mm.");
        zahlen!(ui,a,nu1:"ν1",alpha:"αcw",cot_min:"cot min",cot_max:"cot max",z:"z/d",rho0:"ρ min ohne Bedarf",rho1:"ρ min bei Bedarf",hmin:"h min",sl:"sl/d",st:"st/d",sl_mm:"sl max",st_mm:"st max",bh:"b/h min");
    } else if de {
        ui.label("9.3.2 DE · Bügel ab 200 mm. b/h unter 4 erfordert einen Balkennachweis. Ohne Druckgutschrift und ohne Auflagerabminderung.");
    }
    let mut loeschen = None;
    for (i, m) in v.marken.iter_mut().enumerate() {
        ui.push_id(("marke", i), |ui| {
            text(ui, "D-Bereich oder Punktlast", &mut m.beleg);
            ui.horizontal_wrapped(|ui| {
                zahl(ui, "x min", &mut m.von[0]);
                zahl(ui, "y min", &mut m.von[1]);
                zahl(ui, "x max", &mut m.bis[0]);
                zahl(ui, "y max", &mut m.bis[1]);
                if ui.button("Entfernen").clicked() {
                    loeschen = Some(i)
                }
            });
        });
    }
    if let Some(i) = loeschen {
        v.marken.remove(i);
    }
    if v.marken.len() < 256 && ui.button("Auflagerzone markieren").clicked() {
        v.marken.push(Default::default())
    }
    ui.separator();
    ui.label("U-Bügel um paarweise übereinanderliegende Längsstäbe. Reihenkoordinate entlang der gewählten Achse. Querstart wird auf die nächste vorhandene Achse gelegt. Maße in mm.");
    if let Ok((plan, _)) = f.vorbereiten() {
        for i in 0..4 {
            if let Some(a) = plan.staebe.iter().find(|a| a.lage == i) {
                ui.label(format!(
                    "{} · erste Querachse {:.3} · Ist-Teilung {:.4}",
                    f.lagnamen()[i],
                    a.a[1 - i % 2],
                    plan.abstand_mm[i].unwrap_or_default()
                ));
            }
        }
    }
    let mut entfernen = None;
    let mut neu = None;
    for (i, q) in v.zonen.iter_mut().enumerate() {
        ui.push_id(("zone",i),|ui|{
text(ui,"Bügelzone",&mut q.name);text(ui,"Biege-, Verankerungs- und Montagebeleg",&mut q.beleg);
ui.horizontal_wrapped(|ui|{ui.checkbox(&mut q.y,"Reihen entlang Y");ui.checkbox(&mut q.oben,"Haken oben");ui.label("Reihen");ui.add(egui::DragValue::new(&mut q.n));ui.label("Paare je Reihe");ui.add(egui::DragValue::new(&mut q.paare));});
zahlen!(ui,q,start:"Start",s:"Reihenabstand",quer:"Querstart",d:"Ø",rolle:"Rolle",rolle_min:"Rolle min",haken:"Hakenende",haken_min:"Ende min");
ui.horizontal_wrapped(|ui|{if ui.button("Zone entfernen").clicked(){entfernen=Some(i)}if ui.button("Duplizieren").clicked(){neu=Some(q.clone())}});ui.separator();
});
    }
    if let Some(i) = entfernen {
        v.zonen.remove(i);
    }
    if v.zonen.len() < 64 {
        if ui.button("Bügelzone hinzufügen").clicked() {
            neu = Some(Default::default())
        }
        if let Some(q) = neu {
            v.zonen.push(q)
        }
    }
    if let Err(m) = v.pruefen(f) {
        ui.colored_label(ui.visuals().warn_fg_color, m);
    }
    ui.label("Eingaben im Flächeneditor bestätigen und rechnen. Unter Plan und Nachweise stehen die Einzelwerte neben dem konservativen Vergleich.");
    f.plattenschub = Some(v)
}
fn kurz(a: &Wert) -> String {
    format!("{} · {} · VEd {:.2} / VRd,c {:.2} / VRd,max {:.2} kN/m · Asw {:.1} / min {:.1} / vorh {:.1} mm²/m² · VRd,s {:.1} kN/m",a.richtung,if a.richtung=="Hülle"{"Vergleich".into()}else{format!("{:.2}°",a.winkel)},a.v,a.vrc,a.vmax,a.bedarf,a.min,a.vorhanden,a.vr_s)
}
fn lang(a: &Wert) -> String {
    format!("d {:.2} · z {:.2} · ρl {:.5} · M {:.2} · σcp {:.4} · vmin {:.4} · VRd,cc {:.1} · cot θ ≤ {:.3} · sl/st ≤ {:.1}/{:.1} mm · ΔFtd {:.2} kN/m · ΔAs {:.1} mm²/m",a.d,a.z,a.rho,a.m,a.scp,a.vmin,a.vcc,a.cot_limit,a.s_l,a.s_t,a.delta_zug,a.as_zusatz)
}
fn kombi(t: &Zeile) -> String {
    let a = |v: [f64; 4]| v.map(|n| format!("{n:.1}")).join(" / ");
    format!(
        "Weitergeführt {} · gleichzeitiger Bedarf mit Zuschlag {} mm²/m",
        a(t.lage),
        t.mit_zusatz.map(a).unwrap_or_else(|| "offen".into())
    )
}
fn titel(t: &Zeile) -> String {
    let ort = t
        .baryzentrisch
        .map(|[a, b, c]| format!(" · N = {a:.4} / {b:.4} / {c:.4}"))
        .unwrap_or_default();
    format!(
        "E{} · {}{ort} · Qx/Qy {:.2}/{:.2} kN/m · {}",
        t.element,
        t.fall,
        t.werte[6],
        t.werte[7],
        t.zone.as_deref().unwrap_or("ohne Bügelzone")
    )
}
fn position(t: &Detail, q: &Buegel) -> String {
    format!("P{} · {} · {} Stück Ø{} · {} · D {} · Ende {} · H {:.1} · L {:.1} mm · {:.2} kg · Asw {:.1} mm²/m² · sl/st {:.2}/{:.2} · {}",t.pos,t.zone,t.anzahl,q.d,q.form,q.rolle_mm.unwrap(),q.schenkel_mm.unwrap(),q.achshoehe_mm.unwrap(),q.mm,t.kg,t.asw,t.sl,t.st,t.bindung)
}
fn profil(e: &Ergebnis) -> impl Iterator<Item = &String> {
    e.profil.iter().chain(&e.fehler).chain(&e.offen)
}
fn ordnung(e: &Ergebnis) -> Vec<&Zeile> {
    let mut a = e.zeilen.iter().collect::<Vec<_>>();
    a.sort_by(|x, y| {
        let v = |p: &Zeile| {
            let a = p.richtungen.last().unwrap();
            a.v / a.vrc.max(1e-8)
        };
        v(y).total_cmp(&v(x))
    });
    a
}
pub(in crate::flaechen) fn anzeigen(ui: &mut Ui, e: &Ergebnis) {
    ui.strong("Plattenschub · 6.2 und 9.3.2");
    for t in profil(e) {
        ui.label(t);
    }
    let liste = ordnung(e);
    let id = ui.make_persistent_id("schubauswahl");
    let mut i = ui
        .data(|d| d.get_temp::<usize>(id))
        .unwrap_or(0)
        .min(liste.len() - 1);
    ui.horizontal_wrapped(|ui| {
        ui.label("Rang nach VEd / VRd,c");
        ui.add(egui::DragValue::new(&mut i).range(0..=liste.len() - 1));
        egui::ComboBox::from_id_salt("schubfall")
            .selected_text(titel(liste[i]))
            .show_ui(ui, |ui| {
                egui::ScrollArea::vertical().max_height(240.).show_rows(
                    ui,
                    20.,
                    liste.len(),
                    |ui, r| {
                        for j in r {
                            ui.selectable_value(&mut i, j, titel(liste[j]));
                        }
                    },
                );
            });
    });
    ui.data_mut(|d| d.insert_temp(id, i));
    let t = liste[i];
    let (r, _) =
        ui.allocate_exact_size(egui::vec2(ui.available_width(), 230.), egui::Sense::hover());
    let p = ui.painter_at(r);
    let [lo, hi] = feld(&e.ringe[0]);
    let k = ((r.width() - 16.) as f64 / (hi[0] - lo[0])).min(210. / (hi[1] - lo[1]));
    let pt = |q: Punkt| {
        egui::pos2(
            r.left() + 8. + ((q[0] - lo[0]) * k) as f32,
            r.bottom() - 8. - ((q[1] - lo[1]) * k) as f32,
        )
    };
    for (&id, a) in &e.elemente {
        let col = if id == t.element {
            crate::design::RED
        } else if e.spitzen.contains(&id) {
            crate::design::WARNUNG
        } else {
            crate::design::INK.gamma_multiply(0.25)
        };
        p.add(egui::Shape::closed_line(
            a.iter().copied().map(pt).collect(),
            (if id == t.element { 3. } else { 1. }, col),
        ));
    }
    for a in &e.ringe {
        p.add(egui::Shape::closed_line(
            a.iter().copied().map(pt).collect(),
            (1., crate::design::INK),
        ));
    }
    for q in &e.staebe {
        let a = &q.lokal_mm;
        let m = |i: usize| pt([a[i][0], a[i][1]]);
        p.line_segment(
            [m(a.len() / 4), m(3 * a.len() / 4)],
            (1., crate::design::TEAL),
        );
    }
    if e.spitzen.contains(&t.element) {
        ui.colored_label(
            crate::design::WARNUNG,
            "Extremwert oder Prüfbereich · Lastpfad und Netz gesondert untersuchen",
        );
    }
    ui.label(kombi(t));
    for a in &t.richtungen {
        ui.strong(kurz(a));
        ui.label(lang(a));
    }
    for a in &t.offen {
        ui.label(a);
    }
    for a in &e.details {
        let q = e.staebe.iter().find(|q| q.pos == a.pos).unwrap();
        ui.label(position(a, q));
        let (r, _) = ui.allocate_exact_size(egui::vec2(210., 155.), egui::Sense::hover());
        let p = ui.painter_at(r);
        let pts = schnitt(q, a.y);
        p.add(egui::Shape::line(
            pts.iter()
                .map(|[x, y]| r.min + egui::vec2(*x as f32, *y as f32))
                .collect(),
            (3., crate::design::TEAL),
        ));
    }
}
fn schnitt(q: &Buegel, y: bool) -> Vec<Punkt> {
    let pts: Vec<_> = q
        .lokal_mm
        .iter()
        .map(|p| [p[usize::from(!y)], -p[2]])
        .collect();
    let [a, b] = feld(&pts);
    let s = (175. / (b[0] - a[0])).min(135. / (b[1] - a[1]));
    pts.iter()
        .map(|p| [10. + (p[0] - a[0]) * s, 10. + (p[1] - a[1]) * s])
        .collect()
}
fn esc(t: &str) -> String {
    t.replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
        .replace('"', "&quot;")
}
pub(in crate::flaechen) fn bericht(e: &Ergebnis) -> String {
    let mut s = String::from("<h3>Plattenschub · EC2 6.2 und 9.3.2 · Entwurf</h3>");
    for a in profil(e) {
        write!(s, "<p>{}</p>", esc(a)).unwrap()
    }
    s.push_str("<p>X und Y in Verlegerichtung, Q entlang der Resultierenden. Raster in 1°-Schritten. Hülle aus |Q|, Hauptzug und ungünstigster Lage ohne Zuordnung zu einem Einzelwinkel. * bezeichnet Extremum, Sprung oder markierte Zone.</p>");
    let [lo, hi] = feld(&e.ringe[0]);
    let k = (740. / (hi[0] - lo[0])).min(440. / (hi[1] - lo[1]));
    let pt = |a: Punkt| {
        format!(
            "{:.2},{:.2}",
            10. + k * (a[0] - lo[0]),
            10. + k * (hi[1] - a[1])
        )
    };
    s.push_str("<svg viewBox='0 0 760 460' width='95%' fill='none'>");
    for (id, pts) in &e.elemente {
        write!(
            s,
            "<polygon stroke='{}' points='{}'><title>E{id}</title></polygon>",
            if e.spitzen.contains(id) {
                "#c63c15"
            } else {
                "#bcc9ce"
            },
            pts.iter().copied().map(pt).collect::<Vec<_>>().join(" ")
        )
        .unwrap()
    }
    for r in &e.ringe {
        write!(
            s,
            "<polygon stroke='#182933' points='{}'/>",
            r.iter().copied().map(pt).collect::<Vec<_>>().join(" ")
        )
        .unwrap()
    }
    for q in &e.staebe {
        write!(
            s,
            "<polyline stroke='#00716a' points='{}'><title>P{}</title></polyline>",
            q.lokal_mm
                .iter()
                .map(|p| pt([p[0], p[1]]))
                .collect::<Vec<_>>()
                .join(" "),
            q.pos
        )
        .unwrap()
    }
    s.push_str("</svg>");
    for a in &e.details {
        let q = e.staebe.iter().find(|q| q.pos == a.pos).unwrap();
        write!(s,"<h4>{}</h4><svg width='210' height='155'><polyline fill='none' stroke='#00716a' stroke-width='3' points='{}'/></svg>",esc(&position(a,q)),schnitt(q,a.y).iter().map(|v|format!("{:.2},{:.2}",v[0],v[1])).collect::<Vec<_>>().join(" ")).unwrap()
    }
    s.push_str("<table><thead><tr><th>Fall und Element</th><th>Richtungsnachweis · mm, MPa, kN/m</th></tr></thead><tbody>");
    for (i, t) in ordnung(e).into_iter().enumerate() {
        let a = t.richtungen.last().unwrap();
        write!(
            s,
            "<tr><td>{}{}<br>{}</td><td>{}",
            if e.spitzen.contains(&t.element) {
                "* "
            } else {
                ""
            },
            esc(&titel(t)),
            esc(&t.offen.join(" · ")),
            kurz(a)
        )
        .unwrap();
        if i < 8 || a.bedarf > 0. {
            write!(s, "<br>{}<br>{}", lang(a), kombi(t)).unwrap();
            for q in &t.richtungen[..4] {
                write!(s, "<br>{}", kurz(q)).unwrap()
            }
        }
        s.push_str("</td></tr>")
    }
    s.push_str("</tbody></table>");
    s
}
