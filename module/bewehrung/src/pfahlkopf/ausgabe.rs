use super::*;
use std::fmt::Write;
pub(super) fn ort(p: Punkt) -> String {
    format!("{:.2} / {:.2} / {:.2}", p[0], p[1], p[2])
}
pub(super) fn trifft(q: &Position, y: f64) -> bool {
    y >= q.a[1] - q.d / 2. && y <= q.b[1] + q.d / 2.
}
pub(super) fn rahmen(b: &Platte) -> Vec<(Punkt, Punkt)> {
    let [x, y, h] = b.kern.masse;
    let mut lin = vec![];
    for o in &b.kern.punkte {
        let c = &b.detail.anschluss[&o.id];
        let [a, b] = o.xy;
        let z = if o.pfahl { 0. } else { h };
        if o.pfahl {
            let pt = |i: f64| [a + o.d / 2. * i.cos(), b + o.d / 2. * i.sin(), z];
            for j in 0..64 {
                lin.push((pt(PI * j as f64 / 32.), pt(PI * (j + 1) as f64 / 32.)))
            }
        } else {
            let [u, v] = c.profil.map(|t| t / 2.);
            for s in [-1., 1.] {
                lin.push(([a + s * u, b - v, z], [a + s * u, b + v, z]));
                lin.push(([a - u, b + s * v, z], [a + u, b + s * v, z]))
            }
        }
    }
    for a in [-x / 2., x / 2.] {
        for b in [-y / 2., y / 2.] {
            lin.push(([a, b, 0.], [a, b, h]));
            for z in [0., h] {
                if a < 0. {
                    lin.push(([a, b, z], [-a, b, z]))
                }
                if b < 0. {
                    lin.push(([a, b, z], [a, -b, z]))
                }
            }
        }
    }
    lin
}
fn status(e: &Ergebnis) -> String {
    format!(
        "ENTWURF · keine Freigabe · {} offen · {} Fälle über Grenze",
        e.offen.len(),
        e.faelle.iter().filter(|a| a.eta > 1.).count()
    )
}
fn html(b: &Platte, e: &Ergebnis, s: &mut String) -> R<()> {
    let d = &b.detail;
    let k = &b.kern;
    let [x, y, h] = k.masse;
    let m = d.massstab;
    let extra = d.anschluss.values().map(|c| c.aussen).fold(0., f64::max);
    check(
        x / m <= 354. && y / m <= 185. && (h + 2. * extra) / m <= 185.,
        "Für A3 größeren Maßstabsnenner wählen",
    )?;
    for seite in 0..4 {
        let cut = seite == 3;
        write!(s,r##"<section><h2>{} · {} / {} · {} · Blatt {} / 4 · 1:{m}</h2><strong>{}</strong>
<svg width="390mm" height="203mm" viewBox="0 0 390 203" xmlns="http://www.w3.org/2000/svg" font-size="3.3"><path stroke="#183649" stroke-width=".25" d="M265 200h100m0 -2v4m-100 -4v4"/><text x="272" y="198">100 mm bei A3 · 100 % ohne Anpassung</text><text x="5" y="5">{} × {} × {} mm · Schnitt y {} · x → · {}</text>"##,esc(&k.id),esc(&d.nummer),esc(&d.index),["Untere Zugbänder","Obere Zugbänder","Spaltzuglagen","Schnitt parallel X"][seite],seite+1,esc(&status(e)),x,y,h,d.schnitt,if cut{"z ↑"}else{"y ↑"}).unwrap();
        let proj = |p: Punkt| {
            [
                195. + p[0] / m,
                100. - if cut { p[2] - h / 2. } else { p[1] } / m,
            ]
        };
        let mut line = |a, b, w: f64, col: &str, id: &str| {
            let [u, v] = proj(a);
            let [i, j] = proj(b);
            write!(s,r#"<path stroke="{col}" stroke-width="{w:.3}" stroke-linecap="round" d="M{u:.3} {v:.3}L{i:.3} {j:.3}"><title>{}</title></path>"#,esc(id)).unwrap()
        };
        if cut {
            for z in [0., h] {
                line([-x / 2., 0., z], [x / 2., 0., z], 0.35, "#182933", "Beton")
            }
            for a in [-x / 2., x / 2.] {
                line([a, 0., 0.], [a, 0., h], 0.35, "#182933", "Beton")
            }
            for o in &k.punkte {
                let c = &d.anschluss[&o.id];
                let dy = (o.xy[1] - d.schnitt).abs();
                if dy > o.profil(c)[1] / 2. {
                    continue;
                }
                let r = if o.pfahl {
                    (o.d.powi(2) / 4. - dy * dy).max(0.).sqrt()
                } else {
                    c.profil[0] / 2.
                };
                for a in [o.xy[0] - r, o.xy[0] + r] {
                    let z = if o.pfahl { 0. } else { h };
                    line(
                        [a, 0., z],
                        [a, 0., if o.pfahl { -c.aussen } else { h + c.aussen }],
                        0.3,
                        "#182933",
                        &o.id,
                    )
                }
            }
        } else {
            for (a, b) in rahmen(b) {
                line(a, b, 0.35, "#182933", "Beton")
            }
            line(
                [-x / 2., d.schnitt, 0.],
                [x / 2., d.schnitt, 0.],
                0.3,
                "#b04226",
                "Schnitt",
            )
        }
        for q in &e.pos {
            if cut {
                if !trifft(q, d.schnitt) {
                    continue;
                }
            } else if let Some(i) = q.lage {
                let l = &d.lagen[i];
                if (if l.zusatz { 2 } else { usize::from(l.oben) }) != seite {
                    continue;
                }
            }
            let col = if q.lage.is_none() {
                "#c3541b"
            } else if q.a[0] == q.b[0] {
                "#075c61"
            } else {
                "#314667"
            };
            line(q.a, q.b, q.d / m, col, &q.nr)
        }
        if !cut {
            for (i, o) in k.punkte.iter().enumerate() {
                let [a, z] = proj([o.xy[0], o.xy[1], 0.]);
                write!(s,r#"<text x="{a}" y="{z}" text-anchor="middle" stroke="white" stroke-width="1" paint-order="stroke">A{} · {}</text>"#,i+1,esc(&o.id)).unwrap()
            }
        }
        write!(s,"</svg><p>{} · {} · {} · {} · Deckung {} mm · x/y ab Mitte, z ab UK · global UK {}</p><p>",esc(&d.norm),esc(&k.region),esc(&d.guete),esc(&k.land),d.deckung,ort(k.xyz)).unwrap();
        for (i, l) in d.lagen.iter().enumerate() {
            if !cut && (if l.zusatz { 2 } else { usize::from(l.oben) }) == seite {
                write!(
                    s,
                    " L{} · {} Ø{} {} von {} bis {} · ",
                    i + 1,
                    l.n,
                    l.d,
                    if l.y { "Y" } else { "X" },
                    l.start,
                    l.ende
                )
                .unwrap()
            }
        }
        s.push_str("</p></section>")
    }
    write!(
        s,
        "<h2>{} · Detailprüfung · {:.3} kg</h2><strong>{}</strong>",
        esc(&k.id),
        e.kg,
        esc(&status(e))
    )
    .unwrap();
    for a in &e.offen {
        write!(s, "<p class='warn'>{}</p>", esc(a)).unwrap()
    }
    for a in [&k.beleg, &d.quelle, &d.beleg, &b.stand] {
        write!(s, "<p>{}</p>", esc(a)).unwrap()
    }
    if let Some(r) = &b.quelle {
        write!(
            s,
            "<p>STRUCT · {} · {} · {} · {} · {}</p>",
            esc(&r.quelle.projekt_id),
            esc(&r.revision),
            esc(&r.run),
            esc(&r.bericht),
            esc(&r.pruefwert)
        )
        .unwrap()
    }
    for a in &e.bericht {
        write!(s, "<p>{}</p>", esc(a)).unwrap()
    }
    s.push_str("<h3>Einzelpositionen · gerade Stäbe · mm</h3><table><thead><tr><th>Pos<th>Teil<th>Anfang XYZ<th>Ende XYZ<th>Ø<th>L<th>kg</thead>");
    for q in &e.pos {
        write!(
            s,
            "<tr><td>{}<td>{}<td>{}<td>{}<td>{}<td>{:.1}<td>{:.3}",
            q.nr,
            esc(&q.art),
            ort(q.a),
            ort(q.b),
            q.d,
            q.laenge,
            q.kg
        )
        .unwrap()
    }
    s.push_str("</table>");
    for t in &e.faelle {
        write!(
            s,
            "<h3>{} · {} · η {:.4} · {}</h3>",
            esc(&t.name),
            esc(&t.art),
            t.eta,
            esc(&t.leitend)
        )
        .unwrap();
        for z in &t.zeilen {
            write!(s, "<p>{}</p>", esc(z)).unwrap()
        }
        s.push_str(
            "<table><thead><tr><th>Knoten A mm<th>Knoten B mm<th>N kN · Zug positiv</thead>",
        );
        for q in &t.staebe {
            write!(s, "<tr><td>{}<td>{}<td>{:.4}", ort(q.a), ort(q.b), q.n).unwrap()
        }
        s.push_str("</table>")
    }
    Ok(())
}
fn cad(s: &mut String, b: &Platte, e: &Ergebnis, dy: f64) {
    let id = b
        .kern
        .id
        .chars()
        .map(|x| if x.is_ascii_alphanumeric() { x } else { '_' })
        .collect::<String>();
    writeln!(s,"0\nTEXT\n8\nSTATUS\n10\n0\n20\n{}\n30\n0\n40\n35\n1\n{id} ENTWURF KEINE FREIGABE - {} HINWEISE SIEHE PRUEFPLAN",dy-b.kern.masse[1]/2.-100.,e.offen.len()).unwrap();
    let mut linie = |l: &str, a: Punkt, b: Punkt| {
        writeln!(
            s,
            "0\nLINE\n8\n{id}_{l}\n10\n{}\n20\n{}\n30\n{}\n11\n{}\n21\n{}\n31\n{}",
            a[0],
            a[1] + dy,
            a[2],
            b[0],
            b[1] + dy,
            b[2]
        )
        .unwrap()
    };
    for (a, b) in rahmen(b) {
        linie("BETON", a, b)
    }
    for q in &e.pos {
        linie(&q.nr, q.a, q.b)
    }
}
fn esc(t: &str) -> String {
    t.replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
        .replace('"', "&quot;")
}
fn csv(x: &str) -> String {
    let mut t = x.replace(['\n', '\r', '\t'], " ").replace('"', "\"\"");
    if t.trim_start().starts_with(['=', '+', '-', '@']) {
        t.insert(0, '\'')
    }
    format!("\"{t}\"")
}
pub fn ausgeben(path: &Path, p: &Plan, v: &Eingabe) -> R<()> {
    p.ausgabestand()?;
    if let Some(datei) = &p.pfad {
        let neu = Plan::oeffnen(datei, &std::sync::atomic::AtomicBool::new(false))?;
        check(
            neu.bezug == p.bezug && neu.modell == p.modell,
            "PLAN-Revision geändert",
        )?
    }
    check(
        v.passt(p) && !v.liste.is_empty(),
        "Quelle oder Projekt abweichend",
    )?;
    let mut ids = BTreeSet::new();
    let mut result = vec![];
    for b in &v.liste {
        check(
            ids.insert(b.kern.id.trim()) && b.stand == b.key(p),
            "Platte-ID doppelt oder Detailstand noch nicht bestätigt",
        )?;
        let e = b.rechnen(p)?;
        if let Some(t) = e.fehler.first() {
            return Err(t.clone());
        }
        result.push(e)
    }
    let ext = path
        .extension()
        .and_then(|a| a.to_str())
        .unwrap_or_default()
        .to_ascii_lowercase();
    let mut s=match ext.as_str(){
"json"=>serde_json::to_string_pretty(&json!({"schema":"kionov.rebar-pile-caps/1","designApproved":false,"units":"mm / kN / MPa / kg","input":v,"results":result})).map_err(|e|e.to_string())?,
"html"=>"<!doctype html><meta charset=utf-8><title>Pfahlplan · Entwurf</title><style>@page{size:A3 landscape;margin:12mm}body{font:10pt Arial;color:#183649;overflow-wrap:anywhere;margin:0}section{break-before:page;break-after:page}strong,.warn{color:#982d19}table{width:100%;border-collapse:collapse}td,th{padding:1mm;border:1px solid #c8d3d5;text-align:left}th{background:#edf4f2}tr{break-inside:avoid}p{margin:1mm}</style>".into(),
"csv"=>"\u{feff}Status;Platte;Plan;Index;Position;Teil;Form;Anfang mm;Ende mm;Ø mm;L mm;kg\r\n".into(),
"dxf"=>"0\nSECTION\n2\nHEADER\n9\n$INSUNITS\n70\n4\n0\nENDSEC\n0\nSECTION\n2\nENTITIES\n".into(),_=>return Err("Erweiterung html, json, csv oder dxf erforderlich".into())};
    let mut dy = 0.;
    for (b, e) in v.liste.iter().zip(&result) {
        match ext.as_str() {
            "html" => html(b, e, &mut s)?,
            "csv" => {
                for q in &e.pos {
                    let (nr, art, t, a, z, d, l, m) =
                        (&q.nr, csv(&q.art), "gerade", q.a, q.b, q.d, q.laenge, q.kg);
                    write!(
                        s,
                        "{};{};{};{};{nr};{art};{};{};{};{}\r\n",
                        csv(&status(e)),
                        csv(&b.kern.id),
                        csv(&b.detail.nummer),
                        csv(&b.detail.index),
                        csv(t),
                        csv(&ort(a)),
                        csv(&ort(z)),
                        format!("{d:.2};{l:.3};{m:.4}").replace('.', ",")
                    )
                    .unwrap()
                }
            }
            "dxf" => {
                dy += b.kern.masse[1] / 2.;
                cad(&mut s, b, e, dy);
                dy += 500. + b.kern.masse[1] / 2.
            }
            _ => (),
        }
    }
    if ext == "dxf" {
        s.push_str("0\nENDSEC\n0\nEOF\n")
    }
    use std::io::Write as _;
    let mut f = std::fs::OpenOptions::new()
        .create_new(true)
        .write(true)
        .open(path)
        .map_err(|e| format!("Neuen Dateinamen wählen · {e}"))?;
    f.write_all(s.as_bytes())
        .and_then(|_| f.sync_all())
        .map_err(|e| e.to_string())
}
