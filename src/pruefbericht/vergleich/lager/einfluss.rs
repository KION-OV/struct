//! Streng getrennte Modellvariation. Der Bericht behält beide Netzstufen
//! und die Werte vor der Differenzbildung. Kein Gegenrechnen der Lastfälle.
use super::*;

fn lage(x: &V) -> String {
    format!(
        "{} · ({}) m · {} {}",
        txt(&x["value"]),
        txt(&x["xyzM"]),
        txt(&x["source"]),
        txt(&x["index"])
    )
}

pub(super) fn ausgabe(d: &V, z: &V, out: &mut String) -> R<()> {
    let b = &z["supportSensitivity"];
    let v = &d["system"]["kontrollnetz"]["lagerbild"];
    if b.is_null() && v.is_null() {
        return Ok(());
    }
    let h = &b["supportBalance"];
    let a = &z["supportBalance"];
    let f = seq(&b["cases"]);
    let namen = seq(&d["cases"]);
    if b["schema"] != "kionov.support-sensitivity/1"
        || b["designApproved"] != false
        || h["designApproved"] != false
        || !v.is_object()
        || b["basis"] != v["zuordnung"]
        || b["name"] != v["name"]
        || b["primaryRuns"][0] != z["run"]
        || b["primaryRuns"][1] != z["comparisonRun"]
        || f.len() != namen.len()
        || seq(&h["cases"]).len() != namen.len()
        || seq(&a["cases"]).len() != namen.len()
    {
        return Err("Lagerungsvariante ohne geeigneten Rechenstand oder Beleg.".into());
    }
    let quelle: crate::netzpruefung::kontrolle::Lagerbild =
        serde_json::from_value(v.clone()).map_err(|e| e.to_string())?;
    for i in 0..2 {
        if b["variantRuns"][i]
            != crate::system::hash(&("kionov.support-assumption/1", &b["primaryRuns"][i], &quelle))
        {
            return Err("Prüfwert der zweiten Lagerannahme abweichend.".into());
        }
    }
    titel(
        out,
        "lagerannahme",
        "Einfluss der Lagerung auf das Gesamtmodell",
    );
    let _=write!(out,"<p><b>A</b> ist das untersuchte Tragwerk. <b>B · {}</b> ist die gesonderte Vergleichsrechnung. {} </p><p>Knoten, Bauteile, Lasten, Kombinationen und Bettungen sind auf derselben Netzstufe identisch. Variabel sind Punktlager, Linienlager und Auflagerflächen. Δ Lager = B − A. Δ Netz = Kontrolle − Grundnetz. Die Wechselwirkung ist die Änderung von Δ Lager zwischen beiden Netzen.</p>",txt(&b["name"]),txt(&b["basis"]));
    for (i, name) in ["B · Grundnetz", "B · Kontrollnetz"]
        .into_iter()
        .enumerate()
    {
        crate::pruefbericht::kontrollschnitt::polster(
            d,
            &b["variantPads"][i],
            &v["flaechen"],
            out,
            name,
        )?;
        crate::pruefbericht::kontrollschnitt::schub::felder(
            d,
            &b["variantShearRecovery"][i],
            &b["variantRuns"][i],
            out,
            name,
        )?;
        for z in seq(&b["variantLines"][i]) {
            crate::pruefbericht::kontrollschnitt::schub::linie(d, z, out)?;
        }
    }
    out.push_str("<p class='warn'>Keine Übernahme von B in Bemessung oder Freigabe. Die Größe des Lagereffekts ist keine numerische Toleranz. Bei negativen vertikalen Auflagerkräften ist die Rückhaltung zu prüfen.</p>");
    let _=write!(out,"<p>Freiheitsgrade je Grund- und Kontrollnetz, zuerst A und dann B · {}<br>Bezugsstände B · {}</p>",txt(&b["equations"]),txt(&b["variantRuns"]));
    tabelle(out, "Lager in B|Lage in m|Fest|Steifigkeiten|Zuordnung");
    for (i, p) in seq(&v["punkte"]).iter().enumerate() {
        zeile(
            out,
            &[
                format!("P{} · XYZ, Rx, Ry, Rz", i + 1),
                txt(&p["ort"]),
                txt(&p["fix"]),
                format!("{} · kN/m, kNm/rad", txt(&p["feder"])),
                txt(&b["basis"]),
            ],
        );
    }
    for p in seq(&v["linien"]) {
        zeile(
            out,
            &[
                format!("{} · XYZ", txt(&p["name"])),
                format!("{} → {}", txt(&p["a"]), txt(&p["b"])),
                txt(&p["fix"]),
                format!("{} · kN/m²", txt(&p["feder"])),
                format!("{} · {}", txt(&p["id"]), txt(&p["beleg"])),
            ],
        );
    }
    ende(out);
    for o in seq(&b["open"]).iter().chain(seq(&h["open"])) {
        let _ = write!(out, "<p class='warn'>{}</p>", txt(o));
    }
    if h["inputLimits"].is_object() {
        let _=write!(out,"<p>Netzvergleich B · {} Lagerkomponenten über den Projektgrenzen. Für beide Annahmen gelten dieselben Grenzen.</p>",txt(&h["exceeded"]));
    } else {
        out.push_str("<p>Numerische Toleranzen fehlen.</p>");
    }
    let mut umfang = 0;
    for (k, c) in f.iter().enumerate() {
        let pa = &a["cases"][k];
        let pb = &h["cases"][k];
        if c["case"] != namen[k]
            || c["case"] != pa["case"]
            || c["case"] != pb["case"]
            || c["family"] != pa["family"]
            || c["family"] != pb["family"]
            || seq(&c["sections"]).len() != seq(&pa["cuts"]).len()
            || seq(&c["sections"]).len() != seq(&pb["cuts"]).len()
            || seq(&c["responses"]).len() != 2
        {
            return Err(
                "Abweichende Fälle, Schnittlagen oder Netzstufen in der Lagerstudie.".into(),
            );
        }
        umfang += 64 + seq(&h["groups"]).len() * 3 + seq(&c["sections"]).len() * 10;
        if umfang > 25000 {
            let _=write!(out,"<p>Druckauszug mit {k} von {} Fällen. Vollständige Ergebnisse unter meshStudy.supportSensitivity.</p>",f.len());
            break;
        }
        let _ = write!(out, "<h3>{} · {}</h3>", txt(&c["case"]), txt(&c["family"]));
        for (i, g) in seq(&c["sections"]).iter().enumerate() {
            let (x, y) = (&pa["cuts"][i], &pb["cuts"][i]);
            if g["primary"] != x["internal"]
                || g["variant"] != y["internal"]
                || g["name"] != x["name"]
                || g["name"] != y["name"]
                || g["originM"] != x["originM"]
                || g["originM"] != y["originM"]
            {
                return Err("Schnittbezug im Variantenvergleich abweichend.".into());
            }
            let _ = write!(
                out,
                "<h4>{} · {}</h4>",
                bezug(g),
                if g["geometric"] == true {
                    "Geometrischer Freischnitt"
                } else {
                    "Knotenseite"
                }
            );
            kopf_lager(out);
            for (typ, key) in [
                ("A", "primary"),
                ("B", "variant"),
                ("Δ Lager", "modelDifference"),
            ] {
                let [r, s] = paar(&g[key])?;
                kraft(out, format!("{typ} · Grundnetz"), &r);
                kraft(out, format!("{typ} · Kontrolle"), &s);
                kraft(
                    out,
                    if key == "modelDifference" {
                        "Wechselwirkung".into()
                    } else {
                        format!("{typ} · Δ Netz")
                    },
                    &delta(&g[key])?,
                );
            }
            ende(out);
        }
        out.push_str("<h4>Lagerreaktionen B</h4>");
        reaktionen(out, h, pb)?;
        tabelle(
            out,
            "Netz|Min. uz A [mm]|Min. uz B [mm]|Min. Knoten-Rz B [kN]|Bilanzreste A / B",
        );
        for (i, p) in seq(&c["responses"]).iter().enumerate() {
            let r = &p["variantVerticalMin"];
            zeile(
                out,
                &[
                    ["Grundnetz", "Kontrolle"][i].into(),
                    lage(&p["lowestZ"][0]),
                    lage(&p["lowestZ"][1]),
                    if r.is_null() { "—".into() } else { lage(r) },
                    txt(&p["residual"]),
                ],
            );
        }
        ende(out);
        out.push_str("<p>Ort des größten absoluten Unterschieds je Komponente und Netz. Bei Stäben gilt das positive x-Ufer. Bei Schalen werden die Eckwerte jedes einzelnen Dreiecks verglichen.</p>");
        tabelle(out, "Netz|Größe|A|B|B − A|Ort in m und Element");
        for (i, p) in seq(&c["responses"]).iter().enumerate() {
            for (n, t) in p["differences"]
                .as_object()
                .ok_or("Variantenvergleich ohne Messwerte.")?
            {
                zeile(
                    out,
                    &[
                        ["Grundnetz", "Kontrolle"][i].into(),
                        format!("{} [{}]", esc(n), txt(&t["unit"])),
                        txt(&t["primary"]),
                        txt(&t["variant"]),
                        txt(&t["change"]),
                        format!(
                            "{} · ({}) · {} {} {}",
                            txt(&t["memberId"]),
                            txt(&t["xyzM"]),
                            txt(&t["source"]),
                            txt(&t["index"]),
                            txt(&t["side"])
                        ),
                    ],
                );
            }
        }
        ende(out);
        begrenzen(out)?;
    }
    Ok(())
}
