use super::*;
use std::fmt::Write;
pub(super) fn kanten(a: Punkt, b: Punkt) -> Vec<[Punkt; 2]> {
    let mut out = vec![];
    for i in 0..8 {
        let p = std::array::from_fn(|j| if i & (1 << j) == 0 { a[j] } else { b[j] });
        for j in 0..3 {
            if i & (1 << j) == 0 {
                let mut q = p;
                q[j] = b[j];
                out.push([p, q])
            }
        }
    }
    out
}
pub(super) fn schnitt(p: &Position, x: f64) -> Vec<[P; 2]> {
    let yz = |a: Punkt| [a[1], a[2]];
    let mut s = vec![];
    for u in p.achse.windows(2) {
        let (a, b) = (u[0], u[1]);
        if a[0] == b[0] {
            if (a[0] - x).abs() <= p.d / 2. {
                s.push([yz(a), yz(b)])
            }
        } else if a[0] <= x && x <= b[0] {
            s.push([yz(plus(a, diff(b, a), (x - a[0]) / (b[0] - a[0]))); 2]);
            break;
        }
    }
    s
}
fn esc(t: &str) -> String {
    t.replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
        .replace('"', "&quot;")
}
fn status(e: &Ergebnis) -> String {
    format!(
        "ENTWURF · keine Freigabe · {} offene Hinweise{}",
        e.offen.len(),
        if e.offen.iter().any(|a| a.contains("Dekompression")) {
            " · DEKOMPRESSION NICHT EINGEHALTEN"
        } else {
            ""
        }
    )
}
fn blatt(b: &Balken, e: &Ergebnis, s: &mut String) -> R<()> {
    let k = &b.kern;
    let d = &b.detail;
    let m = d.massstab;
    let x = d.schnitt;
    let w = 360. * m;
    let n = (k.l / w).ceil() as usize;
    check(
        n <= 50 && (k.h + k.b) / m <= 115.,
        "Maßstab verkleinern · maximal 50 A3-Blätter je Träger",
    )?;
    for page in 0..n {
        let x0 = w * page as f64;
        let x1 = (x0 + w).min(k.l);
        write!(s,r##"<section><h2>{} · {} / {} · {} · Blatt {} von {} · 1:{m}</h2><strong>{}</strong>
<svg width="390mm" height="198mm" viewBox="0 0 390 198" xmlns="http://www.w3.org/2000/svg" font-size="3.3">
<path stroke="#183649" stroke-width=".25" d="M265 192h100m0 -2v4m-100 -4v4"/><text x="272" y="190">100 mm bei A3 · 100 % ohne Anpassung</text>"##,esc(&k.id),esc(&d.nummer),esc(&d.index),esc(&k.land),page+1,n,esc(&status(e))).unwrap();
        for view in 0..3 {
            let cut = view == 2;
            let (y, width, height, title) = match view {
                0 => (
                    12.,
                    (x1 - x0) / m,
                    k.h / m,
                    format!(
                        "Längsansicht · A → B · x {x0:.2} – {x1:.2} / {} mm · h {}",
                        k.l, k.h
                    ),
                ),
                1 => (
                    28. + k.h / m,
                    (x1 - x0) / m,
                    k.b / m,
                    format!("Draufsicht · b {} mm", k.b),
                ),
                _ => (
                    46. + (k.h + k.b) / m,
                    k.b / m,
                    k.h / m,
                    format!("Schnitt bei x {x:.2} mm · {} × {}", k.b, k.h),
                ),
            };
            let scale = if cut {
                (38. / height).min(100. / width).min(4.).max(0.1)
            } else {
                1.
            };
            let proj = |a: Punkt| {
                if cut {
                    [a[1], a[2]]
                } else {
                    [a[0] - x0, a[2 - view]]
                }
            };
            write!(s,r##"<text x="12" y="{}">{}{}</text><svg x="12" y="{y}" width="{}" height="{}" viewBox="0 0 {} {}" overflow="hidden"><rect width="100%" height="100%" fill="white" stroke="#293946" stroke-width="{}"/>"##,y-3.,title,if cut{format!(" · 1:{:.3}",m/scale)}else{String::new()},width*scale,height*scale,width*m,height*m,0.5*m).unwrap();
            for an in &e.anker {
                if !cut || x >= an.von[0] && x <= an.bis[0] {
                    let [u, v] = proj(an.von);
                    let [a, b] = proj(an.bis);
                    write!(
                        s,
                        r##"<rect x="{u}" y="{v}" width="{}" height="{}" fill="#c97724"/>"##,
                        a - u,
                        b - v
                    )
                    .unwrap()
                }
            }
            for t in e.pos.iter().rev() {
                let col = match t.art.as_str() {
                    "Spannstahl" => "#006e6c",
                    "Blockring" | "Ankerring" => "#ad4b13",
                    "Längsstahl" => "#182933",
                    _ => "#667584",
                };
                write!(s,r#"<g stroke="{col}" stroke-width="{}" stroke-linecap="round" fill="none"><title>{}</title>"#,t.d,esc(&t.nr)).unwrap();
                if cut {
                    for [[i, j], [a, b]] in schnitt(t, x) {
                        write!(s, r#"<path d="M{i} {j}L{a} {b}"/>"#).unwrap()
                    }
                } else {
                    s.push_str("<polyline points=\"");
                    for p in &t.achse {
                        let [i, j] = proj(*p);
                        write!(s, "{i:.3},{j:.3} ").unwrap()
                    }
                    s.push_str("\"/>")
                }
                s.push_str("</g>")
            }
            if !cut && x >= x0 && x <= x1 {
                write!(
                    s,
                    r#"<path d="M{} 0v{}" stroke="red" stroke-width="{}"/>"#,
                    x - x0,
                    height * m,
                    m * 0.25
                )
                .unwrap()
            }
            s.push_str("</svg>");
            if cut {
                write!(s,r#"<text x="120" y="{}">T · Spannglied mit Hüllrohr Ø{} · z {:.2} · A / Mitte / B {:.1} / {:.1} / {:.1}</text><text x="120" y="{}">L · Längsstahl · B · Feldbügel · AT / BT · Ankerringe · AG / BG · Blockringe</text>"#,y+4.,k.rohr,k.form(x)[0],k.profil[0],k.profil[1],k.profil[2],y+10.).unwrap();
                for (i, (_, u)) in k.kabel().iter().enumerate() {
                    write!(
                        s,
                        r#"<text x="{}" y="{}">T{} y {:.1}</text>"#,
                        120 + i % 6 * 41,
                        y + 16. + (i / 6) as f64 * 4.,
                        i + 1,
                        u
                    )
                    .unwrap()
                }
            }
        }
        write!(s,"</svg><p>{} · {} · {} · Deckung {} mm · x ab A, y ab links, z ab OK · alle Maße in mm</p><p>{}</p></section>",esc(&k.norm),esc(&k.region),esc(&d.guete),d.deckung,esc(&k.system)).unwrap()
    }
    Ok(())
}
fn html(b: &Balken, e: &Ergebnis, s: &mut String) -> R<()> {
    blatt(b, e, s)?;
    let k = &b.kern;
    let d = &b.detail;
    write!(
        s,
        "<h2>{} · {} · {}</h2><strong>{}</strong>",
        esc(&k.id),
        esc(&d.nummer),
        esc(&d.index),
        esc(&status(e))
    )
    .unwrap();
    for x in &e.offen {
        write!(s, "<p class='warn'>{}</p>", esc(x)).unwrap()
    }
    for x in [&k.beleg, &k.beton, &d.quelle, &d.umlenkbeleg, &b.stand] {
        write!(s, "<p>{}</p>", esc(x)).unwrap()
    }
    if let Some(r) = &b.quelle {
        let t = &r.eingabe;
        write!(s,"<h3>STRUCT · Ursprungsstand {}</h3><p>{} · {} · {} · {} · {} · {}</p><p>μ {} · k {} /m · φ {} · Schwinden {} µm/m · {} h · {} · {}</p>",esc(&r.systemrevision),esc(&r.quelle.projekt_id),esc(&r.quelle.revision),esc(&r.modell),esc(&r.snapshot),esc(&r.run),esc(&r.bericht),t.mu,t.k.unwrap_or_default(),t.phi,t.schwinden,t.stunden,esc(&t.verlust),esc(&t.exposition)).unwrap();
        for f in &r.faelle {
            write!(
                s,
                "<p>{} · {} · {} · η {:.5} bei x {:.1} {} · {} Dekompressionsverletzungen</p>",
                esc(&f.name),
                esc(&f.art),
                esc(&f.faktoren.to_string()),
                f.eta,
                f.x,
                esc(&f.seite),
                f.anzahl
            )
            .unwrap()
        }
        s.push_str("<table><thead><tr><th>x mm / Seite<th>Σ P₀ / Pmt kN<th>Gruppe<th>Vor / nach Setzen kN<th>Reibung / Setzen / elastisch kN<th>Kriechen / Schwinden / Relaxation MPa<th>wirksam kN</thead>");
        for q in &r.stationen {
            for (j, v) in q.gruppen.iter().enumerate() {
                write!(s,"<tr><td>{:.2} {}<td>{:.2} / {:.2}<td>{}<td>{:.3} / {:.3}<td>{:.3} / {:.3} / {:.3}<td>{:.3} / {:.3} / {:.3}<td>{:.3}",q.x,esc(&q.seite),q.p0,q.pmt,esc(&t.gruppen[j].name),v.vor,v.nach,v.reibung,v.setzen,v.elastisch,v.kriechen,v.schwinden,v.relaxation,v.wirksam).unwrap()
            }
        }
        s.push_str("</table>");
    }
    s.push_str("<h3>Spannfolge und Detailprüfung</h3>");
    for (i, g) in k.gruppen.iter().enumerate() {
        write!(
            s,
            "<p>{} · {} · {} × {} kN von {} · Schlupf {} mm</p>",
            i + 1,
            esc(&g.name),
            g.anzahl(),
            g.kraft,
            if g.von_b { "B" } else { "A" },
            g.schlupf.unwrap()
        )
        .unwrap()
    }
    for a in &e.bericht {
        write!(s, "<p>{}</p>", esc(a)).unwrap()
    }
    for (a, m) in &e.massen {
        write!(s, "<b>{} {:.3} kg · </b>", esc(a), m).unwrap()
    }
    s.push_str("<h3>Einzelpositionen · mm · Ringmaße auf Achse · Anker als Hüllkörper</h3><table><thead><tr><th>Pos<th>Teil<th>Form<th>Achse ab x / y / z<th>bis oder Hülle<th>Ø<th>L<th>kg</thead>");
    for (nr, art, form, von, bis, d, l, kg) in zeilen(e) {
        write!(
            s,
            "<tr><td>{nr}<td>{art}<td>{}<td>{}<td>{}<td>{d:.1}<td>{l:.2}<td>{kg:.3}",
            esc(form),
            ort(von),
            ort(bis)
        )
        .unwrap()
    }
    s.push_str("</table>");
    Ok(())
}
fn ort(p: Punkt) -> String {
    format!("{:.2} / {:.2} / {:.2}", p[0], p[1], p[2])
}
fn zeilen(e: &Ergebnis) -> impl Iterator<Item = (&str, &str, &str, Punkt, Punkt, f64, f64, f64)> {
    e.pos
        .iter()
        .map(|t| {
            (
                t.nr.as_str(),
                t.art.as_str(),
                t.text.as_str(),
                t.achse[0],
                *t.achse.last().unwrap(),
                t.d,
                t.laenge,
                t.kg,
            )
        })
        .chain(
            e.anker
                .iter()
                .map(|t| (t.nr.as_str(), "Anker", "Hülle", t.von, t.bis, 0., 0., t.kg)),
        )
}

fn csv(x: &str) -> String {
    let mut t = x.replace(['\n', '\r', '\t'], " ").replace('"', "\"\"");
    if t.trim_start().starts_with(['=', '+', '-', '@']) {
        t.insert(0, '\'')
    }
    format!("\"{t}\"")
}
fn cad(s: &mut String, b: &Balken, e: &Ergebnis, dy: f64) {
    let k = &b.kern;
    let id =
        k.id.chars()
            .map(|c| if c.is_ascii_alphanumeric() { c } else { '_' })
            .collect::<String>();
    writeln!(s,"0\nTEXT\n8\nSTATUS\n10\n0\n20\n{}\n30\n0\n40\n35\n1\n{id} ENTWURF KEINE FREIGABE - {} HINWEISE SIEHE PRUEFPLAN {}",dy-100.,e.offen.len(),if status(e).contains("DEKOMPRESSION"){"DEKOMPRESSION VERLETZT"}else{""}).unwrap();
    let mut linie = |l: &str, [a, b]: [Punkt; 2]| {
        writeln!(
            s,
            "0\nLINE\n8\n{id}_{l}\n10\n{}\n20\n{}\n30\n{}\n11\n{}\n21\n{}\n31\n{}",
            a[0],
            a[1] + dy,
            -a[2],
            b[0],
            b[1] + dy,
            -b[2]
        )
        .unwrap()
    };
    for q in kanten([0.; 3], [k.l, k.b, k.h]) {
        linie("BETON", q)
    }
    for a in &e.anker {
        for q in kanten(a.von, a.bis) {
            linie(&a.nr, q)
        }
    }
    for t in &e.pos {
        for q in t.achse.windows(2) {
            linie(&t.nr, [q[0], q[1]])
        }
    }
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
            "Träger-ID doppelt oder Detailstand noch nicht bestätigt",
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
"json"=>serde_json::to_string_pretty(&json!({"schema":"kionov.rebar-prestress/1","designApproved":false,"units":"mm / kN / MPa / kg","input":v,"results":result})).map_err(|e|e.to_string())?,
"html"=>"<!doctype html><meta charset=utf-8><title>Spannplan · Entwurf</title><style>@page{size:A3 landscape;margin:12mm}body{font:10pt Arial;color:#183649;overflow-wrap:anywhere;margin:0}section{break-before:page;break-after:page}strong,.warn{color:#982d19}table{width:100%;border-collapse:collapse}td,th{padding:1mm;border:1px solid #c8d3d5;text-align:left}th{background:#edf4f2}tr{break-inside:avoid}p{margin:1mm}</style>".into(),
"csv"=>"\u{feff}Status;Träger;Plan;Index;Position;Teil;Form;Anfang mm;Ende mm;Ø mm;L mm;kg\r\n".into(),
"dxf"=>"0\nSECTION\n2\nHEADER\n9\n$INSUNITS\n70\n4\n0\nENDSEC\n0\nSECTION\n2\nENTITIES\n".into(),_=>return Err("Erweiterung html, json, csv oder dxf erforderlich".into())};
    let mut dy = 0.;
    for (b, e) in v.liste.iter().zip(&result) {
        match ext.as_str() {
            "html" => html(b, e, &mut s)?,
            "csv" => {
                for (nr, art, t, a, z, d, l, m) in zeilen(e) {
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
                cad(&mut s, b, e, dy);
                dy += b.kern.b + 1000.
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
