//! Auszug der maschinenlesbaren Gegenprobe. Die Netze können im selben
//! Lager unterschiedliche Knoten besitzen. Nur Resultierende vergleichen.
use super::*;
mod einfluss;

fn zahl(x: &V) -> R<f64> {
    x.as_f64()
        .filter(|x| x.is_finite())
        .ok_or_else(|| "Fehlende Zahl in der Lagerbilanz.".to_owned())
}
fn paar(q: &V) -> R<[[f64; 6]; 2]> {
    let mut v = [[0.; 6]; 2];
    if seq(q).len() != 2 {
        return Err("Lagerbilanz ohne vollständigen Netzvergleich.".into());
    }
    for (n, w) in v.iter_mut().enumerate() {
        if seq(&q[n]).len() != 6 {
            return Err("Lagerbilanz ohne sechs Komponenten.".into());
        }
        for (j, a) in w.iter_mut().enumerate() {
            *a = zahl(&q[n][j])?;
        }
    }
    Ok(v)
}
fn delta(q: &V) -> R<[f64; 6]> {
    let [a, b] = paar(q)?;
    Ok(std::array::from_fn(|j| b[j] - a[j]))
}
fn zeige(v: &[f64]) -> String {
    v.iter().copied().map(dez).collect::<Vec<_>>().join(" · ")
}
fn bezug(g: &V) -> String {
    format!(
        "{}<br><span class='klein'>({}) m</span>",
        txt(&g["name"]),
        txt(&g["originM"])
    )
}
fn kraft(out: &mut String, name: String, a: &[f64; 6]) {
    zeile(out, &[name, zeige(&a[..3]), zeige(&a[3..])]);
}
fn kopf_lager(out: &mut String) {
    tabelle(out, "Bezug und Stand|Fx · Fy · Fz [kN]|Mx · My · Mz [kNm]");
}
fn reaktionen(out: &mut String, b: &V, f: &V) -> R<()> {
    let z = &b["inputLimits"];
    let mut liste = Vec::new();
    if z.is_object() {
        let rel = zahl(&z["relativ_prozent"])? * 0.01;
        let abs = [zahl(&z["kraft_kn"])?, zahl(&z["moment_knm"])?];
        for (i, p) in seq(&f["reactions"]).iter().enumerate() {
            let [a, c] = paar(p)?;
            for (j, name) in ["Rx", "Ry", "Rz", "Mx", "My", "Mz"].iter().enumerate() {
                let ziel = abs[j / 3] + rel * a[j].abs().max(c[j].abs());
                let d = c[j] - a[j];
                if d.abs() > ziel {
                    liste.push(format!(
                        "{} · {name} · Δ {} · Ziel ±{} {}",
                        txt(&b["groups"][i]["name"]),
                        dez(d),
                        dez(ziel),
                        if j < 3 { "kN" } else { "kNm" }
                    ));
                }
            }
        }
    }
    if !liste.is_empty() {
        let _ = write!(
            out,
            "<p class='warn'>Außerhalb des Lagerziels<br>{}</p>",
            liste.join("<br>")
        );
    }
    kopf_lager(out);
    for (i, g) in seq(&b["groups"]).iter().enumerate() {
        let p = &f["reactions"][i];
        let [a, c] = paar(p)?;
        kraft(out, format!("{} · Ausgang", bezug(g)), &a);
        kraft(out, "Kontrolle".into(), &c);
        kraft(out, "Änderung".into(), &delta(p)?);
    }
    let [r, s] = paar(&f["residual"])?;
    kraft(out, "Rest am Ursprung · Ausgang".into(), &r);
    kraft(out, "Rest am Ursprung · Kontrolle".into(), &s);
    ende(out);
    Ok(())
}
fn schnitt(out: &mut String, gruppen: &[V], q: &V) -> R<()> {
    let _ = write!(
        out,
        "<h4>{} · {}</h4>",
        bezug(q),
        if q["geometric"] == true {
            "Geometrischer Freischnitt"
        } else {
            "Knotenseite"
        }
    );
    kopf_lager(out);
    let [a, b] = paar(&q["internal"])?;
    kraft(out, "Schnitt · Ausgang".into(), &a);
    kraft(out, "Schnitt · Kontrolle".into(), &b);
    kraft(out, "Δ Schnitt".into(), &delta(&q["internal"])?);
    kraft(out, "Δ Last der Gegenseite".into(), &delta(&q["external"])?);
    kraft(
        out,
        "Δ Lager der Gegenseite".into(),
        &delta(&q["supports"])?,
    );
    for beitrag in seq(&q["parts"]) {
        let g = beitrag[0]
            .as_u64()
            .and_then(|i| gruppen.get(i as usize))
            .ok_or_else(|| "Lagergruppe des Schnittbeitrags fehlt.".to_string())?;
        let w = delta(&beitrag[1])?;
        let mut titel = format!("davon Δ {}", txt(&g["name"]));
        if g["kind"] == "point" {
            let mut r = [0.; 3];
            for (j, x) in r.iter_mut().enumerate() {
                *x = zahl(&g["originM"][j])? - zahl(&q["originM"][j])?;
            }
            let m = [
                r[1] * w[2] - r[2] * w[1],
                r[2] * w[0] - r[0] * w[2],
                r[0] * w[1] - r[1] * w[0],
            ];
            let _ = write!(
                titel,
                "<br><span class='klein'>r ({}) m · r × ΔR ({}) kNm</span>",
                zeige(&r),
                zeige(&m)
            );
        }
        kraft(out, titel, &w);
    }
    let [r, s] = paar(&q["residual"])?;
    kraft(out, "Bilanzrest · Ausgang".into(), &r);
    kraft(out, "Bilanzrest · Kontrolle".into(), &s);
    ende(out);
    if !q["detailOpen"].is_null() {
        let _ = write!(out, "<p>{}</p>", txt(&q["detailOpen"]));
    }
    Ok(())
}
pub(super) fn ausgabe(d: &V, z: &V, out: &mut String) -> R<()> {
    let b = &z["supportBalance"];
    if b.is_null() {
        return Ok(());
    }
    let gruppen = seq(&b["groups"]);
    let faelle = seq(&b["cases"]);
    if b["schema"] != "kionov.support-balance/1"
        || b["designApproved"] != false
        || faelle.len() != seq(&d["cases"]).len()
        || faelle
            .iter()
            .enumerate()
            .any(|(i, f)| f["case"] != d["cases"][i] || seq(&f["reactions"]).len() != gruppen.len())
    {
        return Err("Lagerbilanz passt nicht zum Netzvergleich oder zu den Rechenfällen.".into());
    }
    titel(
        out,
        "lagervergleich",
        "Lager und Lastpfade im Netzvergleich",
    );
    out.push_str("<p>Kontrolle minus Ausgang, globale Achsen. Punktreaktionen in gehaltenen Richtungen. Linien und Bettung als Resultierende mit Momenten um den angegebenen Bezug. An einem Knoten gemeinsam fixierte Linien sind je Richtung zusammengefasst. Parallele Federn gehen anteilig nach Steifigkeit ein.</p>");
    out.push_str("<p>Am Gebäudeschnitt wirken die Lasten und Lager der positiven Seite zusammen auf den negativen Teil. Alle Beiträge beziehen sich auf denselben Schnittpunkt. Für Punktreaktionen ist der Hebelanteil r × ΔR bereits im Moment enthalten. Die Bilanzreste prüfen die Zuordnung, die Netzänderungen die Empfindlichkeit des Ergebnisses.</p>");
    if b["inputLimits"].is_object() {
        let _=write!(out,"<p>{} Komponenten außerhalb der Lagerziele über alle Fälle. Ziele und Quelle im Abschnitt der Kontrollschnitte.</p>",txt(&b["exceeded"]));
    } else {
        out.push_str("<p>Projektziele für den Vergleich der Lagerreaktionen fehlen.</p>");
    }
    for e in seq(&b["open"]) {
        let _ = write!(out, "<p class='warn'>{}</p>", txt(e));
    }
    let mut zeilen = 0usize;
    for (n, f) in faelle.iter().enumerate() {
        let umfang = gruppen.len() * 3
            + 2
            + seq(&f["cuts"])
                .iter()
                .map(|q| 7 + seq(&q["parts"]).len())
                .sum::<usize>();
        if zeilen + umfang > 25_000 {
            let _=write!(out,"<p>Der Druckauszug enthält {n} von {} Fällen. Die vollständige Lagerbilanz steht im JSON unter meshStudy.supportBalance.</p>",faelle.len());
            break;
        }
        zeilen += umfang;
        let _ = write!(out, "<h3>{} · {}</h3>", txt(&f["case"]), txt(&f["family"]));
        reaktionen(out, b, f)?;
        for q in seq(&f["cuts"]) {
            schnitt(out, gruppen, q)?;
        }
        begrenzen(out)?;
    }
    einfluss::ausgabe(d, z, out)
}
