//! A3 quer mit einer SVG-Einheit je Papiermillimeter.
use crate::vermassung::{self, kurz};
use crate::{
    ausgabe::html,
    entwurf::Stand,
    fach::{Feld, Layout},
    plan::Plan,
};
use serde_json::Value;
use std::fmt::Write;

pub fn blaetter(
    p: &Plan,
    s: &Stand,
    f: &Feld,
    z: &Layout,
    payload: &Value,
) -> Result<String, String> {
    let n = s
        .blatt
        .massstab
        .trim()
        .parse::<i32>()
        .ok()
        .filter(|n| (1..=500).contains(n))
        .ok_or("Maßstabsnenner von 1 bis 500 eingeben.")?;
    let q = &f.quelle;
    let v = &f.entwurf;
    let t = &q.plan;
    let m = n as f64;
    let [ua, ub] = f.ueberstand();
    let len = q.laenge() + ub;
    let gesamt = len + ua;
    let bezeichnung = if ua + ub == 0 {
        "Gesamtlänge"
    } else {
        "Beton"
    };
    let height = t
        .sections_mm
        .iter()
        .map(|a| a[2])
        .chain([t.section_mm[1]])
        .max()
        .unwrap();
    let width = t
        .sections_mm
        .iter()
        .map(|a| a[1])
        .chain([t.section_mm[0]])
        .max()
        .unwrap();
    if height > 155 * n || width > 306 * n {
        return Err(format!(
            "{} · Querschnitt zu groß. Maßstabsnenner mindestens {} wählen.",
            t.member_id,
            ((height + 154) / 155).max((width + 305) / 306)
        ));
    }
    let achsen = vermassung::achsen(f, z, payload);
    let span = 338 * n;
    let mut pages = vec![];
    let mut stations = vec![0, q.laenge(), len];
    stations.extend(t.sections_mm.iter().map(|r| r[0]));
    for i in 0..=v.zones.len() {
        let (_, _, b) = f.bereich(v, i);
        stations.extend([b.start, b.end]);
    }
    stations.sort();
    stations.dedup();
    for start in (-ua..len).step_by(span as usize) {
        let end = (start + span).min(len);
        let at = |x: i32| 26. + (x - start) as f64 / m;
        let right = at(end);
        let mut page=format!("<text x='10' y='27' font-size='5'>Längsansicht · abgewickelt · Station {start}–{end} mm · {bezeichnung} {gesamt} mm</text>");
        let mut xs = vec![start, end];
        xs.extend(stations.iter().copied().filter(|x| *x > start && *x < end));
        xs.sort();
        let path = xs
            .iter()
            .rev()
            .map(|&x| format!("{} {}", at(x), 55. + q.schnitt(x)[1] as f64 / m))
            .collect::<Vec<_>>()
            .join(" L");
        write!(
            page,
            "<path d='M26 55 H{right} L{path} Z' fill='#eef3f6' stroke='#123' stroke-width='.3'/>"
        )
        .unwrap();
        if let Some(ec) = s.blatt.profil(f).ec2.get(&s.blatt.land).filter(|e| e.aktiv) {
            for (i, x) in [0, q.laenge()].into_iter().enumerate() {
                if let Some(l) = ec.auflagerlinie(i) {
                    let x1 = (x as f64 - l / 2.).max(start as f64);
                    let x2 = (x as f64 + l / 2.).min(end as f64);
                    if x1 < x2 {
                        let left = 26. + (x1 - start as f64) / m;
                        let right = 26. + (x2 - start as f64) / m;
                        let y = 55. + q.schnitt(x)[1] as f64 / m;
                        write!(page,"<path d='M{left} {y} H{right}' stroke='#9d3315' stroke-width='1'/><text x='{left}' y='{}'>Lager {} · {} mm</text>",y+5.,["A","B"][i],crate::schnittkraft::dez(l)).unwrap();
                    }
                }
            }
        }
        for (id, [a, b, _, _, o, u, _]) in f.oeffnungen() {
            let x = a.max(start as f64);
            let y = b.min(end as f64);
            if x < y {
                write!(page,"<rect x='{}' y='{}' width='{}' height='{}' fill='none' stroke='#9d3315' stroke-width='.4' stroke-dasharray='2 1'/><text x='{}' y='{}'>{}</text>",26.+(x-start as f64)/m,55.+o/m,(y-x)/m,(u-o)/m,26.+(x-start as f64)/m,54.+o/m,kurz(&id,16)).unwrap();
            }
        }
        for (_, d, e) in f.enden() {
            let pts = e
                .punkte
                .iter()
                .filter(|p| p[0] >= start as f64 && p[0] <= end as f64)
                .map(|p| {
                    format!(
                        "{:.3},{:.3}",
                        26. + (p[0] - start as f64) / m,
                        55. + p[2] / m
                    )
                })
                .collect::<Vec<_>>()
                .join(" ");
            write!(
                page,
                "<polyline points='{pts}' fill='none' stroke='#152c40' stroke-width='{}'/>",
                d as f64 / m
            )
            .unwrap();
        }
        for (id, _, y, d) in &q.structure.longitudinal_mm {
            let (von, bis) = f.grenzen(id);
            if von >= end || bis <= start {
                continue;
            }
            let (x1, x2) = (at(von.max(start)), at(bis.min(end)));
            write!(
                page,
                "<path d='M{x1} {} H{x2}' stroke='#152c40' stroke-width='{}'/>",
                55. + *y as f64 / m,
                *d as f64 / m
            )
            .unwrap()
        }
        for (&x, &(i, r)) in z
            .stellen
            .range(start..=if end < len { end - 1 } else { end })
        {
            let (_, lager, b) = f.bereich(v, i);
            let col = if lager { "#923e0b" } else { "#006b79" };
            write!(
                page,
                "<path d='M{} {} V{}' stroke='{col}' stroke-width='{}'/>",
                at(x),
                55. + r[1] as f64 / m,
                55. + r[3] as f64 / m,
                b.diameter as f64 / m
            )
            .unwrap();
        }
        if height <= 110 * n {
            vermassung::band(&mut page, &achsen, start, end, len, m);
        }
        let mut last = -12.;
        for pair in xs.windows(2) {
            let (a, b) = (at(pair[0]), at(pair[1]));
            write!(page,"<path d='M{a} 52 V42 M{a} 45 H{b} M{b} 42 V52' stroke='#123' stroke-width='.2' fill='none'/>").unwrap();
            if b - a > 8. {
                write!(
                    page,
                    "<text x='{}' y='43' text-anchor='middle'>{}</text>",
                    (a + b) / 2.,
                    pair[1] - pair[0]
                )
                .unwrap()
            }
            if a - last > 16. && right - a > 15. {
                write!(
                    page,
                    "<text x='{a}' y='36' text-anchor='middle'>{}</text>",
                    pair[0]
                )
                .unwrap();
                last = a
            }
        }
        write!(page,"<text x='{right}' y='36' text-anchor='middle'>{end}</text><path d='M26 212 V217 M26 215 H{right} M{right} 212 V217' fill='none' stroke='#123' stroke-width='.25'/><text x='{}' y='221' text-anchor='middle'>Blattabschnitt {} mm</text><text x='10' y='228'>Bügel und Teilungen siehe Verlegeanweisung · Schnittblick in Achsrichtung · Längsstäbe schematisch, Enden offen</text>",((26.+right)/2.).max(40.),end-start).unwrap();
        if f.laengs.is_some() {
            page = page.replace(
                "Längsstäbe schematisch, Enden offen",
                "Längsverankerung und Stöße siehe Stabauszug",
            );
        }
        pages.push(page)
    }
    vermassung::tabellen(&mut pages, &achsen);
    crate::laengsliste::seiten(&mut pages, f, span, m);
    crate::laengsliste::details(&mut pages, f, m)?;
    // Ein maßstäblicher Schnitt je tatsächlich vorkommender Biegeform und Bereich.
    let cols = (366 / (width / n + 75)).clamp(1, 3) as usize;
    let mut cuts = String::new();
    let mut count = 0;
    let mut bars = payload["bars"].as_array().unwrap().iter();
    for row in payload["schedule"].as_array().unwrap() {
        let qty = row["count"].as_u64().unwrap() as usize;
        let bar = bars.next().unwrap();
        if qty > 1 {
            bars.nth(qty - 2);
        }
        let x = bar["axisMm"].as_i64().unwrap() as i32;
        let (i, r) = z.stellen[&x];
        let (area, _, form) = f.bereich(v, i);
        let curve = form
            .kurve(r)
            .map_err(|e| format!("{} · {} bei {x} mm · {e}", t.member_id, area))?;
        let mark = kurz(row["mark"].as_str().unwrap(), 14);
        let [w, h] = q.schnitt(x);
        let (ww, hh) = (w as f64 / m, h as f64 / m);
        let col = count % cols;
        let left = 12. + col as f64 * 366. / cols as f64 + 19.;
        let hooks = form.haken.as_ref().unwrap();
        let [name_l, name_r] = hooks.namen();
        let [al, rl, ll] = hooks.links;
        let [ar, rr, lr] = hooks.rechts;
        let path = curve.svg();
        write!(cuts,"<g transform='translate({left} 52)'><text x='-14' y='-24' font-size='4.4' font-weight='bold'>S{} · {mark} · Ø {} · {qty} St.</text><text x='-14' y='-18'>Station {x} mm · {}</text><path d='M0 -2 V-10 M0 -7 H{ww} M{ww} -10 V-2 M-2 0 H-10 M-7 0 V{hh} M-10 {hh} H-2' fill='none' stroke='#123' stroke-width='.2'/><text x='{}' y='-9' text-anchor='middle'>{w}</text><text transform='translate(-9 {}) rotate(-90)' text-anchor='middle'>{h}</text><g transform='scale({})'><rect width='{w}' height='{h}' stroke='#123' stroke-width='{}' fill='none'/><path d='{path}' stroke='#006b79' stroke-width='{}' fill='none'/></g>",count+1,form.diameter,html(&area.chars().take(12).collect::<String>()),ww/2.,hh/2.,1./m,0.25*m,form.diameter).unwrap();
        for (_, [a, b, l, re, o, u, _]) in f.oeffnungen() {
            if a <= x as f64 && b >= x as f64 {
                write!(cuts,"<rect x='{}' y='{}' width='{}' height='{}' fill='none' stroke='#9d3315' stroke-width='.4'/>",l/m,o/m,(re-l)/m,(u-o)/m).unwrap();
            }
        }
        for (_, d, e) in f.enden() {
            let pts = e.schnitt(x);
            if let (Some(a), Some(b)) = (pts.first(), pts.last()) {
                write!(cuts,"<path d='M{} {} L{} {}' stroke='#123' stroke-linecap='round' stroke-width='{}'/>",a[0]/m,a[1]/m,b[0]/m,b[1]/m,d as f64/m).unwrap();
            }
        }
        for (id, a, b, d) in &q.structure.longitudinal_mm {
            if !f.vorhanden(id, x) {
                continue;
            }
            write!(
                cuts,
                "<circle cx='{}' cy='{}' r='{}' fill='#123'/>",
                *a as f64 / m,
                *b as f64 / m,
                *d as f64 / (2. * m)
            )
            .unwrap()
        }
        let [cl, cr, co, cu, _, _] = t.cover_mm;
        if hh < 75. {
            let laengs = q
                .structure
                .longitudinal_mm
                .iter()
                .filter(|(id, ..)| f.vorhanden(id, x))
                .collect::<Vec<_>>();
            write!(
                cuts,
                "<text x='-14' y='82' font-weight='bold'>Längsstäbe · X / Y ab links oben</text>"
            )
            .unwrap();
            for (j, (id, x, y, d)) in laengs.iter().take(5).enumerate() {
                write!(
                    cuts,
                    "<text x='-14' y='{}'>{} · Ø {d} · {x} / {y}</text>",
                    88 + j * 5,
                    kurz(id, 16)
                )
                .unwrap();
            }
            if laengs.len() > 5 {
                cuts += "<text x='-14' y='114'>Weitere Stäbe siehe Liste</text>"
            }
        }
        let dx = r[2] - r[0];
        let dy = r[3] - r[1];
        // Maßskizze je Form neben dem maßstäblichen Schnitt, strikt ohne Maßstab.
        if ww + 12. < 366. / cols as f64 - 68. {
            let k = (30. / dx).min(60. / dy);
            let bw = k * dx;
            let bh = k * dy;
            let x0 = 366. / cols as f32 - 68.;
            write!(cuts,"<g transform='translate({x0} 8)' font-size='3'><text y='-10'>Biegeform · o. M.</text><g transform='scale({k}) translate(-{} -{})'><path d='{path}' stroke='#123' fill='none' stroke-width='{}'/></g><path d='M0 -2 V-6 M0 -4 H{bw} M{bw} -2 V-6 M-2 0 H-6 M-4 0 V{bh} M-2 {bh} H-6' fill='none' stroke='#123' stroke-width='.2'/><text x='{}' y='-5' text-anchor='middle'>{dx}</text><text transform='translate(-5 {}) rotate(-90)' text-anchor='middle'>{dy}</text><text y='{}'>Achsmaße</text></g>",r[0],r[1],form.diameter,bw/2.,bh/2.,bh+6.).unwrap();
        }
        let d = form.diameter;
        if hh > 115. {
            write!(cuts,"<text x='-14' y='164'>Ø {d} · R {} · Schluss {} · {name_l} {al}° +{ll} / {name_r} {ar}° +{lr}</text><text x='-14' y='171'>Einzellänge {:.2} mm · Details siehe Biegeliste</text></g>",form.radius.unwrap(),hooks.lage(),curve.laenge()).unwrap();
            count += 1;
            if count % cols == 0 {
                pages.push(std::mem::take(&mut cuts))
            }
            continue;
        }
        let rolle = 2 * form.radius.unwrap() - d;
        let stahl = kurz(&form.steel, 16);
        let lage = format!("{} {}", hooks.typ(), hooks.lage());
        write!(cuts,"<path d='M-14 118 h80' stroke='#9aa9b1' stroke-width='.25'/><text x='-14' y='125' font-weight='bold'>{stahl} · Ø {d}</text><text x='-14' y='131'>Deckung L/R {cl}/{cr} · O/U {co}/{cu}</text><text x='-14' y='137'>Schluss {lage} · Bogenabstand {}</text><text x='-14' y='143'>Dorn Ø {rolle} · Haken Ø {} / {}</text><text x='-14' y='149'>Außen {} × {}</text>",hooks.abstand,2*rl-d,2*rr-d,r[2]-r[0]+d as f32,r[3]-r[1]+d as f32).unwrap();
        write!(cuts,"<text x='-14' y='155'>Achse {} × {} · R {}</text><text x='-14' y='161'>{name_l} {al}° R{rl} +{ll} · {name_r} {ar}° R{rr} +{lr}</text><text x='-14' y='167'>Bogen {:.2} · Gerade {:.2}</text><text x='-14' y='173'>Einzellänge {:.2} mm</text></g>",r[2]-r[0],r[3]-r[1],form.radius.unwrap(),curve.bogen_mm,curve.gerade_mm,curve.laenge()).unwrap();
        count += 1;
        if count % cols == 0 {
            pages.push(std::mem::take(&mut cuts))
        }
    }
    if !cuts.is_empty() {
        pages.push(cuts)
    }
    let mut out=String::from("<style>.blatt{width:390mm;height:265mm;break-before:page;break-after:page;break-inside:avoid;margin:0 auto}.blatt svg{width:390mm;height:265mm;max-height:none;display:block}@media print{html,body{width:392mm;max-width:none;padding:0;margin:0}}</style>");
    let lage = p
        .lage(f)
        .map(|l| {
            format!(
                "{} · FFB {} · {} · Z {} / {} mm",
                l.name,
                l.storey.ffb_mm.map_or("offen".into(), |z| z.to_string()),
                l.source,
                l.z_mm[0],
                l.z_mm[1]
            )
        })
        .unwrap_or_else(|| format!("Z {} / {} mm", t.axis_mm[0][2], t.axis_mm[1][2]));
    let lage = kurz(&lage, 98);
    let b = &s.blatt;
    let [l, r, o, u, anf, ende] = t.cover_mm;
    let pruef = s.blatt.bericht(f, v, z);
    let status = if q.fixture_only {
        "TESTDATEN"
    } else {
        "PRÜFENTWURF"
    };
    let name = kurz(&p.name, 55);
    let id = kurz(&t.member_id, 29);
    let nr = kurz(&b.nummer, 22);
    let index = kurz(&b.index, 8);
    let erstellt = kurz(&b.zeichner, 20);
    let gepr = kurz(&b.pruefer, 19);
    let datum = kurz(&b.datum, 12);
    let stand = kurz(&q.structure.design_revision, 22);
    let beton = kurz(&b.beton, 15);
    let expo = kurz(&b.exposition, 20);
    let land = kurz(&b.land, 3);
    let stahl = kurz(&v.steel, 16);
    let offen = pruef.offen.len();
    let gesamt = pages.len();
    for (i, content) in pages.iter().enumerate() {
        let blatt = i + 1;
        let skala = if content.contains("Verlegeanweisung · Bügel ab")
            || content.contains("Verbund und Stoßanteile")
        {
            "Tabelle".to_owned()
        } else {
            format!("M 1:{n}")
        };
        write!(out,r#"<div class='blatt'><svg xmlns='http://www.w3.org/2000/svg' viewBox='0 0 390 265' font-family='Arial,sans-serif' font-size='3.4' fill='#142c40'>
        <rect x='1' y='1' width='388' height='263' stroke='#123' stroke-width='.35' fill='none'/>
        <rect x='1' y='1' width='3' height='16' fill='#006576'/>
        <text x='10' y='8' font-size='4.4' font-weight='bold'>BEWEHRUNG   /   {id}</text><text x='10' y='14'>{name}</text>
        <text x='177' y='8' font-weight='bold'>Plan {nr} · Index {index}</text><text x='177' y='14'>Bemessungs- / Vorgabestand {stand}</text>
        <text x='307' y='8' font-weight='bold'>Blatt {blatt} / {gesamt} · {skala}</text><text x='307' y='14'>A3 quer · Maße in mm · {land}</text>
        <path d='M1 17 H389 M1 232 H389 M116 232 V264 M278 232 V264 M116 249 H389' stroke='#123' stroke-width='.3' fill='none'/>
        {content}
        <text x='10' y='238' font-weight='bold'>{status} · {offen} Punkte offen</text>
        <text x='10' y='244'>Keine Fertigungsfreigabe · Druck 100 %</text>
        <path d='M10 250 V258 M10 254 H110 M110 250 V258' stroke='#123' stroke-width='.3'/><text x='60' y='251' text-anchor='middle'>Kontrollmaß 100 mm</text>
        <text x='120' y='238'>Beton {beton} · {expo}</text><text x='120' y='245'>Feldstahl {stahl} · weitere Sorten siehe Schnitte</text>
        <text x='120' y='255'>Deckung L/R {l}/{r} · O/U {o}/{u} · Anfang/Ende {anf}/{ende}</text>
        <text x='120' y='261' font-size='2.9'>{lage}</text>
        <text x='282' y='238'>Bearbeitung · {erstellt}</text><text x='282' y='245'>Prüfperson · {gepr}</text>
        <text x='282' y='255'>Datum · {datum}</text><text x='282' y='261'>Details und Hinweise siehe Prüfprotokoll</text>
        </svg></div>"#).unwrap();
    }
    Ok(out)
}
