use super::*;

fn liste(v: &Value) -> &[Value] {
    v.as_array().map(Vec::as_slice).unwrap_or_default()
}
/// Nur Falllisten verwenden, die im Fachbericht tatsächlich einen Rechengang
/// repräsentieren. Eine Hüllkurve belegt die Rechnung anderer Fälle nicht.
pub(super) fn faelle(r: &mut Fachwert, a: &Value, m: &Netz) {
    let idx = r.index;
    let v = &a[match r.page {
        13 | 19 => "walls",
        38 => "fields",
        40 => "lines",
        _ => "members",
    }][idx];
    let mut vorhanden = BTreeSet::<String>::new();
    let mut fremd = false;
    let mut add = |c: &Value, typ: &Value| {
        if let Some(name) = c.as_str() {
            if m.design
                .iter()
                .any(|d| d.case == name && (typ.is_null() || typ == d.kind))
            {
                vorhanden.insert(name.to_owned());
            } else {
                fremd = true;
            }
        }
    };
    let alle = &["ULS_STR", "SLS_CHAR", "SLS_FREQ", "SLS_QP"][..];
    let erwartet = match r.page {
        5 | 6 | 7 => {
            if v["input"]["manuell"] != true {
                for k in ["faelle", "tragfaehigkeit", "gebrauch", "gzt", "gzg"] {
                    for c in liste(&v["result"][k]) {
                        add(&c["fall"], &Value::Null);
                        if k == "gzg" {
                            add(&c["qp"], &Value::Null)
                        }
                    }
                }
            }
            match r.page {
                5 => &alle[..1],
                7 => &alle[..2],
                _ => alle,
            }
        }
        13 | 19 => {
            for c in liste(&v["cases"]) {
                let q = if r.page == 13 { &c["source"] } else { c };
                let index = if r.page == 13 {
                    &q["index"]
                } else {
                    &q["caseIndex"]
                };
                let name = &q["combination"]["case"];
                if index
                    .as_u64()
                    .and_then(|i| m.faelle.get(i as usize))
                    .is_some_and(|x| name == x)
                {
                    add(name, &q["combination"]["kind"]);
                }
            }
            alle
        }
        33 => {
            for c in liste(&v["cases"]).iter().filter(|c| c["evaluated"] == true) {
                add(&c["case"], &c["kind"])
            }
            alle
        }
        34 => {
            for c in liste(&v["evaluatedCases"]) {
                add(&c["case"], &c["kind"])
            }
            alle
        }
        38 => {
            for c in liste(&v["rows"]) {
                add(&c["case"], &Value::Null);
                add(&c["companion"], &Value::Null)
            }
            &[]
        }
        40 => {
            for c in liste(&v["cases"])
                .iter()
                .filter(|q| q["family"] != "PROJECT_GEO")
            {
                add(&c["case"], &c["family"])
            }
            &alle[1..]
        }
        _ => return,
    };
    if fremd {
        r.blocked = true;
        r.notes
            .push_str("\nFall oder Familie stimmen nicht mit dem bestätigten Lauf überein.");
    }
    for k in erwartet {
        let mut eine = false;
        for f in m.design.iter().filter(|q| q.kind == *k) {
            eine = true;
            if !vorhanden.contains(&f.case) {
                r.missing_cases.push(f.case.clone());
            }
        }
        if !eine {
            r.missing_cases
                .push(format!("{k} · keine Kombination erzeugt"));
        }
    }
    r.recorded_cases = vorhanden.into_iter().collect();
}

fn stoff(k: usize) -> Option<&'static str> {
    match k {
        5 | 19 | 25 | 33 | 34 | 32 => Some("Stahlbeton"),
        6 | 22 | 30 => Some("Stahl"),
        7 | 27 | 31 => Some("Holz"),
        13 => Some("Mauerwerk"),
        14 => Some("Verbund"),
        17 => Some("Aluminium"),
        _ => None,
    }
}
pub(super) fn beurteilen(z: &mut Teil, t: &Körper, s: &Stand, fach: &[crate::nachweise::Bereich]) {
    if !z.assignment_current {
        z.open.push("Aufgabe und Nachweisumfang für den aktuellen Stand noch festlegen oder erneut bestätigen.".into());
    }
    let mut stoffe = BTreeSet::new();
    if let Some(i) = z.selected.and_then(stoff) {
        stoffe.insert(i);
    }
    for q in &z.checks {
        if let Some(a) = stoff(q.page) {
            stoffe.insert(a);
        }
        if q.blocked {
            z.conflicts
                .push(format!("{} · Fachprüfung gesperrt.", q.title))
        }
        if q.open {
            z.open
                .push(format!("{} · Fachliche Teilprüfung offen.", q.title))
        }
        if !q.missing_cases.is_empty() {
            z.open.push(format!(
                "{} · {} Kombinationen oder Familien fehlen.",
                q.title,
                q.missing_cases.len()
            ));
        }
        if q.exceeded {
            z.exceeded = true;
        }
    }
    if stoffe.len() > 1 {
        z.conflicts.push(format!(
            "Mehrere Baustoffgruppen auf demselben Bauteil · {}",
            stoffe.into_iter().collect::<Vec<_>>().join(", ")
        ));
    }
    if t.bettung.is_some() {
        z.open.push("Bettung und Setzungslinien belegen die äußere Standsicherheit der Gründung noch nicht.".into());
    }
    if z.selected.is_none() {
        z.open.push("Hauptnachweis noch nicht zugeordnet.".into());
    }
    for &nr in &z.required {
        if !z.checks.iter().any(|q| q.page == nr) {
            let text = fach
                .iter()
                .find(|f| f.id == nr)
                .map_or_else(|| format!("Bereich {nr}"), |f| f.name.to_string());
            z.open.push(format!("{text} · Nachweis am Bauteil fehlt."));
        }
    }
    if z.selected == Some(5) {
        z.open.push(
            "Stütze · Querkraft, Gebrauchstauglichkeit und Anschlüsse gesondert beurteilen.".into(),
        );
    }
    if z.selected == Some(19)
        && s.betonwand.as_ref().is_some_and(|f| {
            let mut v = f.waende.iter().filter(|w| w.id == t.id).peekable();
            v.peek().is_some() && v.all(|w| w.fenster.is_some())
        })
    {
        z.open
            .push("Es liegen nur Wandausschnitte vor. Gesamtwand und Ränder prüfen.".into());
    }
    if z.selected == Some(13)
        && s.mauerwerk.as_ref().is_some_and(|f| {
            f.waende
                .iter()
                .any(|w| w.objekt == t.id && w.pfeiler.is_some())
        })
    {
        z.open.push("Pfeiler einzeln geprüft. Abdeckung der gesamten Wand, Stürze und Lager gesondert prüfen.".into());
    }
    if z.selected == Some(34)
        && t.flaeche
        && t.kontur
            .windows(2)
            .any(|p| (p[1][2] - p[0][2]).abs() > 1e-6)
    {
        z.open.push(
            "Geneigte oder lotrechte Fläche · Stabilität und globalen Lastabtrag ergänzen.".into(),
        );
    }
    if !s.system.kombinationen.is_empty() {
        z.open
            .push("Freie Kombinationen sind keine automatischen Materialnachweise.".into());
    }
    if z.response_families
        .keys()
        .any(|f| matches!(*f, "ULS_ACC" | "ULS_SEIS" | "ULS_FAT"))
    {
        z.open
            .push("Weitere Bemessungssituationen getrennt beurteilen.".into());
    }
    z.open.sort();
    z.open.dedup();
    z.conflicts.sort();
    z.conflicts.dedup();
}
