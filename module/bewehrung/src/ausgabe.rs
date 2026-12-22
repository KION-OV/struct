//! Lokale prüfbare Listen. Ausschließlich aus übernommenen Positionen erzeugen.
use crate::{
    entwurf::Stand,
    fach::{Feld, Layout, Vorgabe},
    plan::Plan,
};
use std::{fmt::Write as _, fs, io::Write as _, path::Path};

impl Vorgabe {
    pub fn laenge(&self, z: &Layout) -> Option<f64> {
        self.mass(z.rechteck)
    }
    pub fn mass(&self, rect: [f32; 4]) -> Option<f64> {
        if self.haken.is_some() {
            return self.kurve(rect).ok().map(|k| k.laenge());
        }
        self.hook.as_ref().filter(|h| !h.trim().is_empty())?;
        let [a, b, c, d] = rect;
        let r = self.radius? as f64;
        let gerade = 2. * (f64::from(c - a + d - b) - 4. * r);
        Some(gerade + std::f64::consts::TAU * r + self.zugabe? as f64)
    }
}
pub(crate) fn html(s: &str) -> String {
    s.replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
        .replace('"', "&quot;")
}
pub(crate) fn zelle(s: &str) -> String {
    let safe =
        if s.trim_start().starts_with(['=', '+', '-', '@']) || s.starts_with(['\t', '\r', '\n']) {
            "'"
        } else {
            ""
        };
    format!("\"{safe}{}\"", s.replace('"', "\"\""))
}
fn bild(f: &Feld, z: &Layout, payload: &serde_json::Value) -> String {
    let q = &f.quelle;
    let v = &f.entwurf;
    let len = q.laenge();
    let mut svg = String::new();
    let max_h = q
        .plan
        .sections_mm
        .iter()
        .map(|n| n[2])
        .chain([q.plan.section_mm[1]])
        .max()
        .unwrap();
    let [ua, ub] = f.ueberstand();
    let gesamt = len + ua + ub;
    let m = 880. / gesamt as f64;
    let scale = m.min(195. / max_h as f64);
    let at = |x: i32| 60. + (x + ua) as f64 * m;
    let mut stations = vec![-ua];
    stations.extend(q.plan.sections_mm.iter().map(|n| n[0]));
    stations.push(len + ub);
    let contour = stations
        .iter()
        .rev()
        .map(|&x| format!("{} {}", at(x), 65. + q.schnitt(x)[1] as f64 * scale))
        .collect::<Vec<_>>()
        .join(" L");
    write!(svg,"<h3>Längsansicht · abgewickelt · ohne Maßstab</h3><svg viewBox='0 0 1000 325' width='100%' font-size='14'><path d='M60 65 H940 L{contour} Z' fill='#f4f6f7' stroke='#26394b'/>").unwrap();
    let enden = f.enden();
    for (_, d, e) in &enden {
        let pts = e
            .punkte
            .iter()
            .map(|p| {
                format!(
                    "{:.3},{:.3}",
                    60. + m * (p[0] + ua as f64),
                    65. + p[2] * scale
                )
            })
            .collect::<Vec<_>>()
            .join(" ");
        write!(
            svg,
            "<polyline points='{pts}' fill='none' stroke='#112033' stroke-width='{}'/>",
            (*d as f64 * scale).max(1.)
        )
        .unwrap();
    }
    for (id, _, y, d) in &q.structure.longitudinal_mm {
        let (von, bis) = f.grenzen(id);
        let (a, b) = (at(von), at(bis));
        write!(
            svg,
            "<path d='M{a} {} H{b}' stroke='#112033' stroke-width='{}'/>",
            65. + *y as f64 * scale,
            (*d as f64 * scale).max(1.)
        )
        .unwrap();
    }
    for (&x, &(i, r)) in &z.stellen {
        let (_, lager, form) = f.bereich(v, i);
        write!(
            svg,
            "<path d='M{} {} V{}' stroke='{}' stroke-width='{}'/>",
            at(x),
            65. + r[1] as f64 * scale,
            65. + r[3] as f64 * scale,
            if lager { "#141e2e" } else { "#00788c" },
            (form.diameter as f64 * m).max(0.8)
        )
        .unwrap();
    }
    let achsen = crate::vermassung::achsen(f, z, payload);
    let mut labels = vec![];
    let mut cuts = String::new();
    for i in 0..=v.zones.len() {
        let (name, support, form) = f.bereich(v, i);
        let x = form.start;
        let end = form.end;
        let l = at(x);
        let r = at(end);
        let [w, h] = q.schnitt(x);
        let (actual, [a, b, c, d]) = z.stellen[&x];
        let (_, _, section) = f.bereich(v, actual);
        let no = i + 1;
        let eintrag = &achsen[&x];
        write!(
            svg,
            "<path d='M{l} 38 V60 M{l} 50 H{r} M{r} 38 V60' stroke='#192f42' fill='none'/>"
        )
        .unwrap();
        if r - l > 76. {
            write!(
                svg,
                "<text x='{}' y='46' text-anchor='middle'>{}</text>",
                (r + l) / 2.,
                end - x
            )
            .unwrap()
        }
        if labels.iter().all(|n: &f64| (*n - l).abs() > 34.) {
            write!(
                svg,
                "<text x='{l}' y='28' text-anchor='middle'>B{no}</text>"
            )
            .unwrap();
            labels.push(l);
        }
        let count = z.stellen.range(x..=end).count();
        write!(cuts,"<div class='cut'><b>B{no} · {} · {} · {}</b><br>Station {x}–{end} · Länge {} mm<br>{count} Achsen inkl. Rand · Ø {} · {} {}<br>Schnitt bei {x} · {w} × {h} mm<svg viewBox='-20 -20 {} {}' width='100%' height='125'><rect width='{w}' height='{h}' fill='none' stroke='#123' stroke-width='2'/><rect x='{a}' y='{b}' width='{}' height='{}' rx='{}' fill='none' stroke='#00788c' stroke-width='{}'/>",html(name),if support{"Auflager"}else{"Feld"},html(&format!("S{} · {}",eintrag.schnitt,eintrag.marke)),end-x,form.diameter,if form.maximum{"≤"}else{"="},html(&form.spacing),w+40,h+40,c-a,d-b,section.radius.unwrap_or(0),section.diameter).unwrap();
        if let Ok(k) = section.kurve([a, b, c, d]) {
            let start = cuts.rfind("<rect x=").unwrap();
            cuts.truncate(start);
            write!(
                cuts,
                "<path d='{}' fill='none' stroke='#00788c' stroke-width='{}'/>",
                k.svg(),
                section.diameter
            )
            .unwrap();
        }
        for (_, d, e) in &enden {
            let pts = e.schnitt(x);
            if let (Some(a), Some(b)) = (pts.first(), pts.last()) {
                write!(cuts,"<path d='M{} {} L{} {}' stroke='#123' stroke-linecap='round' stroke-width='{d}'/>",a[0],a[1],b[0],b[1]).unwrap();
            }
        }
        for (id, xx, yy, diam) in &q.structure.longitudinal_mm {
            if !f.vorhanden(id, x) {
                continue;
            }
            write!(
                cuts,
                "<circle cx='{xx}' cy='{yy}' r='{}' fill='#112033'/>",
                *diam as f64 / 2.
            )
            .unwrap()
        }
        cuts += "</svg></div>";
    }
    let mass = if gesamt == len {
        format!("Achslänge {len} mm")
    } else {
        format!("Beton {gesamt} mm · Achslänge {len} mm")
    };
    write!(svg,"<path d='M60 270 V300 M60 285 H940 M940 270 V300' stroke='#123' fill='none'/><text x='500' y='310' text-anchor='middle'>{mass}</text></svg><div class='cuts'>{cuts}</div>").unwrap();
    svg
}
pub fn dokument(p: &Plan, s: &Stand, alle: bool, csv: bool) -> Result<String, String> {
    s.fach.aktuell(p)?;
    if s.fach.formular.is_some() || s.fach.feld.is_none() {
        return Err("Trägereingabe zuerst abschließen.".into());
    }
    let mut out = if csv {
        String::from("\u{feff}Projekt;Revision;Träger;Vorgabestand;Marke;Bereich;Kennung;Achse_mm;Fest;Stahl;Durchmesser_mm;Breite_Achse_mm;Höhe_Achse_mm;Radius_mm;Haken;Nettozugabe_mm;Geraden_mm;Boegen_mm;Verankerung_mm;Einzellänge_mm;Form;Status;Geschoss;Geschosstoken;FFB_mm;Z_Anfang_mm;Z_Ende_mm;Z_Quelle;Position_Z_mm;Position_ab_FFB_mm;Plan;Index;Land;Regelstand;Pruefstatus;Schnitt;Rolle_mm;Masse_kg_m;Masse_kg;Abstand_zum_Vorgaenger_mm\r\n")
    } else {
        format!("<!doctype html><html lang='de'><meta charset='utf-8'><title>Verlegeplan und Biegeliste</title><style>body{{font:14px system-ui;color:#112033;max-width:1020px;margin:3em auto}}h1,h2{{color:#00788c}}td,th{{overflow-wrap:anywhere}}table{{border-collapse:collapse;width:100%}}td,th{{border-bottom:1px solid #ccd6dd;text-align:left;padding:6px;overflow-wrap:anywhere}}th{{background:#eff4f8}}p{{overflow-wrap:anywhere}}@media print{{section+section{{break-before:page}}tr{{break-inside:avoid}}}}</style><h1>{} · Verlegeplan und Biegeliste</h1><p>{} · {} · {} · Maße in mm</p><p>{}</p>",html(&p.name),html(&p.bezug.projekt_id),html(&p.bezug.revision),html(&p.bezug.digest),html(&s.notiz))
    };
    if !csv {
        out+="<style>@page{size:A3 landscape;margin:14mm}.bericht{columns:2;column-gap:30px;font-size:12px}.bericht li{break-inside:avoid;margin:3px 0}body{max-width:1450px;margin:18px auto;padding:0 12px;color:#152b3c}h1{border-bottom:3px solid #00788c;padding-bottom:8px;font-size:23px}.kopf div{font-size:12px;background:#f5f9fa}.kopf div:first-child{background:#152b3c;color:white}.kopf{border:2px solid #152b3c}.cut{font-size:13px;border-top:3px solid #00788c!important}section>svg{max-height:300px} @media print{body{font-size:11px;margin:0;padding:0}.kopf div{font-size:10px;padding:3px!important}.cuts,.kopf{gap:3px!important}section>svg{height:245px}h1,h2,h3,p{margin:6px 0}.cut svg{height:95px}.cut{font-size:11px}.kopf div:first-child{color:#152b3c;background:white}table{font-size:11px}}section+section{break-before:page}.cuts,.kopf{display:grid;grid-template-columns:repeat(3,1fr);gap:8px}.kopf div,.cut{border:1px solid #879aaa;padding:7px;break-inside:avoid}.kopf div{overflow-wrap:anywhere}svg{display:block}h3{break-after:avoid}</style>";
    }
    if csv {
        out.truncate(out.len() - 2);
        out.push(';');
        out.push_str(crate::laengsliste::SPALTEN);
        if !p.koerper.is_empty() {
            out.push_str(";PLAN_Bezug;Art_Koerper;Licht_mm;Reserve_mm;Freiraum_mm;Achsbezug_X_mm;Achsbezug_Y_mm");
        }
        out.push_str("\r\n");
    }
    let mut felder = s
        .fach
        .alle()
        .take(if alle { usize::MAX } else { 1 })
        .collect::<Vec<_>>();
    felder.sort_by_key(|f| &f.quelle.plan.member_id);
    for f in felder {
        let q = &f.quelle;
        let t = &q.plan;
        let b = &q.structure;
        let v = &f.entwurf;
        let raum = p.abgleich(f)?;
        s.blatt.sperre(f, v)?;
        let payload = f.payload().map_err(|e| format!("{} · {e}", t.member_id))?;
        let z = f.layout(v)?;
        let lage = p.lage(f);
        let profil = s.blatt.profil(f);
        if !csv {
            if let Some(l) = &f.lauf {
                write!(out,"<h3>STRUCT · Analysebezug</h3><p>{} · SHA-256 {}</p><table><tr><th>Fall</th><th>Element</th><th>Ende</th><th>N [kN]</th><th>Vy [kN]</th><th>Vz [kN]</th><th>Mt [kNm]</th><th>My [kNm]</th><th>Mz [kNm]</th></tr>",html(&l.text()),html(&l.dateihash)).unwrap();
                for (fall, werte) in &l.faelle {
                    for (i, werte) in werte {
                        for (ende, w) in ["A", "B"].into_iter().zip(werte.chunks_exact(6)) {
                            write!(
                                out,
                                "<tr><td>{}</td><td>{i}</td><td>{ende}</td>",
                                html(fall)
                            )
                            .unwrap();
                            for &x in w {
                                write!(out,"<td style='text-align:right;font-variant-numeric:tabular-nums'>{}</td>",html(&crate::schnittkraft::dez(x))).unwrap();
                            }
                            out.push_str("</tr>");
                        }
                    }
                }
                out += "</table>";
            }
        }
        let bericht = s.blatt.bericht(f, v, &z);
        let mut positionen =
            std::collections::BTreeMap::<String, (String, i32, u64, Option<f64>)>::new();
        let mut summen = std::collections::BTreeMap::<(String, i32), (u64, Option<f64>)>::new();
        let status = if q.fixture_only {
            "TESTDATEN · keine Freigabe"
        } else if f.freigegeben() {
            "Prüfentwurf · STRUCT-Referenz vorhanden"
        } else {
            "Lokaler Entwurf · keine Tragwerksfreigabe"
        };
        if !csv {
            let zeichnung = if s.blatt.massstab.trim().is_empty() {
                bild(f, &z, &payload)
            } else {
                crate::druck::blaetter(p, s, f, &z, &payload)?
            };
            write!(
                out,
                "<section><div class='kopf'><div><b>{}</b> · {}</div><div>{}</div><div>{}</div>",
                html(&p.name),
                html(&t.member_id),
                html(s.blatt.bezug()),
                status
            )
            .unwrap();
            for (name, value) in s.blatt.daten().into_iter().chain(profil.daten()) {
                write!(
                    out,
                    "<div>{name} · <b>{}</b></div>",
                    if value.trim().is_empty() {
                        "offen".into()
                    } else {
                        html(value)
                    }
                )
                .unwrap()
            }
            out += "</div>";
            out += &crate::bemessung::diagramm(f, &s.blatt);
            out += &crate::bemessung::deckungsbericht(f, &s.blatt, v, &z);
            write!(out,"<h3>Prüfprotokoll · {}</h3><p>{} · Lagen {} · VEd / VRd,max {}</p><ul class='bericht'>",bericht.status(),html(s.blatt.bezug()),match profil.mehrlagig{Some(true)=>"mehrlagig",Some(false)=>"einlagig",None=>"offen"},if profil.ausnutzung.is_empty(){"offen".into()}else{html(&profil.ausnutzung)}).unwrap();
            for zeile in bericht.zeilen() {
                write!(out, "<li>{}</li>", html(&zeile)).unwrap()
            }
            out += "</ul>";
            out += &raum.html();
            if let Some(l) = &lage {
                write!(out, "<p>{}</p>", html(&l.text())).unwrap();
            }
            write!(out,"<h2>{} · {}</h2><strong>{status} · keine Fertigungsanweisung</strong><p>Vorgabe {} · {} · Objektversion {} · {} × {} · Achse {} · Deckung L/R/O/U/A/B {}</p><p>Feld {}–{} · {} {} · {} Abstände · Fixierungen {:?}</p>{}<h3>Biegeformen</h3><table><tr><th>Marke</th><th>Zone</th><th>Stück</th><th>Stahl / Ø</th><th>Achsenmaß / R</th><th>Haken / Zugabe / Verankerung</th><th>Einzeln / gesamt</th></tr>",html(&t.member_id),html(&b.mark),html(&b.design_revision),html(b.release.as_deref().unwrap_or("Freigabe offen")),html(&t.object_version),t.section_mm[0],t.section_mm[1],crate::schnittkraft::achse(f.welt()),t.cover_mm.map(|v|v.to_string()).join(" / "),v.start,v.end,if v.maximum{"höchstens"}else{"exakt"},html(&v.spacing),z.stellen.range(v.start..=v.end).count()-1,v.locks,zeichnung).unwrap();
        }
        let mut positions = String::new();
        let mut muster = Vec::new();
        let mut bars = payload["bars"].as_array().unwrap().iter();
        for (nr, row) in payload["schedule"].as_array().unwrap().iter().enumerate() {
            let schnitt = format!("S{}", nr + 1);
            let mark = row["mark"].as_str().unwrap();
            let zone = row["area"].as_str().unwrap();
            let form: Vorgabe =
                serde_json::from_value(row["form"].clone()).map_err(|e| e.to_string())?;
            let anker = form
                .anchorage
                .map(|[a, b]| format!("{a} / {b}"))
                .unwrap_or("offen".into());
            let count = row["count"].as_u64().unwrap();
            let pos = positionen.entry(mark.into()).or_insert((
                form.steel.clone(),
                form.diameter,
                0,
                row["cutLength"].as_f64(),
            ));
            pos.2 += count;
            let sum = summen
                .entry((form.steel.clone(), form.diameter))
                .or_insert((0, Some(0.)));
            sum.0 += count;
            sum.1 = sum
                .1
                .zip(row["cutLength"].as_f64())
                .map(|(alt, l)| alt + l * count as f64 / 1000.);
            let rect = &row["sectionAxisMm"];
            let groesse =
                |i: usize| (rect[i + 2].as_f64().unwrap() - rect[i].as_f64().unwrap()).to_string();
            let opt = |n: Option<i32>| n.map(|x| x.to_string()).unwrap_or("offen".into());
            let hook = form
                .hook
                .as_deref()
                .filter(|x| !x.trim().is_empty())
                .unwrap_or("offen");
            let rechteck = serde_json::from_value::<[f32; 4]>(rect.clone()).unwrap();
            let kurve = form.kurve(rechteck).ok();
            let info = if let Some(h) = &form.haken {
                format!(
                    "{} · Abstand {} · {} {:?} / {} {:?} (°, R, mm)",
                    format!("{} {}", h.typ(), h.lage()),
                    h.abstand,
                    h.namen()[0],
                    h.links,
                    h.namen()[1],
                    h.rechts
                )
            } else {
                hook.to_owned()
            };
            let bogen = kurve
                .as_ref()
                .map(|k| format!("{:.2}", k.bogen_mm))
                .unwrap_or("offen".into());
            let gerade = kurve
                .as_ref()
                .map(|k| format!("{:.2}", k.gerade_mm))
                .unwrap_or("offen".into());
            let zugabe = if kurve.is_some() {
                "entfällt".into()
            } else {
                opt(form.zugabe)
            };
            let skizze = if let Some(k) = &kurve {
                format!("<svg width='100' height='80' viewBox='0 0 {} {}'><path d='{}' fill='none' stroke='#00788c' stroke-width='{}'/></svg>Gerade {gerade} · Bogen {bogen}",rechteck[2]+20.,rechteck[3]+20.,k.svg(),form.diameter)
            } else {
                format!("<svg width='100' height='58' viewBox='0 0 100 58'><rect x='14' y='7' width='72' height='44' rx='6' fill='none' stroke='#112033' stroke-width='2'/><text x='50' y='25' text-anchor='middle' font-size='12'>{}</text><text x='50' y='40' text-anchor='middle' font-size='12'>↕ {}</text></svg>",groesse(0),groesse(1))
            };
            let length = |n: u64| {
                row["cutLength"]
                    .as_f64()
                    .map(|x| format!("{:.2}", x * n as f64))
                    .unwrap_or("offen".into())
            };
            if !csv {
                write!(out,"<tr><td>{schnitt} · {}</td><td>{}</td><td>{count}</td><td>{} / {}</td><td>{} × {} / {}{skizze}</td><td>{} / {} / {anker}</td><td>{} / {}</td></tr>",html(mark),html(zone),html(&form.steel),form.diameter,groesse(0),groesse(1),opt(form.radius),html(&info),zugabe,length(1),length(count)).unwrap();
            }
            for bar in bars.by_ref().take(count as usize) {
                let id = bar["guid"].as_str().unwrap();
                let lock = if bar["locked"] == true {
                    "fest"
                } else {
                    "frei"
                };
                let x = bar["axisMm"].to_string();
                if csv {
                    let station = bar["axisMm"].as_i64().unwrap() as i32;
                    let cells = [
                        p.bezug.projekt_id.clone(),
                        p.bezug.revision.clone(),
                        t.member_id.clone(),
                        b.design_revision.clone(),
                        mark.into(),
                        zone.into(),
                        id.into(),
                        x,
                        lock.into(),
                        form.steel.clone(),
                        form.diameter.to_string(),
                        groesse(0),
                        groesse(1),
                        opt(form.radius),
                        info.clone(),
                        zugabe.clone(),
                        gerade.clone(),
                        bogen.clone(),
                        anker.clone(),
                        length(1),
                        row["shapeHash"].as_str().unwrap().into(),
                        status.into(),
                        lage.as_ref().map(|l| l.name.to_owned()).unwrap_or_default(),
                        lage.as_ref()
                            .and_then(|l| l.storey.token.clone())
                            .unwrap_or_default(),
                        lage.as_ref()
                            .and_then(|l| l.storey.ffb_mm)
                            .map(|n| n.to_string())
                            .unwrap_or_default(),
                        t.axis_mm[0][2].to_string(),
                        t.axis_mm[1][2].to_string(),
                        lage.as_ref()
                            .map_or(
                                if q.fixture_only {
                                    "Test"
                                } else {
                                    "Z manuell absolut"
                                },
                                |l| l.source,
                            )
                            .to_owned(),
                        format!("{:.3}", bar["anchorMm"][2].as_f64().unwrap()),
                        lage.as_ref()
                            .and_then(|l| l.storey.ffb_mm)
                            .map(|n| {
                                format!("{:.3}", bar["anchorMm"][2].as_f64().unwrap() - n as f64)
                            })
                            .unwrap_or_default(),
                        s.blatt.nummer.clone(),
                        s.blatt.index.clone(),
                        s.blatt.land.clone(),
                        s.blatt.grundlage.clone(),
                        bericht.status(),
                        schnitt.clone(),
                        opt(form.radius.map(|r| 2 * r - form.diameter)),
                        profil
                            .kg(form.diameter)
                            .map(|kg| kg.to_string())
                            .unwrap_or("offen".into()),
                        profil
                            .kg(form.diameter)
                            .zip(row["cutLength"].as_f64())
                            .map(|(kg, l)| format!("{:.3}", kg * l / 1000.))
                            .unwrap_or("offen".into()),
                        z.stellen
                            .range(..station)
                            .next_back()
                            .map(|(a, _)| (station - *a).to_string())
                            .unwrap_or_default(),
                    ];
                    let mut cells = cells.to_vec();
                    if let Some(l) = &f.lauf {
                        cells[3].push_str(&format!(" · STRUCT {}", l.run));
                    }
                    cells.push("Bügel".into());
                    cells.resize(if p.koerper.is_empty() { 54 } else { 61 }, String::new());
                    if muster.is_empty() {
                        muster = cells.clone();
                    }
                    out += &cells.iter().map(|s| zelle(s)).collect::<Vec<_>>().join(";");
                    out += "\r\n";
                } else {
                    write!(
                        positions,
                        "<tr><td>{}</td><td>{}</td><td>{x}</td><td>{lock}</td></tr>",
                        html(&format!("{id} · {mark} · {schnitt}")),
                        html(zone)
                    )
                    .unwrap()
                }
            }
        }
        if csv {
            crate::laengsliste::csv(&mut out, f, &profil, &muster);
            for hit in &raum.zeilen {
                let mut row = vec![String::new(); 61];
                for i in [0, 1, 2, 3, 21, 22, 23, 24, 25, 26, 27, 30, 31, 32, 33, 34] {
                    row[i] = muster[i].clone()
                }
                row[6] = hit.stab.clone();
                row[7] = format!("{:.2}", hit.von);
                row[40] = "PLAN-Abstand".into();
                row[43] = format!("{:.2}", hit.bis);
                row[54] = hit.objekt.clone();
                row[55] = hit.art.clone();
                row[56] = format!("{:.3}", hit.licht_mm);
                row[57] = format!("{:.4}", hit.reserve_mm);
                row[58] = f.einbau.freiraum.clone();
                row[59] = f.einbau.x.clone();
                row[60] = f.einbau.y.clone();
                out += &row.iter().map(|s| zelle(s)).collect::<Vec<_>>().join(";");
                out += "\r\n";
            }
        }
        if !csv {
            out+="</table><h3>Stahlliste · Gesamtstückzahl je Bügelposition</h3><table><tr><th>Marke</th><th>Stahl</th><th>Ø</th><th>Stück</th><th>Einzeln [mm]</th><th>Gesamt [m]</th><th>kg</th></tr>";
            let wert = |x: Option<f64>| x.map_or("offen".into(), |x| format!("{x:.3}"));
            for (marke, (stahl, d, n, l)) in positionen {
                let m = l.map(|mm| mm * n as f64 / 1000.);
                write!(out,"<tr><td>{}</td><td>{}</td><td>{d}</td><td>{n}</td><td>{}</td><td>{}</td><td>{}</td></tr>",html(&marke),html(&stahl),wert(l),wert(m),wert(m.zip(profil.kg(d)).map(|(l,k)|l*k))).unwrap();
            }
            out+="</table><h3>Mengenliste Bügel · je Stahl und Durchmesser</h3><table><tr><th>Stahl</th><th>Ø</th><th>Stück</th><th>Achslänge gesamt [m]</th><th>kg/m</th><th>Masse [kg]</th></tr>";
            let mut gesamt = Some(0.);
            for ((stahl, d), (zahl, m)) in summen {
                let kg = profil.kg(d);
                let masse = kg.zip(m).map(|(k, l)| k * l);
                gesamt = gesamt.zip(masse).map(|(g, t)| g + t);
                write!(out,"<tr><td>{}</td><td>{d}</td><td>{zahl}</td><td>{}</td><td>{}</td><td>{}</td></tr>",html(&stahl),wert(m),wert(kg),wert(masse)).unwrap()
            }
            write!(
                out,
                "<tr><th colspan='5'>Gesamtmasse Bügel [kg] · ohne Längsstahl</th><th>{}</th></tr>",
                wert(gesamt)
            )
            .unwrap();
            out+="</table><p>Listenskizzen ohne Maßstab. R bezeichnet den Achsradius. Die Stahlliste enthält geometrische Achslängen, keine maschinenspezifischen Bestelllängen. Geometrisch erfasste Haken zählen mit ihren tatsächlichen Bogen- und Geradenlängen. Pauschale Zugaben sind nur Rechenwerte ohne Hakenführung. Verankerungsvorgaben sind getrennte Angaben.</p>";
            if f.laengs.is_some() {
                crate::laengsliste::tabelle(&mut out, f, &profil);
            } else {
                out+="<h3>Längsstäbe · Koordinaten ab linker oberer Querschnittsecke · Enden offen</h3>";
                for (id, x, y, d) in &b.longitudinal_mm {
                    write!(out, "<p>{} · Ø {d} · X {x} · Y {y}</p>", html(id)).unwrap()
                }
            }
            write!(out,"<h3>Bügelpositionen</h3><table><thead><tr><th>Kennung · Marke</th><th>Zone</th><th>Achse</th><th>Bindung</th></tr></thead>{positions}</table></section>").unwrap();
        }
    }
    if !csv {
        out += "</html>"
    }
    Ok(out)
}
pub fn speichern(path: &Path, p: &Plan, s: &Stand, alle: bool, csv: bool) -> Result<(), String> {
    p.ausgabestand()?;
    let ext = if csv { "csv" } else { "html" };
    if !path
        .extension()
        .is_some_and(|x| x.eq_ignore_ascii_case(ext))
    {
        return Err(format!("Dateiendung .{ext} erforderlich."));
    }
    let data = dokument(p, s, alle, csv)?;
    schreiben(path, &data)
}
pub fn protokoll(path: &Path, p: &Plan, s: &Stand) -> Result<(), String> {
    p.ausgabestand()?;
    if !path
        .extension()
        .is_some_and(|e| e.eq_ignore_ascii_case("html"))
    {
        return Err("Dateiendung .html erforderlich.".into());
    }
    s.fach.aktuell(p)?;
    if s.fach.feld.is_none() {
        return Err("Kein Träger vorhanden.".into());
    }
    let mut out=format!("<!doctype html><html lang='de'><meta charset='utf-8'><title>KIONOV.struct · Prüfprotokoll Bewehrung</title><style>body{{font:14px system-ui;color:#142c40;max-width:980px;margin:2em auto;overflow-wrap:anywhere}}h2{{color:#006576}}.rot{{color:#9e3211;font-weight:600}}table{{border-collapse:collapse;width:100%;font-size:12px}}th,td{{border-bottom:1px solid #ccd6dd;text-align:left;padding:5px}}tr{{break-inside:avoid}}li{{margin:4px 0}}section+section{{break-before:page}}@page{{size:A4;margin:18mm}}</style><h1>Detailprüfung · Vorschau ohne Freigabe</h1><p>{} · {} · {} · {}</p>",html(&p.name),html(&p.bezug.revision),html(&s.blatt.nummer),html(&s.blatt.index));
    for f in s.fach.alle() {
        let profil = s.blatt.profil(f);
        write!(
            out,
            "<section><h2>{} · {} · {}</h2><p>{} · {}</p>",
            html(&f.quelle.plan.member_id),
            html(&f.quelle.structure.mark),
            html(&f.quelle.structure.design_revision),
            html(s.blatt.bezug()),
            html(&p.bezug.digest)
        )
        .unwrap();
        for (k, v) in s
            .blatt
            .daten()
            .into_iter()
            .chain(profil.daten())
            .filter(|(_, v)| !v.trim().is_empty())
        {
            write!(out, "<b>{k}</b> {} · ", html(v)).unwrap()
        }
        if let Some(mehr) = profil.mehrlagig {
            out += if mehr { "mehrlagig" } else { "einlagig" }
        }
        if !profil.ausnutzung.is_empty() {
            write!(out, " · VEd / VRd,max {}", html(&profil.ausnutzung)).unwrap()
        }
        match f.layout(&f.eingabe) {
            Err(e) => write!(out, "<p class='rot'>Geometrie · {}</p>", html(&e)).unwrap(),
            Ok(z) => {
                let mut b = s.blatt.bericht(f, &f.eingabe, &z);
                let raum = p.raum(f, &f.eingabe, &z);
                raum.ergaenzen(&mut b);
                out += &raum.html();
                out += &crate::bemessung::diagramm(f, &s.blatt);
                out += &crate::bemessung::deckungsbericht(f, &s.blatt, &f.eingabe, &z);
                write!(out, "<h3>{}</h3><ul>", b.status()).unwrap();
                for zeile in b.zeilen() {
                    write!(
                        out,
                        "<li class='{}'>{}</li>",
                        if zeile.starts_with("Abweichung") {
                            "rot"
                        } else {
                            ""
                        },
                        html(&zeile)
                    )
                    .unwrap()
                }
                out += "</ul>";
            }
        }
        out += "</section>";
    }
    out += "</html>";
    schreiben(path, &out)
}
fn schreiben(path: &Path, data: &str) -> Result<(), String> {
    let mut file = fs::OpenOptions::new()
        .create_new(true)
        .write(true)
        .open(path)
        .map_err(|e| e.to_string())?;
    file.write_all(data.as_bytes())
        .and_then(|_| file.sync_all())
        .map_err(|e| e.to_string())?;
    if fs::read(path).map_err(|e| e.to_string())? != data.as_bytes() {
        return Err("Ausgabe konnte nicht verifiziert werden.".into());
    }
    Ok(())
}
