//! Maßstäbliche Draufsicht und Schnitt in der Achse der gewählten Ankerreihe.
use super::*;
use egui::{vec2, Align2, FontId, Rect, Sense, Stroke};

pub(super) fn bild(ui: &mut Ui, v: &Fuss, r: &Ergebnis, f: &Nachweis, wahl: &mut usize) {
    let k = &f.kontakt;
    let q = &r.bezug.profil;
    let text = ui.visuals().text_color();
    let hinter = ui.visuals().panel_fill;
    let blau = ui.visuals().hyperlink_color;
    let gelb = ui.visuals().warn_fg_color;
    let grau = text.gamma_multiply(0.35);
    let farbe = |x: f64| blau.gamma_multiply((0.13 + 0.65 * x.clamp(0., 1.)) as f32);
    let font = FontId::proportional(11.);
    let breite = ui.available_width().clamp(150., 800.);
    let hoehe = (breite * 0.95).clamp(238., 335.);
    let (a, p) = ui.allocate_painter(vec2(breite, hoehe), Sense::click());
    let mass = ((breite - 64.) / v.b_mm as f32).min((hoehe - 54.) / v.l_mm as f32);
    let c = a.rect.center();
    let ort = |[u, v]: Ort| c + vec2(u as f32, -v as f32) * mass;
    let box_linie = |b: f64, h: f64, f: egui::Color32, dicke: f32| {
        let e = [[-b, -h], [b, -h], [b, h], [-b, h]].map(ort);
        for i in 0..4 {
            p.line_segment([e[i], e[(i + 1) % 4]], Stroke::new(dicke, f));
        }
    };
    for g in &k.zonen {
        let mut mesh = egui::Mesh::default();
        for (x, w) in g.punkte_mm.iter().zip(&g.druck_mpa) {
            mesh.colored_vertex(ort(*x), farbe(*w / r.aufbau.fjd_mpa));
        }
        for i in 2..g.punkte_mm.len() as u32 {
            mesh.add_triangle(0, i - 1, i)
        }
        p.add(egui::Shape::mesh(mesh));
    }
    for g in if k.mit_steg {
        &r.aufbau.flaechen
    } else {
        &r.aufbau.gurtflaechen
    } {
        let [a, b] = g.von;
        let [c, d] = g.bis;
        let e = [[a, b], [c, b], [c, d], [a, d]].map(ort);
        for i in 0..4 {
            p.line_segment([e[i], e[(i + 1) % 4]], Stroke::new(0.6_f32, grau));
        }
    }
    box_linie(v.b_mm / 2., v.l_mm / 2., text, 1.4);
    let (x, y) = (q.b / 2., q.h / 2.);
    for s in [-1., 1.] {
        p.rect_filled(
            Rect::from_two_pos(ort([-x, s * y]), ort([x, s * (y - q.tf)])),
            0.,
            text,
        );
    }
    p.rect_filled(
        Rect::from_two_pos(ort([-q.tw / 2., -y + q.tf]), ort([q.tw / 2., y - q.tf])),
        0.,
        text,
    );
    for l in &r.aufbau.naehte {
        p.line_segment([ort(l.von), ort(l.bis)], Stroke::new(1.25_f32, gelb));
    }
    if let Some(o) = k.mitte_mm {
        let m = ort(o);
        p.circle_filled(m, 4.2, hinter);
        for d in [vec2(4., 0.), vec2(0., 4.)] {
            p.line_segment([m - d, m + d], Stroke::new(1.5_f32, blau));
        }
    }
    let vmax = k
        .anker
        .iter()
        .map(|x| super::ort(x.quer_kn))
        .fold(0., f64::max);
    for (i, x) in k.anker.iter().enumerate() {
        let m = ort(x.ort_mm);
        let radius = (v.loch_mm as f32 * mass * 0.5).max(4.);
        let aktiv = i == *wahl;
        let farbe = if x.zug_kn > TOL { gelb } else { text };
        let ring = (r.anker.scheibe_mm as f32 * mass * 0.5).max(radius + 2.);
        if aktiv {
            p.circle_stroke(m, ring + 3., Stroke::new(1.8_f32, blau));
        }
        p.circle_stroke(m, ring, Stroke::new(0.9_f32, farbe));
        p.circle_filled(m, radius, if x.zug_kn > TOL { farbe } else { hinter });
        p.circle_stroke(m, radius, Stroke::new(1.1_f32, farbe));
        p.text(
            m,
            Align2::CENTER_CENTER,
            (i + 1).to_string(),
            font.clone(),
            if x.zug_kn > TOL { hinter } else { text },
        );
        if vmax > TOL && super::ort(x.quer_kn) > TOL {
            let richtung = vec2(x.quer_kn[0] as f32, -x.quer_kn[1] as f32);
            p.arrow(
                m + richtung.normalized() * (ring + 2.),
                richtung * (14. / vmax as f32),
                Stroke::new(1.4_f32, farbe),
            );
        }
        if a.clicked()
            && a.interact_pointer_pos()
                .is_some_and(|x| x.distance(m) <= ring.max(13.))
        {
            *wahl = i
        }
    }
    p.text(
        a.rect.center_top() + vec2(0., 3.),
        Align2::CENTER_TOP,
        format!("Platte {:.0} × {:.0} × {:.0} mm", v.b_mm, v.l_mm, v.t_mm),
        font.clone(),
        text,
    );
    let start = a.rect.left_bottom() + vec2(10., -9.);
    p.arrow(start, vec2(19., 0.), Stroke::new(1.2_f32, text));
    p.arrow(start, vec2(0., -19.), Stroke::new(1.2_f32, text));
    p.text(
        start + vec2(23., 0.),
        Align2::LEFT_CENTER,
        "u",
        font.clone(),
        text,
    );
    p.text(
        start - vec2(0., 22.),
        Align2::CENTER_BOTTOM,
        "v",
        font.clone(),
        text,
    );
    p.text(
        a.rect.right_bottom() - vec2(3., 4.),
        Align2::RIGHT_BOTTOM,
        format!("Raster {:.0} × {:.0} mm", v.raster_mm[0], v.raster_mm[1]),
        font.clone(),
        text,
    );
    ui.small("Blau zeigt den Druck bis fjd. Das Kreuz markiert den Druckmittelpunkt. Gefüllte Anker tragen Zug. Die Pfeile zeigen Querkräfte. Einen Anker anklicken, um die Werte zu sehen.");
    ui.collapsing("Schnitt durch die Verankerung",|ui|{
        let b=&v.beton;let an=&r.anker;
        let (a,p)=ui.allocate_painter(vec2(breite,225.),Sense::hover());
        let w=b.seiten_mm[2]+b.seiten_mm[3];
        let oben=an.ueberstand_mm.max(v.t_mm+b.t_moertel_mm+80.);
        let mass=((breite-18.)/w as f32).min(178./(b.h_mm+oben) as f32);
        let mitte=a.rect.center()+vec2((b.seiten_mm[2]-b.seiten_mm[3]) as f32,(oben-b.h_mm) as f32)*0.5*mass;
        let pt=|y:f64,z:f64|mitte+vec2(y as f32,-z as f32)*mass;
        let rechteck=|x:f64,y:f64,h:f64,h2:f64,f:egui::Color32|{
            p.rect_filled(Rect::from_two_pos(pt(x,h),pt(y,h2)),0.,f);
        };
        let t=b.t_moertel_mm+v.t_mm;
        rechteck(-b.seiten_mm[2],b.seiten_mm[3],-b.h_mm,0.,grau);
        rechteck(-v.l_mm/2.,v.l_mm/2.,0.,b.t_moertel_mm,gelb);
        rechteck(-v.l_mm/2.,v.l_mm/2.,b.t_moertel_mm,t,text);
        for s in [-1.,1.]{
            rechteck(s*q.h/2.,s*(q.h/2.-q.tf),t,oben,text);
            let d=an.d_mm/2.;
            let achse=s*v.raster_mm[1]*0.5;
            rechteck(achse-d,achse+d,-an.hnom_mm,an.ueberstand_mm,blau);
            if an.kopf_mm2>0.{
                rechteck(achse-an.kopf_d_mm/2.,achse+an.kopf_d_mm/2.,-an.hnom_mm,-an.hef_mm,blau);
            }else{
                rechteck(achse-d*1.3,achse+d*1.3,-an.hnom_mm,-an.hef_mm,blau);
            }
            rechteck(achse-an.scheibe_mm/2.,achse+an.scheibe_mm/2.,t,t+an.scheibe_t_mm,grau);
            rechteck(achse-1.5*d,achse+1.5*d,t+an.scheibe_t_mm,t+an.scheibe_t_mm+an.mutter_mm,text);
        }
        p.text(a.rect.center_top(),Align2::CENTER_TOP,format!("v / Z · hef {:.0} mm · h {:.0} mm",an.hef_mm,b.h_mm),font.clone(),text);
        p.text(a.rect.center_bottom(),Align2::CENTER_BOTTOM,format!("Rand −v {:.0} mm · +v {:.0} mm",v.kanten()[2],v.kanten()[3]),font,text);
        ui.small("Schnitt in v-Richtung. Maße ab Betonoberkante. Mutter, Gewinde, Scheiben und Spreizmechanismus sind schematisch.");
    });
}
