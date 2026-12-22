//! Druckbare lokale Anfrage. SVG und CSS sind eingebettet, ohne Skripte oder Webzugriffe.
use crate::{plan::Plan, werk::*};
use std::fmt::Write;
fn html(s: &str) -> String {
    s.replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
        .replace('"', "&quot;")
}
fn bild(g: &Gruppe, s: &Stift) -> String {
    let Some(n) = unit(s.achse.richtung) else {
        return "Richtung offen".into();
    };
    let x = unit(cross([0., 0., 1.], n)).unwrap_or([1., 0., 0.]);
    let y = cross(n, x);
    let proj = |v: V| [dot(v, x), -dot(v, y)];
    let mut pts = vec![];
    for t in g
        .teile
        .iter()
        .filter(|t| t.geometrie() && s.teile.contains(&t.id))
    {
        for b in &t.bohrungen {
            if b.achse.ok() {
                pts.push((
                    proj(t.ort(b.achse.start)),
                    b.achse.durchmesser / 2.,
                    false,
                    format!("{}/{}", t.id, b.id),
                ));
            }
        }
    }
    for a in &g.stifte {
        if a.achse.ok() {
            pts.push((
                proj(a.achse.start),
                a.achse.durchmesser / 2.,
                true,
                a.id.clone(),
            ));
        }
    }
    let center = proj(s.achse.start);
    let d = pts
        .iter()
        .map(|([x, y], r, _, _)| (x - center[0]).abs().max((y - center[1]).abs()) + r)
        .fold(1., f64::max);
    let k = 112. / d;
    let mut svg = String::from("<svg viewBox='0 0 640 280' role='img' aria-label='Bohrbild'>");
    for ([a, b], r, stift, id) in pts {
        let u = 320. + k * (a - center[0]);
        let v = 140. + k * (b - center[1]);
        let color = if stift { "#172a43" } else { "#00788c" };
        let _=write!(svg,"<circle cx='{u}' cy='{v}' r='{}' stroke='{color}' fill='none' stroke-width='2'><title>{}</title></circle>",(r*k).max(if stift{3.}else{6.}),html(&id));
        if stift {
            let _ = write!(
                svg,
                "<text x='{}' y='{}'>{}</text>",
                u + 6.,
                v - 6.,
                html(&id)
            );
        }
    }
    svg.push_str("</svg>");
    svg
}
pub fn bericht(w: &Werk, p: &Plan) -> String {
    let m = &w.projekt;
    let mut out=String::from("<!doctype html><html lang='de'><meta charset='utf-8'><meta http-equiv='Content-Security-Policy' content=\"default-src 'none'; style-src 'unsafe-inline'\"><title>Prüfbericht Holzbau</title><style>body{font:14px system-ui;color:#172a43;max-width:960px;margin:3em auto;overflow-wrap:anywhere}h2{border-top:2px solid #00788c;padding-top:1em}table{border-collapse:collapse;width:100%}td,th{padding:.5em;border-bottom:1px solid #cedae6;text-align:left}section,tr{break-inside:avoid}svg{background:#f4f8fa;width:100%;max-height:230px}.note{white-space:pre-wrap}small{color:#486078}@page{margin:18mm}</style><body><strong>KIONOV.struct · Holzwerkplanung · Prüfentwurf · Werkstatt gesperrt</strong>");
    let _=write!(out,"<h1>{}</h1><p>{} · {}<br><small>{}</small></p><p class='note'>{}</p><p>Maße in mm · Projektkoordinaten XYZ · Z nach oben</p>",html(&m.name),html(&p.bezug.projekt_id),html(&p.bezug.revision),html(&p.bezug.digest),html(&w.text));
    out.push_str("<h2>Werkzeugprüfung</h2>");
    for g in &m.gruppen {
        for t in &g.teile {
            for s in &t.aufspannungen {
                let _=write!(out,"<h3>{} / {} · {} · {} · Revision {}</h3><p>Beleg {} · Nullpunkt {:?} · Drehung {:?}° · Park {:?} · Grenzen {:?} bis {:?} mm</p>",html(&g.id),html(&t.id),html(&s.id),html(&s.maschine),html(&s.revision),html(&s.beleg),s.nullpunkt,s.drehung,s.park,s.min,s.max);
                for z in &s.zonen {
                    let _ = write!(
                        out,
                        "<p>Spannzone {} · Ecke {:?} · Maße {:?} mm</p>",
                        html(&z.id),
                        z.min,
                        z.mass
                    );
                }
            }
        }
    }
    for f in m.werkzeugpruefung() {
        if !f.maschine.fahrten.is_empty() {
            let _=write!(out,"<h3>{}</h3><table><tr><th>Phase</th><th>Start XYZ</th><th>Ziel XYZ</th><th>Verfahrbereich in mm</th></tr>",html(&f.text()));
            for x in &f.maschine.fahrten {
                let _ = write!(
                    out,
                    "<tr><td>{}</td><td>{:.3?}</td><td>{:.3?}</td><td>{:.3?} bis {:.3?}</td></tr>",
                    html(&x.phase),
                    x.von,
                    x.bis,
                    x.minimum,
                    x.maximum
                );
            }
            out.push_str("</table>");
        }
        let _ = write!(
            out,
            "<p>{}<br><small>{}</small></p>",
            html(&f.text()),
            html(&serde_json::to_string(&f).unwrap())
        );
    }
    for e in m.sperren(p) {
        let _ = write!(out, "<p>{}</p>", html(&e));
    }
    for g in &m.gruppen {
        let _=write!(out,"<h2>{} · {}</h2><p>Maximaler Achsabstand {} mm</p><table><tr><th>Marke</th><th>Revision</th><th>Material</th><th>Maße</th><th>Bohrungen</th></tr>",html(&g.id),html(&g.revision),g.toleranz.map_or("offen".into(),|x|x.to_string()));
        for t in &g.teile {
            let _ = write!(
                out,
                "<tr><td>{}</td><td>{}</td><td>{}</td><td>{:?}</td><td>{}</td></tr>",
                if m.menge_offen(t) {
                    format!("{} · Menge offen", html(&t.id))
                } else {
                    html(&t.id)
                },
                html(&t.revision),
                html(&t.material),
                t.mass,
                t.bohrungen.len()
            );
        }
        out.push_str("</table>");
        let f = g.funde();
        for t in &g.teile {
            let _ = write!(
                out,
                "<p>{} · Profil YZ {:?} · Anfang {:?} · Ende {:?}</p>",
                html(&t.id),
                t.profil(),
                t.form.anfang,
                t.form.ende
            );
            if let Some(text) = t.wand_bericht() {
                let _ = write!(
                    out,
                    "<section><h3>Wandzuschnitt {} · Revision {}</h3><p>{}</p>",
                    html(&t.id),
                    html(&t.revision),
                    html(&text)
                );
                if t.wandtreu() && t.profil().len() == 4 && t.form_ok() {
                    let [h, l, _] = t.mass;
                    let _=write!(out,"<svg role='img' aria-label='Wandansicht außen und innen' viewBox='0 0 {l} {h}'>");
                    for (a, b, col) in [(0, 1, "#164565"), (3, 2, "#00838b")] {
                        let p = t.profil();
                        let links = h - t.stirn(p[a])[1][0];
                        let rechts = h - t.stirn(p[b])[1][0];
                        let _=write!(out,"<path d='M0 {h} V{links} L{l} {rechts} V{h} Z' stroke='{col}' stroke-width='{}' fill='none'/>",l/260.);
                    }
                    for x in &t.form.abtrag {
                        let _=write!(out,"<rect x='{}' y='{}' width='{}' height='{}' fill='#d4e4ea' stroke='#164565' stroke-width='{}'/>",x.start[1],h-x.start[0]-x.mass[0],x.mass[1],x.mass[0],l/500.);
                    }
                    out.push_str("</svg><p>Wandkopf außen dunkelblau, innen türkis. Abträge in Projektion.</p>");
                }
                out.push_str("</section>");
            }
            for r in &t.form.abtrag {
                let _ = write!(
                    out,
                    "<p>{} {} · Start {:?} · Maße {:?}</p>",
                    if r.schlitz { "Schlitz" } else { "Ausklinkung" },
                    html(&r.id),
                    r.start,
                    r.mass
                );
            }
            for b in &t.bohrungen {
                let _ = write!(
                    out,
                    "<p>{} {} · Start {:?} · Richtung {:?} · Ø {} × {}</p>",
                    if b.sack { "Sackbohrung" } else { "Durchgang" },
                    html(&b.id),
                    b.achse.start,
                    b.achse.richtung,
                    b.achse.durchmesser,
                    b.achse.laenge
                );
            }
        }
        for s in &g.stifte {
            let _=write!(out,"<section><h3>{} · {} · {} · Ø {} × {}</h3><p>Start {:?} · Richtung {:?}</p>{}<small>Projektion normal zur gewählten Stiftachse. Dunkel zeigt die Stifte, Türkis die Bohransätze der betroffenen Teile. Symbole vergrößert.</small>",html(&s.id),html(&s.revision),html(&s.typ),s.achse.durchmesser,s.achse.laenge,s.achse.start,s.achse.richtung,bild(g,s));
            for x in f.iter().filter(|x| x.stift == s.id) {
                let _ = write!(
                    out,
                    "<p>{} / {} · {} · Abstand {} mm</p>",
                    html(&x.teil),
                    html(&x.bohrung),
                    html(&x.status),
                    x.versatz_mm.map_or("offen".into(), |n| format!("{n:.3}"))
                );
            }
            out.push_str("</section>");
        }
    }
    out.push_str("<hr>Keine statische Bemessung oder Freigabe. Randabstände und Fertigungsangaben separat nachweisen.</body></html>");
    out
}
