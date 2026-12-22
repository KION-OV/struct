use super::*;
fn zahl(ui: &mut egui::Ui, t: &str, x: &mut f64) {
    ui.horizontal_wrapped(|ui| {
        ui.label(t);
        ui.add(egui::DragValue::new(x).speed(0.05).max_decimals(6));
    });
}
fn explizit(ui: &mut egui::Ui, t: &str, x: &mut Option<f64>) {
    let mut aktiv = x.is_some();
    ui.horizontal_wrapped(|ui| {
        if ui.checkbox(&mut aktiv, t).changed() {
            *x = aktiv.then_some(0.);
        }
        if let Some(y) = x {
            ui.add(egui::DragValue::new(y).speed(0.1).max_decimals(6));
        } else {
            ui.label("offen");
        }
    });
}
fn text(ui: &mut egui::Ui, t: &str, x: &mut String) {
    ui.label(t);
    ui.text_edit_singleline(x);
}
pub fn zeigen(ui: &mut egui::Ui, v: &mut Option<Eingabe>, k: &Kontext<'_>) {
    ui.separator();
    ui.strong("Durchstanzen · Flachdecke");
    if v.is_none() {
        if ui.button("Stützenprüfung anlegen").clicked() {
            *v = Some(Eingabe::default());
        }
        return;
    }
    if ui.button("Durchstanzprüfung entfernen …").clicked() {
        ui.data_mut(|d| d.insert_temp(ui.id().with("entfernen-ds"), true));
    }
    let id = ui.id().with("entfernen-ds");
    if ui.data(|d| d.get_temp::<bool>(id)).unwrap_or_default() {
        if ui.button("Alle Stützeneingaben entfernen").clicked() {
            *v = None;
            ui.data_mut(|d| d.remove::<bool>(id));
            return;
        }
        if ui.button("Abbrechen").clicked() {
            ui.data_mut(|d| d.remove::<bool>(id));
        }
    }
    let v = v.as_mut().unwrap();
    ui.label(format!(
        "{} · {} · {:.1} mm · Achsen lokal in Verlegerichtung",
        k.land, k.region, k.dicke_mm
    ));
    ui.label("Konstante Ortbetonvollplatte ohne Vorspannung, Membrankraft, Kopfverstärkung, hohe Gegenlast oder Öffnung im Stützenkopf. Nur obere Zuglagen und senkrechte Bügel.");
    ui.horizontal_wrapped(|ui| {
        ui.selectable_value(&mut v.generation, 1, "EC2 · Generation 1");
    });
    text(
        ui,
        "Ausgabe, nationale Abschnitte 6.4 / 9.4.3 und Parameterquelle",
        &mut v.ausgabe,
    );
    for (t, x) in [
        ("fck [MPa]", &mut v.fck),
        ("fyk [MPa]", &mut v.fyk),
        ("γc", &mut v.gamma_c),
        ("γs", &mut v.gamma_s),
        ("αcc", &mut v.alpha_cc),
    ] {
        zahl(ui, t, x);
    }
    if k.land == "AT" {
        ui.label("ÖNORM · bestätigte Projektwerte. Obergrenzen gelten gemeinsam.");
        let p = v.at.get_or_insert_with(Default::default);
        for (t, x) in [
            ("CRd,c inkl. γc", &mut p.crdc),
            ("Faktor vmin vor √(k³ fck)", &mut p.vmin),
            ("ρl,max als Anteil", &mut p.rho_max),
            ("βmin", &mut p.beta_min),
            ("vRd,max am Anschnitt [MPa]", &mut p.vmax_rand),
            ("vRd,max / vRd,c bei u1", &mut p.vmax_u1),
            ("k außen", &mut p.k_out),
            ("fywd,ef [MPa]", &mut p.fyd_eff),
            ("Ømax / d", &mut p.phi_d),
            ("κ Reihe 1", &mut p.kappa1),
            ("κ Reihe 2", &mut p.kappa2),
            ("s0,min / d", &mut p.s0_min),
        ] {
            zahl(ui, t, x);
        }
    } else if v.at.is_some() && ui.button("AT-Werte verwerfen").clicked() {
        v.at = None
    }
    let mut weg = None;
    for (i, s) in v.stuetzen.iter_mut().enumerate() {
        egui::CollapsingHeader::new(format!("Stütze {} · {}",i+1,s.name)).id_salt(("ds",i)).default_open(true).show(ui,|ui|{
text(ui,"Kennung",&mut s.name);
zahl(ui,"X [mm]",&mut s.x);zahl(ui,"Y [mm]",&mut s.y);
ui.horizontal_wrapped(|ui|{for x in ["Innen","Rand","Ecke"]{ui.selectable_value(&mut s.lage,x.to_owned(),x);}});
ui.horizontal_wrapped(|ui|{for x in ["Rechteck","Kreis"]{ui.selectable_value(&mut s.form,x.to_owned(),x);}});
let rund=s.rund();zahl(ui,if rund{"Ø [mm]"}else{"cx [mm]"},&mut s.cx);
if !rund{zahl(ui,"cy [mm]",&mut s.cy);}
ui.label("Obere verankerte Zugbewehrung im Mittel über die Stützenbreite zuzüglich beidseits 3d. Unterbrechungen und Rand berücksichtigen.");
for (j,(t,x)) in [("X",&mut s.as_x),("Y",&mut s.as_y)].into_iter().enumerate(){
let [p,ab,_]=k.lagen[j+2];zahl(ui,&format!("As {t} [mm²/m] · Lage {:.1}",1000.*as_mm(p)/ab),x);}
text(ui,"Beleg für Stützstreifen, Verankerung und Modellgrenzen",&mut s.detail);
ui.label("Alle ULS_STR-Fälle. Positive Auflagerkraft vor Abzug. Momente um lokale Achsen am wirksamen Schnitt. β als belegte Untergrenze inklusive Rand, Ausmitte und Öffnungen. Nullwerte ausdrücklich anhaken.");
for f in k.faelle{
if !s.lasten.iter().any(|l|&l.fall==f)&&ui.button(format!("{f} ergänzen")).clicked(){s.lasten.push(Last{fall:f.clone(),..Default::default()})}
}
let mut raus=None;
for (j,l) in s.lasten.iter_mut().enumerate(){
ui.push_id(("last",j),|ui|{
ui.strong(&l.fall);
text(ui,"Quelle und Lauf, Bezug M, β, k und ggf. Lastabzug",&mut l.quelle);
zahl(ui,"VEd [kN]",&mut l.v);
explizit(ui,"Mx [kNm]",&mut l.mx);explizit(ui,"My [kNm]",&mut l.my);
explizit(ui,"Anrechenbares q [kN/m²]",&mut l.q);
zahl(ui,"Belegte Lastfläche [m²]",&mut l.flaeche);
zahl(ui,"β Vorgabe",&mut l.beta);zahl(ui,"kx zu Mx",&mut l.kx);zahl(ui,"ky zu My",&mut l.ky);
if ui.button("Einwirkung entfernen").clicked(){raus=Some(j)}
});}
if let Some(j)=raus{s.lasten.remove(j);}
ui.strong("Bügelreihen ab Stützenrand");
if !s.reihen.is_empty(){zahl(ui,"Seitliche Deckung [mm]",&mut s.deckung);}
let mut raus=None;
for (j,r) in s.reihen.iter_mut().enumerate(){
ui.push_id(("reihe",j),|ui|{
zahl(ui,&format!("Reihe {} · Abstand [mm]",j+1),&mut r.radius);
ui.horizontal_wrapped(|ui|{ui.label("Schenkel");ui.add(egui::DragValue::new(&mut r.anzahl));});
zahl(ui,"Ø [mm]",&mut r.phi);
if ui.button("Reihe entfernen").clicked(){raus=Some(j)}
});}
if let Some(j)=raus{s.reihen.remove(j);}
if ui.button("Reihe ergänzen").clicked(){s.reihen.push(Reihe::default());}
if ui.button("Diese Stütze entfernen").clicked(){weg=Some(i);}
});
    }
    if let Some(i) = weg {
        v.stuetzen.remove(i);
    }
    if ui.button("Stütze hinzufügen").clicked() {
        v.stuetzen.push(Stuetze::default());
    }
    let h = stand(v, k);
    if v.stand != h {
        ui.label("Geltung, Fachangaben und alle Kombinationen prüfen.");
        if ui.button("Eingaben für diesen Stand bestätigen").clicked() {
            v.stand = h;
        }
    } else {
        ui.label("Eingabestand bestätigt · keine Freigabe");
    }
    if let Err(m) = rechnen(v, k) {
        ui.colored_label(ui.visuals().warn_fg_color, m);
    }
}
fn linien(b: &Bild) -> Vec<(Vec<P>, usize)> {
    let mut list = vec![];
    for r in b.ringe.iter().chain([&b.kopf]) {
        let mut weg = r.clone();
        weg.push(r[0]);
        list.push((weg, 0));
    }
    for (seg, c) in [(&b.innen, 1), (&b.aussen, 2)] {
        for &[p, q] in seg {
            if let Some((weg, f)) = list.last_mut() {
                if *f == c && dist(*weg.last().unwrap(), p) < 1e-6 {
                    weg.push(q);
                    continue;
                }
            }
            list.push((vec![p, q], c));
        }
    }
    list
}
fn mass(b: &Bild) -> f64 {
    b.innen
        .iter()
        .chain(&b.aussen)
        .flatten()
        .flatten()
        .map(|x| x.abs())
        .fold(1., f64::max)
        * 1.3
}
const FARBEN: [[u8; 3]; 3] = [[128, 135, 142], [20, 139, 145], [202, 115, 38]];
const TITEL:&str="Lokale Ansicht · +X rechts, +Y oben · grau Beton und Stütze · türkis u1 · orange uout · Punkte Bügelschenkel";
pub fn anzeigen(ui: &mut egui::Ui, e: &Ergebnis) {
    for m in &e.fehler {
        ui.colored_label(ui.visuals().error_fg_color, m);
    }
    for m in &e.offen {
        ui.colored_label(ui.visuals().warn_fg_color, m);
    }
    for z in &e.zeilen {
        ui.label(z);
    }
    for b in &e.bilder {
        ui.strong(&b.name);
        ui.label(TITEL);
        let n = ui.available_width().min(440.);
        let (rect, _) = ui.allocate_exact_size(egui::vec2(n, n), egui::Sense::hover());
        let p = ui.painter_at(rect);
        let f = n / (2. * mass(b) as f32);
        let pos = |[x, y]: P| rect.center() + egui::vec2(x as f32, -y as f32) * f;
        for (weg, c) in linien(b) {
            let [r, g, h] = FARBEN[c];
            p.add(egui::Shape::line(
                weg.into_iter().map(pos).collect(),
                egui::Stroke::new(1.7_f32, egui::Color32::from_rgb(r, g, h)),
            ));
        }
        for &x in &b.punkte {
            p.circle_filled(pos(x), 2.5, ui.visuals().text_color());
        }
    }
}
fn esc(s: &str) -> String {
    s.replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
        .replace('"', "&quot;")
        .replace('\'', "&#39;")
}
pub fn bericht(e: &Ergebnis) -> String {
    let mut s = "<section><h3>Durchstanzen · Prüfstand</h3>".to_string();
    for (t, liste) in [
        ("Fehler · ", &e.fehler),
        ("Offen · ", &e.offen),
        ("", &e.zeilen),
    ] {
        for m in liste {
            s += &format!("<p>{t}{}</p>", esc(m));
        }
    }
    for b in &e.bilder {
        let n = mass(b);
        let f = 230. / n;
        s+=&format!("<figure style='break-inside:avoid'><figcaption>{} · {TITEL} · Ausschnitt ±{n:.1} mm</figcaption><svg xmlns='http://www.w3.org/2000/svg' viewBox='-230 -230 460 460' style='width:100%;max-width:130mm;overflow:hidden'>",esc(&b.name));
        for (weg, c) in linien(b) {
            let [r, g, h] = FARBEN[c];
            s += &format!(
                "<polyline fill='none' stroke='rgb({r},{g},{h})' stroke-width='1.8' points='"
            );
            for [x, y] in weg {
                s += &format!("{:.3},{:.3} ", x * f, -y * f);
            }
            s += "'/>";
        }
        for &[x, y] in &b.punkte {
            s += &format!(
                "<circle cx='{:.3}' cy='{:.3}' r='2.6' fill='#24282c'/>",
                x * f,
                -y * f
            );
        }
        s += "</svg></figure>";
    }
    s += "</section>";
    s
}
