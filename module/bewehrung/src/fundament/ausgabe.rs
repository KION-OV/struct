use super::*;
use std::fmt::Write as _;
use std::io::Write as _;

pub fn ausgeben(path: &Path, p: &Plan, v: &Eingabe) -> R<()> {
    p.ausgabestand()?;
    let sig = v.starten(p)?;
    let erg = v.rechnen(&sig)?;
    speichern(path, p, v, &erg)
}
pub(super) fn speichern(path: &Path, p: &Plan, v: &Eingabe, erg: &[Ergebnis]) -> R<()> {
    p.ausgabestand()?;
    if let Some(q) = &p.pfad {
        let neu = Plan::oeffnen(q, &std::sync::atomic::AtomicBool::new(false))?;
        pruefe(
            neu.bezug == p.bezug && neu.modell == p.modell,
            "Die geöffnete PLAN-Revision wurde zwischenzeitlich geändert.",
        )?;
    }
    let sig = v.starten(p)?;
    pruefe(
        erg.len() == sig.len()
            && erg
                .iter()
                .zip(&sig)
                .zip(&v.fundamente)
                .all(|((e, s), f)| e.stand == *s && f.stand == *s && beleg(&f.pruefer)),
        "Fundamentangaben prüfen, aktuellen Stand bestätigen und neu berechnen.",
    )?;
    let bytes=match path.extension().and_then(|x|x.to_str()).unwrap_or_default().to_ascii_lowercase().as_str(){
        "json"=>serde_json::to_vec_pretty(&serde_json::json!({
            "schema":VERSION,"designApproved":false,"source":&p.bezug,"inputHash":hash(v),"input":v,
            "units":{"lokal_mm":"x y z [mm]", "modell_m":"X Y Z [m]","gewichte_kn":"Beton Erdüberdeckung Auftrieb [kN]",
                "as":"mm²/m","stahl":"mm","masse":"kg","lasten":"Fx Fy Fz [kN] Mx My Mz [kNm] at base before footing, soil and water, +z up"},
            "foundations":v.fundamente.iter().zip(erg).map(|(f,e)|serde_json::json!({
                "id":f.id,"result":e,"bars":e.bewehrung.staebe.len(),"kg":e.bewehrung.masse_kg
            })).collect::<Vec<_>>(),
        })).map_err(|e|e.to_string())?,
        "html"=>html(p,v,erg).into_bytes(),
        _=>return Err("Ziel mit .html oder .json wählen.".into()),
    };
    let mut datei = std::fs::OpenOptions::new()
        .create_new(true)
        .write(true)
        .open(path)
        .map_err(|e| format!("Neue Ausgabedatei anlegen. {e}"))?;
    datei
        .write_all(&bytes)
        .and_then(|_| datei.sync_all())
        .map_err(|e| e.to_string())?;
    drop(datei);
    pruefe(
        std::fs::read(path).map_err(|e| e.to_string())? == bytes,
        "Datei weicht von den berechneten Daten ab.",
    )
}
fn esc(t: &str) -> String {
    t.replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
        .replace('"', "&quot;")
        .replace('\'', "&#39;")
}
fn werte(x: &[f64]) -> String {
    x.iter().copied().map(z).collect::<Vec<_>>().join(" / ")
}
fn titel(h: &mut String, k: &str) {
    let _ = write!(h, "<h3>{}</h3>", esc(k));
}
fn kopf(h: &mut String, spalten: &str) {
    h.push_str("<table><thead><tr>");
    for s in spalten.split('|') {
        let _ = write!(h, "<th>{}</th>", esc(s));
    }
    h.push_str("</tr></thead><tbody>");
}
fn zeile(h: &mut String, spalten: &[String]) {
    h.push_str("<tr>");
    for s in spalten {
        let _ = write!(h, "<td>{}</td>", esc(s));
    }
    h.push_str("</tr>");
}
fn ende(h: &mut String) {
    h.push_str("</tbody></table>");
}
fn svg_linie(h: &mut String, p: P, q: P, breite: f64, farbe: &str) {
    let _=write!(h,"<path d='M{:.3} {:.3} L{:.3} {:.3}' fill='none' stroke='{farbe}' stroke-width='{breite:.3}'/>",p[0],p[1],q[0],q[1]);
}
fn draufsicht(f: &Fundament, e: &Ergebnis, oben: bool) -> String {
    let sk = (335. / f.b[0]).min(270. / f.b[1]);
    let (b, h) = (sk * f.b[0], sk * f.b[1]);
    let [cx, cy] = f.c.map(|x| x * sk);
    let links = 200. - b / 2.;
    let top = 176. - h / 2.;
    let pt = |p: Ort| [200. + sk * p[0], 176. - sk * p[1]];
    let mut a=format!("<svg viewBox='0 0 400 354' role='img' aria-label='Bewehrung {}'><text x='200' y='16' class='title'>{} · Stabpositionen {} und {}</text><rect x='{links}' y='{top}' width='{b}' height='{h}' fill='#f1f5f8' stroke='#163448'/>",
        if oben{"oben"}else{"unten"},if oben{"Obere Lage"}else{"Untere Lage"},if oben{3}else{1},if oben{4}else{2});
    for s in &e.bewehrung.staebe {
        if s.pos > 4 || ((s.pos > 2) != oben) {
            continue;
        }
        let breite = (f.lagen[s.pos - 1].phi * sk).clamp(0.35, 3.8);
        svg_linie(
            &mut a,
            pt(s.lokal_mm[0]),
            pt(s.lokal_mm[1]),
            breite,
            if s.pos % 2 == 1 { "#00788c" } else { "#243b61" },
        );
    }
    let x = 200. + sk * f.mitte[0] - cx / 2.;
    let y = 176. - sk * f.mitte[1] - cy / 2.;
    let _=write!(a,"<rect x='{x}' y='{y}' width='{cx}' height='{cy}' fill='#ffffff' fill-opacity='.78' stroke='#071b2c'/>");
    if !oben {
        if let Some(k) = e
            .faelle
            .iter()
            .filter_map(|l| l.stanzen.as_ref())
            .max_by(|a, b| a.kritisch.eta.total_cmp(&b.kritisch.eta))
        {
            let rad = sk * k.kritisch.a_mm;
            let _=write!(a,"<rect x='{}' y='{}' width='{}' height='{}' rx='{rad}' fill='none' stroke='#a73f16' stroke-width='1.8' stroke-dasharray='4 3'/>",x-rad,y-rad,cx+2.*rad,cy+2.*rad);
        }
    }
    for k in &e.bewehrung.ringe {
        for paar in k.schenkel.chunks_exact(2) {
            let punkte = paar
                .iter()
                .map(|p| pt([p[0], p[1], 0.]))
                .collect::<Vec<_>>();
            svg_linie(&mut a, punkte[0], punkte[1], 1.5, "#ad3c15");
            for [x, y] in punkte {
                let _ = write!(a, "<circle cx='{x}' cy='{y}' r='1.8' fill='#ad3c15'/>");
            }
        }
    }
    let _=write!(a,"<path d='M{links} 319 v8 m0 -4 h{b} m0 -4 v8 M21 {top} h8 m-4 0 v{h} m-4 0 h8' stroke='#425869' fill='none'/><text x='200' y='342'>x · {} mm</text><text transform='translate(14 176) rotate(-90)'>y · {} mm</text></svg>",z(f.b[0]),z(f.b[1]));
    a
}

fn aufriss(f: &Fundament, e: &Ergebnis) -> String {
    let sk = (705. / f.b[0]).min(125. / f.h);
    let links = 400. - sk * f.b[0] / 2.;
    let st = 400. + sk * (f.mitte[0] - f.c[0] / 2.);
    let oben = 188. - sk * f.h;
    let mut a=format!("<svg viewBox='0 0 800 218' role='img' aria-label='Schnitt längs x'><text x='400' y='16' class='title'>Schnitt x · Stützenachse</text><path d='M{links} {oben} H{st} V31 h{} V{oben} H{} V188 H{links} Z' fill='#edf4f6' stroke='#163448'/>",f.c[0]*sk,800.-links);
    for (i, l) in e.bewehrung.lagen.iter().enumerate() {
        let y = 188. - sk * l.achse_mm;
        if i % 2 == 0 {
            svg_linie(
                &mut a,
                [400. + sk * l.start, y],
                [400. + sk * l.ende, y],
                (sk * l.phi).max(0.5),
                "#00788c",
            );
        } else {
            for &x in &l.quer_mm {
                let _ = write!(
                    a,
                    "<circle cx='{}' cy='{y}' r='{}' fill='#162c48'/>",
                    400. + sk * x,
                    (sk * l.phi / 2.).max(0.4)
                );
            }
        }
    }
    let _=write!(a,"<text x='400' y='208'>Höhe {} mm · mittlere Nutzhöhe {} mm · Deckung unten / oben {} / {} mm</text></svg>",z(f.h),z(e.bewehrung.d),z(f.deck[0]),z(f.deck[1]));
    a
}
fn spannungen(s: &kontakt::Sohle, key: usize) -> String {
    let k = (260. / s.b_m[0]).min(165. / s.b_m[1]);
    let pt = |p: P| [160. + k * p[0], 110. - k * p[1]];
    let (b, h) = (k * s.b_m[0], k * s.b_m[1]);
    let xy = s
        .polygon_m
        .iter()
        .map(|&p| {
            let [x, y] = pt(p);
            format!("{x:.4},{y:.4}")
        })
        .collect::<Vec<_>>()
        .join(" ");
    let klein = s.ecken_kpa.into_iter().fold(f64::INFINITY, f64::min);
    let gross = s.ecken_kpa.into_iter().fold(0., f64::max);
    let [_, gx, gy] = s.ebene_kpa;
    let dx = gx * gx + gy * gy;
    let [xm, ym] = pt(s.e_m);
    let mut a = String::from(
        "<svg viewBox='0 0 320 234' role='img' aria-label='Druckpolygon und Resultierende'>",
    );
    let farbe = if gross - klein > 1e-8 && dx > 0. {
        let anfang = pt([
            gx * (klein - s.ebene_kpa[0]) / dx,
            gy * (klein - s.ebene_kpa[0]) / dx,
        ]);
        let ende = pt([
            gx * (gross - s.ebene_kpa[0]) / dx,
            gy * (gross - s.ebene_kpa[0]) / dx,
        ]);
        let _=write!(a,"<defs><linearGradient id='g{key}' gradientUnits='userSpaceOnUse' x1='{}' y1='{}' x2='{}' y2='{}'><stop offset='0' stop-color='#daf5f5'/><stop offset='1' stop-color='#00788c'/></linearGradient></defs>",anfang[0],anfang[1],ende[0],ende[1]);
        format!("url(#g{key})")
    } else {
        "#68bcc5".into()
    };
    let _=write!(a,"<rect x='{}' y='{}' width='{b}' height='{h}' fill='#eee' stroke='#163448'/><polygon points='{xy}' fill='{farbe}' stroke='#163448'/><circle cx='{xm}' cy='{ym}' r='4' fill='#ad3c15' stroke='#fff'/><text x='160' y='16'>Bruttodruck · {} bis {} kPa</text><text x='160' y='214'>Druckkontakt {} % · Punkt = Resultierende</text></svg>",160.-b/2.,110.-h/2.,z(klein),z(gross),z(100.*s.flaeche_m2/s.b_m[0]/s.b_m[1]));
    a
}
fn stahlliste(h: &mut String, f: &Fundament, e: &Ergebnis) {
    titel(h, "Verlegung und Zuschnitt");
    let _=write!(h,"<div class='paar'>{}{}</div>{}<p>Türkis zeigt x, Dunkelblau y. Die gestrichelte Kontur markiert den maßgebenden Rundschnitt. Punktepaare zeigen die Bügel. Lokale Achsen x und y in Fundamentebene.</p>",draufsicht(f,e,false),draufsicht(f,e,true),aufriss(f,e));
    kopf(
        h,
        "Pos.|Lage|Ø mm|Anzahl|Einzeln mm|Gesamt m|kg|Bügel b / h / Dorn / Haken mm",
    );
    for q in &e.bewehrung.positionen {
        let form = if let (Some(b), Some(h), Some(d), Some(a)) =
            (q.breite_mm, q.hoehe_mm, q.dorn_mm, q.haken_mm)
        {
            werte(&[b, h, d, a])
        } else {
            "Gerade".into()
        };
        zeile(
            h,
            &[
                q.pos.to_string(),
                q.text.clone(),
                z(q.phi),
                q.anzahl.to_string(),
                z(q.einzeln_mm),
                z(q.einzeln_mm * q.anzahl as f64 / 1000.),
                z(q.kg),
                form,
            ],
        );
    }
    ende(h);
    let _=write!(h,"<p><b>{} Stäbe · {} m · {} kg</b> bei {} kg/m³. Zuschnitt nach Mittellinie. Bügel mit drei Viertelbögen, zwei 135°-Haken und geradem Auslauf. Schließung und Toleranzen gesondert prüfen.</p>",e.bewehrung.staebe.len(),z(e.bewehrung.laenge_m),z(e.bewehrung.masse_kg),z(f.dichte));
    kopf(h,"Lage|Ø mm|Soll / Ist mm|Unterkante bis Achse mm|d mm|As,min vorhanden mm²/m|Bedarf max. mm²/m");
    for (i, l) in e.bewehrung.lagen.iter().enumerate() {
        let bedarf = e
            .faelle
            .iter()
            .filter(|x| x.art == "ULS_STR")
            .flat_map(|x| &x.schnitte)
            .flat_map(|s| &s.lagen)
            .filter(|q| q.lage == LAGEN[i])
            .map(|q| q.as_erf)
            .fold(0., f64::max);
        zeile(
            h,
            &[
                LAGEN[i].into(),
                z(l.phi),
                werte(&[f.lagen[i].teilung, l.teilung]),
                z(l.achse_mm),
                z(l.d),
                z(l.as_mm2_m),
                z(bedarf),
            ],
        );
    }
    ende(h);
}

fn details(h: &mut String, l: &Last, q: &Fall, key: usize) {
    let s = &q.kontakt;
    let _=write!(h,"<details open class='fall'><summary>{} · {}</summary><div class='druck'>{}<div><p>{} · {}</p><p>Lokale Sohlenkräfte des Überbaus Fx / Fy / Fz in kN und Mx / My / Mz in kNm<br>{}</p><p>Beton / Erde / Auftrieb {} kN · Faktoren {}<br>Zusatzkraft {} kN · N {} kN · eₓ / eᵧ {} m</p><p>p = max(0, {} + {} x + {} y) kPa · gleichmäßiger Abzug {} kPa<br>Ecken −− / +− / ++ / −+ {} kPa<br>{} Iterationen · relativer Rest {:.2e}</p></div></div>",
        esc(&q.name),esc(&q.art),spannungen(s,key),esc(&q.kombination),esc(&l.beleg),werte(&l.aktion),werte(&s.gewichte_kn),werte(&s.faktoren),z(s.zusatz_kn),z(s.n_kn),werte(&s.e_m),z(s.ebene_kpa[0]),z(s.ebene_kpa[1]),z(s.ebene_kpa[2]),z(s.g_kpa),werte(&s.ecken_kpa),s.iterationen,s.rest);
    kopf(
        h,
        "Kante|Streifen|b / Arm m|M kNm|V / V(d) kN|m unten / oben kNm/m|vEd / vRd kN/m|ηV",
    );
    for w in &q.schnitte {
        zeile(
            h,
            &[
                w.rand.clone(),
                w.streifen.clone(),
                werte(&[w.breite_m, w.arm_m]),
                z(w.m_anschnitt_knm),
                werte(&[w.v_anschnitt_kn, w.v_d_kn]),
                werte(&[w.m_unten_knm_m, w.m_oben_knm_m]),
                werte(&[w.v_max_kn_m, w.vrd_kn_m]),
                if q.art == "ULS_STR" {
                    z(w.eta_v)
                } else {
                    "–".into()
                },
            ],
        );
    }
    ende(h);
    if let Some(b) = &q.stanzen {
        let k = &b.kritisch;
        let _=write!(h,"<h4>Durchstanzen · 6.4.4 und 6.4.5</h4><p>λ {} · d {} mm · ρx / ρy {} · ρl {}. Kritischer Abstand {} mm · Umfang {} mm · Innenfläche {} m².</p><p>Nettoreaktion {} kN · abziehbar {} kN · VEd,red {} kN · Mx / My {} kNm · Wx / Wy {} mm² · β {} · erhöht {} kN.</p><p>vEd {} MPa · vRd,c {} MPa · η {} · vRd,max im Rundschnitt {} MPa · Vergleich am Stützenrand {} MPa. Asw,1+2 erforderlich {} mm².</p>",
            z(b.lambda),z(b.d_mm),werte(&b.rho_xy),z(b.rho),z(k.a_mm),z(k.u_mm),z(k.flaeche_m2),z(k.boden_kn),z(k.entlastung_kn),z(k.v_red_kn),werte(&k.momente_knm),werte(&k.w_mm2),z(k.beta),z(k.gewichtet_kn),z(k.ved_mpa),z(k.vrd_mpa),z(k.eta),b.vrd_max_mpa.map(z).unwrap_or_else(||"–".into()),z(b.rand_mpa),z(b.asw_12_mm2));
        if let Some(m) = b.mindestmoment_knm_m {
            let _ = write!(
                h,
                "<p>Zusatzvergleich Innenstütze mit 0,125 V = {} kNm/m.</p>",
                z(m)
            );
        }
        if let Some(a) = b.aussen_mm {
            let _ = write!(
                h,
                "<p>Äußerer Umfang {} mm · Abstand {} mm · vRd,c außen {} MPa.</p>",
                z(b.uout_mm.unwrap_or_default()),
                z(a),
                z(b.vrd_aussen_mpa)
            );
            kopf(
                h,
                "Reihe|a mm|sr / st mm|V kN|Asw,min mm²|Asw,erf mm²|Asw mm²|η",
            );
            for r in &b.reihen {
                zeile(
                    h,
                    &[
                        r.reihe.to_string(),
                        z(r.a_mm),
                        werte(&[r.sr_mm, r.st_mm]),
                        z(r.v_kn),
                        z(r.asw_min),
                        z(r.asw_erf),
                        z(r.asw_vorh),
                        z(r.eta),
                    ],
                );
            }
            ende(h);
        }
        for m in &b.hinweise {
            let _ = write!(h, "<p>{}</p>", esc(m));
        }
        kopf(h,"Kante|Streifen|Lage|mEd / mRd kNm/m|As Biegung / Minimum / Zwang mm²/m|As erforderl. / vorhanden|η");
        for w in &q.schnitte {
            for a in &w.lagen {
                zeile(
                    h,
                    &[
                        w.rand.clone(),
                        w.streifen.clone(),
                        a.lage.clone(),
                        werte(&[a.moment_knm_m, a.widerstand_knm_m]),
                        werte(&[a.as_biegung, a.as_min, a.as_zwang]),
                        werte(&[a.as_erf, a.as_vorh]),
                        z(a.eta),
                    ],
                );
            }
        }
        ende(h);
        titel(h, "Verankerung gerader Stäbe · 9.8.2.2 und 8.4");
        kopf(h,"Kante|Streifen|Lage|x mm|R kN/m|ze / zi mm|Fs kN/m|σsd / fbd MPa|lb,rqd / min mm|lb / frei mm|η");
        for w in &q.schnitte {
            for a in &w.lagen {
                if let Some(b) = &a.anker {
                    zeile(
                        h,
                        &[
                            w.rand.clone(),
                            w.streifen.clone(),
                            a.lage.clone(),
                            z(b.x_mm),
                            z(b.reaktion_kn_m),
                            werte(&[b.ze_mm, b.zi_mm]),
                            z(b.fs_kn_m),
                            werte(&[b.sigma_mpa, b.fbd_mpa]),
                            werte(&[b.lb_rqd_mm, b.lb_min_mm]),
                            werte(&[b.lb_mm, b.frei_mm]),
                            z(b.eta),
                        ],
                    );
                }
            }
        }
        ende(h);
    } else {
        titel(h, "Gebrauchstauglichkeit · gerissener Querschnitt");
        kopf(
            h,
            "Kante|Streifen|Lage|x mm|σs / σc MPa|ρeff|sr,max mm|wk mm",
        );
        for w in &q.schnitte {
            for a in &w.lagen {
                if let Some(g) = &a.gzg {
                    zeile(
                        h,
                        &[
                            w.rand.clone(),
                            w.streifen.clone(),
                            a.lage.clone(),
                            z(g.x_mm),
                            werte(&[g.sigma_s, g.sigma_c]),
                            z(g.rho_eff),
                            z(g.sr_mm),
                            z(g.wk_mm),
                        ],
                    );
                }
            }
        }
        ende(h);
    }
    h.push_str("</details>");
}
fn html(p: &Plan, v: &Eingabe, erg: &[Ergebnis]) -> String {
    let mut h = String::from(
        r#"<!doctype html><html lang="de"><head><meta charset="utf-8"><meta name="viewport" content="width=device-width,initial-scale=1"><title>KIONOV.struct · Bewehrungsplanung · Fundamentplan</title>
<style>
*{box-sizing:border-box}body{font:15px/1.45 'Segoe UI',sans-serif;color:#102334;background:#eef3f6;margin:0}main{max-width:1180px;padding:3%;margin:auto;background:white}header{border-top:5px solid #00788c;padding-top:18px}h1{font-size:30px;margin:6px 0}h2{border-top:2px solid #00788c;padding-top:12px}h3,h4,summary{color:#00657a;margin:22px 0 7px}summary{cursor:pointer;font-size:18px;font-weight:650}p,li{overflow-wrap:anywhere}p{margin:8px 0}small,a{color:#126275}small{font-weight:600;letter-spacing:.5px}.warn,.rot{padding:9px 14px;border-left:3px solid #ad6a1e;background:#fff8ea}.rot{border-color:#b62815;background:#fff1ef}.paar,.druck{display:grid;grid-template-columns:1fr 1fr;align-items:center;gap:12px}.druck{grid-template-columns:32% auto}svg{width:100%;display:block;break-inside:avoid}svg text{font:10.5px 'Segoe UI',sans-serif;fill:#162b43;text-anchor:middle}.title{font-weight:bold;font-size:13px}table{border-collapse:collapse;font:12px/1.36 'Segoe UI',sans-serif;width:100%;font-variant-numeric:tabular-nums;margin:12px 0 20px}th,td{text-align:right;border-bottom:1px solid #dae2e7;padding:6px}th{background:#e4f3f5}tr:nth-child(even){background:#f6f9fa}th:first-child,td:first-child{text-align:left}tr{break-inside:avoid}article{overflow-x:auto}summary,h2,h3,h4{break-after:avoid}.fall{border-top:1px solid #cad6db;margin-top:24px}
@media(max-width:680px){.paar,.druck{display:block}main{padding:12px}table{font-size:11px}}
@media print{@page{size:A4 landscape;margin:12mm}main{padding:0}article{overflow:visible}body{font-size:10pt;background:white}table{font-size:8pt}td,th{padding:3px}.fall,article+article{break-before:page}svg{max-height:92mm}}
</style></head><body><main><header><small>KIONOV.struct · Bewehrungsplanung · EC2 · GENERATION 1</small><h1>Einzelfundamente</h1>"#,
    );
    let _=write!(h,"<p>{} · PLAN {} · Revision {} · {}</p><p class='warn'>Rechen- und Verlegeunterlage zur Fachprüfung. Keine Ausführungsfreigabe. Baugrund, Gleichgewicht, Setzungen und Gleiten nach EC7 sind getrennt nachzuweisen.</p></header>",esc(&p.name),esc(&p.bezug.projekt_id),esc(&p.bezug.revision),esc(&p.bezug.digest));
    let mut key = 0;
    for (f, e) in v.fundamente.iter().zip(erg) {
        let _ = write!(
            h,
            "<article><h2>{} · {} · {}</h2><p>{} · {} Abweichungen · {} offen</p>",
            esc(&f.id),
            esc(&f.land),
            esc(&f.region),
            esc(&f.norm),
            e.fehler.len(),
            e.offen.len()
        );
        for x in &e.fehler {
            let _ = write!(h, "<p class='rot'><b>Abweichung</b> · {}</p>", esc(x));
        }
        for x in &e.offen {
            let _ = write!(h, "<p class='warn'><b>Offen</b> · {}</p>", esc(x));
        }
        if let Some(q) = &f.herkunft {
            let _ = write!(
                h,
                "<p>STRUCT · {} · Modell {} · Lauf {} · Bericht {} · Momentaufnahme {}</p>",
                esc(&q.regel),
                esc(&q.modell),
                esc(&q.lauf),
                esc(&q.bericht),
                esc(&q.snapshot)
            );
        }
        let _=write!(h,"<p>Fundament x / y {} mm · h {} mm · Stütze {} mm · Versatz {} mm. Sohlenmitte {} m · Winkel {}°.</p><p>Gründungstiefe {} mm · Wichten Beton / Boden / gesättigt / Wasser {} kN/m³. Deckung unten / oben / −x / +x / −y / +y {} mm.</p><p>fck {} MPa · fyk {} MPa · dg {} mm · wlim {} mm · Kriechen {}. Prüfvermerk {} · {}</p>",
        werte(&f.b),z(f.h),werte(&f.c),werte(&f.mitte),werte(&f.ort),z(f.winkel),z(f.tiefe),werte(&[f.beton,f.erde,f.satt,f.wasser]),werte(&f.deck),z(f.fck),z(f.fyk),z(f.dg),z(f.wlim),z(f.kriechen),esc(&f.pruefer),esc(&e.stand));
        for (titel, m) in [
            ("Geltung", &f.normbeleg),
            ("Tragmodell", &f.verfahren),
            ("Baugrund", &f.boden),
            ("Horizontalkräfte", &f.horizontal),
            ("Verankerung", &f.beleg_verankerung),
            ("Risse und Zwang", &f.risse),
            ("Bügeldetail", &f.buegelnachweis),
            ("Nationaler Anhang", &e.regeln.beleg),
        ] {
            if !m.trim().is_empty() {
                let _ = write!(h, "<p><b>{titel}</b> · {}</p>", esc(m));
            }
        }
        stahlliste(&mut h, f, e);
        let n = &e.regeln;
        titel(&mut h, "Rechenansatz und Kennwerte");
        let _=write!(h,"<p>γC / γS / αcc / αct,Verbund {} · CRd,c Querkraft / Durchstanzen {} · vmin-Faktoren {} · βmin {} · kx / ky {} · ρ-Grenze {}.</p><p>Nettoreaktion aus druckfreier Fuge und gleichmäßiger Last. Biegung am Stützenrand und an inneren Extremstellen. Schub konservativ mit größter Querkraft ohne Reduktion. Fs = R ze / (0,9d) bei x = min(h/2, Auskragung), e = 0,15b. Verbund nach 8.4 ohne günstige Form- und Deckungsfaktoren.</p><p>Geschlossene Rundschnitte bis 2d oder zum nächsten Rand. vRd,c = max(C k ∛(100 ρ fck), vmin) · 2d/a. Druckstrebengrenze {} × vRd,c, Randgrenze {} MPa, jeweils soweit größer als null. Erhöhte Restkraft aus beiden Momentenrichtungen. Kriechen bei quasi-ständiger Belastung. Rissbreite im gerissenen Streifen nach 7.3.4.</p>",
        werte(&[n.gamma_c,n.gamma_s,n.acc,n.act_b]),werte(&[n.c_schub,n.c_stanz]),werte(&[n.v600,n.v800]),z(n.beta_min),werte(&n.k_stanz),z(n.rho_max),z(n.vmax),z(n.vmax_rand));
        if let Some(q) = &e.deckung {
            h.push_str(&deckung::bericht(q))
        }
        titel(&mut h, "Bemessungskombinationen");
        kopf(
            &mut h,
            "Name|Art|N kN|Kontakt %|qmax kPa|η Biegung|η Schub|η Stanzen ohne Bügel|wk,max mm",
        );
        for q in &e.faelle {
            let s = &q.kontakt;
            let u = q.stanzen.is_some();
            let lagen = || q.schnitte.iter().flat_map(|x| &x.lagen);
            zeile(
                &mut h,
                &[
                    q.name.clone(),
                    q.art.clone(),
                    z(s.n_kn),
                    z(100. * s.flaeche_m2 / s.b_m[0] / s.b_m[1]),
                    z(s.ecken_kpa.into_iter().fold(0., f64::max)),
                    if u {
                        z(lagen().map(|a| a.eta).fold(0., f64::max))
                    } else {
                        "–".into()
                    },
                    if u {
                        z(q.schnitte.iter().map(|a| a.eta_v).fold(0., f64::max))
                    } else {
                        "–".into()
                    },
                    q.stanzen
                        .as_ref()
                        .map_or_else(|| "–".into(), |a| z(a.kritisch.eta)),
                    if !u {
                        z(lagen()
                            .filter_map(|a| a.gzg.as_ref().map(|x| x.wk_mm))
                            .fold(0., f64::max))
                    } else {
                        "–".into()
                    },
                ],
            );
        }
        ende(&mut h);
        for (l, q) in f.lasten.iter().zip(&e.faelle) {
            key += 1;
            details(&mut h, l, q, key);
        }
        h.push_str("</article>");
    }
    titel(&mut h, "Normgrundlagen");
    for &(name, url) in QUELLEN {
        let _ = write!(h, "<p><a href='{}'>{}</a></p>", esc(url), esc(name));
    }
    h.push_str("</main></body></html>");
    h
}
