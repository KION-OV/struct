use super::*;
use std::fmt::Write as _;
use std::io::Write as _;
fn esc(s: &str) -> String {
    s.replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
        .replace('"', "&quot;")
        .replace('\'', "&#39;")
}
fn liste(a: &[f64]) -> String {
    a.iter().copied().map(z).collect::<Vec<_>>().join(" / ")
}
fn ja(b: bool) -> String {
    if b { "ja" } else { "nein" }.into()
}
fn row<const N: usize>(t: &mut String, f: [String; N]) {
    t.push_str("<tr>");
    for s in f {
        let _ = write!(t, "<td>{}</td>", esc(&s));
    }
    t.push_str("</tr>");
}
fn start(t: &mut String, s: &str) {
    t.push_str("<div class='tabelle'><table><thead><tr>");
    for q in s.split('|') {
        let _ = write!(t, "<th>{}</th>", esc(q));
    }
    t.push_str("</tr></thead><tbody>");
}
fn ende(t: &mut String) {
    t.push_str("</tbody></table></div>");
}
pub(super) fn projektion(p: Ort, a: f64, z0: f64, k: f64, oben: bool) -> Punkt {
    [
        40. + (p[1] - a) * k,
        40. + (if oben { z0 - p[2] } else { p[2] - z0 }) * k,
    ]
}
fn schnitt(t: &mut String, e: &Ergebnis, v: &Eingabe) {
    let b = &e.basis;
    let ymin = b.rand.min(-b.wand_mm * 0.5);
    let ymax = e
        .eisen
        .iter()
        .flat_map(|s| &s.lokal_mm)
        .map(|p| p[1])
        .fold(500., f64::max)
        + 50.;
    let h = v.winkel.wand_mm + 55.;
    let k = (830. / (ymax - ymin)).min(490. / (h + b.platte_mm));
    let z0 = if b.unten { h } else { -b.platte_mm };
    let p = |y: f64, z: f64| projektion([0., y, z], ymin, z0, k, b.unten);
    t.push_str(
        "<svg viewBox='0 0 920 610' role='img' aria-label='Schnitt durch die Anschlussstäbe'>",
    );
    for (a, c, d, f) in [
        (b.rand, ymax, -b.platte_mm, 0.),
        (-b.wand_mm / 2., b.wand_mm / 2., 0., h),
    ] {
        let [x, y] = p(a, d);
        let [u, w] = p(c, f);
        let _ = write!(
            t,
            "<rect x='{x}' y='{}' width='{}' height='{}' fill='#edf2f4' stroke='#859aa9'/>",
            y.min(w),
            u - x,
            (w - y).abs()
        );
    }
    let mut einmal = BTreeSet::new();
    for s in &e.eisen {
        if s.form != "Randstab" && !einmal.insert(s.pos) {
            continue;
        }
        let farbe = match s.form.as_str() {
            "Winkelstab" => "#006865",
            "Steckbügel" => "#bd531a",
            _ => "#355797",
        };
        if s.form == "Randstab" {
            let q = s.lokal_mm[0];
            let [x, y] = p(q[1], q[2]);
            let _ = write!(
                t,
                "<circle cx='{x}' cy='{y}' r='{}' fill='{farbe}'/>",
                s.d * k * 0.5
            );
            continue;
        }
        let _ = write!(
            t,
            "<polyline fill='none' stroke='{farbe}' stroke-width='{}' points='",
            s.d * k
        );
        for q in &s.lokal_mm {
            let [x, y] = p(q[1], q[2]);
            let _ = write!(t, "{x},{y} ");
        }
        t.push_str("'/>");
    }
    let [x, y] = p(b.von_y, 0.);
    let [u, _] = p(b.bis_y, 0.);
    let _=write!(t,"<path d='M{x} {y}H{u}' stroke='#172937' stroke-dasharray='3 3' stroke-width='2'/><text x='40' y='577' fill='#006865'>Winkelstäbe</text><text x='206' y='577' fill='#bd531a'>Steckbügel</text><text x='365' y='577' fill='#355797'>Randstäbe</text><text x='544' y='577'>Fuge {} mm</text></svg>",z(b.breite()));
}
pub(super) fn html(p: &Plan, v: &[Eingabe], projekt: &Projekt) -> String {
    let mut t=String::from("<!doctype html><html lang='de'><head><meta charset='utf-8'><title>Plattenanschlüsse · KIONOV.struct · Bewehrungsplanung</title><style>body{font:15px/1.5 system-ui;color:#172937;max-width:1280px;margin:2.5rem auto;padding:0 2rem}h1,h2,h3{line-height:1.15}h1{font-size:2.1rem}h2{border-top:3px solid #006865;padding-top:1rem}header,summary{font-weight:bold;color:#006865}header{letter-spacing:.08em}p,li{overflow-wrap:anywhere}ul{padding-left:1rem}.fehler{color:#982816}.tabelle{overflow:auto}table{width:100%;border-collapse:collapse;font-size:.84rem;margin:12px 0}td,th{border-bottom:1px solid #d5dfe6;padding:.5rem;text-align:right}td:first-child,th:first-child{text-align:left}th{background:#edf4f4}summary{cursor:pointer}details{margin:.65rem 0}svg{max-width:830px;width:100%;font-family:system-ui}svg text{font-size:16px}@media print{body{margin:0;padding:0}.tabelle{overflow:visible}table{font-size:7.5pt}th,td{padding:2pt}tr,svg{break-inside:avoid}details>*{display:block}}</style></head><body><header>KIONOV.struct · Bewehrungsplanung · EC2 · Entwurf</header><h1>Plattenanschlüsse</h1>");
    let _=write!(t,"<p>{} · Revision {} · {} Anschlüsse · {} kg Grund- und Randstahl der einbezogenen Flächen · {} kg zusätzliche Anschlussbewehrung.</p><p><strong>Keine Fertigungsfreigabe.</strong> {} nicht einbezogene Flächen. {} Konflikte zwischen vorhandenen Positionen.</p>",esc(&p.name),esc(&p.bezug.revision),v.len(),z(projekt.bestand_kg),z(projekt.zulage_kg),projekt.unbearbeitet.len(),projekt.fehlstellen.len());
    for x in &projekt.fehlstellen {
        let _ = write!(t, "<p class='fehler'>{}</p>", esc(x));
    }
    if !projekt.unbearbeitet.is_empty() {
        let _ = write!(
            t,
            "<details><summary>Unbestätigte oder abweichende Flächen</summary><p>{}</p></details>",
            esc(&projekt.unbearbeitet.join(" · "))
        );
    }
    for (q, e) in v.iter().zip(&projekt.ergebnisse) {
        let b = &e.basis;
        let r = &e.regeln;
        let _=write!(t,"<h2>{}</h2><p>{} · {} · {} an {}<br>{} · {}<br>STRUCT {}<br>PLAN {}<br>Bestätigter Eingabestand {}</p><p>Abschnitt {} bis {} mm ab Wandende · Platte {} mm · Wand {} mm · Fugenbreite {} mm · {} Stäbe · {} kg · {} Überschreitungen · {} offen.</p>",esc(&e.name),esc(&e.land),esc(&e.region),esc(&e.platte),esc(&e.wand),if b.unten{"Wandfuß"}else{"Wandkopf"},esc(&r.norm),esc(&e.lauf),esc(&e.snapshot),esc(&e.stand),z(q.von_mm),z(q.bis_mm),z(b.platte_mm),z(b.wand_mm),z(b.breite()),e.eisen.len(),z(e.kg),e.fehler.len(),e.offen.len());
        for x in &e.fehler {
            let _ = write!(t, "<p class='fehler'>{}</p>", esc(x));
        }
        t.push_str("<details open><summary>Offene Prüfungen</summary><ul>");
        for m in &e.offen {
            let _ = write!(t, "<li>{}</li>", esc(m));
        }
        t.push_str("</ul></details><h3>Querschnitt</h3><p>Projektion der zusätzlichen Positionen auf die Schnittebene. Die Stäbe liegen an verschiedenen Stationen. Räumliche Achsen im DXF und Einzelstäbe im CSV.</p>");
        schnitt(&mut t, e, q);
        let _=write!(t,"<p>Fugenursprung XYZ {} m · Längsrichtung {} · Platteninneres {} · Richtung Wand {}.</p><p>Mindestdeckung der neuen Positionen {} / gefordert {} mm. Geprüfter Parallelabstand {} mm, kleinster Abstand an Kreuzungen {} mm. {} verworfene Lagen.</p>",liste(&b.null_m),liste(&b.richtung[0]),liste(&b.richtung[1]),liste(&b.richtung[2]),opt(e.abstand.deckung_mm),z(q.deckung_mm),opt(e.abstand.parallel_mm),opt(e.abstand.kreuzung_mm),e.abstand.verworfen);
        t.push_str("<h3>Kraftübertragung je Meter Fuge</h3>");
        let _=write!(t,"<p>Druckgrenze im gewählten Anschlussmodell {} MPa. Die Momentengrenzen nutzen ein durchgehendes Rechteckdruckfeld und rechnerisch unbegrenzte Zugkraft der Winkel. Außerhalb dieser Grenzen ist selbst bei dichterem Raster keine Lösung innerhalb des Ansatzes möglich. Die Einhaltung alleine genügt nicht zum Nachweis.</p>",z(r.betonspannung));
        t.push_str("<details><summary>Geometrische Momentengrenzen in kNm/m</summary>");
        start(&mut t,"Fall|Element|N [kN/m]|M Fuge|Grenzen gewählte Achsen|Grenzen bei voller Breite ab Deckung|Im Bereich");
        for x in e.faelle.iter().filter(|x| x.bereich == "Wand") {
            let g = |q: Option<Punkt>| {
                q.map(|p| liste(&p))
                    .unwrap_or_else(|| "Druckkraft zu hoch".into())
            };
            row(
                &mut t,
                [
                    x.fall.clone(),
                    x.quelle.clone(),
                    z(x.n),
                    z(x.moment_fuge),
                    g(x.grenze_mit_achsen),
                    g(x.grenze_mit_deckung),
                    ja(x.kontakt_ausreichend == Some(true)),
                ],
            );
        }
        ende(&mut t);
        t.push_str("</details>");
        let _=write!(t,"<p>Rechnerische Auflagerlinie y {} mm ab Wandmitte. Randlängsstäbe mit {} kN je Stab und {} mm Überstand bei mindestens {} mm Verankerung. Der rechnerische Grenzabstand aus der benötigten Stahlfläche berücksichtigt keine Biegerollen, Kollisionen oder Querbewehrung. Änderungen erfordern eine erneute Verlegung.</p>",z(q.auflager_mm),z(q.rand.zug_kn),z(q.rand.ueberstand_mm),z(e.rand_lbd_mm));
        start(
            &mut t,
            "Lage|Gerade und gebogene Anschlüsse verankert|Grenzabstand aus As [mm]",
        );
        for (i, n) in [
            "Wand zur Stirn",
            "Wand zum Feld",
            "Platte unten",
            "Platte oben",
        ]
        .iter()
        .enumerate()
        {
            row(
                &mut t,
                [
                    n.to_string(),
                    ja(e.tragfaehig_verankert[i]),
                    opt(e.nennteilung_grenze_mm[i]),
                ],
            );
        }
        ende(&mut t);
        let _=write!(t,"<p>fcd {} MPa · fyd {} MPa · fbd horizontal / vertikal {} / {} MPa · α5 {} · Fuge {} · μ {} · ν {} · Statische Höhen {} mm · z {} mm.</p><p>Rechtwinklige Bewehrung. Direkter Fugenschub aus der resultierenden Linienkraft geteilt durch die Kontaktbreite. Widerstand nach 6.2.5 mit c = 0 und ohne günstige Normalpressung. Nur der nach Zug verbleibende Stahlanteil wird angesetzt. Die zwei Druckfelder liegen jeweils im äußeren Drittel der Kontaktfläche. Auflagerzug der Platte mit Versatzmaß d und Zuschlag aus Drillmoment und Membranschub. Die Lasten an den Elementschwerpunkten ersetzen keine bestätigten Anschlussschnitte.</p>",z(r.fcd),z(r.fyd),z(r.fbd_h),z(r.fbd_v),z(r.alpha5),esc(&q.arbeitsfuge),z(r.mu),z(r.nu),liste(&r.d_mm),liste(&r.z_mm));
        start(
            &mut t,
            "Bereich|As erforderlich [mm²/m]|As verlegt [mm²/m]|Teilung max. [mm]",
        );
        for (i, n) in [
            "Wand zur Stirn",
            "Wand zum Feld",
            "Platte unten",
            "Platte oben",
        ]
        .iter()
        .enumerate()
        {
            row(
                &mut t,
                [
                    n.to_string(),
                    z(e.as_erforderlich[i]),
                    z(e.as_verlegt[i]),
                    z(e.max_teilung[i / 2]),
                ],
            );
        }
        ende(&mut t);
        t.push_str("<details><summary>Alle STR-Fälle mit Quellen und Vorzeichen</summary><p>N und T positiv entsprechend den lokalen Bezugsachsen. In der Wand bezeichnet M die Resultierende vor der Verschiebung in die Fuge. Die ausgewiesene Fugenpressung ist der größte Wert der beiden Druckfelder. Für die Platte ist ein positives Moment Zug unten.</p>");
        start(&mut t,"Fall|Quelle|N [kN/m]|M [kNm/m]|Q / T [kN/m]|M Fuge [kNm/m]|C [kN/m]|T gesamt [kN/m]|Druck [MPa]|vEd / vRd [MPa]|Kraftvergleich");
        for x in &e.faelle {
            let w = x.bereich == "Wand";
            let nur = |t: String| if w { t } else { "–".into() };
            row(
                &mut t,
                [
                    x.fall.clone(),
                    format!("{} · {}", x.bereich, x.quelle),
                    z(x.n),
                    z(x.m),
                    liste(&[x.q, x.t]),
                    nur(z(x.moment_fuge)),
                    nur(liste(&x.druck)),
                    liste(&x.zug_gesamt),
                    nur(z(x.druck_mpa)),
                    nur(liste(&[x.schub_mpa, x.schub_widerstand_mpa])),
                    ja(x.erfuellt),
                ],
            );
        }
        ende(&mut t);
        t.push_str("</details><h3>Biegeliste</h3><p>Gerade Schenkel bis zum Tangentenpunkt. Die Länge der Bögen wird analytisch auf der Stabachse ermittelt.</p>");
        start(
            &mut t,
            "Pos.|Form|Stück|Ø [mm]|Rolle [mm]|Gerade [mm]|Winkel [°]|Bogen [mm]|Länge [mm]|kg",
        );
        for x in &e.liste {
            row(
                &mut t,
                [
                    x.nr.to_string(),
                    x.form.clone(),
                    x.anzahl.to_string(),
                    z(x.d),
                    opt(x.rolle),
                    liste(&x.gerade_mm),
                    liste(&x.winkel),
                    z(x.bogen_mm),
                    z(x.laenge_mm),
                    z(x.kg),
                ],
            )
        }
        ende(&mut t);
        t.push_str("<details><summary>Einzelanschlüsse und Verankerung nach Abschnitt 8</summary><p>Abstände und Längen in mm. Lagen 1 und 2 sind die Wandstäbe von der Stirn zum Feld, 3 und 4 die untere und obere Plattenlage.</p>");
        start(&mut t,"Pos.|Station|Lage|Grundstab|Zug [kN]|D min.|Licht / Nachbar|α6|Faktor|Quer|l0 ist / Soll|lbd ist / Soll|Erfüllt");
        for x in &e.orte {
            row(
                &mut t,
                [
                    x.pos.to_string(),
                    z(x.x),
                    (x.lage + 1).to_string(),
                    x.stab.to_string(),
                    z(x.zug_kn),
                    z(x.rolle_erf_mm),
                    format!("{} / {}", z(x.licht_mm), opt(x.nachbar_mm)),
                    z(x.alpha6),
                    z(x.faktor),
                    x.quer.to_string(),
                    liste(&[x.l0_ist_mm, x.l0_soll_mm]),
                    liste(&[x.lbd_ist_mm, x.lbd_soll_mm]),
                    ja(x.erfuellt),
                ],
            )
        }
        ende(&mut t);
        t.push_str("</details><h3>Annahmen und Belege</h3>");
        for t0 in [
            &q.beleg,
            &q.geometrie,
            &q.betonage,
            &q.montage,
            &q.kraftquelle,
        ] {
            let _ = write!(t, "<p>{}</p>", esc(t0));
        }
    }
    t.push_str("</body></html>");
    t
}
fn opt(a: Option<f64>) -> String {
    a.map(z).unwrap_or_else(|| "–".into())
}
fn praxis(s: &str) -> String {
    let a = if s.trim_start().starts_with(['=', '+', '-', '@']) {
        "'"
    } else {
        ""
    };
    format!(
        "\"{a}{}\"",
        s.replace(['\n', '\r', '\t'], " ").replace('"', "\"\"")
    )
}
fn tabellen(p: &Projekt, dxf: bool) -> String {
    let mut s = if dxf {
        String::from("0\r\nSECTION\r\n2\r\nHEADER\r\n9\r\n$ACADVER\r\n1\r\nAC1015\r\n9\r\n$INSUNITS\r\n70\r\n6\r\n0\r\nENDSEC\r\n0\r\nSECTION\r\n2\r\nENTITIES\r\n")
    } else {
        String::from("\u{feff}Status;Quelle;Bauteil;Position;Stab;Form;Durchmesser_mm;Laenge_mm;Masse_kg;Rolle_mm;Geraden_mm;Winkel_grad;Achse_XYZ_m\r\n")
    };
    let mut eintrag = |layer: String,
                       a: &str,
                       b: &str,
                       pos: usize,
                       nr: usize,
                       form: &str,
                       d: f64,
                       mm: f64,
                       kg: f64,
                       welt: &[Ort],
                       r: Option<&Position>| {
        if dxf {
            for x in welt.windows(2) {
                let _=write!(s,"0\r\nLINE\r\n100\r\nAcDbEntity\r\n8\r\nENTWURF_{layer}_P{pos}\r\n100\r\nAcDbLine\r\n10\r\n{:.9}\r\n20\r\n{:.9}\r\n30\r\n{:.9}\r\n11\r\n{:.9}\r\n21\r\n{:.9}\r\n31\r\n{:.9}\r\n",x[0][0],x[0][1],x[0][2],x[1][0],x[1][1],x[1][2]);
            }
        } else {
            let dec = |x: f64| format!("{x:.8}").replace('.', ",");
            let ort = welt
                .iter()
                .map(|p| p.map(dec).join(" "))
                .collect::<Vec<_>>()
                .join(" / ");
            let bl = |a: &[f64]| a.iter().copied().map(dec).collect::<Vec<_>>().join(" / ");
            let _ = write!(
                s,
                "Entwurf;{};{};{};{};{};{};{};{};{};{};{};{}\r\n",
                a,
                praxis(b),
                pos,
                nr,
                praxis(form),
                dec(d),
                dec(mm),
                dec(kg),
                r.and_then(|q| q.rolle).map(dec).unwrap_or_default(),
                r.map(|p| bl(&p.gerade_mm)).unwrap_or_default(),
                r.map(|p| bl(&p.winkel)).unwrap_or_default(),
                praxis(&ort)
            );
        }
    };
    let mut felder = BTreeMap::new();
    for q in &p.bestand {
        let nr = felder.len() + 1;
        let i = *felder.entry(&q.feld).or_insert(nr);
        eintrag(
            format!("F{i}"),
            "Bestand",
            &q.feld,
            q.pos,
            q.nummer,
            &q.art,
            q.d,
            q.mm,
            q.kg,
            &q.welt_m,
            None,
        );
    }
    for (i, e) in p.ergebnisse.iter().enumerate() {
        for (k, a) in e.eisen.iter().enumerate() {
            eintrag(
                format!("A{}", i + 1),
                "Anschluss",
                &e.name,
                a.pos,
                k + 1,
                &a.form,
                a.d,
                a.mm,
                a.kg,
                &a.welt_m,
                e.liste.iter().find(|q| q.nr == a.pos),
            );
        }
    }
    if dxf {
        s.push_str("0\r\nENDSEC\r\n0\r\nEOF\r\n");
    }
    s
}
pub(super) fn speichern(path: &Path, p: &Plan, v: &[Eingabe], q: &Projekt) -> R<()> {
    p.ausgabestand()?;
    if let Some(datei) = &p.pfad {
        let neu = Plan::oeffnen(datei, &std::sync::atomic::AtomicBool::new(false))?;
        gilt(
            neu.bezug == p.bezug,
            "PLAN-Datei wurde geändert. Erneut öffnen.",
        )?;
    }
    gilt(
        q.ergebnisse.len() == v.len()
            && q.ergebnisse
                .iter()
                .zip(v)
                .all(|(a, b)| a.stand == b.bestaetigt),
        "Ergebnisse veraltet.",
    )?;
    let bytes=match path.extension().and_then(|a|a.to_str()).unwrap_or_default().to_ascii_lowercase().as_str(){
        "html"=>html(p,v,q).into_bytes(),"csv"=>tabellen(q,false).into_bytes(),"dxf"=>tabellen(q,true).into_bytes(),
        "json"=>serde_json::to_vec_pretty(&serde_json::json!({"schema":"kionov.junctions/1","designApproved":false,"source":p.bezug,"input":v,"result":q,"units":{"welt_m":"m","lokal_mm":"mm","d":"mm","kg":"kg","lasten":"kN/m, kNm/m","spannungen":"MPa"}})).map_err(|m|m.to_string())?,
        _=>return Err("HTML, JSON, DXF oder CSV wählen.".into())
    };
    let mut datei = std::fs::OpenOptions::new()
        .create_new(true)
        .write(true)
        .open(path)
        .map_err(|e| e.to_string())?;
    datei
        .write_all(&bytes)
        .and_then(|_| datei.sync_all())
        .map_err(|e| e.to_string())?;
    drop(datei);
    gilt(
        std::fs::read(path).map_err(|m| m.to_string())? == bytes,
        "Datei weicht von der Ausgabe ab.",
    )
}
pub(crate) fn export(path: &Path, p: &Plan, felder: &[Feld], v: &[Eingabe]) -> R<()> {
    p.ausgabestand()?;
    let q = rechnen(p, felder, v)?;
    speichern(path, p, v, &q)
}
