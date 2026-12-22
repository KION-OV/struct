use super::*;
// Die Fachmodule liefern ihre eigenen Geltungsgrenzen. Hier werden weder
// Ausnutzungen aus unterschiedlichen Verfahren verrechnet noch Freigaben ergänzt.
const BEREICHE: &[(&str, &str, &str)] = &[
    ("loadDerivations", "EC1 · Lastableitung", ""),
    ("lineSupports", "Modell · Linienlager", "lines"),
    (
        "elasticBuckling",
        "Gesamtmodell · Kritischer Lastfaktor",
        "",
    ),
    ("columnDesign", "EC2 · Stahlbetonstützen", "members"),
    ("concreteBeamDesign", "EC2 · Stahlbetonträger", "members"),
    ("coldFormedSteelDesign", "EC3 · Kaltprofile", "members"),
    ("concreteWallDesign", "EC2 · Stahlbetonwände", "walls"),
    ("strutTieDesign", "EC2 · D-Bereiche und Knoten", "models"),
    ("prestressDesign", "EC2 · Spannbeton", "beams"),
    (
        "concreteFireDesign",
        "EC2 · Stahlbeton im Brandfall",
        "checks",
    ),
    ("steelDesign", "EC3 · Stahlbau", "members"),
    ("plateGirderDesign", "EC3 · Blechträger", "members"),
    ("steelColumnBases", "EC3 und EC2 · Stützenfüße", "members"),
    ("steelFireDesign", "EC3 · Stahl im Brandfall", "members"),
    ("steelConnections", "EC3 · Stahlanschlüsse", "joints"),
    ("compositeDesign", "EC4 · Verbundbau", "members"),
    ("timberFireDesign", "EC5 · Holz im Brandfall", "members"),
    ("timberDesign", "EC5 · Holzbau", "members"),
    ("timberConnections", "EC5 · Holzanschlüsse", "joints"),
    ("timberFloorDesign", "EC5 · Holzdecken", "floors"),
    ("timberWallDesign", "EC5 · Holztafelwände", "walls"),
    ("timberCltDesign", "EC5 · Brettsperrholz", "panels"),
    (
        "timberDetails",
        "EC5 · Ausklinkungen, Durchbrüche und Querzug",
        "members",
    ),
    ("masonryDesign", "EC6 · Mauerwerk", "walls"),
    ("foundationDesign", "EC7 · Gründung", "foundations"),
    ("retainingWallDesign", "EC7 · Stützwand", "walls"),
    ("pileFoundationDesign", "EC7 · Pfahlgruppen", "foundations"),
    ("steelFatigueDesign", "EC3 · Ermüdung", "members"),
    (
        "plateBedding",
        "Bodenplatte · Federkräfte, Druck und Setzung",
        "plates",
    ),
    ("groundDesign", "EC7 · Setzungen und Grundwasser", ""),
    ("seismicDesign", "EC8 · Erdbeben", ""),
    ("aluminiumDesign", "EC9 · Aluminium", "members"),
];
fn eintraege<'a>(v: &'a V, k: &str) -> &'a [V] {
    if k.is_empty() {
        if v.is_array() {
            seq(v)
        } else if v.is_object() {
            std::slice::from_ref(v)
        } else {
            &[]
        }
    } else {
        seq(&v[k])
    }
}
fn kennung(v: &V) -> String {
    let mut ids = Vec::new();
    for k in ["id", "jointId", "memberId", "object", "name"] {
        if let Some(x) = v[k].as_str().filter(|x| !x.is_empty()) {
            if !ids.contains(&x) {
                ids.push(x)
            }
        }
    }
    esc(&ids.join(" · "))
}
fn probleme<'a>(v: &'a V, p: &mut BTreeSet<&'a str>, flags: &mut bool) {
    match v {
        V::Array(l) => {
            for x in l {
                probleme(x, p, flags)
            }
        }
        V::Object(m) => {
            for (k, x) in m {
                match k.as_str() {
                    "blocked"
                    | "block"
                    | "error"
                    | "offen"
                    | "fehler"
                    | "ueberschritten"
                    | "warnings"
                    | "open"
                    | "issues"
                    | "errors"
                    | "hinweise"
                    | "exceeded"
                    | "familiesWithoutUnblockedCase"
                    | "casesToReview" => {
                        if *x == true || !seq(x).is_empty() {
                            *flags = true
                        }
                        for a in std::iter::once(x).chain(seq(x)) {
                            if let Some(t) = a.as_str().filter(|t| !t.trim().is_empty()) {
                                p.insert(t);
                            }
                        }
                    }
                    "criteriaMet" if *x == false => *flags = true,
                    "ausnutzung" | "utilization" if x.as_f64().is_some_and(|x| x > 1.) => {
                        *flags = true
                    }
                    "input" | "eingabe" => continue,
                    _ => {}
                }
                probleme(x, p, flags)
            }
        }
        _ => {}
    }
}
pub(super) fn uebersicht(d: &V, out: &mut String) -> R<()> {
    titel(out, "nachweise", "Nachweisübersicht");
    out.push_str("<p>Die Liste erfasst die im Rechenlauf vorhandenen Fachmodule. Der Eintrag „nicht angesetzt“ sagt nichts darüber aus, ob der Nachweis erforderlich ist. Blockierte und offene Nachweise vor einer Verwendung klären. Die Ergebnisse der Bewehrungsplanung sind getrennt zu prüfen.</p>");
    tabelle(out, "Bereich|Objekt|Bearbeitungsstand und Hinweise");
    for &(k, name, feld) in BEREICHE {
        let daten = eintraege(&d[k], feld);
        if daten.is_empty() {
            let status = if d[k].is_null() {
                "Nicht angesetzt"
            } else {
                "Eingabe ohne ausgewiesenen Nachweis"
            };
            zeile(out, &[name.into(), "–".into(), status.into()]);
            continue;
        }
        for v in daten {
            let mut hinweise = BTreeSet::new();
            let mut pruefen = false;
            probleme(v, &mut hinweise, &mut pruefen);
            let block = v["block"].is_string() || v["blocked"].is_string();
            let status = if block {
                "<span class='problem'>Berechnung gesperrt</span>"
            } else if pruefen || !hinweise.is_empty() {
                "<span class='problem'>Prüfbedarf</span>"
            } else {
                "Ergebnisdaten vorhanden"
            };
            let _ = write!(
                out,
                "<tr><td><a href='#{k}'>{name}</a></td><td>{}</td><td>{status}</td></tr>",
                kennung(v)
            );
            for x in hinweise {
                let _ = write!(out, "<tr><td></td><td colspan='2'>{}</td></tr>", esc(x));
            }
            begrenzen(out)?;
        }
    }
    ende(out);
    Ok(())
}
fn wort(k: &str) -> String {
    match k {
        "input" => "Eingabe",
        "blocked" | "block" => "Gesperrt",
        "result" => "Ergebnis",
        "memberId" => "Bauteil",
        "jointId" => "Anschluss",
        "wallId" => "Wand",
        "scope" => "Anwendungsbereich",
        "status" => "Status",
        "object" => "Objekt",
        "cases" | "faelle" => "Lastfälle",
        "fall" | "case" => "Fall",
        "criteriaMet" => "Kriterien erfüllt",
        "kind" => "Art",
        "contributions" => "Beiträge",
        "loadCase" => "Lastfall",
        "source" => "Herkunft",
        "issues" | "warnings" => "Hinweise",
        "exceeded" | "ueberschritten" => "Überschritten",
        "designApproved" => "Bemessungsfreigabe",
        "units" => "Einheiten",
        "coverage" => "Abdeckung",
        "generation" => "Normgeneration",
        "utilization" => "Ausnutzung",
        "node" => "Knoten",
        "reactionXYZ" => "Reaktion XYZ",
        "maxima" => "Maxima",
        "run" => "Rechenstand",
        "atBaseLocal" => "An der Sohle, lokal",
        "atBaseExcludesFootingCoverWater" | "oberbau_allein" => {
            "Ohne Fundamentgewicht, Überdeckung und Sohlenwasser"
        }
        "sourceCombination" => "Kombination im Gesamtmodell",
        "familiesWithoutUnblockedCase" => "Ausstehende Nachweisgruppen",
        "netCompressionKN" => "Resultierende Druckkraft [kN]",
        "concreteCoverUpliftKN" => "Eigengewicht · Erdauflast · Auftrieb [kN]",
        "additionalCompressionKN" => "Zusatzdruckkraft [kN]",
        "contact" => "Sohldruck",
        "casesToReview" => "Zu prüfende Fälle",
        "design" => "Bemessung",
        "gross" => "Brutto",
        "surchargeEffectiveKPa" => "Effektive Auflast [kPa]",
        "settlement" => "Setzung",
        "bearing" => "Grundbruch",
        "sliding" => "Gleiten",
        "equilibrium" => "Gleichgewicht",
        "factors" => "Faktoren",
        "planReference" => "PLAN-Bezug",
        "planAnchor" => "Position aus der PLAN-Zeichnung",
        "xyM" => "X / Y [m]",
        "assumption" => "Begründung der Idealisierung",
        "limits" => "Grenzen",
        "checks" => "Prüfungen",
        "edgeMarginKNm" => "Differenz zum Kippmoment [kNm]",
        "gzg" => "Gebrauchstauglichkeit",
        "gzt" => "Tragfähigkeit",
        "seismicDesign" => "Erdbeben",
        "alphaCr" => "Kritischer Lastfaktor αcr",
        "comparison" => "Einordnung",
        "finding" => "Bewertung",
        "threshold" => "Grenzwert",
        "confirmedRun" => "Bestätigter Rechenstand",
        "limitations" => "Anwendungsgrenzen",
        "normalization" => "Normierung",
        "reverse" => "Lastumkehr",
        "method" => "Verfahren",
        "accuracy" => "Genauigkeit",
        "modalWork" => "Anteile der modalen Arbeit",
        "massSources" => "Massenansätze",
        "nodeMassT" => "Knotenmassen [t]",
        "movingMassT" => "Schwingende Massen [t]",
        "fixedMassT" => "Gebundene Massen [t]",
        "limit" => "Grenze",
        "pointM" => "Ort [m]",
        "reason" => "Begründung",
        "globalAction" => "Globale Einwirkung",
        _ => {
            let mut s = String::new();
            for c in k.chars() {
                if c == '_' {
                    s.push(' ')
                } else if s.is_empty() {
                    s.extend(c.to_uppercase())
                } else {
                    if c.is_uppercase() {
                        s.push(' ')
                    }
                    s.push(c)
                }
            }
            return esc(&s);
        }
    }
    .into()
}
fn daten(out: &mut String, v: &V, gruppe: &str) -> R<()> {
    match v {
        V::Object(a) => {
            let mut zeilen = Vec::new();
            let mut kinder = Vec::new();
            for (k, v) in a {
                if v.is_null()
                    || v.as_str() == Some("")
                    || v.as_array().is_some_and(Vec::is_empty)
                    || v.as_object().is_some_and(serde_json::Map::is_empty)
                {
                    continue;
                }
                if v.is_object()
                    || v.is_array()
                        && (seq(v).len() > 18
                            || seq(v).iter().any(|q| q.is_object() || q.is_array()))
                {
                    kinder.push((wort(k), v))
                } else {
                    zeilen.push(format!("<b>{}</b> {}", wort(k), txt(v)))
                }
            }
            for (i, p) in zeilen.chunks(5).enumerate() {
                zeile(
                    out,
                    &[
                        if i == 0 {
                            gruppe.to_string()
                        } else {
                            String::new()
                        },
                        p.join(" &nbsp; · &nbsp; "),
                    ],
                );
                begrenzen(out)?;
            }
            for (titel, v) in kinder {
                let pfad = if gruppe.is_empty() {
                    titel
                } else {
                    format!("{gruppe} / {titel}")
                };
                daten(out, v, &pfad)?;
            }
        }
        V::Array(a) if a.iter().all(|v| !v.is_object() && !v.is_array()) => {
            for (n, part) in a.chunks(12).enumerate() {
                zeile(
                    out,
                    &[
                        format!("{gruppe} [{}–{}]", n * 12, n * 12 + part.len() - 1),
                        part.iter().map(txt).collect::<Vec<_>>().join(" · "),
                    ],
                );
                begrenzen(out)?;
            }
        }
        V::Array(a) => {
            for (i, z) in a.iter().enumerate() {
                daten(out, z, &format!("{gruppe} [{}]", i))?
            }
        }
        _ => zeile(out, &[gruppe.to_owned(), txt(v)]),
    }
    begrenzen(out)
}
pub(super) fn details(d: &V, out: &mut String) -> R<()> {
    titel(out, "details", "Fachberechnungen und Eingabewerte");
    out.push_str("<p>Die folgenden Abschnitte gehören zum angegebenen Rechenstand. Zahlen in eckigen Klammern sind die Indizes in den Rechendaten. Die Fachmodule führen eigene Eingabe- und Prüfstände. Werte werden für die Anzeige gerundet.</p>");
    let mut gefunden = false;
    for &(k, name, feld) in BEREICHE {
        if d[k].is_null() {
            continue;
        }
        gefunden = true;
        let _ = write!(out, "<h3 id='{k}'>{name}</h3>");
        tabelle(out, "Größe und Bezug|Ansatz oder Ergebnis");
        if !feld.is_empty() {
            if let Some(m) = d[k].as_object() {
                for (id, v) in m {
                    if id != feld {
                        daten(out, v, &wort(id))?
                    }
                }
            }
            for (i, v) in seq(&d[k][feld]).iter().enumerate() {
                let name = kennung(v);
                let _ = write!(
                    out,
                    "<tr><th colspan='2'>Nachweis {} · {}</th></tr>",
                    i + 1,
                    name
                );
                daten(out, v, "")?;
            }
        } else {
            daten(out, &d[k], "")?
        }
        ende(out);
    }
    if !gefunden {
        out.push_str("<p class='warn'>Keine Fachnachweise im aktuellen Lauf. Die vorliegende FEM-Auswertung enthält keine Bemessung der Bauteile.</p>")
    }
    Ok(())
}
