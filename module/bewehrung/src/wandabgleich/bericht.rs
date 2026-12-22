use super::*;
use std::fmt::Write as _;
fn esc(t: &str) -> String {
    t.replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
        .replace('"', "&quot;")
        .replace('\'', "&#39;")
}
fn opt(x: Option<f64>) -> String {
    x.map_or_else(|| "–".into(), z)
}
fn paar(p: P) -> String {
    format!("{} / {}", z(p[0]), z(p[1]))
}
fn vektor(p: &[f64]) -> String {
    p.iter().copied().map(z).collect::<Vec<_>>().join(" · ")
}
fn nummern(n: &[usize]) -> String {
    n.iter()
        .map(usize::to_string)
        .collect::<Vec<_>>()
        .join(", ")
}
fn ja(v: bool) -> &'static str {
    if v {
        "ja"
    } else {
        "nein"
    }
}
fn tabelle(t: &mut String, kopf: &str) {
    t.push_str("<table><thead><tr>");
    for n in kopf.split('|') {
        let _ = write!(t, "<th>{}</th>", esc(n));
    }
    t.push_str("</tr></thead><tbody>");
}
fn zeile<const N: usize>(t: &mut String, werte: [String; N]) {
    t.push_str("<tr>");
    for n in werte {
        let _ = write!(t, "<td>{}</td>", esc(&n));
    }
    t.push_str("</tr>");
}
fn zu(t: &mut String) {
    t.push_str("</tbody></table>");
}
fn liste(t: &mut String, titel: &str, texte: &[String]) {
    if texte.is_empty() {
        return;
    }
    let _ = write!(t, "<h4>{} · {}</h4><ul>", esc(titel), texte.len());
    for x in texte {
        let _ = write!(t, "<li>{}</li>", esc(x));
    }
    t.push_str("</ul>");
}
fn bild(t: &mut String, e: &Ergebnis) {
    let [l, r, u, o] = netz::grenze(&e.ringe_mm[0]);
    let s = (425. / (r - l)).min(315. / (o - u));
    t.push_str("<svg viewBox='0 0 960 374' width='100%' role='img' aria-label='Wandseiten und tatsächliche Stabachsen'>");
    for seite in 0..2 {
        let x = 240. + 480. * seite as f64;
        let ort = |p: P| [x + (p[0] - (r + l) * 0.5) * s, 347. - (p[1] - u) * s];
        let _ = write!(
            t,
            "<text x='{x}' y='19' text-anchor='middle' fill='#172e42'>{} · Wandansicht</text>",
            ["−n", "+n"][seite]
        );
        t.push_str(
            "<path fill-rule='evenodd' stroke='#26394b' stroke-width='1.8' fill='#edf3f7' d='",
        );
        for ring in &e.ringe_mm {
            for (i, p) in ring.iter().enumerate() {
                let [x, y] = ort(*p);
                let _ = write!(t, "{}{x:.3} {y:.3} ", if i == 0 { "M" } else { "L" });
            }
            t.push('Z');
        }
        t.push_str("'/>");
        for a in e.achsen.iter().filter(|v| v.lage / 2 == seite) {
            let [[x, y], [u, v]] = [a.a, a.b].map(ort);
            let _=write!(t,"<line x1='{x:.3}' y1='{y:.3}' x2='{u:.3}' y2='{v:.3}' stroke='{}' stroke-width='{:.2}'><title>Pos. {} · {} · Ø {} mm</title></line>",["#007570","#3669b1"][a.richtung()],(s*a.d).clamp(0.9,3.),a.pos,typ(a.lage),z(a.d));
        }
        for (i, q) in e.quer.punkte.iter().enumerate() {
            let [x, y] = ort(q.koordinaten_mm);
            let _ = write!(
                t,
                "<circle cx='{x:.3}' cy='{y:.3}' r='3' fill='{}'><title>Haken {}</title></circle>",
                if q.anrechenbar { "#bd6a08" } else { "#a72134" },
                i + 1
            );
        }
    }
    t.push_str("</svg><p>Beide Seiten in gleicher Blickrichtung. Türkis zeigt horizontale und Blau vertikale Grundstäbe. Orange markiert zugeordnete Haken, Rot fehlerhafte Haken. Rand- und Ersatzstäbe stehen im Randdetail.</p>");
}
fn fall(t: &mut String, f: &Fall) {
    let _ = write!(
        t,
        "<details><summary>{} · {} · Element {} · η {}</summary>",
        esc(&f.name),
        esc(&f.art),
        f.element.map_or("–".into(), |x| x.to_string()),
        opt(f.element.map(|_| f.eta))
    );
    if let Some(q) = &f.kritisch {
        let s = &q["check"];
        let d = &s["diagonal"];
        let werte = |a: &Value| {
            a.as_array()
                .map(|werte| {
                    werte
                        .iter()
                        .map(|v| opt(v.as_f64()))
                        .collect::<Vec<_>>()
                        .join(" · ")
                })
                .unwrap_or_default()
        };
        let _ = write!(
            t,
            "<p>h/v in m · {} · {} Prüfstellen im gewählten Element · Obergrenze Querkraft {}.</p>",
            werte(&q["hzM"]),
            q["stations"].as_u64().unwrap_or_default(),
            opt(q["shearUpperBound"].as_f64())
        );
        let _=write!(t,"<p>Nh, Nv, Nhv, Mh, Mv, Mhv, Qh, Qv in kN/m und kNm/m · {}<br>η Druckstrebe {} · η Querkraftsumme {} · Zusatzmoment {} kNm/m</p>",werte(&q["wall"]),opt(d["eta"].as_f64()),opt(s["etaShearSum"].as_f64()),opt(s["stability"]["Madd"].as_f64()));
        for j in 0..2 {
            let v = &s["directions"][j];
            let _ = write!(
                t,
                "<p><b>{}</b> · N {} kN/m",
                ["Horizontal", "Vertikal"][j],
                opt(v["N"].as_f64())
            );
            if f.art == ART[0] {
                let _ = write!(
                    t,
                    " · M {} kNm/m · η N {} · η M {} · V {} / VRdc {} kN/m",
                    werte(&v["M"]),
                    opt(v["etaN"].as_f64()),
                    opt(v["etaM"].as_f64()),
                    opt(v["V"].as_f64()),
                    opt(v["VRdc"].as_f64())
                );
            } else {
                let _ = write!(
                    t,
                    " · M {} kNm/m · σc {} MPa",
                    opt(v["M"].as_f64()),
                    opt(v["concreteMPa"].as_f64())
                );
                for i in 0..2 {
                    let r = &v["faces"][i];
                    let _ = write!(
                        t,
                        " · {} σs {} MPa · wk ≤ {} mm",
                        ["−n", "+n"][i],
                        opt(r["steelMPa"].as_f64()),
                        opt(r["wkUpperMm"].as_f64())
                    );
                }
            }
            t.push_str("</p>");
        }
    }
    if !f.schnitte.is_empty() {
        tabelle(
            t,
            "v [m]|Seite|h von / bis [m]|Nv [kN]|Vh [kN]|Mv [kNm]|Mhv [kNm]|Qv [kN]|M Ebene [kNm]",
        );
        for s in &f.schnitte {
            if let Some(seg) = s["segments"].as_array() {
                for q in seg {
                    let n = &q["Nv_Vh_Mv_Mhv_Qv_Mplane"];
                    zeile(
                        t,
                        [
                            opt(s["height"].as_f64()),
                            if s["side"] == "above" {
                                "oben"
                            } else {
                                "unten"
                            }
                            .into(),
                            format!("{} / {}", opt(q["from"].as_f64()), opt(q["to"].as_f64())),
                            opt(n[0].as_f64()),
                            opt(n[1].as_f64()),
                            opt(n[2].as_f64()),
                            opt(n[3].as_f64()),
                            opt(n[4].as_f64()),
                            opt(n[5].as_f64()),
                        ],
                    );
                }
            }
        }
        zu(t);
    }
    t.push_str("</details>");
}
fn abschnitt(t: &mut String, a: &Abschnitt) {
    let [l, r, u, o] = a.bereich_mm;
    let _=write!(t,"<h4>{}</h4><p>h {}–{} mm · v {}–{} mm · {} m² · {} Dreiecke · Prüfstand STRUCT aktuell {} · η STRUCT {}</p>",esc(&a.name),z(l),z(r),z(u),z(o),z(a.flaeche_m2),a.elemente,ja(a.aktuell),z(a.eta_quelle));
    if a.vergleich.is_empty() {
        t.push_str("<p>Kein auswertbares Wandprofil.</p>");
        return;
    }
    if let Some([y, x1, x2]) = a.belegung.vert_stelle_mm {
        let _=write!(t,"<p>Höchster gleichzeitiger vertikaler Bewehrungsgrad {} % bei v {} mm und h {}–{} mm. Geradlinige Zusatzstäbe je Lage −h, −v, +h, +v · {}. Erhöhte Mindestbewehrung {}.</p>",z(a.belegung.vert_beide*100.),z(y),z(x1),z(x2),nummern(&a.belegung.zusatz),ja(a.erhoehte_mindestbewehrung));
    }
    tabelle(t,"Lage|Ø · s · a STRUCT [mm]|Ø [mm]|a [mm]|c [mm]|Rand [mm]|s Raster [mm]|s max. [mm]|s wirksam [mm]|Teile|Länge [m]|Positionen");
    for (i, l) in a.vergleich.iter().enumerate() {
        zeile(
            t,
            [
                l.lage.clone(),
                vektor(&a.geplant[i]),
                z(l.d_mm),
                z(l.achse_mm),
                z(l.deckung_mm),
                z(l.stirn_mm),
                opt(l.teilung_mm),
                opt(l.max_luecke_mm),
                opt(l.wirksam_mm),
                l.anzahl_teile.to_string(),
                z(l.laenge_m),
                nummern(&l.positionen),
            ],
        );
    }
    zu(t);
    tabelle(t,"As [mm²/m]|STRUCT|Schale|Konstruktiv|Risse|Erforderlich|Verlegt wirksam|Höchste lokale Dichte");
    for l in &a.vergleich {
        zeile(
            t,
            [
                l.lage.clone(),
                z(l.soll_mm2_m),
                opt(l.gzt_mm2_m),
                z(l.konstruktiv),
                z(l.risse),
                z(l.erforderlich),
                opt(l.vorhanden_mm2_m),
                z(l.hoechste_dichte),
            ],
        );
    }
    zu(t);
    t.push_str("<details><summary>Betonschnitte und Stabenden</summary>");
    tabelle(t,"Lage|Stationen [mm]|Breite von / bis [mm]|Achsen|Randachsen [mm]|s max. [mm]|As [mm²/m]|Endzone|Positionen");
    for s in &a.streifen {
        zeile(
            t,
            [
                typ(s.lage).into(),
                paar(s.stationen),
                paar(s.beton),
                s.staebe.to_string(),
                s.rand_mm.map_or("–".into(), paar),
                opt(s.max_luecke_mm),
                opt(s.as_mittel),
                ja(s.verankerungszone).into(),
                nummern(&s.positionen),
            ],
        );
    }
    zu(t);
    t.push_str("</details>");
    if !a.schnitte.is_empty() {
        tabelle(
            t,
            "v [mm]|Annäherung|h von / bis [mm]|Vertikale Stäbe − / +|As − / + [mm²]|Pos. −|Pos. +",
        );
        for s in &a.schnitte {
            zeile(
                t,
                [
                    z(s.hoehe_mm),
                    if s.von_oben { "oben" } else { "unten" }.into(),
                    paar(s.grenzen_mm),
                    format!("{} / {}", s.staebe[0], s.staebe[1]),
                    paar(s.as_mm2),
                    nummern(&s.positionen[0]),
                    nummern(&s.positionen[1]),
                ],
            );
        }
        zu(t);
    }
    if a.faelle.is_empty() {
        t.push_str("<p>Keine vollständige Gegenrechnung möglich.</p>");
        return;
    }
    tabelle(
        t,
        "Fall|Art|η STRUCT|η mit Verlegung|Maßgebendes Element|Offene Elemente|Überschritten",
    );
    for f in &a.faelle {
        zeile(
            t,
            [
                f.name.clone(),
                f.art.clone(),
                z(f.eta_quelle),
                opt(f.element.map(|_| f.eta)),
                f.element.map_or("–".into(), |i| i.to_string()),
                nummern(&f.fehlend),
                nummern(&f.ueber),
            ],
        );
    }
    zu(t);
    for f in &a.faelle {
        fall(t, f);
    }
}
fn randeinlagen(t: &mut String, e: &Ergebnis) {
    t.push_str("<h4>Freie Ränder und Öffnungen</h4>");
    tabelle(t,"Ring / Kante|Art|Länge [mm]|Eckstabsicherung|Steckbügel|s max. / Soll [mm]|Längs − / +|Diagonal|Positionen");
    for s in &e.raender {
        zeile(
            t,
            [
                format!("{} / {}", s.ring, s.kante + 1),
                s.art.clone(),
                z(s.laenge_mm),
                if s.steck_erforderlich {
                    "gefordert"
                } else {
                    "siehe Detail"
                }
                .into(),
                s.steckbuegel.to_string(),
                format!(
                    "{} / {}",
                    opt(s.groesste_teilung_mm),
                    opt(s.soll_teilung_mm)
                ),
                format!("{} / {}", s.laengs[0], s.laengs[1]),
                s.diagonalen.to_string(),
                nummern(&s.positionen),
            ],
        );
    }
    zu(t);
    if !e.unterbrechungen.is_empty() {
        t.push_str("<p>Ersatzvergleich nach dem gewählten Umlenkmodell. Jede unterbrochene Achse zählt nur einmal. Beide Randstreifen erhalten je die Hälfte. Die Lastumlenkung im Stabwerk bleibt gesondert nachzuweisen.</p>");
        tabelle(
            t,
            "Öffnung|Lage|Achsen|As unterbrochen [mm²]|Je Rand [mm²]|Ersatz − / + [mm²]|Positionen",
        );
        for q in &e.unterbrechungen {
            zeile(
                t,
                [
                    q.ring.to_string(),
                    typ(q.lage).into(),
                    q.achsen_mm.len().to_string(),
                    z(q.unterbrochen_mm2),
                    z(q.unterbrochen_mm2 / 2.),
                    paar(q.ersatz_mm2),
                    nummern(&q.positionen),
                ],
            );
        }
        zu(t);
    }
}
pub(crate) fn bericht(e: &Ergebnis) -> String {
    let mut t = String::from("<section><h3>Wandabgleich mit STRUCT</h3>");
    let _ = write!(
        t,
        "<p>{} · {} · {}<br>{}<br>Lauf {} · Bericht {}<br>Ursprung {} m · n {} · Dicke {} mm</p>",
        esc(&e.land),
        esc(&e.region),
        esc(&e.grundlage),
        esc(&e.quelle),
        esc(&e.lauf),
        esc(&e.bericht),
        vektor(&e.ursprung_m),
        vektor(&e.normale),
        z(e.hoehe_mm)
    );
    t.push_str("<p>h = Z × n, v = Z. Zugkräfte positiv. Positive Momente ziehen im Wandmodell auf +n. Größere Teilung aus verlegtem Raster, größter Achslücke und Breite je Stab im zusammenhängenden Bewehrungsbereich. Endzonen in der Deckung benötigen eigene Verankerung. Überlappende Auswertungsfenster werden für die Wandabdeckung vereinigt.</p>");
    bild(&mut t, e);
    let q = &e.quer;
    let _=write!(t,"<p>{} m² Nettofläche · {} m² außerhalb der Abschnitte · {} Überschreitungen · {} offen. Keine Freigabe.</p>",z(q.flaeche_m2),z(e.fehlende_flaeche_m2),e.fehler.len(),e.offen.len());
    liste(&mut t, "Überschreitungen", &e.fehler);
    liste(&mut t, "Offene Punkte", &e.offen);
    for a in &e.abschnitte {
        abschnitt(&mut t, a);
    }
    randeinlagen(&mut t, e);
    let _=write!(t,"<h4>Querabstützung</h4><p>ρv,max {} % · Grenzwert {} % · geschlossene Bügel {} · außenliegende Hauptbewehrung {} · Entfall {}<br>Bedarf {} Schenkel/m² · {} anrechenbar · {} erforderlich</p>",z(q.vert_max*100.),opt(q.grenze.map(|v|v*100.)),if q.grenze.is_some(){ja(q.geschlossen)}else{"offen"},ja(q.aussen),ja(q.entfall),opt(q.mindestdichte),q.vorhanden,q.erforderlich.map_or("–".into(),|n|n.to_string()));
    if q.geschlossen {
        let _ = write!(
            t,
            "<p>Ø mindestens {} mm · Abstand höchstens {} mm · an Decken {} mm über {} mm</p>",
            opt(q.mindest_buegel_mm),
            opt(q.max_abstand_mm),
            opt(q.eng_mm),
            opt(q.eng_hoehe_mm)
        );
    }
    if !q.bereiche.is_empty() {
        tabelle(&mut t, "Abschnitt|Beton [m²]|Schenkel anteilig|Schenkel/m²");
        for b in &q.bereiche {
            zeile(
                &mut t,
                [
                    b.abschnitt.clone(),
                    z(b.flaeche_m2),
                    z(b.wirksam),
                    z(b.dichte),
                ],
            );
        }
        zu(&mut t);
    }
    if !q.punkte.is_empty() {
        t.push_str("<details><summary>Hakenpositionen</summary>");
        tabelle(
            &mut t,
            "Nr.|h / v [mm]|Wandmitte XYZ [m]|Pos. − / +|Anrechenbar",
        );
        for (i, b) in q.punkte.iter().enumerate() {
            zeile(
                &mut t,
                [
                    (i + 1).to_string(),
                    paar(b.koordinaten_mm),
                    vektor(&b.modell_m),
                    b.positionen
                        .map(|n| n.map_or("–".into(), |j| j.to_string()))
                        .join(" / "),
                    ja(b.anrechenbar).into(),
                ],
            );
        }
        zu(&mut t);
        t.push_str("</details>");
    }
    let d = &e.detail;
    tabelle(&mut t, "Prüfgrundlage|Projektangabe");
    for (name, inhalt) in [
        ("Aussteifung", &d.beleg),
        ("Ausführung", &d.ausfuehrung),
        ("Verankerung", &d.verankerung),
        ("Öffnungen", &d.umlenkung),
        ("Querverbindungen", &d.querbeleg),
    ] {
        zeile(&mut t, [name.into(), inhalt.clone()]);
    }
    if let Some(a) = &d.at {
        zeile(
            &mut t,
            [
                "AT · Projektregeln".into(),
                format!(
                    "{} · {} Schenkel/m² · ρ Bügel {} · ρ Rand {}",
                    a.quelle,
                    z(a.querdichte),
                    z(a.grenze_buegel),
                    z(a.grenze_rand)
                ),
            ],
        );
    }
    if let Some(h) = &d.haken {
        zeile(&mut t, [format!("Haken Ø {} mm", z(h.d)), h.beleg.clone()]);
    }
    zu(&mut t);
    t.push_str("<p>Nachrechnung mit 45°-Druckfeldern, N-M-Interaktion und vertikaler Nennkrümmung im STRUCT-Streifenmodell. Der GZG-Vergleich verwendet eine Rissabschätzung ohne Zugversteifung. Lager, D-Bereiche, Anschlüsse und räumliche Stabilität gesondert untersuchen.</p>");
    for (name, url) in QUELLEN.iter().filter(|(n, _)| {
        n.starts_with("EN ")
            || if e.land == "DE" {
                n.starts_with("DIN")
            } else {
                n.starts_with("ÖNORM")
            }
    }) {
        let _ = write!(t, "<a href='{}'>{}</a><br>", esc(url), esc(name));
    }
    t.push_str("</section>");
    t
}
