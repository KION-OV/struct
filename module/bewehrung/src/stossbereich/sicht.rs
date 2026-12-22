use super::*;
fn zeile(ui: &mut egui::Ui, t: &str, s: &mut String) {
    ui.horizontal_wrapped(|ui| {
        ui.label(t);
        ui.add(
            egui::TextEdit::singleline(s)
                .desired_width(195.)
                .hint_text("offen")
                .char_limit(512),
        );
    });
}
fn skizze(ui: &mut egui::Ui, s: &Verbindung, z: &Layout) {
    let lo = s.von as f64 - lang(s) * 0.22;
    let hi = s.bis as f64 + lang(s) * 0.22;
    let (r, _) = ui.allocate_exact_size(
        egui::vec2(ui.available_width().max(40.), 115.),
        egui::Sense::hover(),
    );
    let p = ui.painter_at(r);
    let pt = |x: f64, y: f32| {
        egui::pos2(
            r.left() + r.width() * ((x - lo) / (hi - lo)) as f32,
            r.top() + y,
        )
    };
    let col = ui.visuals().text_color();
    let blau = egui::Color32::from_rgb(25, 149, 157);
    let orange = egui::Color32::from_rgb(210, 119, 42);
    let a = s.von as f64;
    let b = s.bis as f64;
    for t in [a, b - lang(s) / 3.] {
        p.rect_filled(
            egui::Rect::from_two_pos(pt(t, 23.), pt(t + lang(s) / 3., 87.)),
            0.,
            blau.linear_multiply(0.13),
        );
    }
    for &x in z.stellen.keys() {
        if (lo..=hi).contains(&(x as f64)) {
            p.line_segment(
                [pt(x as f64, 26.), pt(x as f64, 84.)],
                egui::Stroke::new(1.2_f32, col),
            );
        }
    }
    for (von, bis, y, c) in [(lo, b, 47., blau), (a, hi, 65., orange)] {
        p.line_segment([pt(von, y), pt(bis, y)], egui::Stroke::new(4_f32, c));
    }
    for v in [a, b] {
        p.text(
            pt(v, 16.),
            egui::Align2::CENTER_CENTER,
            format!("{v:.0}"),
            egui::FontId::proportional(11.),
            col,
        );
    }
    p.text(
        pt(mitte(s), 101.),
        egui::Align2::CENTER_CENTER,
        format!("l₀ vorhanden {:.0} mm", lang(s)),
        egui::FontId::proportional(12.),
        col,
    );
    ui.small("Achse ab A · reale Bügelstationen senkrecht · Enddrittel hinterlegt · Querabstand schematisch");
}
pub(crate) fn zeigen(ui: &mut egui::Ui, e: &mut Option<Eingabe>, bl: &Blatt, f: &Feld) {
    ui.collapsing("8.7 · Übergreifungsstöße",|ui|{
if e.is_none(){
if ui.button("Stoßnachweis ergänzen").clicked(){*e=Some(Eingabe::default());}
return
}
let q=e.as_mut().unwrap();
ui.label("EC2 Generation 1 · gerippte Einzelstäbe mit geraden Stoßenden · Betonage von oben. Stäbe, Übergang und Verbundwerte in der Längsbewehrung bearbeiten.");
ui.horizontal_wrapped(|ui|{for p in [DE,AT]{ui.selectable_value(&mut q.profil,p.into(),p);}});
zeile(ui,"Ausgabe, nationale Abschnitte und Geltung",&mut q.ausgabe);
zeile(ui,"Beleg für Stahl, Duktilität und Anwendung",&mut q.stahl);
zeile(ui,"fyk [MPa]",&mut q.fyk);zeile(ui,"γs",&mut q.gs);zeile(ui,"γc",&mut q.gc);
if q.profil==AT{zeile(ui,"αct für Verbund",&mut q.alpha_ct);zeile(ui,"Höhe guter Verbund ab Unterkante mm",&mut q.at_limit);zeile(ui,"Bügel · Dmin / φ",&mut q.at_rolle);}
if let Some(detail)=&f.laengs{
let l=detail.bilanz(&f.quelle);
let z=f.layout(&f.entwurf);
if l.stoesse.is_empty(){ui.label("Zuerst in der Längsbewehrung einen Stoß mit Übergangsstation anlegen.");}
if ui.button("Aktuelle Stoßpaare zuordnen").clicked(){
q.stoesse=l.stoesse.iter().map(|s|q.stoesse.iter().find(|t|passt(t,&s.links,&s.rechts)).cloned().unwrap_or_else(||Satz{links:s.links.clone(),rechts:s.rechts.clone(),..Default::default()})).collect();
q.stand.clear();
}
for (i,s) in l.stoesse.iter().enumerate(){ui.push_id(("stoss",i),|ui|{
ui.separator();ui.strong(format!("{} → {} · {:.1} mm licht · Übergang bei {} mm",s.links,s.rechts,s.licht,s.uebergang));
if let Ok(z)=&z{skizze(ui,s,z);}
let Some(p)=q.stoesse.iter_mut().find(|p|passt(p,&s.links,&s.rechts))else{ui.label("Stoßpaar neu zuordnen.");return};
ui.horizontal_wrapped(|ui|{for t in [ZUG,DRUCK]{ui.selectable_value(&mut p.art,t.into(),t);}for t in ["gut","mäßig"]{ui.selectable_value(&mut p.verbund,t.into(),format!("Verbund {t}"));}});
ui.horizontal_wrapped(|ui|{for t in ["STRUCT","Extern"]{if ui.selectable_value(&mut p.herkunft,t.into(),t).changed(){p.kombi.clear();p.zugelassen=false;}}});
if p.herkunft=="STRUCT"{match kombinationen(f){
Ok(liste)=>{egui::ComboBox::from_id_salt("kombi").selected_text(if p.kombi.is_empty(){"ULS_STR auswählen"}else{&p.kombi}).show_ui(ui,|ui|{for k in liste{ui.selectable_value(&mut p.kombi,k.clone(),k);}});},
Err(m)=>{ui.label(m);}
}}else if p.herkunft=="Extern"{zeile(ui,"Externe GZT-Kombination / Hülle",&mut p.kombi);}
zeile(ui,"Beleg der Spannung über die Stoßlänge",&mut p.beleg);
zeile(ui,"|σsd| am Stoß [MPa]",&mut p.sigma);
zeile(ui,"Lage, Betonage und Detailbeleg",&mut p.zone);
if q.profil==AT{
zeile(ui,"α6 Projekt",&mut p.alpha_at);zeile(ui,"Max. Anteil [%]",&mut p.anteil_at);zeile(ui,"l₀,min Projekt [mm]",&mut p.min_at);zeile(ui,"Zusätzliches Minimum ΣAst [mm²], ggf. 0",&mut p.quer_at);
}
ui.checkbox(&mut p.zugelassen,"Spannungshülle, Beanspruchungsart und Anwendungsbereich fachlich bestätigt");
});}
if q.stand!=stand(q,bl,f,&f.entwurf)&&ui.button("Nachweise und Belege dem aktuellen Stand zuordnen").clicked(){q.stand=stand(q,bl,f,&f.entwurf);}
match z{Ok(z)=>{
let mut b=Bericht::default();pruefen(q,bl,f,&f.entwurf,&z,&mut b);
for t in b.zeilen(){ui.label(t);}
},Err(m)=>{ui.label(m);}}
}else{ui.label("Längsbewehrung fehlt.");}
if ui.button("Ergänzenden Stoßnachweis entfernen").clicked(){*e=None;}
});
}
