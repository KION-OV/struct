use super::*;
#[derive(Clone, Copy)]
struct Partner {
    nr: usize,
    lage: usize,
    x: f64,
    lage_q: f64,
    a: f64,
    b: f64,
    d: f64,
}
struct Gruppe {
    x: f64,
    staebe: [Partner; 2],
    pos: [usize; 2],
}
fn partner(t: &Teil<'_>, e: &Ergebnis, v: &Eingabe, wand: bool) -> R<Vec<[Partner; 2]>> {
    let b = &e.basis;
    let j = if wand { 1 } else { b.j };
    let k = if wand { 2 } else { 1 };
    let l = 3 - k;
    let mut seiten: [Vec<Partner>; 2] = Default::default();
    for (i, s) in
        t.e.plan
            .staebe
            .iter()
            .enumerate()
            .filter(|(_, s)| s.lage % 2 == j)
    {
        let [a, p] = [s.start_m, s.ende_m].map(|x| b.lokal(x));
        let x = a[0];
        if x < v.von_mm - EPS || x > v.bis_mm + EPS {
            continue;
        }
        let (anfang, ende) = (a[k].min(p[k]), a[k].max(p[k]));
        let grenze = if wand { -b.platte_mm / 2. } else { b.rand };
        if anfang > grenze + t.f.eingabe.rand_mm + s.d / 2. + 1. || ende <= grenze {
            continue;
        }
        gilt(
            (p[0] - x).abs() < EPS && (p[l] - a[l]).abs() < EPS,
            "Die Grundstäbe liegen schräg zur Anschlussachse.",
        )?;
        let n = if wand {
            usize::from(a[1] > 0.)
        } else {
            s.lage / 2
        };
        seiten[n].push(Partner {
            nr: i + 1,
            lage: s.lage,
            x,
            lage_q: a[l],
            a: anfang,
            b: ende,
            d: s.d,
        });
    }
    for q in &mut seiten {
        q.sort_by(|a, b| a.x.total_cmp(&b.x));
    }
    let name = if wand { "Wand" } else { "Platte" };
    gilt(seiten[0].len()==seiten[1].len()&&(2..=1000).contains(&seiten[0].len()),format!("{name} · {} und {} ankommende Stäbe. Für die paarweise Anordnung beide Raster mit zwei bis 1000 Achsen angleichen.",seiten[0].len(),seiten[1].len()))?;
    Ok(seiten[0]
        .iter()
        .copied()
        .zip(seiten[1].iter().copied())
        .map(|(a, b)| [a, b])
        .collect())
}
fn l_form(v: &Eingabe, x: f64, i: usize) -> Form {
    let p = &v.winkel;
    let y = p.einstand[i];
    let z = -p.tiefe[i];
    let r = (p.rolle + p.d) / 2.;
    let mut f = Form::neu(p.d, [x, y, p.wand_mm]);
    f.linie([x, y, z + r]);
    f.biegen([x, y + r, z + r], [0., 0., -1.]);
    f.linie([x, y + r + p.platte_mm, z]);
    f
}
fn u_form(v: &Eingabe, b: &Achsen, x: f64) -> Form {
    let p = &v.steck;
    let r = (p.rolle + p.d) / 2.;
    let y = b.rand + v.stirn_mm + r;
    let unten = -b.platte_mm + p.achse_mm;
    let oben = -p.achse_mm;
    let mut f = Form::neu(p.d, [x, y + p.schenkel_mm, unten]);
    f.linie([x, y, unten]);
    f.biegen([x, y, unten + r], [0., -1., 0.]);
    f.linie([x, y - r, oben - r]);
    f.biegen([x, y, oben - r], [0., 0., 1.]);
    f.linie([x, y + p.schenkel_mm, oben]);
    f
}
pub(super) fn vorgaben(e: &Ergebnis, v: &Eingabe) -> R<()> {
    let r = &e.regeln;
    let b = &e.basis;
    gilt(
        wert(v.auflager_mm, b.von_y, b.bis_y),
        "Rechnerische Auflagerlinie innerhalb der Kontaktbreite angeben.",
    )?;
    let q = &v.winkel;
    let u = &v.steck;
    let l = (q.d + q.rolle) / 2.;
    let a = (u.d + u.rolle) / 2.;
    gilt(wert(q.rolle,r.rolle_l*q.d,2.*b.platte_mm-q.d)&&wert(q.einstand[0],b.von_y+q.d/2.+v.deckung_mm,b.bis_y)&&wert(q.einstand[1],q.einstand[0]+q.d+r.licht,b.bis_y-v.deckung_mm-q.d/2.)&&q.tiefe.iter().all(|d|wert(*d,l,b.platte_mm-v.deckung_mm-q.d/2.))&&
        wert(q.wand_mm,100.,10000.)&&wert(q.platte_mm,100.,10000.)&&wert(q.raster_mm,40.,500.)&&wert(q.verschieben_mm,0.,250.),"Winkelstäbe · Achsen innerhalb der Auflagerbreite, Rollendurchmesser, Schenkellängen, Teilung und Einbindetiefen prüfen.")?;
    gilt(
        wert(
            u.rolle,
            r.rolle_u * u.d,
            b.platte_mm - 2. * u.achse_mm - u.d - r.licht,
        ) && wert(u.achse_mm, v.deckung_mm + u.d / 2., b.platte_mm / 2.)
            && wert(v.stirn_mm, v.deckung_mm + u.d / 2., b.wand_mm)
            && wert(u.schenkel_mm, 100., 10000.)
            && wert(u.raster_mm, 40., r.teilung_mm + EPS)
            && wert(u.verschieben_mm, 0., 250.),
        "Steckbügel · Platz für zwei Bögen, Steg, Deckung, Abstände und Schenkellänge prüfen.",
    )?;
    let t = &v.rand;
    let radius = (u.d + t.d) / 2.;
    gilt(
        wert(
            t.abstand_mm,
            v.stirn_mm + a,
            v.stirn_mm + a + u.schenkel_mm - radius,
        ) && wert(
            t.tiefe_mm,
            u.achse_mm + radius,
            (b.platte_mm - t.d - r.licht) * 0.5,
        ) && wert(t.ueberstand_mm, 1., 1e4)
            && wert(t.zug_kn, 0., 1e3)
            && wert(t.as_mm2, 1., 1e5),
        "Randstäbe müssen innerhalb der U-Bügel liegen und die geforderten Abstände einhalten.",
    )?;
    Ok(())
}
fn rand(e: &mut Ergebnis, v: &Eingabe, s: &Teil<'_>, raum: &mut Raum) -> R<()> {
    let t = &v.rand;
    let lbd = e.regeln.anker(t.d, t.zug_kn, e.regeln.fbd_h);
    e.rand_lbd_mm = lbd;
    let kraft = as_mm2(t.d) * e.regeln.fyd / 1000.;
    let y = e.basis.rand + t.abstand_mm;
    for z0 in [-t.tiefe_mm, t.tiefe_mm - e.basis.platte_mm] {
        let mut f = Form::neu(t.d, [v.von_mm - t.ueberstand_mm, y, z0]);
        f.linie([v.bis_mm + t.ueberstand_mm, y, z0]);
        let m = raum
            .probe(
                e,
                v,
                f,
                e.regeln.licht,
                format!("{} · Randstab z {} mm", v.name, z(z0)),
                None,
            )
            .map_err(|m| format!("Randstab · {m}"))?;
        let pos = raum.setzen(e, m, "Randstab", s.f.dichte);
        e.fehlt(t.ueberstand_mm+EPS>=lbd&&t.zug_kn<=kraft+EPS&&t.as_mm2<=as_mm2(t.d)+EPS,format!("Pos. {pos} · Randstahl {} / {} mm², Zugkraft {} / {} kN und Verankerung {} / {} mm je Ende prüfen.",z(as_mm2(t.d)),z(t.as_mm2),z(t.zug_kn),z(kraft),z(t.ueberstand_mm),z(lbd)));
    }
    Ok(())
}
fn suche(
    t: &Teil<'_>,
    e: &mut Ergebnis,
    v: &Eingabe,
    wand: bool,
    raum: &mut Raum,
) -> R<Vec<Gruppe>> {
    let paare = partner(t, e, v, wand)?;
    let (weg, teilung, name) = if wand {
        (v.winkel.verschieben_mm, v.winkel.raster_mm, "Winkelstab")
    } else {
        (v.steck.verschieben_mm, v.steck.raster_mm, "Steckbügel")
    };
    let mut dx = vec![0.];
    for i in 1..=(weg / 5.).ceil() as usize {
        let d = (i as f64 * 5.).min(weg);
        dx.extend([d, -d]);
    }
    let mut gesetzt: Vec<Gruppe> = vec![];
    let n = paare.len();
    for (i, staebe) in paare.into_iter().enumerate() {
        let x0 = 0.5 * (staebe[0].x + staebe[1].x);
        let mut grund = String::from(
            "Die Randlücke oder der Versatz zwischen beiden Ausgangsstäben ist zu groß.",
        );
        let mut gefunden = false;
        for &d in &dx {
            let x = x0 + d;
            if x < v.von_mm - EPS
                || x > v.bis_mm + EPS
                || staebe.iter().any(|q| (q.x - x).abs() > weg + EPS)
                || gesetzt
                    .last()
                    .is_some_and(|q| x - q.x < 2. * e.regeln.licht || x - q.x > teilung + EPS)
            {
                continue;
            }
            if i == 0 && x - v.von_mm > teilung * 0.5 + EPS
                || i + 1 == n && v.bis_mm - x > teilung * 0.5 + EPS
            {
                continue;
            }
            let id = format!("{} · {name} bei {} mm", v.name, z(x));
            let f = if wand {
                l_form(v, x, 0)
            } else {
                u_form(v, &e.basis, x)
            };
            let a = match raum.probe(e, v, f, e.regeln.licht, id.clone(), None) {
                Ok(a) => a,
                Err(m) => {
                    grund = m;
                    raum.ablehnen(e)?;
                    continue;
                }
            };
            let b = if wand {
                match raum.probe(
                    e,
                    v,
                    l_form(v, x, 1),
                    e.regeln.licht,
                    format!("{id} · 2"),
                    Some(&a),
                ) {
                    Ok(q) => Some(q),
                    Err(m) => {
                        grund = m;
                        raum.ablehnen(e)?;
                        continue;
                    }
                }
            } else {
                None
            };
            let pos = raum.setzen(e, a, name, t.f.dichte);
            let pos2 = b
                .map(|p| raum.setzen(e, p, name, t.f.dichte))
                .unwrap_or(pos);
            gesetzt.push(Gruppe {
                x,
                staebe,
                pos: [pos, pos2],
            });
            gefunden = true;
            break;
        }
        gilt(
            gefunden,
            format!(
                "{name} {} bei {} mm · kein Platz innerhalb ±{} mm. {grund}",
                i + 1,
                z(x0),
                z(weg)
            ),
        )?;
    }
    Ok(gesetzt)
}
fn kontrollieren(
    t: &Teil<'_>,
    e: &mut Ergebnis,
    v: &Eingabe,
    wand: bool,
    liste: &[Gruppe],
) -> R<()> {
    let art = if wand { "Winkelstab" } else { "Steckbügel" };
    let b = &e.basis;
    let r = &e.regeln;
    let d = if wand { v.winkel.d } else { v.steck.d };
    let rolle = if wand { v.winkel.rolle } else { v.steck.rolle };
    let rad = (d + rolle) / 2.;
    let (von, bis) = if wand {
        (0., v.winkel.wand_mm)
    } else {
        let x = b.rand + v.stirn_mm + rad;
        (x, x + v.steck.schenkel_mm)
    };
    let start = if wand { 0 } else { 2 };
    let mut meldungen = vec![];
    let mut breite_max = 0f64;

    for (k, g) in liste.iter().enumerate() {
        let links = if k == 0 {
            2. * (g.x - v.von_mm)
        } else {
            g.x - liste[k - 1].x
        };
        let rechts = if k + 1 == liste.len() {
            2. * (v.bis_mm - g.x)
        } else {
            liste[k + 1].x - g.x
        };
        let breite = links.max(rechts);
        breite_max = breite_max.max(breite);
        let ab = (if k == 0 { g.x } else { links / 2. })
            .min(if k + 1 == liste.len() {
                b.lauf_mm - g.x
            } else {
                rechts / 2.
            })
            .min(v.deckung_mm + d / 2.);
        gilt(ab >= d * 0.5, "Abstand im Bogen nicht ermittelbar.")?;
        for (i, s) in g.staebe.iter().enumerate() {
            let index = start + i;
            let kraft = e
                .faelle
                .iter()
                .filter(|q| q.bereich == if wand { "Wand" } else { "Platte" })
                .map(|q| q.zug_gesamt[i])
                .fold(0., f64::max)
                * breite
                / 1000.;
            let sigma = 1000. * kraft / as_mm2(d);
            let sigma_host = 1000. * kraft / as_mm2(s.d) + t.e.nachweis.anschluss[s.lage].zug;
            let lage = if wand {
                v.winkel.einstand[i]
            } else if (i == 0) == b.unten {
                -b.platte_mm + v.steck.achse_mm
            } else {
                -v.steck.achse_mm
            };
            let licht = (g.x - s.x).hypot(lage - s.lage_q) - (s.d + d) * 0.5;
            let mut nachbar = None;
            let bereich = |q: &Gruppe| {
                let h = q.staebe[i];
                (
                    (q.x - 0.5 * d).min(h.x - 0.5 * h.d),
                    (q.x + 0.5 * d).max(h.x + 0.5 * h.d),
                )
            };
            if k > 0 {
                nachbar = Some(bereich(g).0 - bereich(&liste[k - 1]).1)
            }
            if k + 1 < liste.len() {
                nachbar = Some(
                    nachbar
                        .unwrap_or(f64::INFINITY)
                        .min(bereich(&liste[k + 1]).0 - bereich(g).1),
                )
            }
            let phi = d.max(s.d);
            let alpha6 = r.a6(phi);
            let delta = (licht - (4. * s.d.min(d)).min(50.)).max(0.);
            let faktor = if v.land == "DE" && nachbar.is_some_and(|x| x <= 5. * phi + EPS) {
                1.30
            } else {
                1.
            };
            let fbd = if wand { r.fbd_v } else { r.fbd_h };
            let soll = faktor
                * (r.l0(d, sigma, fbd, alpha6)
                    .max(r.l0(s.d, sigma_host, fbd, alpha6))
                    + delta);
            let anfang = s.a.max(von);
            let ende = s.b.min(bis);
            let vorhanden = (ende - anfang).max(0.);
            let lbd = r.anker(d, kraft, r.fbd_h);
            let nutzbar = if wand {
                v.winkel.platte_mm
            } else {
                v.steck.schenkel_mm
            };
            let rolle_min = r.rolle(d, kraft, ab, wand);
            let mut quer = 0;
            for x in t.e.plan.staebe.iter().filter(|x| x.lage == (s.lage ^ 1)) {
                let [a, c] = [x.start_m, x.ende_m].map(|w| b.lokal(w));
                let y = a[if wand { 2 } else { 1 }];
                if y >= anfang - EPS
                    && y <= ende + EPS
                    && a[0].min(c[0]) <= s.x.min(g.x) + EPS
                    && a[0].max(c[0]) >= s.x.max(g.x) - EPS
                {
                    quer += 1;
                }
            }
            let passt = breite > 0.
                && rolle + EPS >= rolle_min
                && sigma <= r.fyd + EPS
                && sigma_host <= r.fyd + EPS
                && licht + EPS >= r.licht
                && vorhanden + EPS >= soll
                && nutzbar + EPS >= lbd
                && nachbar.is_some_and(|x| x + EPS >= (2. * phi).max(20.))
                && quer > 0
                && as_mm2(d) <= 0.5 * as_mm2(s.d) + EPS
                && quer as f64 * as_mm2(t.lagen[s.lage ^ 1][0]) + EPS >= as_mm2(d);
            if !passt && meldungen.len() < 60 {
                meldungen.push(format!("{art} · Pos. {} bei {} mm · Ø {} zu Ø {} · Rolle {} / {} mm · Stahl {} und {} MPa · licht {} mm, Nachbar {} mm · Übergreifung {} / {} mm, Anker {} / {} mm · {} Querungen. Anschlussfläche höchstens 50 % des Gegenstabs.",g.pos[i],z(g.x),z(d),z(s.d),z(rolle),z(rolle_min),z(sigma),z(sigma_host),z(licht),z(nachbar.unwrap_or(0.)),z(vorhanden),z(soll),z(nutzbar),z(lbd),quer));
            }
            e.orte.push(Ortssatz {
                form: art.into(),
                x: g.x,
                lage: index,
                stab: s.nr,
                gegenstab: g.staebe[i ^ 1].nr,
                pos: g.pos[i],
                breite_mm: breite,
                zug_kn: kraft,
                sigma_mpa: sigma,
                rolle_erf_mm: rolle_min,
                ab_mm: ab,
                licht_mm: licht,
                nachbar_mm: nachbar,
                alpha6,
                faktor,
                delta_mm: delta,
                quer,
                l0_soll_mm: soll,
                l0_ist_mm: vorhanden,
                lbd_soll_mm: lbd,
                lbd_ist_mm: nutzbar,
                erfuellt: passt,
            });
        }
    }
    let as_ist = as_mm2(d) * 1000. / breite_max;
    e.max_teilung[usize::from(!wand)] = breite_max;
    for j in start..start + 2 {
        e.as_verlegt[j] = as_ist;
        if e.as_erforderlich[j] > EPS {
            e.nennteilung_grenze_mm[j] = Some(as_mm2(d) * 1000. / e.as_erforderlich[j]);
        }
        if as_ist + EPS < e.as_erforderlich[j] {
            meldungen.push(format!(
                "{art} · Lage {} · {} mm²/m verlegt, {} mm²/m erforderlich.",
                j + 1,
                z(as_ist),
                z(e.as_erforderlich[j])
            ));
        }
    }
    for m in meldungen {
        e.fehlt(false, m);
    }
    Ok(())
}
/// Eine Wandgrundlage kann am Mittelebenenmodell ins Leere ragen.
/// Die tatsächliche Stirnfläche ist die Oberfläche der angeschlossenen Platte.
fn grundenden(t: &Teil<'_>, e: &mut Ergebnis, v: &Eingabe, wand: bool) -> R<()> {
    let b = &e.basis;
    let mut fehler = vec![];
    for (i, s) in t.e.plan.staebe.iter().enumerate() {
        let [a, c] = [s.start_m, s.ende_m].map(|p| b.lokal(p));
        if a[0].max(c[0]) < v.von_mm - EPS || a[0].min(c[0]) > v.bis_mm + EPS {
            continue;
        }
        let z0 = a[2].min(c[2]);
        if wand {
            if z0 >= s.d / 2. + v.deckung_mm - EPS {
                continue;
            }
            let y0 = a[1].min(c[1]);
            let y1 = a[1].max(c[1]);
            if y0 < b.von_y + s.d / 2. + v.deckung_mm - EPS
                || y1 > b.bis_y - s.d / 2. - v.deckung_mm + EPS
                || z0 < -b.platte_mm + v.deckung_mm + s.d / 2. - EPS
            {
                fehler.push(format!("Wand · Pos. {} / Stab {} · Grundstab ragt über die Rohbaukante der Platte oder unterschreitet die Enddeckung. Im Mittelebenenmodell mindestens {} mm Stirnabstand der Wand prüfen.",s.pos,i+1,z(b.platte_mm/2.+v.deckung_mm)));
            }
        } else if s.lage % 2 == b.j && a[1].min(c[1]) < b.bis_y + EPS {
            let beginn = a[1].min(c[1]);
            if beginn >= v.auflager_mm - EPS {
                fehler.push(format!("Platte · Pos. {} / Stab {} · Stabende bei y {} mm erreicht die rechnerische Auflagerlinie {} mm nicht.",s.pos,i+1,z(beginn),z(v.auflager_mm)));
            }
        }
    }
    for m in fehler {
        e.fehlt(false, m);
    }
    Ok(())
}
pub(super) fn verlegen(
    s: &Teil<'_>,
    w: &Teil<'_>,
    v: &Eingabe,
    e: &mut Ergebnis,
    raum: &mut Raum,
) -> R<()> {
    grundenden(s, e, v, false)?;
    grundenden(w, e, v, true)?;
    rand(e, v, s, raum)?;
    let gruppe = suche(s, e, v, false, raum)?;
    kontrollieren(s, e, v, false, &gruppe)?;
    let gruppe = suche(w, e, v, true, raum)?;
    kontrollieren(w, e, v, true, &gruppe)?;
    let ende = e.basis.rand + v.stirn_mm + 0.5 * (v.steck.rolle + v.steck.d) + v.steck.schenkel_mm;
    let nutzbar = ende - e.basis.bis_y;
    let soll = e.regeln.reichweite * v.spannweite_mm;
    e.fehlt(
        nutzbar + EPS >= soll,
        format!(
            "Obere Randbewehrung ab Auflagerrand {} / {} mm.",
            z(nutzbar),
            z(soll)
        ),
    );
    let mut fehler = vec![];
    for i in 0..4 {
        e.tragfaehig_verankert[i] = e.orte.iter().any(|q| q.lage == i)
            && e.orte.iter().filter(|q| q.lage == i).all(|q| q.erfuellt);
    }
    for q in &mut e.faelle {
        if q.bereich == "Wand" {
            let stahl = (e.as_verlegt[0] + e.as_verlegt[1]) * e.regeln.fyd / 1000.;
            q.schub_widerstand_mpa = (e.regeln.mu * (stahl - q.zug[0] - q.zug[1])
                / e.basis.breite())
            .max(0.)
            .min(q.schub_grenze_mpa);
            if !e.tragfaehig_verankert[0] || !e.tragfaehig_verankert[1] {
                q.schub_widerstand_mpa = 0.;
            }
            if q.schub_mpa > q.schub_widerstand_mpa + EPS {
                fehler.push(format!(
                    "{} · {} · Fugenschub {} / {} MPa.",
                    q.fall,
                    q.quelle,
                    z(q.schub_mpa),
                    z(q.schub_widerstand_mpa)
                ));
                q.erfuellt = false;
            }
        }
        let start = if q.bereich == "Wand" { 0 } else { 2 };
        q.erfuellt &= (0..2).all(|i| {
            e.tragfaehig_verankert[start + i] && q.as_mm2_m[i] <= e.as_verlegt[start + i] + EPS
        });
    }
    for m in fehler {
        e.fehlt(false, m);
    }
    if e.orte.iter().any(|q| !q.erfuellt) {
        e.offen("Bei nicht verankerten Stäben darf die rechnerische Fugen- und Stahltragfähigkeit nicht angesetzt werden.");
    }
    e.offen("Zusätzliche Verbindungen mit eigenen Verankerungen. Versatz, Stoßanteile und Spaltzug im Übergreifungsbereich des Gesamtquerschnitts sowie die Eignung der Querbewehrung am D-Bereich belegen.");
    Ok(())
}
