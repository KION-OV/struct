use super::*;
fn bez(v: &V) -> String {
    let ort = &v["ort"];
    let mut t = format!("<b>{}</b> · {}", txt(&v["wert"]), txt(&ort["name"]));
    if ort["x_m"].is_number() {
        let _ = write!(t, " · x {} m", txt(&ort["x_m"]));
    }
    if ort["seite"].as_str().is_some_and(|s| !s.is_empty()) {
        let _ = write!(t, " · {}", txt(&ort["seite"]));
    }
    t
}
fn ort(v: &V) -> String {
    let o = &v["ort"];
    format!(
        "{} · {} {}<br>{} m<br>{}",
        bez(v),
        txt(&o["art"]),
        txt(&o["index"]),
        txt(&o["punkt_m"]),
        txt(&o["gleichzeitig"])
    )
}
fn kontrollwert(a: &V, b: &V) -> String {
    if b.is_null() {
        return "–".into();
    }
    let mut t = bez(b);
    if b["ort"]["name"] != a["ort"]["name"] {
        t.push_str("<br>Fallwechsel")
    }
    let d = seq(&a["ort"]["punkt_m"])
        .iter()
        .zip(seq(&b["ort"]["punkt_m"]))
        .filter_map(|(p, q)| Some((p.as_f64()? - q.as_f64()?).powi(2)))
        .sum::<f64>()
        .sqrt();
    if d > 1e-6 {
        let _ = write!(t, "<br>Ortswechsel {} m", dez(d));
    }
    t
}
fn einheit(k: &str, a: &str) -> &'static str {
    match k {
        "schale" | "schalenrand" if a.contains('M') => "kNm/m",
        "schale" | "schalenrand" => "kN/m",
        "sehne" | "verschiebung" => "mm",
        _ if a.contains('M') => "kNm",
        _ => "kN",
    }
}
pub(super) fn ausgabe(d: &V, out: &mut String) -> R<()> {
    let v = &d["memberEnvelopes"];
    if v.is_null() {
        return Ok(());
    }
    let z = &d["meshStudy"];
    let f = &z["memberEnvelopes"];
    let ok = |q: &V, run: &V| {
        q["schema"] == "kionov.member-envelopes/1"
            && q["run"] == *run
            && q["designApproved"] == false
    };
    if !ok(v, &d["run"]) || z.is_object() && !ok(f, &z["comparisonRun"]) {
        return Err("Bauteilverzeichnis gehört zu einem anderen Lauf.".into());
    }
    let teile = v["members"]
        .as_object()
        .ok_or("Bauteilverzeichnis fehlt.")?;
    titel(
        out,
        "bauteilwerte",
        "Schnittgrößen und Verformungen je Bauteil",
    );
    out.push_str("<p>Alle tragenden FE-Teile, gruppiert nach Geschoss. Bei geteilten Profilen steht das Original bei den Teilflächen. Die Zahl und der Fall gehören jeweils nur zu dieser einen Extremstelle. Kein Mischen unterschiedlicher Orte oder Fälle. Die Zeile im Kontrollnetz bezieht sich auf dessen eigenes Extremum.</p>");
    let mut liste = teile.iter().collect::<Vec<_>>();
    liste.sort_by_key(|(id, t)| (t["storey"].as_str().unwrap_or(""), id.as_str()));
    let rollen = seq(&d["responseChecks"]["members"])
        .iter()
        .filter_map(|x| Some((x["memberId"].as_str()?, &x["meshCriteriaMet"])))
        .collect::<std::collections::BTreeMap<_, _>>();
    out.push_str("<p>Übersicht über die charakteristische Senkung und die Tragfähigkeitsschnittgrößen. Für Flächen in den Elementmitten gelten Hauptmoment und Querkraftbetrag. Für Stäbe werden die vorzeichenbehafteten Werte mit dem größten Betrag von My bzw. Vz gezeigt. Die übrigen Komponenten stehen beim Bauteil. Die Verschiebung bezieht sich auf das globale System.</p>");
    tabelle(
        out,
        "Geschoss und Bauteil|Art|GZG min. uz [mm]|GZT Moment|GZT Querkraft|Netzprüfung",
    );
    for (i, (id, t)) in liste.iter().enumerate() {
        let g = &t["response"]["familien"];
        let a = &g["ULS_STR"];
        let u = &g["SLS_CHAR"]["verschiebung"]["uz"]["min"];
        let schale = a["schale"]["|Q|"].is_object();
        let k = if schale { "schale" } else { "stab" };
        let sp = |z: &str| {
            let p = &a[k][z];
            if !p.is_object() {
                return "offen".into();
            }
            let min = p["min"]["wert"].as_f64().unwrap_or(0.).abs()
                > p["max"]["wert"].as_f64().unwrap_or(0.).abs();
            let y = if min { &p["min"] } else { &p["max"] };
            format!("{} {}", bez(y), einheit(k, z))
        };
        zeile(
            out,
            &[
                format!("{} · <a href='#bt-{i}'>{}</a>", txt(&t["storey"]), esc(id)),
                txt(&t["material"]),
                if u.is_object() {
                    bez(u)
                } else {
                    "offen".into()
                },
                sp(if schale { "|M₁,₂|max" } else { "My" }),
                sp(if schale { "|Q|" } else { "Vz" }),
                if rollen.get(id.as_str()).is_some_and(|x| **x == true) {
                    "Projektziele eingehalten".into()
                } else {
                    "offen".into()
                },
            ],
        );
    }
    ende(out);
    out.push_str("<p>Die Vektoren enthalten die jeweils gleichzeitigen Werte. Stab lokal N, Vy, Vz, Mt, My, Mz. Schale lokal Nx, Ny, Nxy, Mx, My, Mxy, Qx, Qy. Verschiebung global ux, uy, uz in mm. Für das Netz und den Lastabtrag sind die gesonderten Kontrollschnitte maßgeblich. Eine Lagerreaktion gehört dem gesamten gemeinsamen Knoten, auch wenn sie in mehreren Bauteilauszügen vorkommt.</p>");
    for (i, (id, t)) in liste.into_iter().enumerate() {
        let q = &t["response"];
        let f = &f["members"][id]["response"];
        if q["bezug"].as_str() != Some(id.as_str()) || z.is_object() && f["bezug"] != q["bezug"] {
            return Err(format!("{id} · Bauteilbezug der Hüllen fehlt."));
        }
        let _ = write!(
            out,
            "<details id='bt-{i}'><summary>{} · {} · {} · {} Elemente</summary>",
            txt(&t["storey"]),
            esc(id),
            txt(&t["material"]),
            txt(&t["elements"])
        );
        if t["parent"].is_string() {
            let _ = write!(out, "<p>PLAN-Körper {}</p>", txt(&t["parent"]));
        }
        if !seq(&q["offen"]).is_empty() {
            let _ = write!(out, "<p class='warn'>{}</p>", txt(&q["offen"]));
        }
        for (art, a) in q["familien"]
            .as_object()
            .ok_or("Typen der Hüllen fehlen.")?
        {
            let _ = write!(out, "<h4>{}</h4>", esc(crate::bauwerkslauf::titel(art)));
            if let Some(werte) = d["meshStudy"]["ziel"]["memberFamilies"][id][art].as_object() {
                tabelle(
                    out,
                    "Netzvergleich|Fall und Komponente|Betrag Δ|Grenze|Darüber|Paare",
                );
                for (typ, w) in werte {
                    zeile(
                        out,
                        &[
                            esc(typ),
                            format!("{} · {}", txt(&w["case"]), txt(&w["component"])),
                            format!("{} {}", txt(&w["absoluteDifference"]), txt(&w["unit"])),
                            txt(&w["limit"]),
                            if w["limit"].is_number() {
                                txt(&w["exceeded"])
                            } else {
                                "offen".into()
                            },
                            txt(&w["comparisons"]),
                        ],
                    );
                }
                ende(out);
            }
            tabelle(out,"Größe|Min. und gleichzeitiger Vektor|Max. und gleichzeitiger Vektor|Kontrolle min.|Kontrolle max.");
            for (typ, bez) in [
                ("stab", "Stab"),
                ("schale", "Schalenmitte"),
                ("schalenrand", "Querkraft an Ecken, Momente an Kantenmitten"),
                ("verschiebung", "global"),
                ("sehne", "Stabsehne"),
                ("auflager", "Lagerknoten"),
            ] {
                let Some(z) = a[typ].as_object() else {
                    continue;
                };
                for (n, p) in z {
                    let b = &f["familien"][art][typ][n];
                    for j in ["min", "max"] {
                        let h = &p[j]["ort"];
                        let k = h["fall"].as_u64().ok_or("Hülle ohne Fallnummer.")? as usize;
                        if h["bauteil"].as_str() != Some(id.as_str()) || d["cases"][k] != h["name"]
                        {
                            return Err(format!("{id} · Falsche Zuordnung in der Bauteilhülle."));
                        }
                    }
                    zeile(
                        out,
                        &[
                            format!("{bez} · {} [{}]", esc(n), einheit(typ, n)),
                            ort(&p["min"]),
                            ort(&p["max"]),
                            kontrollwert(&p["min"], &b["min"]),
                            kontrollwert(&p["max"], &b["max"]),
                        ],
                    );
                }
            }
            ende(out);
            begrenzen(out)?;
        }
        out.push_str("</details>");
    }
    Ok(())
}
