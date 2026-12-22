use super::*;
fn zahl(v: &Value, k: &str) -> R<f64> {
    v[k].as_f64()
        .filter(|x| x.is_finite())
        .ok_or_else(|| format!("Geneigte Druckzone · {k} fehlt"))
}
fn valid(v: &Value, d: &Bemessung, res: &Value) -> R<()> {
    let fs = res["faelle"].as_array().ok_or("STRUCT-Fälle fehlen")?;
    let rows = v["cases"]
        .as_array()
        .ok_or("Geneigte Druckzone ohne Fallliste")?;
    ok(
        v["designApproved"] == false
            && v["method"].as_str().is_some_and(da)
            && v["orientation"].as_str().is_some_and(da)
            && rows.len() == fs.len(),
        "Geneigte Druckzone · Status, Verfahren oder Anzahl der Fälle abweichend",
    )?;
    for f in fs {
        let name = f["fall"].as_str().ok_or("Fallname fehlt")?;
        let c = rows
            .iter()
            .find(|c| c["fall"] == name)
            .ok_or("Geneigte Druckzone · STR-Fall fehlt")?;
        if let Some(msg) = c.get("blocked") {
            ok(
                msg.as_str().is_some_and(da) && c.get("eta_radial").is_none(),
                "Ungültige Sperre für Druckzone",
            )?;
            continue;
        }
        let n = zahl(c, "n_ed_kn")?;
        let o = &c["massgebend"];
        let x = zahl(o, "station_m")? * 1000.;
        let side = o["seite"].as_str().ok_or("Schnittseite fehlt")?;
        let my = zahl(o, "my_knm")?;
        let mz = zahl(o, "mz_knm")?;
        let ort = d.faelle.iter().any(|a| {
            a.name == name
                && gleich(a.x, x)
                && a.seite.starts_with(side)
                && gleich(a.my, my)
                && gleich(a.mz, mz)
        }) || d.faelle.windows(2).any(|p| {
            let (a, b) = (&p[0], &p[1]);
            if a.name != name
                || b.name != name
                || a.x >= x
                || b.x <= x
                || a.seite.split_whitespace().last() != b.seite.split_whitespace().last()
            {
                return false;
            }
            let dx = (x - a.x) / 1000.;
            let t = (x - a.x) / (b.x - a.x);
            (side == "Extremum" || o == &f["massgebend"])
                && gleich(my, a.my + dx * (a.vz + 0.5 * t * (b.vz - a.vz)))
                && gleich(mz, a.mz - dx * (a.vy + 0.5 * t * (b.vy - a.vy)))
        });
        ok(
            ort && gleich(n, zahl(f, "n_ed_kn")?),
            &format!("{name} · geneigte Druckzone und gleichzeitiger Schnitt weichen ab"),
        )?;
        let bem = |m: f64, achse: &str| -> R<f64> {
            let t = &f[achse];
            Ok(
                (m.abs() + n * (zahl(t, "e_i_mm")? + zahl(t, "e_2_mm")?) / 1000.)
                    .max(n * zahl(t, "e_min_mm")? / 1000.),
            )
        };
        let (ay, az) = (bem(my, "y")?, bem(mz, "z")?);
        let (ry, rz) = (zahl(c, "my_rd_knm")?, zahl(c, "mz_rd_knm")?);
        let eta = zahl(c, "eta_radial")?;
        let angle = zahl(c, "druckrichtung_grad")?.to_radians();
        let rest = zahl(c, "rest_kn")?;
        let quer = zahl(c, "querrest_knm")?;
        ok(
            gleich(ay, zahl(o, "my_ed_abs_knm")?)
                && gleich(az, zahl(o, "mz_ed_abs_knm")?)
                && ry.hypot(rz) > 0.
                && ry * ay + rz * az > 0.
                && gleich(eta, ay.hypot(az) / ry.hypot(rz))
                && c["exceeded"] == (eta > 1.)
                && gleich(zahl(c, "beton_kn")? + zahl(c, "stahl_kn")? - n, rest)
                && rest.abs() < 0.001
                && gleich((rz * ay - ry * az) / ay.hypot(az), quer)
                && quer.abs() < 0.001
                && zahl(c, "drucktiefe_mm")? > 0.
                && gleich(
                    zahl(c, "projektion_mm")?,
                    d.b * angle.sin().abs() + d.h * angle.cos().abs(),
                )
                && c["hinweise"].is_array()
                && c["stationen"].as_u64().is_some_and(|s| s > 0)
                && c["richtungen"].as_u64().is_some_and(|s| s > 0),
            &format!("{name} · Druckzone, Kräftegleichgewicht oder Ausnutzung widersprüchlich"),
        )?
    }
    Ok(())
}
pub(in crate::stuetzenkorb) fn lesen(item: &Value, d: &Bemessung, res: &Value) -> R<Option<Value>> {
    if let Some(v) = item.get("biaxialSection") {
        valid(v, d, res)?;
        Ok(Some(v.clone()))
    } else {
        Ok(None)
    }
}
fn zeile(c: &Value) -> String {
    let name = c["fall"].as_str().unwrap_or("?");
    if let Some(s) = c["blocked"].as_str() {
        return format!("{name} · geneigte Druckzone gesperrt · {s}");
    }
    let o = &c["massgebend"];
    let z = |v: &Value| {
        v.as_f64()
            .map(crate::schnittkraft::dez)
            .unwrap_or_else(|| "offen".into())
    };
    format!("{} · geneigte Druckzone · x {} m {} · N {} kN · My/Mz,Ed {}/{} und Rd {}/{} kNm · η radial {} · {}° ab z · Tiefe {} mm · {} Stationen / {} Richtungen{}",name,z(&o["station_m"]),o["seite"].as_str().unwrap_or("?"),z(&c["n_ed_kn"]),z(&o["my_ed_abs_knm"]),z(&o["mz_ed_abs_knm"]),z(&c["my_rd_knm"]),z(&c["mz_rd_knm"]),z(&c["eta_radial"]),z(&c["druckrichtung_grad"]),z(&c["drucktiefe_mm"]),c["stationen"],c["richtungen"],if c["exceeded"]==true{" · ÜBERSCHRITTEN"}else{""})
}
pub(in crate::stuetzenkorb) fn hinweis(ui: &mut eframe::egui::Ui, r: &Herkunft) {
    if let Some(v) = &r.schief {
        for c in v["cases"].as_array().into_iter().flatten() {
            if c.get("blocked").is_some() || c["exceeded"] == true {
                ui.colored_label(crate::design::RED, zeile(c));
            } else {
                ui.label(zeile(c));
            }
        }
    } else {
        ui.label("Ältere Referenz ohne Direktvergleich der geneigten Druckzone.");
    }
}
pub(super) fn pruefen(s: &Stuetze, e: &mut Ergebnis) -> R<()> {
    let Some(r) = &s.referenz else { return Ok(()) };
    let Some(v) = &r.schief else {
        if s.quer.is_some() {
            e.offen("STRUCT · kein Direktvergleich der geneigten Druckzone in dieser Referenz.")
        }
        return Ok(());
    };
    valid(v, &r.daten, &r.ergebnis)?;
    e.info(format!(
        "STRUCT · {} · {} · {}",
        v["method"], v["scope"], v["orientation"]
    ));
    for c in v["cases"].as_array().unwrap() {
        let t = zeile(c);
        e.info(t.clone());
        if c["exceeded"] == true || c.get("blocked").is_some() {
            e.check(false, t)
        }
        for a in c["hinweise"].as_array().into_iter().flatten() {
            e.offen(format!("STRUCT · {} · {}", c["fall"], a))
        }
    }
    if !s.deckungsgleich(r) {
        e.offen("Geneigte Druckzone nur für die frühere Referenz. Neu rechnen.")
    }
    Ok(())
}
