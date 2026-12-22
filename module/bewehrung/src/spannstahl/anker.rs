use super::*;
// 6.58 für eine begrenzte, zentrische Druckstrebenaufweitung.
// Andere Lastpfade nur mit gesondertem Nachweis, kein universeller Zulassungsersatz.
fn spalt(p: f64, a: f64, b: f64) -> f64 {
    p * 0.25 * (1. - a / b)
}
fn verteilen(
    s: &Balken,
    e: &mut Ergebnis,
    idx: usize,
    i: Option<usize>,
    y: f64,
    bereich: P,
    bedarf: P,
) -> R<()> {
    let k = &s.kern;
    let d = &s.detail;
    let a = &d.enden[idx];
    let lokal = i.is_some();
    let r = if lokal { &a.ringe } else { &a.block };
    let name = format!(
        "{}{}",
        ["A", "B"][idx],
        i.map_or("G".into(), |j| format!("T{}", j + 1))
    );
    check(
        (1..=128).contains(&r.n) && r.s >= r.d && r.erste >= 0. && r.d >= 6. && r.rolle >= r.d,
        &format!("{name} · Ringzahl, Maße oder Raster fehlen"),
    )?;
    let letzte = r.erste + (r.n - 1) as f64 * r.s;
    e.test(
        r.erste - r.d / 2. >= a.tiefe
            && letzte + r.d / 2. <= a.zone
            && r.s <= a.max_s
            && r.erste - a.tiefe <= a.max_s
            && a.zone - letzte <= a.max_s,
        format!("{name} · Ringe außerhalb der Ankerzone oder Teilung zu groß"),
    );
    let nutz = 2. * r.n as f64 * fl(r.d);
    let kraft = bedarf[0].max(bedarf[1]) / (2. * r.n as f64);
    e.test(
        d.naht >= kraft,
        format!("{name} · Nahtwiderstand nicht ausreichend"),
    );
    for j in 0..2 {
        let soll = (bedarf[j] * 1000. / d.spannung).max(if lokal { a.min_as[j] } else { 0. });
        e.test(
            nutz >= soll,
            format!("{name} · Spaltzugrichtung {} zu schwach", ["y", "z"][j]),
        );
        e.bericht.push(format!("{name} · {} · TEd {:.3} kN · As ≥ {soll:.2} / {nutz:.2} mm² · σs {:.2} MPa · Kraft je Schenkel {:.3} kN",["y","z"][j],bedarf[j],bedarf[j]*1000./nutz,bedarf[j]/(2.*r.n as f64)));
    }
    let dir = if idx == 0 { 1. } else { -1. };
    let z0 = k.profil[2 * idx];
    for j in 0..r.n {
        let x = r.erste + j as f64 * r.s;
        let station = if idx == 0 { x } else { k.l - x };
        let z = if lokal { k.form(station)[0] } else { k.h / 2. };
        let off = if lokal { 0. } else { (z0 - z).abs() };
        e.test(
            r.b - r.d >= bereich[0] && r.h - r.d >= bereich[1] + 2. * off,
            format!("{name} · Ankerkraft wird nicht auf beiden Seiten umfasst"),
        );
        if lokal {
            e.test(
                (z - z0 - dir * x * k.form(idx as f64 * k.l)[1]).abs() < (r.h - k.rohr - r.d) / 2.,
                format!("{name} · Lastpfad außerhalb des Rings"),
            )
        }
        raum::ring(
            e,
            d,
            format!("{name}.{}", j + 1),
            if lokal { "Ankerring" } else { "Blockring" },
            [station, y, z],
            [r.b, r.h],
            r.d,
            r.rolle,
        )?
    }
    Ok(())
}
pub(super) fn rechnen(s: &Balken, e: &mut Ergebnis) -> R<()> {
    let k = &s.kern;
    let d = &s.detail;
    let kabel = k.kabel();
    let gamma = if k.land == "DE" { 1.35 } else { d.gamma };
    check(
        (1. ..=2.).contains(&gamma)
            && (10. ..=k.fyk / k.gs).contains(&d.spannung)
            && d.umlenkung > 0.
            && da(&d.umlenkbeleg),
        "γP, zulässige Spannung, Umlenkung und Belege ergänzen",
    )?;
    if k.land == "AT" {
        e.offen(
            "Nationale Parameter, Abstände und Projektgeltung anhand ÖNORM und Zulassung prüfen",
        )
    }
    if d.spannung > 300. {
        e.offen("Spaltzugspannung über 300 MPa · gesonderter Rissbreitennachweis")
    }
    e.bericht.push(format!("8.10.3 · ungünstiger Ansatz γP {gamma:.3} × Pressenkraft je Spannglied · σs ≤ {:.2} MPa · Ringnaht {:.2} kN · {}",d.spannung,d.naht,d.nahtbeleg));
    check(
        d.enden[0].zone + d.enden[1].zone < k.l,
        "Ankerzonen überschneiden sich",
    )?;
    for (idx, a) in d.enden.iter().enumerate() {
        let seite = ["A", "B"][idx];
        let z = k.profil[2 * idx];
        let p = k.form(k.l * idx as f64)[1];
        let [b, h] = a.platte;
        check(da(&a.beleg)&&b>k.rohr&&h>k.rohr&&a.netto>0.&&a.netto<=b*h-fl(k.rohr)&&a.tiefe>0.&&a.zone>a.tiefe&&(1. ..=60.).contains(&a.beta)&&a.sigma>0.&&a.max_s>0.&&a.anker_kg>0.&&a.min_as.iter().all(|x|*x>0.)&&a.zugabe.iter().all(|x|(0. ..=5000.).contains(x))&&a.teilkraft.iter().chain(&a.gesamt).all(|x|*x>=0.),&format!("{seite} · Zulassung, Fläche abzüglich Rohr, Abmessungen, Mindeststahl, Zusatzkräfte und Zuschläge prüfen"))?;
        let delta = 2. * (a.zone - a.tiefe) * a.beta.to_radians().tan();
        let einzel = a.breite;
        let gesamt = a.hoehe;
        let span = kabel.last().unwrap().1 - kabel[0].1 + b;
        check(
            einzel[0] >= b
                && einzel[1] >= h
                && gesamt[0] >= span
                && gesamt[1] >= h
                && gesamt[0] <= k.b
                && gesamt[1] <= k.h
                && einzel[0] <= b + delta
                && einzel[1] <= h + delta
                && gesamt[0] <= span + delta
                && gesamt[1] <= h + delta,
            "Ausbreitungswinkel, Einzel- und Blockbreite prüfen",
        )?;
        if [einzel, gesamt]
            .iter()
            .flatten()
            .any(|&v| 2. * v > a.zone - a.tiefe)
        {
            e.offen(format!("{seite} · Ausbreitung außerhalb des begrenzten Druckfeldes · ergänzendes Stabwerk nach 6.59 erforderlich"))
        }
        e.test(
            gesamt[1] / 2. <= z.min(k.h - z),
            format!("{seite} · Blockausbreitung reicht über Betonkante"),
        );
        let mut sum = 0.;
        for (i, &(j, y)) in kabel.iter().enumerate() {
            let g = &k.gruppen[j];
            let kraft = g.kraft * gamma;
            sum += kraft;
            let sigma = kraft * 1000. / a.netto;
            let nr = format!("{seite}T{}", i + 1);
            e.test(
                sigma <= a.sigma,
                format!("{nr} · Pressung hinter Anker nicht gedeckt"),
            );
            let w = p * a.tiefe * if idx == 0 { 1. } else { -1. };
            let von = [
                if idx == 0 { 0. } else { k.l - a.tiefe },
                y - b / 2.,
                z + w.min(0.) - h / 2.,
            ];
            let bis = [
                if idx == 0 { a.tiefe } else { k.l },
                y + b / 2.,
                z + w.max(0.) + h / 2.,
            ];
            e.test(
                von[1] >= 0.
                    && von[2] >= 0.
                    && bis[1] <= k.b
                    && bis[2] <= k.h
                    && y.min(k.b - y) >= einzel[0] / 2.
                    && z.min(k.h - z) >= einzel[1] / 2.,
                format!("{nr} · Ankerkörper oder Einzelausbreitung außerhalb des Betons"),
            );
            if i > 0 {
                e.test(
                    y - kabel[i - 1].1 >= (b + d.frei).max(einzel[0]),
                    format!("{nr} · Anker oder lokale Druckfelder überlappen"),
                )
            }
            e.anker.push(Kasten {
                nr: nr.clone(),
                von,
                bis,
                kg: a.anker_kg,
                gruppe: i,
            });
            *e.massen.entry("Anker".into()).or_default() += a.anker_kg;
            let bedarf = [0, 1].map(|u| spalt(kraft, a.platte[u], einzel[u]).max(a.teilkraft[u]));
            e.bericht.push(format!("{nr} · {} · PEd {kraft:.2} kN · Pressung {sigma:.2} / {:.2} MPa · Achse y/z {:.2}/{z:.2} · β {:.2}° · {}",if g.von_b==(idx==1){"Spannanker"}else{"Festanker"},a.sigma,y,a.beta,a.beleg));
            verteilen(s, e, idx, Some(i), y, [b, h], bedarf)?
        }
        let bedarf = [0, 1].map(|u| spalt(sum, [span, h][u], gesamt[u]).max(a.gesamt[u]));
        e.bericht.push(format!("{seite} · Blockkraft {sum:.2} kN · Achsbereich ab x {:.2} bis {:.2} mm ab Stirnseite · eigene Ringserie",a.tiefe,a.zone));
        verteilen(s, e, idx, None, k.b / 2., [span, h], bedarf)?
    }
    e.offen("Zulassung, Ankerkörper, Schweißdetails, Spaltzugmodell, Stirnzug, Montage, Verpressung und Umlenkung fachlich bestätigen");
    Ok(())
}
