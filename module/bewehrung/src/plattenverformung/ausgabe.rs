use super::*;
use egui::{Color32, Pos2, Sense, Stroke, Ui, Vec2};
use std::fmt::Write as _;
fn esc(t: &str) -> String {
    t.replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
        .replace('"', "&quot;")
        .replace('\'', "&#39;")
}
fn opt(x: Option<f64>) -> String {
    x.map_or_else(|| "–".into(), z)
}
fn paar(p: P) -> String {
    format!("{} / {}", z(p[0]), z(p[1]))
}
const KURVEN: [(&str, &str, Color32); 7] = [
    ("Kurzzeitlast", "#627789", Color32::from_rgb(98, 119, 137)),
    ("Beim Ausbau", "#8c61a1", Color32::from_rgb(140, 97, 161)),
    ("Ende", "#00736c", Color32::from_rgb(0, 115, 108)),
    ("Nach Ausbau", "#b75516", Color32::from_rgb(183, 85, 22)),
    ("Schwindanteil", "#6e8437", Color32::from_rgb(110, 132, 55)),
    ("Absolut am Ende", "#155192", Color32::from_rgb(21, 81, 146)),
    (
        "Änderung absolut",
        "#8e4234",
        Color32::from_rgb(142, 66, 52),
    ),
];
fn punkte(f: &linie::Fall, l: f64) -> Vec<Vec<P>> {
    let n = if f.art == QP { 4 } else { 1 };
    let max = f
        .extrem
        .iter()
        .take(n)
        .map(|p| p.w_mm.abs())
        .fold(0.01, f64::max);
    (0..n)
        .map(|j| f.kurve.iter().map(|p| [p.x_mm / l, p.w[j] / max]).collect())
        .collect()
}
fn grafik(ui: &mut Ui, a: &Auswertung, f: &linie::Fall) {
    let (r, _) = ui.allocate_exact_size(
        Vec2::new(ui.available_width().clamp(150., 830.), 164.),
        Sense::hover(),
    );
    let stift = ui.painter_at(r);
    stift.rect_filled(r, 5., Color32::from_rgb(245, 248, 249));
    let px = |p: P| {
        Pos2::new(
            r.left() + 6. + (r.width() - 12.) * p[0] as f32,
            r.center().y + p[1] as f32 * 72.,
        )
    };
    stift.line_segment(
        [px([0., 0.]), px([1., 0.])],
        Stroke::new(1_f32, Color32::from_gray(110)),
    );
    ui.horizontal_wrapped(|ui| {
        for (i, p) in punkte(f, a.laenge_mm).iter().enumerate() {
            stift.add(egui::Shape::line(
                p.iter().copied().map(px).collect(),
                Stroke::new(1.7_f32, KURVEN[i].2),
            ));
            ui.colored_label(KURVEN[i].2, KURVEN[i].0);
        }
    });
}
fn grundlagen(e: &Ergebnis) -> Vec<String> {
    let v = &e.eingabe;
    let c = &v.klima;
    let t = &e.zeit;
    let mut info=vec![
        format!("{} · {} · {}",e.land,e.region,v.norm),
        format!("h {} mm · fck {} MPa · fyk {} MPa · Ecm {} MPa · fctm {} MPa · fct,eff {} MPa",z(e.h_mm),z(e.fck),z(e.fyk),z(e.gzg[0]),z(e.gzg[1]),z(e.gzg[2])),
        format!("Satz vor Ausbau {} · frühere Spitzenlast {} · {}",v.vor,v.spitze.as_deref().unwrap_or("keine angesetzt"),v.nachweis),
        format!("Zement {:?} · RH {} % · bis t0 {} °C · h0 {} mm · kh {} · ts {} d · t0 {} d · ta {} d · t {}",c.zement,z(c.rh),z(c.temperatur),z(t.h0_mm),z(t.kh),z(c.ts),z(c.t0),z(c.ta),if c.endwert{"∞".into()}else{format!("{} d",z(c.t))}),
        format!("Belastungsalter korrigiert {} / {} d · φRH {} · βH {} d · fck(t0) {} MPa · Zugfestigkeit beim ersten Lastschritt {} MPa",z(t.t0_korr),z(t.ta_korr),z(t.phi_rh),z(t.beta_h),z(t.fck_0),z(t.fct_0)),
        format!("φ(ta,t0) {} · φ(t,t0) {} · φ(t,ta) {} · Ec,eff {} / {} / {} MPa",z(t.phi_ausbau),z(t.phi_ende_0),z(t.phi_ende_a),z(t.e_eff[0]),z(t.e_eff[1]),z(t.e_eff[2])),
        format!("Anhang B in ‰ · εcd,0 {} · Trocknen {} · autogen {}. Angesetzter Schwund beim Ausbau und am Ende {} ‰.",z(1000.*t.ecd0),paar(t.trocknen.map(|x|x*1000.)),paar(t.autogen.map(|x|x*1000.)),paar(t.schwinden.map(|x|x*1000.))),
        format!("Abgleich mit φeff={} aus der Flächenbemessung · {}",z(e.gzg[3]),c.abgleich),
    ];
    if let Some(q) = &c.projekt {
        info.push(format!("Zeitwerte nach Projektvorgabe · {}. Vergleich nach Anhang B für die drei Kriechzahlen {} / {} / {}.",q.beleg,z(t.phi_anhang[0]),z(t.phi_anhang[1]),z(t.phi_anhang[2])));
    }
    info
}
fn streifen(s: &Streifen, a: &Auswertung) -> Vec<String> {
    let mut basis=vec![
        format!("{} · A {} · B {} · Breite {} mm · L {} mm · Winkel {}°",s.system.name(),paar(s.a),paar(s.b),z(s.breite),z(a.laenge_mm),z(a.winkel_grad)),
        format!("Ausbau / Ende · Setzung A {} mm · Setzung B {} mm · Verdrehung A {} mrad · Überhöhung {} mm",paar(s.setzung_links),paar(s.setzung_rechts),paar(s.verdrehung_mrad),z(s.ueberhoehung)),
        format!("Grenzen Ende / nach Ausbau {} / {} mm · {}",z(s.grenze_mm),z(s.ausbau_mm),s.randbeleg),
    ];
    if let Some(q) = &a.geometrie {
        basis.push(format!("Biegeschlankheit am Schnitt {} mm · d {} mm · As erforderlich / vorhanden {} / {} mm²/m · ρ {} % · ρ′ {} % · K {} · 310/σs {} · Längenfaktor {} · nationale Grenze {} · L/d {} gegenüber {}. {}",z(q.x_mm),z(q.d_mm),z(q.as_erf),z(q.as_vorh),z(100.*q.rho),z(100.*q.rho_druck),z(q.system_k),z(q.sigma_korrektur),z(q.laengenfaktor),z(q.national),z(q.vorhanden),z(q.zulaessig),if q.erfuellt{"Geometriekriterium eingehalten."}else{"Direkter Nachweis erforderlich."}));
    }
    if let Some(q) = &s.kriterium {
        basis.push(format!("Anwendung von 7.4.2 · {}", q.beleg));
    }
    basis
}
fn kurz(f: &linie::Fall) -> String {
    if let Some(m) = &f.meldung {
        return format!("{} · {m}", f.fall);
    }
    if f.art == QP {
        format!(
            "{} · Ende {} mm · nach Ausbau {} mm · ζ bis {}",
            f.fall,
            opt(f.ende_mm),
            opt(f.nach_ausbau_mm),
            z(f.zeta_max)
        )
    } else {
        format!(
            "{} · kurzzeitig {} mm · ζ bis {}",
            f.fall,
            opt(f.extrem.first().map(|p| p.w_mm.abs())),
            z(f.zeta_max)
        )
    }
}
fn info(f: &linie::Fall) -> String {
    format!("{} · |N| bis {} kN/m · |M| bis {} kNm/m · Querbiegung bis {} kNm/m · Drillmoment bis {} kNm/m · gerissen {} mm · {} Auswertungen",f.art,z(f.n_max),z(f.m_max),z(f.quer_max),z(f.drill_max),z(f.gerissen_mm),f.ausgewertet)
}
fn legende() -> &'static str {
    "Positive Werte zeigen nach unten. Die Grenzwerte gelten für den Durchhang gegenüber der Auflagersehne und die Änderung am selben Ort. Bei Kragarmen zählt die Einspannung als Bezug. SLS_CHAR und SLS_FREQ sind getrennte Kurzzeitvergleiche. Eine Streifenrechnung liefert keine globale Durchbiegung der Platte."
}
fn intervalle(a: &Auswertung) -> Vec<String> {
    a.luecken
        .iter()
        .map(|q| {
            format!(
                "{}–{} mm · {} · verfügbare Breite an beiden Enden {} mm · Netzbreite {} mm",
                z(q.von_mm),
                z(q.bis_mm),
                q.ursache,
                paar(q.beton_mm),
                paar(q.netz_mm)
            )
        })
        .collect()
}
pub(crate) fn anzeigen(ui: &mut Ui, e: &Ergebnis) {
    ui.strong("Plattenverformung · 7.4");
    ui.label(legende());
    ui.collapsing("Bauablauf, Kriechen und Schwinden", |ui| {
        for t in grundlagen(e) {
            ui.label(t);
        }
    });
    for t in &e.fehler {
        ui.colored_label(ui.visuals().error_fg_color, t);
    }
    for t in &e.offen {
        ui.colored_label(ui.visuals().warn_fg_color, t);
    }
    for (i, (a, s)) in e.streifen.iter().zip(&e.eingabe.streifen).enumerate() {
        ui.push_id(i,|ui|{
            ui.strong(&a.name);
            for t in streifen(s,a){ui.label(t);}
            if !a.luecken.is_empty(){ui.collapsing("Unterbrochene Breiten",|ui|for q in intervalle(a){ui.label(q);});}
            for (j,f) in a.faelle.iter().enumerate(){
                egui::CollapsingHeader::new(kurz(f)).id_salt(j).show(ui,|ui|{
                    ui.label(info(f));
                    if f.kurve.is_empty(){return}
                    grafik(ui,a,f);
                    for (n,p)in f.extrem.iter().enumerate(){ui.label(format!("{} · {} mm bei x = {} mm",KURVEN[n].0,z(p.w_mm),z(p.x_mm)));}
                    if let Some(t)=f.schnitte.iter().max_by(|a,b|a.k[2].abs().max(a.k[0].abs()).total_cmp(&b.k[2].abs().max(b.k[0].abs()))){
                        let w=t.dauer.map_or(t.kurz,|l|l.ende);
                        ui.small(format!("Stärkste örtliche Krümmung im Vergleich · x {} mm · M {} kNm/m · Mcr {} kNm/m · ζ aktuell / vorher / angesetzt {} / {} / {} · I I/II {} / {} cm⁴/m",z(t.x_mm),z(t.werte[3]),opt(w.mcr_knm_m),z(w.zeta_aktuell),z(w.zeta_vorher),z(w.zeta),z(w.i_i/1e4),opt(w.i_ii.map(|x|x/1e4))));
                    }
                });
            }
        });
    }
}
fn grundriss(out: &mut String, e: &Ergebnis) {
    let mut lo = [f64::INFINITY; 2];
    let mut hi = [f64::NEG_INFINITY; 2];
    let baender = e
        .eingabe
        .streifen
        .iter()
        .map(|s| {
            let [c, t] = s.richtung();
            let p = |v: P, d: f64| [v[0] - d * t * s.breite / 2., v[1] + d * c * s.breite / 2.];
            [p(s.a, 1.), p(s.b, 1.), p(s.b, -1.), p(s.a, -1.)]
        })
        .collect::<Vec<_>>();
    for p in e.ringe_mm.iter().flatten().chain(baender.iter().flatten()) {
        for i in 0..2 {
            lo[i] = lo[i].min(p[i]);
            hi[i] = hi[i].max(p[i]);
        }
    }
    let sk = (648. / (hi[0] - lo[0])).min(340. / (hi[1] - lo[1]));
    let q = |x: P| [26. + (x[0] - lo[0]) * sk, 366. - (x[1] - lo[1]) * sk];
    let polygon = |r: &[P]| {
        r.iter()
            .map(|&p| {
                let [x, y] = q(p);
                format!("{x:.3},{y:.3}")
            })
            .collect::<Vec<_>>()
            .join(" ")
    };
    out.push_str("<svg role='img' aria-label='Streifen im lokalen Grundriss' viewBox='0 0 700 390' style='max-width:760px;width:100%;height:auto'>");
    for (i, p) in e.ringe_mm.iter().enumerate() {
        let _ = write!(
            out,
            "<polygon fill='{}' stroke='#263c47' points='{}'/>",
            if i == 0 { "#ecf2f4" } else { "white" },
            polygon(p)
        );
    }
    for (i, (a, p)) in e.streifen.iter().zip(&baender).enumerate() {
        let c = if a.luecken.is_empty() {
            "#00736c"
        } else {
            "#a64d19"
        };
        let [x, y] = q(e.eingabe.streifen[i].a);
        let _=write!(out,"<polygon points='{}' fill='{c}' stroke='{c}' fill-opacity='0.16'/><text font-size='13' x='{x}' y='{y}' fill='{c}'>{}</text>",polygon(p),i+1);
    }
    out.push_str("</svg>");
}
fn diagramm(out: &mut String, f: &linie::Fall, l: f64) {
    out.push_str("<svg role='img' aria-label='Biegelinien des Streifens' viewBox='0 0 700 212' style='max-width:760px;width:100%;height:auto'><path d='M10 92 H690' stroke='#c0ced4'/>");
    for (i, p) in punkte(f, l).iter().enumerate() {
        let q = p
            .iter()
            .map(|xy| format!("{:.3},{:.3}", 10. + xy[0] * 680., 92. + xy[1] * 82.))
            .collect::<Vec<_>>()
            .join(" ");
        let (name, c, _) = KURVEN[i];
        let _=write!(out,"<polyline fill='none' stroke='{c}' stroke-width='1.8' points='{q}'/><text x='{}' y='200' font-size='14' fill='{c}'>{name}</text>",10+165*i);
    }
    out.push_str("</svg>");
}
fn tab(out: &mut String, labels: &str) {
    out.push_str("<table><thead><tr>");
    for s in labels.split('|') {
        let _ = write!(out, "<th>{}</th>", esc(s));
    }
    out.push_str("</tr></thead><tbody>");
}
fn zeile(out: &mut String, werte: &[String]) {
    out.push_str("<tr>");
    for s in werte {
        let _ = write!(out, "<td>{}</td>", esc(s));
    }
    out.push_str("</tr>");
}
fn absatz(out: &mut String, t: &str) {
    let _ = write!(out, "<p>{}</p>", esc(t));
}
pub(crate) fn bericht(e: &Ergebnis) -> String {
    let mut out = String::from("<section><h2>Plattenverformung · 7.4</h2>");
    let o = &mut out;
    absatz(o, legende());
    for x in grundlagen(e) {
        absatz(o, &x);
    }
    for x in &e.fehler {
        let _ = write!(o, "<p><b>Überschreitung</b> · {}</p>", esc(x));
    }
    for x in &e.offen {
        let _ = write!(o, "<p><b>Offen</b> · {}</p>", esc(x));
    }
    grundriss(o, e);
    for (i, (a, s)) in e.streifen.iter().zip(&e.eingabe.streifen).enumerate() {
        let _ = write!(o, "<h3>{} · {}</h3>", i + 1, esc(&a.name));
        for x in streifen(s, a) {
            absatz(o, &x);
        }
        for x in intervalle(a) {
            absatz(o, &x);
        }
        o.push_str("<details><summary>Grundbewehrung an den Schnitten</summary>");
        tab(
            o,
            "Abschnitt|von–bis mm|Stäbe unten X/Y, oben X/Y|Wirksam mm²/m|Positionen",
        );
        for (i, b) in a.bereiche.iter().enumerate() {
            zeile(
                o,
                &[
                    (i + 1).to_string(),
                    format!("{}–{}", z(b.von_mm), z(b.bis_mm)),
                    format!("{:?}", b.staebe),
                    b.as_mm2_m.map(z).join(" / "),
                    format!("{:?}", b.positionen),
                ],
            );
        }
        o.push_str("</tbody></table></details>");
        if !a.faelle.is_empty() {
            tab(
                o,
                "Kombination|Familie|Kurz mm|Ende mm|η Ende|Nach Ausbau mm|η Ausbau|ζmax",
            );
            for f in &a.faelle {
                zeile(
                    o,
                    &[
                        f.fall.clone(),
                        f.art.clone(),
                        opt(f.extrem.first().map(|q| q.w_mm)),
                        opt(f.ende_mm),
                        opt(f.eta),
                        opt(f.nach_ausbau_mm),
                        opt(f.eta_nach),
                        z(f.zeta_max),
                    ],
                );
            }
            o.push_str("</tbody></table>");
        }
        for f in &a.faelle {
            let _ = write!(o, "<h4>{}</h4>", esc(&kurz(f)));
            absatz(o, &info(f));
            if f.kurve.is_empty() {
                continue;
            }
            diagramm(o, f, a.laenge_mm);
            tab(o, "Extremwert|x in mm|w in mm");
            for (j, p) in f.extrem.iter().enumerate() {
                zeile(o, &[KURVEN[j].0.into(), z(p.x_mm), z(p.w_mm)]);
            }
            o.push_str(
                "</tbody></table><details><summary>Zwischenschnitte und Risszustand</summary>",
            );
            tab(
                o,
                "Abschnitt|x mm|N kN/m|M kNm/m|Mcr kNm/m|ζ aktuell / vorher / angesetzt|I I/II cm⁴/m|κ Last und Schwinden 1/km",
            );
            for q in &f.schnitte {
                let w = q.dauer.map_or(q.kurz, |p| p.ende);
                let ges = q.dauer.map_or(q.kurz.k(), |p| p.k_gesamt);
                zeile(
                    o,
                    &[
                        (q.bereich + 1).to_string(),
                        z(q.x_mm),
                        z(q.werte[0]),
                        z(q.werte[3]),
                        opt(w.mcr_knm_m),
                        format!(
                            "{} / {} / {}",
                            z(w.zeta_aktuell),
                            z(w.zeta_vorher),
                            z(w.zeta)
                        ),
                        format!("{} / {}", z(w.i_i / 1e4), opt(w.i_ii.map(|x| x / 1e4))),
                        paar([(ges - w.schwinden) * 1e6, w.schwinden * 1e6]),
                    ],
                );
            }
            o.push_str("</tbody></table></details>");
        }
    }
    o.push_str("<h3>Regelwerke</h3>");
    for (name, url) in QUELLEN {
        let _ = write!(o, "<p><a href='{}'>{}</a></p>", esc(url), esc(name));
    }
    o.push_str("</section>");
    out
}
