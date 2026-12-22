use super::*;
use std::io::Write;
fn esc(t: &str) -> String {
    t.replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
        .replace('"', "&quot;")
        .replace('\'', "&#39;")
}
pub(super) fn schnitt(s: &Eisen, u: f64) -> Vec<Vec<P>> {
    let mut out = vec![];
    for a in s.achse.windows(2) {
        let (p, q) = (a[0], a[1]);
        let dx = q[0] - p[0];
        if dx.abs() < 1e-8 {
            if nah(u, p[0]) {
                out.push(vec![[p[2], p[1]], [q[2], q[1]]])
            }
        } else {
            let t = (u - p[0]) / dx;
            if (0. ..=1.).contains(&t) {
                out.push(vec![[p[2] + t * (q[2] - p[2]), p[1] + t * (q[1] - p[1])]])
            }
        }
    }
    out
}
fn ecken([x, y, z, t]: [f64; 4]) -> Vec<P> {
    vec![[x, z], [y, z], [y, t], [x, t], [x, z]]
}
pub(super) fn bild(m: &Modell, d: &Detail, e: &Ergebnis, cut: bool) -> Vec<(Vec<P>, String, f64)> {
    let mut out = vec![];
    let [_, _, b, t] = d.rand;
    out.push((
        ecken(if cut { [0., m.dicke, b, t] } else { d.rand }),
        String::new(),
        0.,
    ));
    for h in eisen::loecher(m) {
        if !cut || d.schnitt >= h[0] && d.schnitt <= h[1] {
            out.push((
                ecken(if cut { [0., m.dicke, h[2], h[3]] } else { h }),
                "Ö".into(),
                0.,
            ))
        }
    }
    if !cut {
        out.push((vec![[d.schnitt, b], [d.schnitt, t]], "A".into(), 0.));
        for (i, k) in d.knoten.iter().enumerate() {
            let [x, y, _] = ort(m, i);
            out.push((
                ecken([x - k[0] / 2., x + k[0] / 2., y - k[1] / 2., y + k[1] / 2.]),
                format!("K{}", i + 1),
                0.,
            ))
        }
        for (i, s) in m.staebe.iter().enumerate() {
            out.push((
                [s.a, s.b]
                    .map(|j| {
                        let [x, y, _] = ort(m, j);
                        [x, y]
                    })
                    .to_vec(),
                format!("S{}", i + 1),
                0.,
            ))
        }
    }
    for s in &e.staebe {
        if cut {
            for p in schnitt(s, d.schnitt) {
                out.push((p, s.pos.clone(), s.d))
            }
        } else {
            out.push((
                s.achse.iter().map(|p| [p[0], p[1]]).collect(),
                s.pos.clone(),
                s.d,
            ))
        }
    }
    out
}
fn svg(m: &Modell, d: &Detail, e: &Ergebnis) -> R<String> {
    let [l, r, b, t] = d.rand;
    let scale = d.massstab;
    check(
        (1. ..=200.).contains(&scale)
            && d.schnitt > l
            && d.schnitt < r
            && ((r - l) + m.dicke) / scale <= 330.
            && (t - b) / scale <= 184.,
        "A3 · Maßstab 1 bis 200 passend zum Blatt und Schnitt innerhalb der Kontur wählen",
    )?;
    let mut h=String::from("<svg xmlns='http://www.w3.org/2000/svg' width='390mm' height='224mm' viewBox='0 0 390 224' style='font:3.1px Arial'>");
    for cut in [false, true] {
        let left = if cut { 45. + (r - l) / scale } else { 17. };
        let width = if cut { m.dicke } else { r - l };
        let map = |[x, y]: P| {
            [
                left + (x - if cut { 0. } else { l }) / scale,
                18. + (t - y) / scale,
            ]
        };
        let title = if cut {
            format!("A–A · u = {:.1} · Blick +u", d.schnitt)
        } else {
            format!(
                "Ansicht u/v · M 1:{scale} · Achsmaße mm · c = {}",
                m.deckung
            )
        };
        let right = left + width / scale;
        let bottom = 18. + (t - b) / scale;
        h+=&format!("<text x='{left}' y='6'>{title}</text><path d='M{left} 12H{right} M{left} 10v4 M{right} 10v4' stroke='#234' stroke-width='.2'/><text x='{}' y='11'>{width:.1}</text>",(left+right)/2.);
        if !cut {
            h+=&format!("<path d='M9 18 V{bottom} M7 18h4 M7 {bottom}h4' stroke='#234' stroke-width='.2'/><text transform='translate(8 {}) rotate(-90)'>{:.1}</text>",(18.+bottom)/2.,t-b)
        }
        let mut labels = BTreeSet::new();
        let mut used = vec![];
        let mut text = String::new();
        for (path, pos, dia) in bild(m, d, e, cut) {
            let pts: Vec<_> = path.into_iter().map(map).collect();
            let color = if dia == 0. {
                "#667485"
            } else if pos.starts_with('N') {
                "#899f99"
            } else {
                "#006966"
            };
            let [x, y] = if pts.len() == 2 {
                [(pts[0][0] + pts[1][0]) / 2., (pts[0][1] + pts[1][1]) / 2.]
            } else {
                pts[pts.len() / 2]
            };
            if pts.len() == 1 || pts.iter().all(|p| p == &pts[0]) {
                h += &format!(
                    "<circle cx='{x}' cy='{y}' r='{}' fill='{color}'/>",
                    dia / (2. * scale)
                )
            } else {
                let p = pts
                    .iter()
                    .map(|p| format!("{:.4},{:.4}", p[0], p[1]))
                    .collect::<Vec<_>>()
                    .join(" ");
                h += &format!(
                    "<polyline points='{p}' stroke='{color}' stroke-width='{}' fill='none' {}/>",
                    if dia == 0. { 0.25 } else { dia / scale },
                    if dia == 0. && !pos.is_empty() {
                        "stroke-dasharray='1 1'"
                    } else {
                        ""
                    }
                )
            }
            if !pos.is_empty() && !pos.starts_with('N') && labels.insert(pos.clone()) {
                let tx = (x + 2.).min(374.);
                let mut ty = y - 2.;
                while used
                    .iter()
                    .any(|&(u, v): &(f64, f64)| (tx - u).abs() < 11. && (ty - v).abs() < 4.)
                    && ty < 212.
                {
                    ty += 4.
                }
                used.push((tx, ty));
                text+=&format!("<path d='M{x} {y}L{tx} {ty}' stroke='#923' stroke-width='.15'/><text x='{tx}' y='{ty}' fill='#822'>{pos}</text>")
            }
        }
        h += &text
    }
    h+="<path d='M17 218h100 M17 216v4 M117 216v4' stroke='black' stroke-width='.35'/><text x='121' y='219'>Kontrolle 100 mm · A3 quer, 100 % · Netz N nach Liste · keine Freigabe</text></svg>";
    Ok(h)
}
fn fmt(p: Punkt) -> String {
    format!("{:.3} / {:.3} / {:.3}", p[0], p[1], p[2])
}
fn html(m: &Modell, d: &Detail, e: &Ergebnis, b: &Basis, v: &Eingabe) -> R<String> {
    let title = esc(&format!(
        "{} · {} · {} / {} · {} · {}",
        d.nummer, d.index, m.bauteil, m.name, b.land, b.region
    ));
    let mut h=format!("<section><h2>{title} · Prüfentwurf ohne Freigabe</h2><p>{} · {} · t {} mm · {} · {:.3} kg · {} Konflikte / {} offen</p>{}<br>{}</section>",esc(&b.norm),esc(&d.stahl),m.dicke,if b.probe{"TESTDATEN"}else if v.quelle["source"]["revision"]=="Lokal"{"Isoliert"}else{"PLAN"},e.kg,e.fehler.len(),e.offen.len(),svg(m,d,e)?,esc(&format!("{} · {} · {}",v.quelle["source"]["projekt_id"],v.quelle["source"]["revision"],v.quelle["run"])));
    h+=&format!("<section><h2>{title} · Stahlliste · Achsen u/v/w in mm</h2><p>Ursprung STRUCT · w = 0 an Vorderseite · ρ {} kg/m³ · Summenmasse {:.3} kg</p><table><thead><tr><th>Nr.</th><th>Pos.</th><th>Zuordnung</th><th>Ø</th><th>Start</th><th>Ende</th><th>Biegung / Gerade / Biegung</th><th>mm</th><th>kg</th></tr></thead><tbody>",d.dichte,e.kg);
    for (i, s) in e.staebe.iter().enumerate() {
        h+=&format!("<tr><td>{}</td><td>{}</td><td>{}</td><td>{}</td><td>{}</td><td>{}</td><td>{}</td><td>{:.2}</td><td>{:.3}</td></tr>",i+1,s.pos,s.zuordnung,s.d,fmt(s.achse[0]),fmt(*s.achse.last().unwrap()),s.form,s.mm,s.kg)
    }
    h += "</tbody></table><h3>Knoten · Mittelpunkt / Breite × Höhe in mm</h3>";
    for (i, k) in m.knoten.iter().enumerate() {
        h += &format!(
            "<div>K{} · {} · {} · {} × {}</div>",
            i + 1,
            esc(&k.name),
            fmt(ort(m, i)),
            d.knoten[i][0],
            d.knoten[i][1]
        )
    }
    h+=&format!("<h3>Verlegung in mm</h3><div>Betonkontur · u {} bis {} · v {} bis {} · Dicke {} · Achsschnitt u {}</div>", d.rand[0],d.rand[1],d.rand[2],d.rand[3],m.dicke,d.schnitt);
    for (i, o) in eisen::loecher(m).enumerate() {
        h += &format!(
            "<div>Öffnung {} · u {} bis {} · v {} bis {} · {} × {}</div>",
            i + 1,
            o[0],
            o[1],
            o[2],
            o[3],
            o[1] - o[0],
            o[3] - o[2]
        )
    }
    if let Some(n) = &d.netz {
        h+=&format!("<div>N1 horizontal, N2 vertikal · beidseits Ø{} · Achsabstand zur Fläche {} / {} · {}</div>",n.d,n.rand,n.rand+n.lage,esc(&n.beleg))
    }
    if let Some(a) = &d.konsole {
        h+=&format!("<div>Konsole K{} / Z{} · ac {} · hc {} · z {} · k1 {} · k2 {} · VRd,c {} kN · {}</div>",a.knoten+1,a.zug+1,a.ac,a.hc,a.z,a.k1,a.k2,a.vrd,esc(&a.beleg))
    }
    h += "</section><section><h2>Prüfprotokoll · ";
    h += &title;
    h += "</h2>";
    for a in e.fehler.iter().chain(&e.offen) {
        h += &format!("<div style='color:#962a16'>{}</div>", esc(a))
    }
    for s in [
        &b.geltung,
        &b.beleg,
        &d.regel,
        &d.beleg,
        &m.geometrie,
        &m.bewehrung,
        &m.details,
    ] {
        h += &format!("<p>{}</p>", esc(s))
    }
    for (i, g) in d.positionen.iter().enumerate() {
        h += &format!(
            "<div>P{} · {} · {} Ø{} · {}</div>",
            i + 1,
            g.zweck.name(),
            g.n,
            g.d,
            esc(&g.beleg)
        )
    }
    for s in &e.nachweis {
        h += &format!("<div>{}</div>", esc(s))
    }
    h += "</section>";
    Ok(h)
}
pub fn ausgeben(path: &Path, p: &Plan, v: &Eingabe) -> R<()> {
    p.ausgabestand()?;
    if let Some(file) = &p.pfad {
        let now = Plan::oeffnen(file, &std::sync::atomic::AtomicBool::new(false))?;
        check(
            now.bezug == p.bezug && now.modell == p.modell,
            "PLAN-Revision geändert",
        )?
    }
    let b = v.daten(p)?;
    let ext = path
        .extension()
        .and_then(|x| x.to_str())
        .unwrap_or("")
        .to_ascii_lowercase();
    let mut data=match ext.as_str(){
"html"=>String::from("<!doctype html><meta charset=utf-8><title>Zugbänder · Prüfentwurf</title><style>@page{size:A3 landscape;margin:12mm}body{font:10pt Arial;color:#18323c;margin:0}section{break-before:page;overflow-wrap:anywhere}section:first-child{break-before:auto}table{width:100%;border-collapse:collapse}th,td{border-bottom:1px solid #ccc;padding:4px;text-align:left}tr{break-inside:avoid}h2{font-size:14pt}</style>"),
"csv"=>String::from("\u{feff}Entwurf;Lauf;Modell;Nr;Pos;Gruppe;Durchmesser_mm;Form;Achse_uvw_mm;Laenge_mm;Masse_kg;Fehler;Offen\r\n"),
"dxf"=>String::from("0\nSECTION\n2\nHEADER\n9\n$INSUNITS\n70\n4\n0\nENDSEC\n0\nSECTION\n2\nENTITIES\n"),
"json"=>String::new(),_=>return Err("HTML, JSON, CSV oder DXF wählen".into())};
    let mut results = vec![];
    let mut shift = 0.;
    for (i, m) in b.modelle.iter().enumerate() {
        let d = &v.details[i];
        let e = rechnen::rechnen(v, &b, i)?;
        check(
            !e.staebe.is_empty()
                && [&d.stahl, &d.nummer, &d.index, &d.regel, &d.beleg]
                    .iter()
                    .all(|s| da(s)),
            "Positionen und Plankopf mit Belegen ergänzen",
        )?;
        match ext.as_str() {
            "html" => data += &html(m, d, &e, &b, v)?,
            "csv" => {
                for (j, s) in e.staebe.iter().enumerate() {
                    let axis = s
                        .achse
                        .iter()
                        .copied()
                        .map(fmt)
                        .collect::<Vec<_>>()
                        .join(" | ");
                    data += &format!(
                        "{};{};\"M{} {}\";{};{};{};{};\"{}\";\"{}\";{:.3};{:.4};{};{}\r\n",
                        if b.probe { "TEST" } else { "ENTWURF" },
                        v.quelle["run"].as_str().unwrap(),
                        i + 1,
                        m.bauteil.replace('"', "\"\""),
                        j + 1,
                        s.pos,
                        s.zuordnung,
                        s.d,
                        s.form,
                        axis,
                        s.mm,
                        s.kg,
                        e.fehler.len(),
                        e.offen.len()
                    )
                }
            }
            "dxf" => {
                check(
                    e.fehler.is_empty(),
                    "DXF gesperrt. Geometrie und Nachweise im HTML prüfen.",
                )?;
                let [l, r, _, t] = d.rand;
                data+=&format!("0\nTEXT\n8\nENTWURF\n10\n{shift}\n20\n{}\n40\n25\n1\nM{} {} KEINE FREIGABE / {} OFFEN\n",t+50.,i+1,if b.probe{"TEST"}else{"ENTWURF"},e.offen.len());
                for path in std::iter::once(d.rand).chain(eisen::loecher(m)) {
                    for a in ecken(path).windows(2) {
                        data += &format!(
                            "0\nLINE\n8\nBETON\n10\n{}\n20\n{}\n11\n{}\n21\n{}\n",
                            shift + a[0][0] - l,
                            a[0][1],
                            shift + a[1][0] - l,
                            a[1][1]
                        )
                    }
                }
                for s in &e.staebe {
                    for a in s.achse.windows(2) {
                        data += &format!(
                            "0\nLINE\n8\nM{}_{}\n10\n{}\n20\n{}\n30\n{}\n11\n{}\n21\n{}\n31\n{}\n",
                            i + 1,
                            s.pos,
                            shift + a[0][0] - l,
                            a[0][1],
                            a[0][2],
                            shift + a[1][0] - l,
                            a[1][1],
                            a[1][2]
                        )
                    }
                }
                shift += r - l + 1000.;
            }
            _ => results.push(e),
        }
    }
    if ext == "json" {
        data=serde_json::to_string_pretty(&json!({"schema":"kionov.rebar-ties/1","designApproved":false,"units":"mm / kg / kN / MPa","input":v,"results":results})).map_err(|e|e.to_string())?
    }
    if ext == "dxf" {
        data += "0\nENDSEC\n0\nEOF\n"
    }
    std::fs::OpenOptions::new()
        .write(true)
        .create_new(true)
        .open(path)
        .and_then(|mut f| f.write_all(data.as_bytes()))
        .map_err(|e| format!("Neue Datei wählen · {e}"))
}
