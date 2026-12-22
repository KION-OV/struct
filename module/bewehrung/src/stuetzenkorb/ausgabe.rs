use super::korb::Ergebnis;
use super::*;
use std::fmt::Write as _;
use std::io::Write as _;
fn esc(t: &str) -> String {
    t.replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
        .replace('"', "&quot;")
}
fn dez(t: f64) -> String {
    format!("{:.3}", if t.abs() < 0.0005 { 0. } else { t }).replace('.', ",")
}
fn lagen(q: &korb::Pos) -> String {
    if q.stab.is_empty() {
        format!(
            "x {}",
            q.x.iter().map(|x| dez(*x)).collect::<Vec<_>>().join(" / ")
        )
    } else {
        format!(
            "y,z {}",
            q.stab
                .iter()
                .map(|p| format!("{} | {}", dez(p[0]), dez(p[1])))
                .collect::<Vec<_>>()
                .join(" / ")
        )
    }
}
fn html(p: &Plan, v: &Eingabe, es: &[Ergebnis]) -> String {
    let mut h=String::from("<!doctype html><html lang=de><meta charset=utf-8><title>Stützenbewehrung · Prüfentwurf</title><style>@page{size:A3 landscape;margin:15mm}body{font:14px system-ui;color:#172e3b}section{break-before:page}h2{color:#006e72}svg{width:46%;height:330px}td,th{padding:5px;text-align:left;border-bottom:1px solid #ccd7da}p,td,pre{white-space:pre-wrap;overflow-wrap:anywhere}table{width:100%;border-collapse:collapse}aside{color:#994116}tr,svg{break-inside:avoid}</style>");
    write!(
        h,
        "<h1>Stützenbewehrung · Prüfentwurf ohne Freigabe</h1><p>{} · {} · {} · {}</p>",
        esc(&p.name),
        esc(&p.bezug.projekt_id),
        esc(&p.bezug.revision),
        esc(&p.bezug.digest)
    )
    .unwrap();
    for (i, (s, e)) in v.liste.iter().zip(es).enumerate() {
        let d = &s.daten;
        if i > 0 {
            h.push_str("<section>")
        }
        write!(
            h,
            "<h2>{} · {} × {} · Länge {} mm · {} kg</h2><p>{} · {}</p>",
            esc(&d.id),
            d.b,
            d.h,
            d.l,
            dez(e.kg),
            esc(&s.pruefung),
            e.stand
        )
        .unwrap();
        for m in &e.offen {
            write!(h, "<aside>Offen · {}</aside>", esc(m)).unwrap()
        }
        blatt(&mut h, p, s, e);
        h.push_str("<table><thead><tr><th>Pos.</th><th>Form</th><th>Stück</th><th>Ø</th><th>Gerade</th><th>Bögen</th><th>Einzel [mm]</th><th>Σ kg</th><th>Biegemaße in mm</th></tr></thead>");
        for q in &e.pos {
            write!(h,"<tr><td>{}</td><td>{}</td><td>{}</td><td>{}</td><td>{}</td><td>{}</td><td>{}</td><td>{}</td><td>{}</td></tr>",q.nr,q.form,q.zahl(),q.d,dez(q.gerade),dez(q.bogen),dez(q.l),dez(q.kg),q.masse).unwrap()
        }
        h.push_str("</table><p>Stabachsen in mm · Masse mit 7 850 kg/m³ ohne Verschnitt</p>");
        for q in &e.pos {
            write!(h, "<p>{} · {}</p>", q.nr, lagen(q)).unwrap()
        }
        h.push_str("<h3>Vergleiche und Fundstellen</h3>");
        for m in &e.vergleich {
            write!(h, "<p>{}</p>", esc(m)).unwrap()
        }
        let m = &d.modell;
        let t = &s.detail;
        write!(h,"<h3>Bemessungsangaben · {}</h3><p>fck {} MPa · fyk {} MPa · γc {} · γs {} · αcc {} · Knicklänge y/z {} / {} m · Kriechen {} / {} · Zusatzexzentrizität {} / {} mm</p>",esc(&m.regel),dez(m.fck),dez(m.fyk),dez(m.gamma_c),dez(m.gamma_s),dez(m.alpha),dez(m.l0[0]),dez(m.l0[1]),dez(m.phi[0]),dez(m.phi[1]),dez(m.imperfektion[0]),dez(m.imperfektion[1])).unwrap();
        write!(h,"<p>Feldraster {} mm · verdichtet {} mm · Achse am Fuß {} mm · am Kopf {} mm · Einrückung {} mm · Größtkorn {} mm · Stahl {}</p>",dez(m.korb.s),dez(m.korb.s_ende),dez(t.anfang),dez(t.ende),dez(t.innen),dez(t.korn),esc(&t.stahl)).unwrap();
        let g = &m.grenzen;
        write!(h,"<p>9.5 · Mindestseite {} mm · Mindest-Ø längs {} mm · As,min aus max({} N/fyd, {} Ac) · As,max {} Ac · Stababstand ≤ {} mm · Bügel Ø ≥ {} mm · Rastergrenzen {} ØL / {} mm</p>",g.seite,g.d_min,g.as_n,g.as_ac,g.rho_max,g.stab_max,g.buegel_min,g.s_faktor,g.s_max).unwrap();
        h.push_str("<h3>Biegeformen · lokale Achsmaße</h3>");
        for q in &e.pos {
            if q.plan.is_empty() {
                continue;
            }
            let [lo, hi] = breite(q);
            let z0 = q.plan.iter().map(|p| p[1]).fold(f64::INFINITY, f64::min);
            let z1 = q
                .plan
                .iter()
                .map(|p| p[1])
                .fold(f64::NEG_INFINITY, f64::max);
            write!(h,"<figure style='display:inline-block;width:42%;break-inside:avoid'><svg style='width:100%;height:160px' viewBox='{} {} {} {}'><polyline fill='none' stroke='#00788c' stroke-width='{}' points='",lo-q.d,z0-q.d,hi-lo+2.*q.d,z1-z0+2.*q.d,q.d).unwrap();
            for [y, z] in &q.plan {
                write!(h, "{y},{z} ").unwrap()
            }
            write!(
                h,
                "'/></svg><figcaption>{} · {} · {} Stück · L {} mm<br>{}</figcaption></figure>",
                q.nr,
                q.form,
                q.zahl(),
                dez(q.l),
                q.masse
            )
            .unwrap();
        }
        if i > 0 {
            h.push_str("</section>")
        }
    }
    h.push_str("</html>");
    h
}
pub(super) fn breite(q: &korb::Pos) -> Punkt {
    q.plan
        .iter()
        .fold([f64::INFINITY, f64::NEG_INFINITY], |[a, b], p| {
            [a.min(p[0]), b.max(p[0])]
        })
}
pub(super) fn grenzen(d: &Bemessung, e: &Ergebnis) -> Punkt {
    e.pos
        .iter()
        .fold([0., d.l], |[a, b], q| [a.min(q.von), b.max(q.bis)])
}
fn csv(v: &Eingabe, es: &[Ergebnis]) -> String {
    let mut out=String::from("\u{feff}Status;Stütze;Stahl;Position;Form;Stück;Durchmesser_mm;Geraden_mm;Bogen_mm;Einzel_mm;Gesamt_m;Masse_kg;Maße_mm;Lage_mm;Stand;Offen\r\n");
    let z = |t: &str| {
        format!(
            "\"{}{}\"",
            if t.trim_start().starts_with(['=', '+', '-', '@']) {
                "'"
            } else {
                ""
            },
            t.replace('"', "\"\"").replace(['\n', '\r'], " ")
        )
    };
    for (s, e) in v.liste.iter().zip(es) {
        for q in &e.pos {
            write!(
                out,
                "Prüfentwurf ohne Freigabe;{};{};{};{};{};{};{};{};{};{};{};{};{};{};{}\r\n",
                z(&s.daten.id),
                z(&s.detail.stahl),
                q.nr,
                q.form,
                q.zahl(),
                dez(q.d),
                dez(q.gerade),
                dez(q.bogen),
                dez(q.l),
                dez(q.l * q.zahl() as f64 / 1000.),
                dez(q.kg),
                z(&q.masse),
                z(&lagen(q)),
                e.stand,
                z(&e.offen.iter().cloned().collect::<Vec<_>>().join(" / "))
            )
            .unwrap();
        }
    }
    out
}
fn dxf(v: &Eingabe, es: &[Ergebnis]) -> String {
    let mut out=String::from("0\nSECTION\n2\nHEADER\n9\n$ACADVER\n1\nAC1015\n9\n$INSUNITS\n70\n4\n0\nENDSEC\n0\nSECTION\n2\nENTITIES\n");
    let mut offset = 0.;
    for (i, (s, e)) in v.liste.iter().zip(es).enumerate() {
        let d = &s.daten;
        let id: String =
            d.id.chars()
                .map(|c| if c.is_ascii_alphanumeric() { c } else { '_' })
                .collect();
        writeln!(out,"0\nTEXT\n8\nINFO\n10\n{offset}\n20\n{}\n30\n0\n40\n30\n1\nS{} {} - ENTWURF OFFEN - mm - {}",d.h+100.,i+1,id,e.stand).unwrap();
        for q in &e.pos {
            let mut line = |x: f64, a: Punkt, b: Punkt, y: f64| {
                writeln!(
                    out,
                    "0\nLINE\n8\nS{}_{}\n10\n{}\n20\n{}\n30\n{x}\n11\n{}\n21\n{}\n31\n{y}",
                    i + 1,
                    q.nr,
                    offset + a[0],
                    d.h - a[1],
                    offset + b[0],
                    d.h - b[1]
                )
                .unwrap();
            };
            for &a in &q.stab {
                line(q.von, a, a, q.bis);
            }
            for &x in &q.x {
                for ab in q.plan.windows(2) {
                    line(x, ab[0], ab[1], x);
                }
            }
        }
        offset += d.b + 3500.;
    }
    out.push_str("0\nENDSEC\n0\nEOF\n");
    out
}
fn geprueft(p: &Plan, v: &Eingabe) -> R<Vec<Ergebnis>> {
    p.ausgabestand()?;
    v.pruefen(p)?;
    eingang::aktuell(p)?;
    let mut es = vec![];
    for s in &v.liste {
        let e = s.rechnen(p)?;
        ok(
            e.stand == s.stand && da(&s.pruefung) && e.fehler.is_empty(),
            &format!(
                "{} · Eingaben prüfen, Abweichungen korrigieren und Stand bestätigen.",
                s.daten.id
            ),
        )?;
        es.push(e);
    }
    Ok(es)
}
fn daten(p: &Plan, v: &Eingabe, es: &[Ergebnis]) -> serde_json::Value {
    let mut plan = serde_json::json!({
        "schema":"kionov.rebar-column-cages/1",
        "designApproved":false,
        "source":&p.bezug,
        "input":v,
        "results":es,
        "units":"x ab Fuß, y/z ab Ecke in mm, kN, kNm, MPa, kg"
    });
    // Hash des vollständigen, sortierten JSON-Objekts vor Hinzufügen des Prüfwerts.
    // So kann STRUCT Änderungen zwischen Ausgabe, Vorschau und Übernahme erkennen.
    plan["returnHash"] = hash(&plan).into();
    plan
}
pub(crate) fn intern(p: &Plan, v: &Eingabe) -> R<serde_json::Value> {
    let es = geprueft(p, v)?;
    Ok(daten(p, v, &es))
}
pub fn ausgeben(path: &Path, p: &Plan, v: &Eingabe) -> R<()> {
    let es = geprueft(p, v)?;
    let ext = path
        .extension()
        .and_then(|v| v.to_str())
        .unwrap_or_default()
        .to_ascii_lowercase();
    let bytes = match ext.as_str() {
        "json" => {
            let plan = daten(p, v, &es);
            serde_json::to_vec_pretty(&plan).map_err(|e| e.to_string())?
        }
        "html" => html(p, v, &es).into_bytes(),
        "csv" => csv(v, &es).into_bytes(),
        "dxf" => dxf(v, &es).into_bytes(),
        _ => return Err("Neues Ziel mit .html, .json, .csv oder .dxf wählen.".into()),
    };
    let mut f = std::fs::OpenOptions::new()
        .create_new(true)
        .write(true)
        .open(path)
        .map_err(|e| format!("Neue Datei erforderlich · {e}"))?;
    f.write_all(&bytes)
        .and_then(|_| f.sync_all())
        .map_err(|e| e.to_string())?;
    drop(f);
    ok(
        std::fs::read(path).map_err(|e| e.to_string())? == bytes,
        "Dateikontrolle fehlgeschlagen.",
    )
}

// Separates A3-Blatt. Eine SVG-Einheit entspricht bei 100 % genau einem Papier-mm.
fn blatt(h: &mut String, p: &Plan, s: &Stuetze, e: &Ergebnis) {
    let d = &s.daten;
    let [a, b] = grenzen(d, e);
    let mass = |l: f64, platz: f64| {
        [2., 5., 10., 20., 25., 50., 100., 200., 500., 1000.]
            .into_iter()
            .find(|m| l / m <= platz)
            .unwrap_or(1000.)
    };
    let mq = mass(d.b.max(d.h), 140.);
    let ml = mass((b - a).max(d.b * 1.6), 172.);
    let x0 = 95. - d.b / (2. * mq);
    let y0 = 108. - d.h / (2. * mq);
    let x1 = 272. - d.b / (2. * ml);
    let oben = |x: f64| 26. + (b - x) / ml;
    let id = esc(&d.id.chars().take(32).collect::<String>());
    let projekt = esc(&p.bezug.projekt_id.chars().take(42).collect::<String>());
    let rev = esc(&p.bezug.revision.chars().take(26).collect::<String>());
    h.push_str("<div style='break-before:page;break-after:page'><svg xmlns='http://www.w3.org/2000/svg' viewBox='0 0 386 260' style='display:block;width:386mm;height:260mm;font-family:Arial,sans-serif;font-size:3.3px;fill:#172e3b'><rect x='1' y='1' width='384' height='258' fill='none' stroke='#172e3b' stroke-width='0.45'/>");
    write!(h,"<text x='7' y='10' font-size='5'>Stütze {id} · Querschnitt 1∶{mq}</text><text x='186' y='10' font-size='5'>Ansicht 1∶{ml} · Station ab Fuß in mm</text>").unwrap();
    for (x, y, w, hoehe) in [
        (x0, y0, d.b / mq, d.h / mq),
        (x1, oben(d.l), d.b / ml, d.l / ml),
    ] {
        write!(h,"<rect x='{x}' y='{y}' width='{w}' height='{hoehe}' fill='#f1f5f6' stroke='#172e3b' stroke-width='0.35'/>").unwrap()
    }
    for q in &e.pos {
        let farbe = match q.nr.as_str() {
            "L1" => "#152936",
            "L2" | "L3" => "#954f28",
            "L4" => "#793c90",
            "B1" | "B2" => "#00788c",
            _ => "#b35b11",
        };
        for &[y, z] in &q.stab {
            write!(h,"<circle cx='{}' cy='{}' r='{}' fill='{farbe}'/><path stroke='{farbe}' stroke-width='{}' d='M{} {}V{}'/>",x0+y/mq,y0+z/mq,q.d/2./mq,(q.d/ml).max(0.18),x1+y/ml,oben(q.bis),oben(q.von)).unwrap();
        }
        if !q.plan.is_empty() {
            write!(
                h,
                "<polyline fill='none' stroke='{farbe}' stroke-width='{}' points='",
                (q.d / mq).max(0.18)
            )
            .unwrap();
            for &[y, z] in &q.plan {
                write!(h, "{},{} ", x0 + y / mq, y0 + z / mq).unwrap()
            }
            h.push_str("'/>");
            let [u, v] = breite(q);
            for &x in &q.x {
                write!(
                    h,
                    "<path stroke='{farbe}' stroke-width='{}' d='M{} {}H{}'/>",
                    (q.d / ml).max(0.18),
                    x1 + u / ml,
                    oben(x),
                    x1 + v / ml
                )
                .unwrap()
            }
        }
    }
    if korbquer::ring(s) {
        for q in e.pos.iter().filter(|q| q.nr == "B1" || q.nr == "B2") {
            let [y, z] = q.plan[0];
            write!(h,"<circle cx='{}' cy='{}' r='1.5' fill='#9a4016'/><text x='{}' y='{}'>Naht {}</text>",x0+y/mq,y0+z/mq,x0+y/mq+3.,y0+z/mq-1.,q.nr).unwrap();
        }
        h.push_str("<text x='8' y='186'>Sonderring · Nähte nach dem Biegen · Nachweis im Prüfbericht</text>");
    }
    let rechts = x0 + d.b / mq;
    let unten = y0 + d.h / mq;
    write!(h,"<path fill='none' stroke='#172e3b' stroke-width='.22' d='M{x0} {y0}v-10m0 2H{rechts}m0 -2v10 M{x0} {y0}h-10m2 0V{unten}m-2 0h10 M{x1} {}H345m-2 0V{}m2 0H{x1}'/><g text-anchor='middle'><text x='95' y='{}'>{} mm</text><text transform='translate({} 108) rotate(-90)'>{} mm</text><text transform='translate(349 {}) rotate(-90)'>{} mm</text></g>",oben(d.l),oben(0.),y0-10.,d.b,x0-10.,d.h,oben(d.l/2.),d.l).unwrap();
    for (x, farbe) in [
        (s.detail.zone_a, "#b35b11"),
        (d.l - s.detail.zone_b, "#00788c"),
    ] {
        let y = oben(x);
        write!(h,"<path d='M202 {y}H332' stroke='{farbe}' stroke-width='.25' stroke-dasharray='1 1'/><text fill='{farbe}' x='201' y='{}' text-anchor='end'>x {}</text>",y-1.,dez(x)).unwrap();
    }
    let k = &d.modell.korb;
    write!(h,"<text x='8' y='192'>L1 · {} Ø{} · Deckung {} mm · y → z ↓</text><text x='8' y='198'>B1/B2 · Ø{} · Raster Feld {} / Ende {} mm</text><text x='8' y='204'>Überlagerung der Lagen · Einzelpositionen und Stationen siehe Liste</text>",2*(k.ny+k.nz-2),k.d,k.c,k.buegel,k.s,k.s_ende).unwrap();
    h.push_str("<path fill='none' stroke='#172e3b' stroke-width='.3' d='M1 212H385 M1 235H385 M135 235V259 M277 235V259 M10 242v6m0 -3h100m0 -3v6'/><text x='10' y='254'>Kontrollmaß 100 mm · A3 quer · Druck 100 %</text>");
    write!(h,"<text x='8' y='220' font-size='4' fill='#9a4016'>Prüfentwurf · offene Nachweise beachten · keine Ausführungsfreigabe</text><text x='8' y='229'>Stand {}</text><text x='141' y='244'>{projekt}</text><text x='141' y='253'>Revision {rev}</text><text x='282' y='244'>KIONOV.struct · Bewehrungsplanung · {}</text><text x='282' y='253'>Stahlmasse {} kg · Achsmaße</text></svg></div>",e.stand,d.modell.land,dez(e.kg)).unwrap();
}
