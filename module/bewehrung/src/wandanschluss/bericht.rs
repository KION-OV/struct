use super::*;
use std::fmt::Write as _;
fn esc(t: &str) -> String {
    t.replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
        .replace('"', "&quot;")
        .replace('\'', "&#39;")
}
fn opt(n: Option<f64>) -> String {
    n.map_or("–".into(), z)
}
fn wert(q: &[f64]) -> String {
    q.iter().copied().map(z).collect::<Vec<_>>().join(" / ")
}
fn ja(q: bool) -> String {
    if q { "ja" } else { "nein" }.into()
}
fn auf(t: &mut String, kopf: &str) {
    t.push_str("<table><thead><tr>");
    for s in kopf.split('|') {
        let _ = write!(t, "<th>{}</th>", esc(s));
    }
    t.push_str("</tr></thead><tbody>");
}
fn zeile<const N: usize>(t: &mut String, q: [String; N]) {
    t.push_str("<tr>");
    for s in q {
        let _ = write!(t, "<td>{}</td>", esc(&s));
    }
    t.push_str("</tr>");
}
fn zu(t: &mut String) {
    t.push_str("</tbody></table>");
}
fn skizze(t: &mut String, e: &Ergebnis) {
    let mut schon = BTreeSet::new();
    t.push_str("<h4>Biegeformen in der Stabebene</h4>");
    for s in &e.staebe {
        if s.rolle_mm.is_none()
            || !schon.insert((s.form.clone(), s.d.to_bits(), (s.mm * 1000.).round() as u64))
        {
            continue;
        }
        let a = &s.lokal_mm;
        let grenzen = |j: usize| {
            a.iter()
                .map(|p| p[j])
                .fold([f64::INFINITY, f64::NEG_INFINITY], |[l, r], x| {
                    [l.min(x), r.max(x)]
                })
        };
        let [l, r] = grenzen(0);
        let [u, o] = grenzen(1);
        let [b, h] = grenzen(2);
        let (j, min, max) = if r - l > o - u { (0, l, r) } else { (1, u, o) };
        let k = (280. / (max - min).max(1.)).min(146. / (h - b).max(1.));
        let _=write!(t,"<svg viewBox='0 0 320 205' style='width:310px;max-width:100%' role='img' aria-label='Biegeform Pos. {}'><text x='8' y='16' fill='#172e42'>{} · Ø {} · D {} mm</text><polyline fill='none' stroke='#00716b' stroke-linecap='round' stroke-width='{:.3}' points='",s.pos,esc(&s.form),z(s.d),opt(s.rolle_mm),(s.d*k).clamp(1.5,7.));
        for p in a {
            let _ = write!(
                t,
                "{:.3},{:.3} ",
                160. + (p[j] - (min + max) * 0.5) * k,
                102. - (p[2] - (b + h) * 0.5) * k
            );
        }
        let _ = write!(
            t,
            "'/><text x='8' y='198' fill='#172e42'>Pos. {} · L {} mm</text></svg>",
            s.pos,
            z(s.mm)
        );
    }
}
pub(crate) fn bericht(e: &Ergebnis) -> String {
    let mut t = String::from("<section><h3>Wandanschlüsse und Biegeliste</h3>");
    let _=write!(t,"<p>{} · {}<br>{} Stäbe · {} kg · {} Überschreitungen · {} offen. Die Massen sind in der Randstahlmenge enthalten.</p>",esc(&e.geltung),esc(&e.lageplan),e.staebe.len(),z(e.kg),e.fehler.len(),e.offen.len());
    for x in e
        .fehler
        .iter()
        .chain(&e.offen)
        .chain(&e.d_modelle)
        .chain(&e.belege)
        .filter(|s| !s.is_empty())
    {
        let _ = write!(t, "<p>{}</p>", esc(x));
    }
    let r = &e.verbund;
    let _=write!(t,"<p>{}<br>fctk,0.05 {} · fctd {} · fcd {} · fyd {} MPa<br>η1 h / v {} · fbd h / v {} MPa · α5 {} · 8.3 bis 8.7, Einzelstäbe<br>Deckung der Anschlusseisen −n / +n / Rand, gefordert {} mm, vorhanden {} / {} / {} mm. Kleinster geprüfter Parallelabstand {} mm, kleinster Abstand an Kreuzungen {} mm.</p>",esc(&r.beleg),z(r.fctk05),z(r.fctd),z(r.fcd),z(r.fyd),wert(&r.eta_1),wert(&r.fbd),z(r.alpha5),wert(&e.deckung_mm),opt(e.abstaende.deckung_mm[0]),opt(e.abstaende.deckung_mm[1]),opt(e.abstaende.deckung_mm[2]),opt(e.abstaende.licht_parallel_mm),opt(e.abstaende.abstand_kreuzung_mm));
    t.push_str("<h4>Stahlspannungen der Grundstäbe</h4>");
    auf(
        &mut t,
        "Lage|Zug [MPa]|Kombination|Druck [MPa]|Kombination|Beide Enden erfasst",
    );
    for (i, q) in e.spannung.iter().enumerate() {
        zeile(
            &mut t,
            [
                LAGEN[i].into(),
                z(q.zug),
                q.zugfall.clone(),
                z(q.druck),
                q.druckfall.clone(),
                ja(e.enden_geprueft[i]),
            ],
        );
    }
    zu(&mut t);
    t.push_str("<p>Grundwert lb,rqd = Ø σsd / (4 fbd). Das Minimum basiert auf fyd. Bei den Grundstäben liegen die Schalenmaxima und die höheren projektseitigen Endspannungen zugrunde. Die Steckbügel übertragen nur die angegebene zusätzliche Zugkraft. Die gerade Verankerung der Grundstäbe wird unabhängig geprüft.</p><details><summary>Alle Stabenden</summary>");
    auf(&mut t,"Stab / Pos.|Lage|Ende|Kante|Schnitt [mm]|Versatz [mm]|Stirn [mm]|Nutzbar [mm]|σ Zug / Druck [MPa]|lbd Zug / Druck [mm]|Erfüllt");
    for q in &e.enden {
        zeile(
            &mut t,
            [
                format!("{} / {}", q.stab, q.pos),
                LAGEN[q.lage].into(),
                if q.anfang { "Anfang" } else { "Ende" }.into(),
                text(q.ring, q.kante),
                z(q.schnitt_mm),
                z(q.versatz_mm),
                z(q.abstand_mm),
                z(q.nutzbar_mm),
                wert(&[q.zug.sigma, q.druck.sigma]),
                wert(&[q.zug.lbd, q.druck.lbd]),
                ja(q.erfuellt),
            ],
        );
    }
    zu(&mut t);
    t.push_str("</details><h4>Steckbügel und erfasste Eckstäbe</h4>");
    auf(&mut t,"Kante|Art|U|s max. / Soll [mm]|As − / + [mm²]|Soll je Seite [mm²]|ab [mm]|D min. [mm]|Grenzkraft [kN]|Beleg");
    for r in &e.raender {
        zeile(
            &mut t,
            [
                text(r.ring, r.kante),
                r.art.clone(),
                r.buegel.to_string(),
                wert(&[r.max_ist_mm, r.teilung_mm]),
                wert(&r.mindestflaeche_mm2),
                z(r.as_mm2),
                z(r.ab_mm),
                z(r.rolle_min_mm),
                z(r.tragkraft_kn),
                r.beleg.clone(),
            ],
        );
    }
    zu(&mut t);
    t.push_str("<details><summary>Übergreifungen der Steckbügel</summary>");
    t.push_str("<p>Zusätzlicher Zuganschluss im Randbereich. Alle Grundstäbe werden unabhängig gerade verankert. Für einen Längsstoß der Tragbewehrung sind Stoßanteile und Längsversatz gesondert nachzuweisen.</p>");
    auf(&mut t,"Kante|Pos.|Station [mm]|Seite|Grundstab|F [kN]|σ ges. [MPa]|Licht [mm]|Nachbar [mm]|Quer|Anteil [%]|α6|Zugabe [mm]|Faktor quer|l0 ist / Soll [mm]|Erfüllt");
    for q in &e.stoss {
        zeile(
            &mut t,
            [
                text(q.ring, q.kante),
                q.pos.to_string(),
                z(q.achse_mm),
                ["−", "+"][q.seite].into(),
                q.grund_nr.to_string(),
                z(q.kraft_kn),
                z(q.sigma_grund_mpa),
                z(q.licht_mm),
                q.nachbar_mm.map(z).unwrap_or_else(|| "–".into()),
                q.querstaebe.to_string(),
                z(q.anteil * 100.),
                z(q.alpha6),
                z(q.delta_mm),
                z(q.faktor_quer),
                wert(&[q.vorhanden_mm, q.erforderlich_mm]),
                if q.erfuellt {
                    "Ja".into()
                } else {
                    "Nein".into()
                },
            ],
        );
    }
    zu(&mut t);
    t.push_str("</details><details><summary>Verankerung der Zusatzstäbe</summary>");
    auf(
        &mut t,
        "Kante|Pos.|Form|σsd [MPa]|Vorhanden je Ende [mm]|lbd [mm]|Erfüllt",
    );
    for q in &e.zusaetze {
        zeile(
            &mut t,
            [
                text(q.ring, q.kante),
                q.pos.to_string(),
                q.form.clone(),
                z(q.anker.sigma),
                wert(&q.vorhanden_mm),
                z(q.anker.lbd),
                ja(q.erfuellt),
            ],
        );
    }
    zu(&mut t);
    t.push_str("</details>");
    if !e.horizontal.is_empty() {
        t.push_str("<h4>Horizontalbewehrung mit vertikalen Zusatzstäben</h4>");
        auf(
            &mut t,
            "Abschnitt|Seite|ρv [%]|As,h vorhanden / Bedarf [mm²/m]|Ø ist / min. [mm]|Erfüllt",
        );
        for q in &e.horizontal {
            zeile(
                &mut t,
                [
                    q.name.clone(),
                    ["−n", "+n"][q.seite].into(),
                    z(q.rho_v * 100.),
                    wert(&[q.vorhanden, q.erforderlich]),
                    wert(&[q.d, q.grenze_d]),
                    ja(q.erfuellt),
                ],
            );
        }
        zu(&mut t);
    }
    if !e.quer.is_empty() {
        let _=write!(t,"<h4>Querabstützung</h4><p>Bemessungszugkraft {} kN je S-Haken. Positionen liegen in mm ab Wandursprung. Bogenpressung nach 8.3, Gleichung (8.1).</p>",z(e.haken_kraft_kn));
        auf(&mut t,"Nr.|Pos.|Vorgabe|Verlegt|Δ [mm]|Pos. − / +|ab [mm]|D min. [mm]|Grenzkraft [kN]|Erfüllt");
        for q in &e.quer {
            zeile(
                &mut t,
                [
                    q.nr.to_string(),
                    q.pos.to_string(),
                    wert(&q.plan_mm),
                    wert(&q.ist_mm),
                    z(q.versatz_mm),
                    format!("{} / {}", q.umfasst[0], q.umfasst[1]),
                    z(q.ab_mm),
                    z(q.rolle_min_mm),
                    z(q.tragkraft_kn),
                    ja(q.erfuellt),
                ],
            );
        }
        zu(&mut t);
    }
    skizze(&mut t, e);
    t.push_str("<h4>Zuschnitte und Biegemaße</h4><p>Geraden zwischen Tangentenpunkten, Winkel mit Richtungswechsel, Biegerollendurchmesser D und analytische Achslänge. Die gekrümmten Achsen im DXF und CSV folgen den Konturen mit höchstens 0,02 mm Sehnenabweichung.</p>");
    auf(
        &mut t,
        "Pos.|Anzahl|Form|Bezug|Ø [mm]|D [mm]|Gerade [mm]|Winkel [°]|Bögen [mm]|L je Stab [mm]|kg",
    );
    for s in &e.positionen {
        zeile(
            &mut t,
            [
                s.pos.to_string(),
                s.anzahl.to_string(),
                s.form.clone(),
                s.bezug.clone(),
                z(s.d_mm),
                opt(s.rolle_mm),
                wert(&s.gerade_mm),
                wert(&s.winkel_grad),
                z(s.bogen_mm),
                z(s.laenge_mm),
                z(s.kg),
            ],
        );
    }
    zu(&mut t);
    t.push_str("<p>Die Einzelpositionen sind Teil der Gesamtstückliste. Ausführungs- und Montageprüfung sowie D-Bereiche anhand aktueller Belege abschließen. Keine Fertigungsfreigabe.</p></section>");
    t
}
