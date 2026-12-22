//! Datenprüfung zusätzlich zum Flächenimport. Die vollständigen
//! Bemessungsobjekte werden aus den gebundenen Schnittgrößen nachgerechnet.
//! Im Fachstand bleiben nur die Eingaben und eine Fallübersicht.
use super::*;
fn lesen<T: serde::de::DeserializeOwned>(v: &Value, name: &str) -> R<T> {
    serde_json::from_value(v.clone())
        .map_err(|e| format!("Wand · {name} fehlt oder ist ungültig. {e}"))
}
fn liste<'a>(v: &'a Value, name: &str) -> R<&'a [Value]> {
    v[name]
        .as_array()
        .map(Vec::as_slice)
        .ok_or_else(|| format!("Wand · {name} fehlt."))
}
fn vergleichen(a: &Value, b: &Value, wo: &str) -> R<()> {
    fn wert(a: &Value, b: &Value) -> bool {
        match (a, b) {
            (Value::Array(a), Value::Array(b)) => {
                a.len() == b.len() && a.iter().zip(b).all(|(x, y)| wert(x, y))
            }
            (Value::Object(a), Value::Object(b)) => {
                a.len() == b.len() && a.iter().all(|(k, x)| b.get(k).is_some_and(|y| wert(x, y)))
            }
            (Value::Number(a), Value::Number(b)) => match (a.as_f64(), b.as_f64()) {
                (Some(x), Some(y)) => nah(x, y),
                _ => false,
            },
            _ => a == b,
        }
    }
    pruefe(
        wert(a, b),
        format!("{wo} stimmt nicht mit der Gegenrechnung überein."),
    )
}
impl Wand {
    pub(super) fn eingaben(&self, p: &Projekt, h: f64) -> R<()> {
        let de = p.land == "DE";
        pruefe([&self.name,&self.material,&self.risse,&self.lagerung,&self.details].iter().all(|s|!leer(s)&&s.len()<=4096)&&self.fachlich,"Abschnitt, Material, Stabilität, Risse und Konstruktionsdetails im Wandbericht belegen.")?;
        if ![16., 20., 25., 30., 35., 40., 45., 50.].contains(&self.fck)
            || !(400.0..=600.).contains(&self.fyk)
            || !(15000.0..=50000.).contains(&self.ecm)
            || !(0.1..=6.).contains(&self.fct)
            || !(4.0..=64.).contains(&self.dg)
            || !(10.0..=100.).contains(&self.cmin)
            || !(0.05..=0.5).contains(&self.wk)
            || self.riss_as.iter().any(|x| !(1.0..=20000.).contains(x))
        {
            return Err(
                "Normalbeton C16/20 bis C50/60, Stahl, Betondeckung, Korn und Rissparameter prüfen"
                    .into(),
            );
        }
        if !(80.0..=600.).contains(&self.dicke_min)
            || !(80.0..=600.).contains(&(h))
            || !(0.1..=40.).contains(&self.l0)
            || !self.phi.is_some_and(|p| (0.0..=10.).contains(&p))
            || !(0.001..=0.1).contains(&self.theta)
            || de && self.theta < 0.005
            || !de && !(1.0..=200.).contains(&self.lambda_at)
            || !(h / 1000. ..=100.).contains(&self.rand)
        {
            return Err("Wanddicke 80–600 mm, Randbreite ≥ Dicke, l₀, θ, Kriechen und Grenzschlankheit prüfen".into());
        }
        for i in 0..2 {
            if !(self.cmin..=150.).contains(&self.decke[i])
                || self.stahl[i].iter().any(|v| {
                    !(6.0..=40.).contains(&v.d)
                        || !(30.0..=1000.).contains(&v.s)
                        || v.s - v.d < v.d.max(20.).max(self.dg + 5.)
                })
            {
                return Err("Betondeckung, Stäbe und lichte Abstände prüfen".into());
            }
        }
        let platz: f64 = (0..2)
            .map(|i| self.decke[i] + self.stahl[i][0].d + self.stahl[i][1].d)
            .sum();
        if platz + (self.dg + 5.).max(20.) > h
            || (0..2).any(|i| (0..2).any(|j| self.lage(i, j) >= h / 2.))
        {
            return Err("Beide Bewehrungskörbe passen nicht in die Wand".into());
        }
        if self.schnitte.len() > 32 {
            return Err("Maximal 32 zusätzliche Schnitthöhen pro Abschnitt".into());
        }

        Ok(())
    }
}
fn header(q: &Value, b: &Bezug<'_>, r: &Value, p: &Projekt) -> R<()> {
    if let Some(zuordnung) = q.get("planReference") {
        let schale = liste(&r["surfaceMembers"], "members")?
            .iter()
            .find(|q| q["memberId"] == b.id)
            .ok_or("Bezugsfläche des Wandelements fehlt.")?;
        for key in ["projectId", "modelId", "revisionId", "snapshotHash", "run"] {
            pruefe(
                zuordnung[key] == schale[key] && zuordnung[key].is_string(),
                format!("Wandbezug · {key} widerspricht der gebundenen Schale."),
            )?;
        }
        pruefe(
            zuordnung["generation"] == 1
                && zuordnung["country"] == b.land
                && zuordnung["region"] == b.region,
            "Wandbezug und nationaler Lastansatz widersprechen sich.",
        )?;
    }
    pruefe(
        q["schema"] == "kionov.rc-wall/1"
            && q["designApproved"] == false
            && q["run"] == b.lauf
            && q["revision"] == r["system"]["revision"]
            && q["revision"].as_str().is_some_and(|x| !x.is_empty())
            && r["system"]["iteration"].is_null(),
        "Wandlauf, Revision, lineares Modell oder Schema widersprüchlich.",
    )?;
    pruefe(q["convention"]=="h = global Z × n, v = global Z. Zug positiv, positive M ziehen auf +n. Reihenfolge −n/+n, je h/v."&&q["units"]=="Geometrie m, Profil mm, As mm²/m, Kräfte kN/m, Momente kNm/m, Spannungen MPa, Rissbreite mm","Unbekannte Orientierung, Vorzeichen oder Einheiten der Wand.")?;
    pruefe(
        p.land == b.land
            && p.region == b.region
            && (!b.probe || p.probe)
            && p.norm == if b.land == "DE" { DE } else { AT }
            && belegt(&p.quelle)
            && belegt(&p.geltung),
        "Land, Bundesland, Normausgabe, Ausgabestand oder Probenstatus der Wand ungültig.",
    )?;
    if b.land == "AT" {
        pruefe(
            p.quelle.contains("ÖNORM B 1992-1-1:2018-01-01") && !p.quelle.contains("DIN EN"),
            "Österreichische Wandparameter mit nationaler Grundlage belegen.",
        )?;
    }
    p.regeln.pruefen(b.land == "DE")?;
    let rows = liste(q, "walls")?;
    let mut namen = BTreeSet::new();
    pruefe(
        p.waende.len() == rows.len() && p.waende.len() <= 512,
        "Anzahl der Wandabschnitte stimmt nicht mit der Eingabe überein.",
    )?;
    for (w, a) in p.waende.iter().zip(rows) {
        pruefe(
            !leer(&w.id)
                && !leer(&w.name)
                && namen.insert(w.name.trim())
                && a["memberId"] == w.id
                && a["section"] == w.name,
            "Doppelte, fehlende oder ausgetauschte Wandzuordnung.",
        )?;
    }
    Ok(())
}
pub(crate) fn importieren(r: &Value, b: &Bezug<'_>) -> R<Option<Eingabe>> {
    let Some(q) = r.get("concreteWallDesign") else {
        return Ok(None);
    };
    let mut p: Projekt = lesen(&q["input"], "Profil")?;
    header(q, b, r, &p)?;
    let basis: [Punkt; 3] = lesen(&r["surfaceAxesXYZ"][b.id], "Schalenbasis")?;
    let mut status = vec![];
    let system = b.system();
    let mut zahl = 0;
    for (w, a) in p
        .waende
        .iter()
        .zip(liste(q, "walls")?)
        .filter(|(w, _)| w.id == b.id)
    {
        let s = abschnitt(b, &p, w, a, r, basis, &system, &mut zahl)
            .map_err(|m| format!("Wand {} · {} · {m}", b.id, w.name))?;
        status.push(s);
    }
    if status.is_empty() {
        return Ok(None);
    }
    p.waende.retain(|w| w.id == b.id);
    let quelle = Quelle {
        kennung: b.id.into(),
        plan_objekt: b.quell_id.into(),
        lauf: b.lauf.into(),
        bericht: b.bericht.into(),
        basis,
        projekt: p,
        status,
    };
    Ok(Some(Eingabe {
        quelle,
        ausbau: Detail {
            at: (b.land == "AT").then(At::default),
            ..Default::default()
        },
    }))
}
#[allow(clippy::too_many_arguments)]
fn abschnitt(
    b: &Bezug<'_>,
    p: &Projekt,
    w: &Wand,
    a: &Value,
    r: &Value,
    basis: [Punkt; 3],
    system: &BTreeMap<(&str, usize), &Last>,
    zahl: &mut usize,
) -> R<Status> {
    let mut s = Status {
        name: w.name.clone(),
        ..Default::default()
    };
    if let Some(t) = a.get("blocked") {
        let grund = t
            .as_str()
            .filter(|x| !x.trim().is_empty())
            .ok_or("Ungültige Sperrmeldung.")?;
        pruefe(
            a["criteriaMet"] == false && a.get("cases").is_none(),
            "Widersprüchliche Sperre im Wandabschnitt.",
        )?;
        s.gesperrt = Some(grund.into());
        return Ok(s);
    }
    w.eingaben(p, b.h)?;
    let g = netz::Geometrie::neu(w, b, basis)?;
    let macht = modell::Modell::neu(w, p, b.h);
    pruefe(
        a["sourceId"] == b.quell_id && a["designApproved"] == false && a["material"] == b.material,
        "PLAN-Objekt, Werkstoff oder Freigabestatus stimmen nicht.",
    )?;
    let teile = liste(&r["system"], "teile")?;
    let teil = teile
        .iter()
        .find(|q| q["id"] == b.id)
        .ok_or("Tragwerksteil fehlt.")?;
    pruefe(
        a["storey"] == teil["geschoss"],
        "Geschoss stimmt nicht mit der Wand überein.",
    )?;
    let ecm: f64 = lesen(&teil["e_gpa"], "Steifigkeit der Schale")?;
    pruefe(
        teil["rolle"] == "Tragend"
            && teil["gesperrt"] == false
            && teil["flaeche"] == true
            && teil["bogen"].is_null()
            && teil["stahlprofil"].is_null()
            && teil["material"] == b.material
            && nah(lesen(&teil["b"], "Schalendicke")?, b.h / 1000.)
            && ecm > 0.
            && ecm.is_finite(),
        "Tragende Schale, Werkstoff, Dicke und Steifigkeit der Wand prüfen.",
    )?;
    let arm = w.stahl.map(|s| s.map(Stab::a));
    let decke = [0, 1].map(|i| [0, 1].map(|j| w.lage(i, j)));
    for (key, erwartet) in [
        ("thicknessMm", json!(b.h)),
        ("fcd", json!(p.regeln.acc * w.fck / p.regeln.gc)),
        ("fyd", json!(w.fyk / p.regeln.gs)),
        (
            "AsMinDirectTensionPerFace",
            json!(500. * b.h * w.fct / w.fyk),
        ),
        ("reinforcement", json!(arm)),
        ("axisDistanceMm", json!(decke)),
        ("mesh", json!(&g)),
    ] {
        vergleichen(&a[key], &erwartet, key)?;
    }
    s.aktuell = w.key(p, b.lauf) == w.stand;
    pruefe(
        a["reviewCurrent"] == s.aktuell,
        "Der Prüfvermerk widerspricht dem gespeicherten Wandstand.",
    )?;
    s.offen = lesen(&a["open"], "offene Punkte")?;
    let mindesthinweise = [
        (!s.aktuell, "Wandansatz für diesen Stand"),
        (g.ringe.len() > 1 || g.ringe[0].len() != 4, "Öffnungsränder"),
        (
            !b.material
                .split(|c: char| !c.is_ascii_alphanumeric())
                .any(|x| x == format!("C{}", w.fck)),
            "Betonklasse",
        ),
        (g.grenzen[1] <= 4. * b.h / 1000., "Kurzes Druckglied"),
        (
            g.bereich
                .into_iter()
                .zip(g.grenzen)
                .any(|(x, y)| !nah(x, y)),
            "Ausschnitt",
        ),
        (leer(&w.d_beleg), "Randbereiche"),
        (
            arm[0][1] + arm[1][1] >= 0.02 * b.h * 1000.,
            "Querbewehrung für hohen",
        ),
        (
            !w.symmetrisch || !nah(arm[0][1], arm[1][1]) || !nah(decke[0][1], decke[1][1]),
            "Nennkrümmung",
        ),
        (
            (ecm * 1000. - w.ecm).abs() > 1e-4,
            "Abweichende globale Steifigkeit",
        ),
        (
            w.stahl
                .iter()
                .flatten()
                .any(|q| q.s > 5. * (w.decke[0].min(w.decke[1]) + q.d / 2.)),
            "Große Stababstände",
        ),
    ];
    for (erforderlich, anfang) in mindesthinweise {
        pruefe(
            !erforderlich || s.offen.iter().any(|t| t.starts_with(anfang)),
            format!("Erforderlicher STRUCT-Hinweis fehlt · {anfang}"),
        )?;
    }
    let namen = liste(r, "cases")?;
    let ergebnisse = liste(r, "results")?;
    let komb: Vec<_> = liste(&r["designBasis"], "combinations")?
        .iter()
        .filter(|d| d["kind"].as_str().is_some_and(|t| ART.contains(&t)))
        .collect();
    let faelle = liste(a, "cases")?;
    let n = faelle.len().saturating_mul(g.felder.len());
    *zahl += n;
    pruefe(
        komb.len() == faelle.len() && n <= 25000 && *zahl <= 100000,
        "Unvollständige Fälle oder zu viele Wandwerte pro Abschnitt.",
    )?;
    let mut regiert = (0, 0);
    let mit_feld = b.lasten.iter().any(|l| l.feld.is_some());
    pruefe(
        mit_feld == (a["fieldPeak"]["schema"] == "kionov.wall-field/1")
            && b.lasten.iter().all(|l| l.feld.is_some() == mit_feld),
        "Abweichender Stand von Schalenfeld und Wandprüfung.",
    )?;
    let mut feldversagen = vec![];
    let mut spitze = 0_f64;
    let mut variabel = false;
    for (i, (q, d)) in faelle.iter().zip(komb).enumerate() {
        let name = d["case"].as_str().ok_or("Kombinationsname fehlt.")?;
        let art = d["kind"].as_str().ok_or("Kombinationsart fehlt.")?;
        let j: usize = lesen(&q["caseIndex"], "Fallindex")?;
        pruefe(
            namen.get(j).is_some_and(|x| x == name)
                && q["combination"] == *d
                && j < ergebnisse.len(),
            "Unpassender Fallindex oder unpassende Kombination.",
        )?;
        let rows = liste(q, "rows")?;
        pruefe(
            g.felder.len() == rows.len(),
            "Unvollständige Abschnittszeilen.",
        )?;
        let mut eta = 0.;
        let mut pos = 0;
        let mut werte = vec![];
        let mut lasten = vec![];
        let mut feld_eta = 0_f64;
        for (index, (feld, zeile)) in g.felder.iter().zip(rows).enumerate() {
            pruefe(
                zeile["element"] == feld.index,
                "Dreieck einem anderen Abschnitt zugeordnet.",
            )?;
            let roh: [f64; 8] = lesen(&zeile["raw"], "Schnittgrößen der Schale")?;
            pruefe(
                roh.iter().all(|x| zwischen(*x, -1e9, 1e9))
                    && zeile["raw"] == ergebnisse[j]["mitte"][feld.index],
                "Rohe Schalenkräfte stimmen nicht mit dem bestätigten Lauf überein.",
            )?;
            let wand = g.drehen(roh);
            let rebar = system.get(&(name, feld.index)).ok_or("REBAR-Fall fehlt.")?;
            pruefe(
                rebar.art == art
                    && wandwerte(rebar)
                        .into_iter()
                        .zip(wand)
                        .all(|(x, y)| nah(x, y)),
                "Transformierte Wandkräfte stimmen nicht mit dem Schalenimport überein.",
            )?;
            vergleichen(&zeile["wall"], &json!(wand), "Wandkräfte")?;
            if mit_feld {
                lasten.push(*rebar);
                let sp = feld.pruefen(rebar, &macht, art, g.bereich)?;
                let dto = &zeile["fieldPeak"];
                let hz: P = lesen(&dto["hzM"], "h/v des örtlichen Wandwertes")?;
                let [x, y] = gleichungen::feld::wand::uv(feld.dreieck, hz);
                let [a, b, c, d] = g.bereich;
                let ort = std::array::from_fn::<_, 3, _>(|i| {
                    g.null[i] + hz[0] * g.achsen[0][i] + hz[1] * g.achsen[1][i]
                });
                pruefe(
                    x >= -1e-7
                        && y >= -1e-7
                        && x + y <= 1. + 1e-7
                        && zwischen(hz[0], a - 1e-7, b + 1e-7)
                        && zwischen(hz[1], c - 1e-7, d + 1e-7),
                    "Maßgebende Stelle liegt außerhalb des Wandzuschnitts.",
                )?;
                vergleichen(&dto["xyzM"], &json!(ort), "Weltkoordinate der Wandspitze")?;
                let satz = feld.bei(rebar, hz);
                vergleichen(&dto["wall"], &json!(satz), "Schnittgrößen der Wandspitze")?;
                let (v, u) = macht
                    .pruefen(satz, art)
                    .unwrap_or_else(|m| (json!({"criteriaMet":false,"blocked":m}), 0.));
                vergleichen(&dto["check"], &v, "Nachweis der Wandspitze")?;
                pruefe(
                    nah(sp.eta, u)
                        && nah(sp.eta, lesen(&dto["eta"], "Örtliche Ausnutzung")?)
                        && dto["allSampleChecksAndShearBoundMet"] == sp.alle,
                    format!(
                        "{name} · Element {} · Feldverlauf oder Prüfergebnis verändert.",
                        feld.index
                    ),
                )?;
                if let Some(q) = sp.schub {
                    vergleichen(
                        &zeile["fieldShear"]["VRdc"],
                        &json!(q.mindest),
                        "VRdc im Wandfeld",
                    )?;
                    vergleichen(
                        &zeile["fieldShear"]["eta"],
                        &json!(q.schranke),
                        "Schubobergrenze der Wand",
                    )?;
                }
                if !sp.alle {
                    feldversagen.push([j, feld.index]);
                }
                variabel |= sp.variabel;
                feld_eta = feld_eta.max(sp.eta);
                spitze = spitze.max(sp.eta);
            }
            let (neu, u) = macht
                .pruefen(wand, art)
                .unwrap_or_else(|m| (json!({"criteriaMet":false,"blocked":m}), 0.));
            vergleichen(
                &zeile["check"],
                &neu,
                &format!("{name} · Element {} · EC2", feld.index),
            )?;
            if neu["criteriaMet"] != true {
                s.versagen.push([j, feld.index]);
            }
            if u > eta {
                pos = index;
                eta = u;
            }
            if u > s.max_eta {
                s.max_eta = u;
                regiert = (i, index);
            }
            werte.push(wand);
        }
        vergleichen(
            &q["cuts"],
            &json!(g.schnitte(w, &werte, None)?),
            "Wandschnitt und integrierte Kräfte",
        )?;
        pruefe(
            q["governingRow"] == pos && nah(lesen(&q["eta"], "Fallausnutzung")?, eta),
            "Maßgebende Zeile oder Ausnutzung geändert.",
        )?;
        if mit_feld {
            vergleichen(
                &q["fieldCuts"],
                &json!(g.schnitte(w, &werte, Some(&lasten))?),
                "Integrierte Wandschnitte mit Momentenverlauf",
            )?;
            let k: usize = lesen(&q["fieldPeak"]["governingRow"], "Maßgebende Feldzeile")?;
            pruefe(
                nah(feld_eta, lesen(&q["fieldPeak"]["eta"], "Feldspitze")?)
                    && rows
                        .get(k)
                        .and_then(|r| r["fieldPeak"]["eta"].as_f64())
                        .is_some_and(|eta| nah(eta, feld_eta)),
                "Örtliches Fallergebnis oder zugehörige Zeile geändert.",
            )?;
        }
        s.faelle.push(Laststand {
            fall: name.into(),
            art: art.into(),
            index: j,
            eta: if mit_feld { feld_eta } else { eta },
        });
    }
    pruefe(
        ART.iter().all(|art| s.faelle.iter().any(|q| q.art == *art)),
        "STR oder eine der drei GZG-Familien fehlt.",
    )?;
    pruefe(
        nah(lesen(&a["eta"], "Ausnutzung")?, s.max_eta)
            && a["governingCaseRow"] == json!(regiert)
            && a["failedCaseElement"] == json!(s.versagen)
            && a["criteriaMet"] == json!(s.offen.is_empty() && s.versagen.is_empty()),
        "Wandübersicht widerspricht den Einzelergebnissen.",
    )?;
    if mit_feld {
        let sp = &a["fieldPeak"];
        let [i, j]: [usize; 2] = lesen(&sp["governingCaseRow"], "Maßgebender Elementfall")?;
        let peak = faelle
            .get(i)
            .and_then(|f| f["rows"][j]["fieldPeak"]["eta"].as_f64());
        pruefe(
            sp["failedCaseElement"] == json!(feldversagen)
                && sp["variableMoments"] == variabel
                && peak.is_some_and(|u| nah(u, spitze))
                && nah(lesen(&sp["eta"], "Spitze der Wandprüfung")?, spitze)
                && (!variabel
                    || s.offen
                        .iter()
                        .any(|e| e.starts_with("Örtlich veränderliche Biegung")))
                && (feldversagen.is_empty()
                    || s.offen.iter().any(|e| e.starts_with("Örtliche Kriterien"))),
            "Offene Feldwerte, Grenzwerte oder Bezug der maßgebenden Wandstelle stimmen nicht.",
        )?;
        s.max_eta = spitze;
        for id in feldversagen {
            if !s.versagen.contains(&id) {
                s.versagen.push(id);
            }
        }
    } else {
        s.offen.push("Älterer Bericht mit Schwerpunktwerten. Für örtliche Biegung und Querkraft mit aktuellem Schalenfeld neu berechnen.".into());
    }
    Ok(s)
}
