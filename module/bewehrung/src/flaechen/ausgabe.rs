use super::*;
use std::fmt::Write as _;
use std::io::Write as _;

pub fn export(path: &Path, p: &Plan, felder: &[Feld]) -> R<()> {
    p.ausgabestand()?;
    pruefe_zuordnung(felder, p)?;
    if felder.is_empty() {
        return Err("Entwurf enthält keine Platten oder Wände.".into());
    }
    let fertig = felder.iter().map(Feld::rechnen).collect::<R<Vec<_>>>()?;
    let daten = felder.iter().zip(&fertig).collect::<Vec<_>>();
    speichern(path, p, &daten)
}
pub(super) fn speichern(path: &Path, p: &Plan, daten: &[(&Feld, &Ergebnis)]) -> R<()> {
    p.ausgabestand()?;
    if let Some(pfad) = &p.pfad {
        let neu = Plan::oeffnen(pfad, &std::sync::atomic::AtomicBool::new(false))?;
        if neu.bezug != p.bezug {
            return Err("Die PLAN-Revision hat sich geändert. Bitte erneut öffnen.".into());
        }
    }
    for (f, e) in daten {
        f.bezug(p)?;
        if e.stand != f.stand() || f.bestaetigt != e.stand {
            return Err("Berechnung nicht aktuell.".into());
        }
    }
    let bytes=match path.extension().and_then(|v|v.to_str()).unwrap_or_default().to_ascii_lowercase().as_str(){
        "html"=>html(p,daten).into_bytes(),
        "csv"=>csv(daten).into_bytes(),
        "dxf"=>dxf(daten).into_bytes(),
        "json"=>serde_json::to_vec_pretty(&serde_json::json!({
            "schema":"kionov.surface-reinforcement/1","designApproved":false,"source":p.bezug,
            "units":{"start_m":"XYZ m","ende_m":"XYZ m","a":"local mm","b":"local mm","d":"mm","mm":"mm","kg":"kg","je_element":"mm²/m"},
            "layers":["-Z x","-Z y","+Z x","+Z y"],
            "fieldData":{"schema":gleichungen::feld::SCHEMA,"coordinates":"weights of the three nodes in input.netz","rule":"concurrent actions at each point, not a proof of nonlinear extrema"},
            "members":daten.iter().map(|(f,e)|serde_json::json!({"input":f,"result":e,"totals":{"massKg":e.kg(),"bars":e.anzahl(),"positions":e.positionen()}})).collect::<Vec<_>>(),
        })).map_err(|e|e.to_string())?,
        _=>return Err("Neuen Dateinamen mit .html, .csv, .dxf oder .json wählen.".into())
    };
    let mut aus = std::fs::OpenOptions::new()
        .write(true)
        .create_new(true)
        .open(path)
        .map_err(|e| format!("Kann keine neue Ausgabe anlegen. {e}"))?;
    aus.write_all(&bytes)
        .and_then(|_| aus.sync_all())
        .map_err(|e| e.to_string())?;
    drop(aus);
    if std::fs::read(path).map_err(|e| e.to_string())? != bytes {
        return Err("Gespeicherte Daten stimmen nicht überein.".into());
    }
    Ok(())
}

fn mask(s: &str) -> String {
    s.replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
        .replace('"', "&quot;")
        .replace('\'', "&#39;")
}
fn praxis(s: &str) -> String {
    let s = s.replace(['\r', '\n', '\t'], " ").replace('"', "\"\"");
    let v = if s.trim_start().starts_with(['=', '+', '-', '@']) {
        "'"
    } else {
        ""
    };
    format!("\"{v}{s}\"")
}
fn csv(daten: &[(&Feld, &Ergebnis)]) -> String {
    let mut out=String::from("\u{feff}Status;Bauteil;Land;Region;Prüfwert;Stahl;Lage;Position;Stab;Durchmesser_mm;Länge_mm;Anfang_X_m;Anfang_Y_m;Anfang_Z_m;Ende_X_m;Ende_Y_m;Ende_Z_m;Masse_kg;Offen;Überschreitungen;Form;Biegerolle_mm;Schenkel_mm;Achshöhe_mm;Verankerung_mm;Bezug;Stabachse_XYZ_m\r\n");
    for (f, e) in daten {
        for (i, s) in e.plan.staebe.iter().enumerate() {
            let kg = s.mm as f64 * s.d * s.d * std::f64::consts::PI / 4. * 1e-9 * f.dichte;
            let xyz = s
                .start_m
                .into_iter()
                .chain(s.ende_m)
                .map(|v| format!("{v:.7}").replace('.', ","))
                .collect::<Vec<_>>()
                .join(";");
            let _ = write!(
                out,
                "Entwurf;{};{};{};{};{};{};{};{};{};{};{};{};{};{};Gerade;;;;;;\r\n",
                praxis(&f.id),
                f.land,
                praxis(&f.region),
                e.stand,
                praxis(&f.stahl),
                praxis(f.lagnamen()[s.lage]),
                s.pos,
                i + 1,
                s.d.to_string().replace('.', ","),
                s.mm,
                xyz,
                format!("{kg:.6}").replace('.', ","),
                e.offen.len(),
                e.fehlerzahl()
            );
        }
        if let Some(q) = &e.randstahl {
            let n = |x: f64| format!("{x:.6}").replace('.', ",");
            let opt = |x: Option<f64>| x.map(n).unwrap_or_default();
            for (i, s) in q.staebe.iter().enumerate() {
                let achse = s
                    .punkte_m
                    .iter()
                    .map(|p| {
                        p.iter()
                            .map(|x| format!("{x:.8}").replace('.', ","))
                            .collect::<Vec<_>>()
                            .join(" ")
                    })
                    .collect::<Vec<_>>()
                    .join(" / ");
                let mut werte = vec![
                    "Entwurf".into(),
                    praxis(&f.id),
                    f.land.clone(),
                    praxis(&f.region),
                    e.stand.clone(),
                    praxis(&f.stahl),
                    "Zusatzbewehrung".into(),
                    s.pos.to_string(),
                    (e.plan.staebe.len() + i + 1).to_string(),
                    n(s.d),
                    n(s.mm),
                ];
                for p in [s.punkte_m.first(), s.punkte_m.last()]
                    .into_iter()
                    .flatten()
                {
                    werte.extend(p.iter().map(|x| format!("{x:.7}").replace('.', ",")));
                }
                werte.extend([
                    n(s.kg),
                    e.offen.len().to_string(),
                    e.fehlerzahl().to_string(),
                    praxis(&s.form),
                    opt(s.rolle_mm),
                    opt(s.schenkel_mm),
                    opt(s.achshoehe_mm),
                    n(s.lbd_mm),
                    praxis(&s.bezug),
                    praxis(&achse),
                ]);
                out.push_str(&werte.join(";"));
                out.push_str("\r\n");
            }
        }
        if let Some(q) = &e.plattenschub {
            let n = |x: f64| format!("{x:.6}").replace('.', ",");
            let opt = |x: Option<f64>| x.map(n).unwrap_or_default();
            for (i, s) in q.staebe.iter().enumerate() {
                let achse = s
                    .punkte_m
                    .iter()
                    .map(|p| {
                        p.iter()
                            .map(|x| format!("{x:.8}").replace('.', ","))
                            .collect::<Vec<_>>()
                            .join(" ")
                    })
                    .collect::<Vec<_>>()
                    .join(" / ");
                let mut werte = vec![
                    "Entwurf".into(),
                    praxis(&f.id),
                    f.land.clone(),
                    praxis(&f.region),
                    e.stand.clone(),
                    praxis(&f.stahl),
                    "Schubbügel".into(),
                    s.pos.to_string(),
                    (e.plan.staebe.len()
                        + e.randstahl.as_ref().map_or(0, |v| v.staebe.len())
                        + i
                        + 1)
                    .to_string(),
                    n(s.d),
                    n(s.mm),
                ];
                for p in [s.punkte_m.first(), s.punkte_m.last()]
                    .into_iter()
                    .flatten()
                {
                    werte.extend(p.iter().map(|x| format!("{x:.7}").replace('.', ",")));
                }
                werte.extend([
                    n(s.kg),
                    e.offen.len().to_string(),
                    e.fehlerzahl().to_string(),
                    praxis(&s.form),
                    opt(s.rolle_mm),
                    opt(s.schenkel_mm),
                    opt(s.achshoehe_mm),
                    n(s.lbd_mm),
                    praxis(&s.bezug),
                    praxis(&achse),
                ]);
                out.push_str(&werte.join(";"));
                out.push_str("\r\n");
            }
        }
    }
    out
}
fn dxf(daten: &[(&Feld, &Ergebnis)]) -> String {
    // ASCII-DXF mit Meterkoordinaten, Lagen getrennt und Endpunkten in 3D.
    let mut o=String::from("0\nSECTION\n2\nHEADER\n9\n$ACADVER\n1\nAC1015\n9\n$INSUNITS\n70\n6\n0\nENDSEC\n0\nSECTION\n2\nENTITIES\n");
    let linie = |out: &mut String, layer: &str, f: Ort, t: Ort| {
        let _ = writeln!(out, "0\nLINE\n100\nAcDbEntity\n8\n{layer}\n100\nAcDbLine");
        for (i, p) in [f, t].iter().enumerate() {
            for (j, x) in p.iter().enumerate() {
                let _ = writeln!(out, "{}\n{x:.9}", 10 + j * 10 + i);
            }
        }
    };
    for (idx, (f, e)) in daten.iter().enumerate() {
        let id =
            f.id.chars()
                .take(40)
                .map(|c| if c.is_ascii_alphanumeric() { c } else { '_' })
                .collect::<String>();
        let prefix = format!("ENTWURF_{}_{id}", idx + 1);
        for (q, ring) in f.grundriss().iter().enumerate() {
            let layer = format!("{prefix}_RAND_{q}");
            for (&a, &b) in ring.iter().zip(ring.iter().cycle().skip(1)) {
                linie(&mut o, &layer, f.global(a, 0.), f.global(b, 0.));
            }
        }
        if let Some(q) = &e.plattenschub {
            for st in &q.staebe {
                let layer = format!("{prefix}_SCHUB_P{}", st.pos);
                for p in st.punkte_m.windows(2) {
                    linie(&mut o, &layer, p[0], p[1]);
                }
            }
        }
        for st in &e.plan.staebe {
            let layer = format!(
                "{prefix}_{}_P{}",
                ["MINUS_X", "MINUS_Y", "PLUS_X", "PLUS_Y"][st.lage],
                st.pos
            );
            linie(&mut o, &layer, st.start_m, st.ende_m);
        }
        if let Some(q) = &e.randstahl {
            for st in &q.staebe {
                let layer = format!("{prefix}_ZUSATZ_P{}", st.pos);
                for p in st.punkte_m.windows(2) {
                    linie(&mut o, &layer, p[0], p[1]);
                }
            }
        }
    }
    o.push_str("0\nENDSEC\n0\nEOF\n");
    o.replace('\n', "\r\n")
}
fn figur(f: &Feld, e: &Ergebnis, lage: usize) -> String {
    let ringe = f.grundriss();
    let [lo, hi] = geometrie::grenzen(&ringe[0]);
    let w = hi[0] - lo[0];
    let h = hi[1] - lo[1];
    let k = (600. / w).min(348. / h);
    let ort = |q: Punkt| {
        [
            330. + (q[0] - (hi[0] + lo[0]) / 2.) * k,
            201. - (q[1] - (hi[1] + lo[1]) / 2.) * k,
        ]
    };
    let mut o=String::from("<svg xmlns='http://www.w3.org/2000/svg' viewBox='0 0 660 410' role='img' aria-label='Stabachsen und Öffnungen'><path fill='#eff5f5' stroke='#113348' stroke-width='1.8' fill-rule='evenodd' d='");
    for r in &ringe {
        for (i, &q) in r.iter().enumerate() {
            let [x, y] = ort(q);
            let op = if i == 0 { 'M' } else { 'L' };
            let _ = write!(o, "{op}{x:.4} {y:.4} ");
        }
        o.push('Z');
    }
    o.push_str("'/>");
    let as_vorh = e.nachweis.vorhanden[lage].unwrap_or_default();
    for tri in &f.netz {
        let v = e.nachweis.je_element.get(&tri.id).map(|q| q[lage]);
        let farbe = match v {
            None => "#f2bb51",
            Some(x) if x > as_vorh + 1e-6 => "#ee826f",
            Some(_) => continue,
        };
        let _ = write!(o, "<polygon fill='{farbe}' fill-opacity='0.66' points='");
        for q in tri.punkte {
            let [x, y] = ort(f.lokal(q));
            let _ = write!(o, "{x:.4},{y:.4} ");
        }
        let _ = write!(
            o,
            "'><title>Element {} · {}</title></polygon>",
            tri.id,
            v.map(|x| format!("{x:.2} mm²/m"))
                .unwrap_or_else(|| "offen".into())
        );
    }
    for s in e.plan.staebe.iter().filter(|s| s.lage == lage) {
        let [x, y] = ort(s.a);
        let [u, v] = ort(s.b);
        let _=write!(o,"<path d='M{x:.3} {y:.3} L{u:.3} {v:.3}' stroke='#00717a' stroke-width='1.2'><title>Pos. {} · {} mm</title></path>",s.pos,s.mm);
    }
    let _=write!(o,"<g text-anchor='middle' fill='#1b3c52' font-size='13'><text x='330' y='16'>X · {w:.1} mm</text><text x='330' y='398'>Y · {h:.1} mm · {:.2}°</text></g></svg>",f.winkel_grad);
    o
}
fn html(p: &Plan, daten: &[(&Feld, &Ergebnis)]) -> String {
    let mut out = String::from(
        r#"<!doctype html><html lang="de"><head><meta charset="utf-8"><meta name="viewport" content="width=device-width, initial-scale=1"><title>KIONOV.struct · Bewehrungsplanung · Flächenbewehrung</title>
<style>
@page{size:A3 landscape;margin:14mm}*{box-sizing:border-box}body{margin:0 auto;background:#edf2f5;color:#142a3d;font:15px/1.48 'Segoe UI',sans-serif}
article{max-width:1460px;background:white;margin:20px auto;padding:32px 42px;overflow-wrap:anywhere}
header,footer,.facts{display:flex;flex-wrap:wrap;gap:12px;align-items:center;justify-content:space-between}
header{border-bottom:2px solid #142a3d;padding-bottom:15px;font-weight:600}header b{font-size:20px}b span,.tag{color:#006e79}.warning{color:#893a10;background:#fff0d6;padding:6px 12px;border-radius:4px}
h1{font-size:30px;margin:17px 0 0;letter-spacing:-.7px}h2{font-size:21px;margin:24px 0 8px}h3{margin:13px 0 7px;font-size:17px}
p{margin:4px 0 8px}.facts{padding:9px 0 13px;border-bottom:1px solid #cad7df}
.figures{display:grid;grid-template-columns:repeat(2,minmax(0,1fr));gap:16px;margin:14px 0}
figure{margin:0;break-inside:avoid;border:1px solid #c6d6dc;padding:7px 12px}figcaption{font-weight:600}svg{display:block;width:100%;height:auto;max-height:34vh}
table{width:100%;font-size:14px;border-collapse:collapse;font-variant-numeric:tabular-nums}th,td{text-align:right;border-bottom:1px solid #d5dfe6;padding:6px}
th:first-child,td:first-child{text-align:left}th{background:#e8f2f4}thead{display:table-header-group}tr{break-inside:avoid}
.small,footer{font-size:12px;color:#425968}footer{margin-top:12px;border-top:1px solid #8da3b4;padding-top:10px}li{margin:4px 0}
@media(max-width:740px){article{padding:14px}.figures{grid-template-columns:1fr}table{font-size:11px}th,td{padding:3px}}
@media print{body{background:white;font-size:10pt}article{padding:0;margin:0;max-width:none;break-before:page}article:first-child{break-before:auto}svg{max-height:78mm}
.figures{gap:4mm}.break{break-before:page}h2,h3{break-after:avoid}*{print-color-adjust:exact}table{font-size:9pt}}
</style></head><body>"#,
    );
    for (f, e) in daten {
        let _=write!(out,"<article><header><b>KIONOV<span>.rebar</span></b><span>{} · {}</span><span class='warning'>Entwurf · keine Ausführungsfreigabe</span></header>",
            mask(&p.name),mask(&p.bezug.revision));
        let _ = write!(
            out,
            "<h1>{} · {}</h1><p>{} · {} · {} · {}</p>",
            mask(&f.id),
            if f.eingabe.wand {
                "Wandbewehrung"
            } else {
                "Plattenbewehrung"
            },
            f.land,
            mask(&f.region),
            mask(&f.grundlage),
            mask(&f.stahl)
        );
        let anzahl = if e.fehlerzahl() == 1 {
            "Überschreitung"
        } else {
            "Überschreitungen"
        };
        let _=write!(out,"<div class='facts'><b>{:.3} m² netto</b><span>Dicke {:.1} mm</span><span>{} Stäbe · {} Positionen</span><b>{:.2} kg</b><span class='warning'>{} {anzahl} · {} offen</span></div><div class='figures'>",
            e.plan.netto_m2,f.dicke_mm,e.anzahl(),e.positionen(),e.kg(),e.fehlerzahl(),e.offen.len());
        for (i, name) in f.lagnamen().iter().enumerate() {
            let v = e.plan.abstand_mm[i]
                .map(|s| format!("{s:.2} mm"))
                .unwrap_or_else(|| "eine Achse".into());
            let _ = write!(
                out,
                "<figure><figcaption>{name} · Ø {} mm · Raster {v}</figcaption>{}</figure>",
                f.eingabe.stab_mm[i],
                figur(f, e, i)
            );
        }
        let _=write!(out,"</div><p>Stabachsen in den Verlegeachsen, ohne Maßstabsbindung. Rot zeigt zu wenig Stahl, Gelb einen offenen Bedarf. Die Zeichnungen enthalten gerade Stäbe ohne zusätzliche Rand- oder Stoßbewehrung.</p><footer><span>Bearbeitet von {}</span><span>Stand {}</span></footer>",
            mask(&f.betrachter),e.stand);
        out.push_str("<h2 class='break'>Zuschnitt und Mengen</h2><table><thead><tr><th>Pos.</th><th>Lage</th><th>Ø mm</th><th>Anzahl</th><th>Einzeln mm</th><th>Gesamt m</th><th>Masse kg</th></tr></thead><tbody>");
        for t in &e.plan.positionen {
            let _=write!(out,"<tr><td>{}</td><td>{}</td><td>{:.1}</td><td>{}</td><td>{}</td><td>{:.3}</td><td>{:.3}</td></tr>",
                t.pos,f.lagnamen()[t.lage],t.d,t.anzahl,t.mm,t.mm as f64*t.anzahl as f64/1000.,t.kg);
        }
        let _=write!(out,"</tbody></table><p>Stahlmenge aus den einzelnen Achslängen bei {:.1} kg/m³. Gesamt {:.2} kg ohne Verschnitt.</p>",f.dichte,e.plan.kg);
        out.push_str("<h2>Verlegehinweise und offene Details</h2><ul>");
        for t in e.hinweise() {
            let _ = write!(out, "<li>{}</li>", mask(t));
        }
        let _=write!(out,"</ul><h2>Herkunft der Rechnung</h2><p>{}</p><p class='small'>Ursprung XYZ {:.7?} m · Basis {:.7?} · Drehung {:.2}°</p>",
            mask(&f.quelle),f.nullpunkt_m,f.achsen,f.winkel_grad);
        if let Some(h) = &f.herkunft {
            let _ = write!(
                out,
                "<p class='small'>PLAN {} · STRUCT {}<br>Berichtsprüfwert {} · {}</p>",
                mask(&h.snapshot),
                mask(&h.lauf),
                mask(&h.bericht),
                mask(&h.stoff)
            );
            for (fall, q) in &h.kombinationen {
                let _ = write!(
                    out,
                    "<p>{} = {}</p>",
                    mask(fall),
                    q.iter()
                        .map(|(k, f)| format!("{f} × {}", mask(k)))
                        .collect::<Vec<_>>()
                        .join(" + ")
                );
            }
        }
        out.push_str(&ec2::bericht(&e.nachweis));
        if let Some(q) = &e.plattenschub {
            out.push_str(&plattenschub::bericht(q));
        }
        if let Some(q) = &e.randstahl {
            out.push_str(&randstahl::bericht(q));
        }
        if let Some(q) = &e.deckung {
            out.push_str(&crate::deckung::bericht(q));
        }
        if let Some(q) = &e.durchstanzen {
            out.push_str(&crate::durchstanzen::bericht(q));
        }
        if let Some(q) = &e.verformung {
            out.push_str(&crate::plattenverformung::bericht(q));
        }
        if let Some(q) = &e.wandabgleich {
            out.push_str(&crate::wandabgleich::bericht(q));
        }
        if let Some(q) = &e.wandanschluss {
            out.push_str(&crate::wandanschluss::bericht(q));
        }
        out.push_str("</article>");
    }
    out.push_str("</body></html>");
    out
}
