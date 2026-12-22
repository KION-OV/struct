use super::*;
use crate::rechenlauf::Lauf;
use serde_json::json;
pub(super) fn aktuell(p: &Plan) -> R<()> {
    if let Some(path) = &p.pfad {
        let (img, rev) = crate::kplan::load(path, &std::sync::atomic::AtomicBool::new(false))?;
        let h: Value = serde_json::from_slice(&img.project).map_err(|e| e.to_string())?;
        ok(
            rev.digest == p.bezug.digest
                && h["book"]["meta"]["uid"] == p.bezug.projekt_id
                && h["modelId"].as_str() == p.modell.as_deref()
                && format!(
                    "{} · Stand {}",
                    text(&h["book"]["meta"], "revision")?,
                    rev.number
                ) == p.bezug.revision,
            "PLAN wurde geändert. Aktuelle Revision öffnen.",
        )?;
    }
    Ok(())
}
fn liste<'a>(v: &'a Value, k: &str) -> R<&'a [Value]> {
    v[k].as_array()
        .filter(|a| !a.is_empty())
        .map(Vec::as_slice)
        .ok_or_else(|| format!("STRUCT · {k} fehlt."))
}
fn zahl(v: &Value, k: &str) -> R<f64> {
    v[k].as_f64().ok_or_else(|| format!("STRUCT · {k} fehlt."))
}
fn text<'a>(v: &'a Value, k: &str) -> R<&'a str> {
    v[k].as_str()
        .filter(|s| da(s))
        .ok_or_else(|| format!("STRUCT · {k} fehlt."))
}
fn eins<'a>(v: &'a Value, k: &str, feld: &str, id: &str) -> R<&'a Value> {
    let mut it = liste(v, k)?.iter().filter(|m| m[feld] == id);
    let a = it.next().ok_or_else(|| format!("{id} fehlt in {k}."))?;
    ok(it.next().is_none(), "Doppelte Zuordnung im STRUCT-Bericht.")?;
    Ok(a)
}
fn prueffall(f: &Value, d: &Bemessung, as_mm: f64) -> R<()> {
    let m = &d.modell;
    let n = zahl(f, "n_ed_kn")?;
    let fy = m.fyk / m.gamma_s;
    let nr = (as_mm * fy + d.b * d.h * m.fck * m.alpha / m.gamma_c) / 1000.;
    let a = n / nr;
    let exp = if a <= 0.1 {
        1.
    } else if a <= 0.7 {
        1. + (a - 0.1) * 0.5 / 0.6
    } else {
        1.5 + (a - 0.7) * 0.5 / 0.3
    };
    let o = &f["massgebend"];
    let my = zahl(o, "my_ed_abs_knm")?;
    let mz = zahl(o, "mz_ed_abs_knm")?;
    let ry = zahl(&f["y"], "m_rd_knm")?;
    let rz = zahl(&f["z"], "m_rd_knm")?;
    let eta = (my / ry).powf(exp) + (mz / rz).powf(exp);
    ok(
        n > 0.
            && n < nr
            && gleich(nr, zahl(f, "n_rd_kn")?)
            && gleich(exp, zahl(f, "exponent")?)
            && gleich(
                zahl(f, "as_min_mm2")?,
                (m.grenzen.as_n * n * 1000. / fy).max(m.grenzen.as_ac * d.b * d.h),
            )
            && inhalt(zahl(o, "station_m")? * 1000., -1e-5, d.l + 1e-5)
            && ry > 0.
            && rz > 0.
            && my >= 0.
            && mz >= 0.
            && gleich(eta, zahl(o, "interaktion")?)
            && zahl(f, "obere_grenze")? + 1e-8 >= eta,
        "STRUCT · N–M-Referenz, Mindeststahl oder Interaktion widersprüchlich.",
    )
}
fn uebernehmen(
    p: &Plan,
    r: &Value,
    normal: &[u8],
    item: &Value,
    modell: &str,
    original: &str,
) -> R<Stuetze> {
    let id = text(item, "memberId")?;
    if let Some(m) = item["blocked"].as_str() {
        return Err(format!("STRUCT sperrt {id} · {m}"));
    }
    let anker: Option<Anker> = serde_json::from_value(item["planAnchor"].clone())
        .map_err(|e| format!("PLAN-Anker unvollständig · {e}"))?;
    let l = if let Some(a) = &anker {
        let ort = punkt(p, id, a, text(r, "run")?)?;
        // Die gemeinsame Laufprüfung erwartet zwei XY-Punkte. Für die lotrechte
        // Projektion ist beides der zuvor ausdrücklich bestätigte PLAN-Punkt.
        let teil = &p.teile[p.index(id).ok_or("PLAN-Objekt fehlt.")?];
        let projektion = Plan {
            ausgabesperre: p.ausgabesperre,
            bezug: p.bezug.clone(),
            modell: p.modell.clone(),
            pfad: p.pfad.clone(),
            name: p.name.clone(),
            revision_id: p.revision_id.clone(),
            aktiv: p.aktiv,
            ebenen: p.ebenen.clone(),
            hoehen: vec![],
            koerper: vec![],
            teile: vec![crate::plan::Bauteil {
                a: ort,
                b: ort,
                art: teil.art.clone(),
                dicke: teil.dicke,
                hoehe: teil.hoehe,
                token: teil.token.clone(),
                geschoss: teil.geschoss,
                bezug: teil.bezug.clone(),
            }],
        };
        Lauf::lesen(normal, &projektion, id, modell)?
    } else {
        Lauf::lesen(normal, p, id, modell)?
    };
    let t = eins(&r["system"], "teile", "id", id)?;
    let stab = eins(r, "memberResults", "memberId", id)?;
    let [a, b] = l.achse;
    let teil = &p.teile[p.index(id).ok_or("PLAN-Tragteil fehlt.")?];
    ok(
        p.ebenen
            .get(teil.geschoss)
            .is_some_and(|s| t["geschoss"] == *s)
            && ["kontur", "loecher", "aussparungen"]
                .iter()
                .all(|&k| t[k].is_null() || t[k].as_array().is_some_and(Vec::is_empty)),
        "Geschoss abweichend oder kein Vollquerschnitt.",
    )?;
    if let Some(q) = &anker {
        let wahl = match (q.kind.as_str(), q.point.as_str()) {
            ("LINE", "a") => "Anfang",
            ("LINE", "b") => "Ende",
            ("CIRCLE", "a") => "Mitte",
            _ => return Err("Unbekannter Punkt.".into()),
        };
        if let Some(h) = t.get("planpunkt") {
            ok(
                h["punkt"] == wahl && h["annahme"] == q.assumption,
                "STRUCT-System und Stützenanker widersprechen sich.",
            )?;
        }
    } else {
        ok(t["planpunkt"].is_null(), "PLAN-Anker im Ergebnis fehlt.")?;
    }

    ok(a[..2]==b[..2]&&b[2]>a[2]&&t["rolle"]=="Tragend"&&t["flaeche"]==false&&t["punkte"]==stab["axisM"]&&t["versatz"]==stab["offsetM"]&&t["bogen"].is_null()&&t["stahlprofil"].is_null()&&t["verhalten"].is_null()&&stab["sectionM"]==json!([t["b"],t["h"]])&&stab["localAxesXYZ"].is_array(),"Vertikale, aufsteigende und gerade STRUCT-Vollstütze mit übereinstimmenden Systemdaten erforderlich.")?;
    let mut m: Modell = serde_json::from_value(item["input"].clone())
        .map_err(|e| format!("STRUCT-Stützeneingabe · {e}"))?;
    let res = &item["result"];
    let key = std::mem::take(&mut m.bestaetigt);
    ok(
        !m.manuell
            && m.werte.is_empty()
            && key == hash(&("ec2-column-1", &l.run, id, &m))
            && res["stand"] == key,
        "Stützenangaben unbestätigt, manuell oder verändert.",
    )?;
    m.bestaetigt = key;
    let basis = &r["designBasis"];
    ok(
        basis["country"] == m.land && basis["region"] == m.region,
        "Land oder Region abweichend.",
    )?;
    let mut d = Bemessung {
        id: id.into(),
        b: zahl(t, "b")? * 1000.,
        h: zahl(t, "h")? * 1000.,
        l: (b[2] - a[2]) as f64,
        modell: m,
        faelle: vec![],
        lastquelle: format!("STRUCT {} · {}", l.run, text(basis, "basis")?),
    };
    let innen = d.modell.korb.einzug();
    let punkte = d.achsen(innen)?;
    let g = &res["geometrie"];
    let coords = liste(g, "staebe_ab_ecke_mm")?;
    let area = fl(d.modell.korb.d) * punkte.len() as f64;
    ok(
        gleich(zahl(g, "b_mm")?, d.b)
            && gleich(zahl(g, "h_mm")?, d.h)
            && gleich(zahl(g, "stahl_mm2")?, area)
            && gleich(zahl(g, "fyd_mpa")?, d.modell.fyk / d.modell.gamma_s)
            && gleich(
                zahl(g, "fcd_mpa")?,
                d.modell.alpha * d.modell.fck / d.modell.gamma_c,
            )
            && punkte.len() == coords.len(),
        "STRUCT · Querschnitt oder Material weicht ab.",
    )?;
    for (p, q) in punkte.iter().zip(coords) {
        ok(
            gleich(p[0], zahl(q, "y")?) && gleich(p[1], zahl(q, "z")?),
            "STRUCT · Stabposition weicht ab.",
        )?;
    }
    let daten = l
        .schnitte
        .as_ref()
        .ok_or("STRUCT-Schnittverläufe fehlen.")?;
    let mut count = 0;
    for k in liste(basis, "combinations")?
        .iter()
        .filter(|k| k["kind"] == "ULS_STR")
    {
        let name = text(k, "case")?;
        let f = eins(res, "faelle", "fall", name)?;
        prueffall(f, &d, area)?;
        // Beide wirksamen Höhen müssen zu den tatsächlich bemessenen Stabachsen passen.
        for (richtung, idx, h) in [("y", 1, d.h), ("z", 0, d.b)] {
            let i2 = punkte
                .iter()
                .map(|pt| (h / 2. - pt[idx]).powi(2))
                .sum::<f64>()
                / punkte.len() as f64;
            ok(
                gleich(zahl(&f[richtung], "d_mm")?, h / 2. + i2.sqrt()),
                "STRUCT · Wirksame Höhe widerspricht der angegebenen Stablage.",
            )?;
        }
        let samples = &daten
            .cases
            .iter()
            .find(|f| f.case == name)
            .ok_or("Schnittwerte zur Kombination fehlen.")?
            .samples;
        let mass = &f["massgebend"];
        let ort = zahl(mass, "station_m")?;
        let aktive = samples
            .windows(2)
            .find(|paar| {
                paar[0].element_index == paar[1].element_index
                    && paar[0].x_m - 1e-8 <= ort
                    && ort <= paar[1].x_m + 1e-8
                    && (if gleich(ort, paar[0].x_m) && paar[0].side == "right" {
                        mass["seite"] != "links"
                    } else if gleich(ort, paar[1].x_m) && paar[1].side == "left" {
                        mass["seite"] != "rechts"
                    } else {
                        true
                    })
            })
            .ok_or("Maßgebende Station außerhalb des gelieferten Elements.")?;
        let x = ort - aktive[0].x_m;
        let anteil = x / (aktive[1].x_m - aktive[0].x_m);
        let v = aktive[0].values;
        let w = aktive[1].values;
        let my = v[4] + x * (v[2] + 0.5 * anteil * (w[2] - v[2]));
        let mz = v[5] - x * (v[1] + 0.5 * anteil * (w[1] - v[1]));
        ok(
            gleich(zahl(mass, "my_knm")?, my) && gleich(zahl(mass, "mz_knm")?, mz),
            "Maßgebende Momente widersprechen dem STRUCT-Schnittverlauf.",
        )?;
        for s in samples {
            let [n, vy, vz, mt, my, mz] = s.values;
            ok(
                gleich(-n, zahl(f, "n_ed_kn")?),
                "Druckkraft widerspricht Schnittverlauf.",
            )?;
            d.faelle.push(Last {
                name: name.into(),
                x: s.x_m * 1000.,
                seite: format!("{} E{}", s.seite(), s.element_index),
                n: -n,
                vy,
                vz,
                mt,
                my,
                mz,
            });
        }
        count += 1;
    }
    ok(
        count > 0 && count == liste(res, "faelle")?.len() && d.faelle.len() <= 50000,
        "ULS_STR-Sätze fehlen, sind überzählig oder zu umfangreich.",
    )?;
    let mut hinweise: Vec<String> = serde_json::from_value(res["offen"].clone())
        .map_err(|_| "STRUCT · offene Punkte fehlen.")?;
    hinweise.extend(
        serde_json::from_value::<Vec<String>>(g["hinweise"].clone())
            .map_err(|_| "Geometriehinweise fehlen.")?,
    );
    if r["syntheticAssumptions"] == true {
        hinweise.push("Synthetische Prüfannahmen · keine Projektgeltung".into())
    }
    if let Some(a) = &anker {
        hinweise.push(format!("PLAN liefert nur den Punkt {} {} ({:.4}, {:.4}) m. Höhe, Profil und Aufstellung aus STRUCT · {}",a.kind,a.point,a.xy[0],a.xy[1],a.assumption));
    } else {
        hinweise.push("PLAN bestätigt Grundrissachse, eine Querschnittsseite und Höhe. Fußkote, zweite Seite, Verdrehung und Versatz mit STRUCT abgleichen.".into());
    }
    if !l.geprueft {
        hinweise.push("STRUCT-Analyse ungeprüft".into())
    }
    let mut q = Herkunft {
        anker,
        modell: modell.into(),
        snapshot: l.snapshot.clone(),
        run: l.run.clone(),
        datei: original.into(),
        achse: l.achse,
        versatz: l.versatz,
        basis: l.basis(),
        daten: d.clone(),
        ergebnis: res.clone(),
        schief: korbquer::lesen(item, &d, res)?,
        hinweise,
        stand: String::new(),
    };
    bezug(p, &q)?;
    q.stand = q.schluessel();
    Ok(Stuetze {
        daten: d,
        detail: Detail {
            innen,
            ..Default::default()
        },
        referenz: Some(q),
        ..Default::default()
    })
}
pub(super) fn lesen(p: &Plan, bytes: &[u8]) -> R<Eingabe> {
    ok(
        (p.pfad.is_some() || p.intern())
            && !p.eigen()
            && !p.bezug.beispiel
            && bytes.len() <= 64 * 1024 * 1024,
        "Reale geöffnete PLAN-Datei und STRUCT-Bericht bis 64 MiB erforderlich.",
    )?;
    aktuell(p)?;
    let doc: Value = serde_json::from_slice(bytes).map_err(|e| e.to_string())?;
    let hand = doc.pointer("/result/payload");
    let r = hand.unwrap_or(&doc);
    let c = &r["columnDesign"];
    let basis = &r["designBasis"];
    let norm = &r["system"]["norm"];
    let run = text(r, "run")?;
    ok(
        r["analysis"] == "linear"
            && c["schema"] == "kionov.column-design/1"
            && c["designApproved"] == false
            && c["run"] == run
            && basis["run"] == run
            && r["system"]["bestaetigt"] == run
            && norm["basis"] == basis["basis"]
            && norm["probe"] == r["syntheticAssumptions"]
            && norm["probe"].is_boolean(),
        "STRUCT · Lauf, Schema, Teststatus oder Bemessungsgrundlage widersprüchlich.",
    )?;
    let pr = &c["planReference"];
    let req = &doc["request"];
    let bez = if !pr.is_null() {
        pr
    } else {
        ok(
            hand.is_some(),
            "PLAN-Referenz fehlt. Lokaler STRUCT-Bericht ohne PLAN ist nicht importierbar.",
        )?;
        req
    };
    let modell = text(bez, "modelId")?;
    let b = &p.bezug;
    let snap = crate::planauftrag::snapshot(&b.projekt_id, modell, &b.revision, &b.digest);
    let passt = |v: &Value| {
        v["projectId"] == b.projekt_id
            && v["modelId"] == modell
            && v["revisionId"] == b.revision
            && v["snapshotHash"] == snap
    };
    ok(
        passt(bez)
            && p.modell.as_ref().is_none_or(|x| x == modell)
            && (hand.is_none() && req.is_null() || req["appId"] == "struct" && passt(req)),
        "Projekt, Modell, Auftrag, Revision oder Snapshot weicht ab.",
    )?;
    for t in [basis, norm, pr] {
        if !t.is_null() {
            ok(
                t["country"] == basis["country"]
                    && t["region"] == basis["region"]
                    && t["generation"] == 1,
                "EC2-Länderprofil oder Generation widersprüchlich.",
            )?;
        }
    }
    ok(
        pr.is_null() || pr["run"] == run,
        "planReference · Lauf abweichend.",
    )?;
    let items = liste(c, "members")?;
    ok(items.len() <= 128, "Mehr als 128 Stützen.")?;
    // Bestehende Laufprüfung auf einer privaten Kopie. Nur die beiden optionalen
    // Schlüssel dürfen aus der vorab vollständig geprüften Referenz stammen.
    let mut normal = r.clone();
    for m in normal["memberResults"]
        .as_array_mut()
        .ok_or("memberResults fehlt.")?
    {
        if !items.iter().any(|a| a["memberId"] == m["memberId"]) {
            continue;
        }
        for (k, x) in [("modelId", modell), ("snapshotHash", snap.as_str())] {
            if m[k].is_null() {
                ok(!pr.is_null(), "Modellbezug im Tragteil fehlt.")?;
                m[k] = json!(x)
            }
            ok(m[k] == x, "Tragteil und PLAN-Referenz widersprechen sich.")?;
        }
    }
    let daten = serde_json::to_vec(&normal).map_err(|e| e.to_string())?;
    let mut v = Eingabe::neu(p);
    let original = format!("sha256:{:x}", Sha256::digest(bytes));
    for item in items {
        v.liste.push(
            uebernehmen(p, r, &daten, item, modell, &original)
                .map_err(|e| format!("{} · {e}", item["memberId"]))?,
        );
    }
    v.pruefen(p)?;
    Ok(v)
}

fn punkt(p: &Plan, id: &str, a: &Anker, run: &str) -> R<crate::plan::Pt> {
    let teil = &p.teile[p.index(id).ok_or("PLAN-Bezug fehlt.")?];
    let ort=match (a.kind.as_str(),teil.art.as_str(),a.point.as_str()){
("LINE","Linie","a")|("CIRCLE","Kreis","a")=>teil.a,
("LINE","Linie","b")=>teil.b,
_=>return Err("Nur Anfang oder Ende einer Linie und Mittelpunkt eines Kreises sind als bestätigter Punkt zulässig.".into())
};
    ok(
        a.run == run
            && (8..=2048).contains(&a.assumption.trim().chars().count())
            && a.assumption.chars().any(char::is_alphabetic)
            && teil.laenge() > 1e-8
            && dist([ort.x, ort.y], a.xy) < 1e-8,
        "PLAN-Punkt, Lauf oder bestätigte Idealisierung abweichend.",
    )?;
    Ok(ort)
}
pub(super) fn bezug(p: &Plan, r: &Herkunft) -> R<()> {
    let d = &r.daten;
    let [a, b] = r.achse;
    ok(
        a[..2] == b[..2] && b[2] > a[2] && gleich(d.l, b[2] as f64 - a[2] as f64),
        "Stützenachse oder Höhe widersprüchlich.",
    )?;
    if let Some(anker) = &r.anker {
        let ort = punkt(p, &d.id, anker, &r.run)?;
        ok(
            r.versatz == [0; 3],
            "Punktbezug erfordert eine unversetzte Achse.",
        )?;
        for (i, x) in [ort.x, ort.y].into_iter().enumerate() {
            ok(
                gleich(x * 1000., a[i] as f64 + r.versatz[i] as f64)
                    && gleich(x * 1000., a[i] as f64),
                "Bestätigter Punkt weicht vom tatsächlichen Stützenfuß ab.",
            )?;
        }
    } else {
        let t = &p.teile[p.index(&d.id).ok_or("PLAN-Stütze fehlt.")?];
        ok(
            t.art == "Stütze"
                && gleich(t.hoehe * 1000., d.l)
                && (gleich(t.dicke * 1000., d.b) || gleich(t.dicke * 1000., d.h))
                && [t.a, t.b].iter().all(|ort| {
                    gleich(ort.x * 1000., a[0] as f64) && gleich(ort.y * 1000., a[1] as f64)
                }),
            "PLAN-Stütze, Höhe oder Profilbreite stimmt nicht mit STRUCT überein.",
        )?;
    }
    Ok(())
}

/// Ausschließlich bereits gelesene, laufgebundene Referenzen zusammenführen.
/// Die Vorschau arbeitet auf einer Kopie, ein Fehler lässt den Bestand unverändert.
pub(super) fn abgleich(p: &Plan, alt: &Eingabe, neu: &Eingabe) -> R<Eingabe> {
    alt.pruefen(p)?;
    neu.pruefen(p)?;
    let mut ziel = alt.clone();
    for s in &neu.liste {
        let id = &s.daten.id;
        let a = ziel
            .liste
            .iter_mut()
            .find(|q| q.daten.id == *id)
            .ok_or_else(|| format!("{id} · Kein vorhandener Korb für die Aktualisierung."))?;
        let bisher = a
            .referenz
            .as_ref()
            .ok_or_else(|| format!("{id} · Manuelle Eingabe ohne STRUCT-Ursprung."))?;
        let quelle = s.referenz.as_ref().ok_or("Neue STRUCT-Referenz fehlt.")?;
        ok(
            !a.sonderfall() && !s.sonderfall(),
            &format!("{id} · Schlossstäbe oder Stöße erfordern eine gesonderte Bemessung."),
        )?;
        ok(
            bisher.daten.id == *id
                && bisher.run == quelle.run
                && bisher.modell == quelle.modell
                && bisher.snapshot == quelle.snapshot
                && bisher.anker == quelle.anker
                && bisher.achse == quelle.achse
                && bisher.versatz == quelle.versatz
                && bisher.basis == quelle.basis,
            &format!("{id} · Lauf, PLAN-Punkt, Lage oder Achsen abweichend."),
        )?;
        // Aus der Ursprungsbemessung dürfen nur die in REBAR verlegten Korbdaten
        // verändert zurückkehren. Die globale Schnittrechnung bleibt identisch.
        let mut erwartet = bisher.daten.clone();
        erwartet.modell.korb = a.daten.modell.korb.clone();
        ok(erwartet==a.daten,&format!("{id} · Lokales Profil, Material, Bemessungsannahmen oder Lasten vom Ursprung abweichend."))?;
        erwartet.modell.korb.innen = (a.detail.innen > 0.).then_some(a.detail.innen);
        erwartet.modell.bestaetigt = quelle.daten.modell.bestaetigt.clone();
        ok(s.deckungsgleich(quelle)&&erwartet==quelle.daten&&a.detail.innen==quelle.daten.modell.korb.einzug(),
&format!("{id} · Bemessungsgrundlage, Korb, Raster oder Einrückung passen nicht zur verlegten Bewehrung."))?;
        let punkte = a.daten.achsen(a.detail.innen)?;
        let soll = liste(&quelle.ergebnis["geometrie"], "staebe_ab_ecke_mm")?;
        ok(
            punkte.len() == soll.len()
                && punkte.iter().zip(soll).all(|(p, q)| {
                    q["y"].as_f64().is_some_and(|x| gleich(p[0], x))
                        && q["z"].as_f64().is_some_and(|x| gleich(p[1], x))
                }),
            &format!("{id} · Anzahl oder Koordinaten der Stäbe weichen ab."),
        )?;
        a.daten = quelle.daten.clone();
        a.referenz = Some(quelle.clone());
        a.stand.clear();
        a.pruefung.clear();
    }
    Ok(ziel)
}
