use super::*;
use import::{arr, num};
fn flaeche(d: &Detail, z: &Zweck) -> f64 {
    d.positionen
        .iter()
        .filter(|g| g.zweck == *z)
        .map(|g| g.n as f64 * fl(g.d))
        .sum()
}
fn knotenrand(d: &Detail, i: usize, u: Punkt, v: Punkt, offset: f64) -> Option<P> {
    let (mut a, mut b) = (-1e10f64, 1e10f64);
    for j in 0..2 {
        let h = d.knoten[i][j] / 2.;
        let y = v[j] * offset;
        if u[j].abs() < 1e-10 {
            if y.abs() > h {
                return None;
            }
        } else {
            let l = (-h - y) / u[j];
            let r = (h - y) / u[j];
            a = a.max(l.min(r));
            b = b.min(l.max(r))
        }
    }
    (a <= b).then_some([a, b])
}
fn verankerung(
    m: &Modell,
    d: &Detail,
    r: &Regeln,
    e: &mut Ergebnis,
    z: &Zweck,
    kraft: f64,
    fall: &str,
    de: bool,
) -> R<()> {
    let a = flaeche(d, z);
    let fs = m.fyk / r.gs;
    let fd = m.fck * r.acc / r.gc;
    e.bedarf(z, kraft * 1000. / fs, a, fall);
    if a <= 0. {
        return Ok(());
    }
    let sigma = kraft * 1000. / a;
    let mut stat = [0.; 2];
    for (j, g) in d
        .positionen
        .iter()
        .enumerate()
        .filter(|(_, g)| g.zweck == *z)
    {
        let pos = format!("{fall} · P{}", j + 1);
        let mut verf = [g.halb; 2];
        let mut eta = r.verbund;
        let mut faktor = r.quer;
        let mut feld = [0.; 2];
        match *z {
            Zweck::Zug(i) => {
                let s = &m.staebe[i];
                let u = ein(diff(ort(m, s.b), ort(m, s.a)));
                let v = quer(u);
                if s.gut {
                    eta = 1.
                }
                if !s.querzug {
                    faktor = 1.
                }
                stat[0] += fl(g.d) * g.n as f64 * g.versatz;
                stat[1] += fl(g.d) * g.n as f64 * g.lage;
                for h in 0..2 {
                    let k = [s.a, s.b][h];
                    let Some([lo, hi]) =
                        knotenrand(d, k, u.map(|v| if h == 0 { -v } else { v }), v, g.versatz)
                    else {
                        e.pruefe(false, format!("{pos} · verfehlt K{}", k + 1));
                        continue;
                    };
                    e.pruefe(
                        lo <= 0. && hi >= 0. && g.ende[h] >= hi,
                        format!("{pos} · K{} nicht durchlaufen", k + 1),
                    );
                    feld[h] = hi;
                    verf[h] = g.ende[h] - lo;
                    if let Some(pl) = &m.knoten[k].pressung {
                        let proj = sk(u, [-pl.normal[1], pl.normal[0], 0.]).abs();
                        verf[h] =
                            verf[h].min(g.ende[h] + (pl.breite[0] / 2. - pl.ex[0].abs()) * proj)
                    }
                }
            }
            Zweck::Strebe(i, _) => verf = [g.halb - m.staebe[i].ausbreitung / 2.; 2],
            Zweck::Knoten(k, h) => {
                let pl = m.knoten[k].pressung.as_ref().unwrap();
                verf = [g.halb - pl.breite[h] / 2. - pl.ex[h].abs(); 2]
            }
            _ => continue,
        }
        let fbd = 2.25 * eta * r.act * m.fctk / r.gc;
        let grund = g.d * sigma / (4. * fbd);
        let soll = if kraft > 1e-7 {
            (faktor * grund).max(10. * g.d).max(100.)
        } else {
            0.
        };
        for h in 0..2 {
            let end = &g.haken[h];
            if end.winkel != 0 {
                let min = d.form_min.max(if de {
                    if g.d < 20. {
                        4.
                    } else {
                        7.
                    }
                } else {
                    0.
                }) * g.d;
                let ab = end.ab.min(m.deckung + g.d / 2.).min(if g.n > 1 {
                    g.teilung / 2.
                } else {
                    f64::INFINITY
                });
                let druck = sigma * fl(g.d) * (1. / ab + 1. / (2. * g.d)) / fd;
                e.pruefe(
                    end.rolle >= min.max(druck),
                    format!(
                        "{pos} · Ende {} · Rolle {:.1} < {:.1} mm",
                        h + 1,
                        end.rolle,
                        min.max(druck)
                    ),
                );
                e.nachweis.push(format!(
                    "{pos} · 8.3 · Ende {} · a_b {ab:.1}, Dmin {:.1}, Druck {:.1} mm",
                    h + 1,
                    min,
                    druck
                ));
                e.fehlt(
                    end.wirksam == 0.,
                    format!(
                        "P{} · äquivalente Hakenlänge, Schenkel und Querhalt separat prüfen",
                        j + 1
                    ),
                );
                verf[h] += end.wirksam
            }
            e.pruefe(
                verf[h] + 1e-6 >= soll,
                format!("{pos} · Ende {} · Verankerung zu kurz", h + 1),
            )
        }
        e.nachweis.push(format!("{pos} · σs {sigma:.2} MPa · fbd {fbd:.3} MPa · lb,rqd {grund:.2} × {faktor:.2} · lbd {soll:.1} / A {:.1} B {:.1} mm",verf[0],verf[1]));
        if let Some(s) = &g.ueber {
            let l = if let Zweck::Zug(i) = z {
                let a = &m.staebe[*i];
                len(diff(ort(m, a.a), ort(m, a.b)))
            } else {
                0.
            };
            let alpha = if de {
                if g.d >= 16. {
                    2.
                } else {
                    1.4
                }
            } else {
                1.
            };
            let zusatz = if s.sprung.abs() - g.d > (4. * g.d).min(50.) {
                s.sprung.abs() - g.d
            } else {
                0.
            };
            let l0 = (s.alpha6 * grund * faktor)
                .max(15. * g.d)
                .max(200.)
                .max(s.min)
                + zusatz;
            e.pruefe(
                s.laenge >= l0
                    && s.alpha6 >= alpha
                    && s.alpha6 <= 3.
                    && s.min > 0.
                    && s.mitte - s.laenge / 2. >= g.ende[0] + feld[0]
                    && s.mitte + s.laenge / 2. <= g.ende[0] + l - feld[1],
                format!("{pos} · Stoßlänge, α6 oder Knotenabstand prüfen"),
            );
            e.nachweis.push(format!(
                "{pos} · 8.7 · α6 {:.2} · l0 ≥ {l0:.1} / {:.1} mm · {}",
                s.alpha6, s.laenge, s.beleg
            ));
            e.fehlt(da(&s.beleg), format!("P{} · Stoßbeleg fehlt", j + 1));
            e.fehlt(
                false,
                format!(
                    "P{} · Stoßanteil, Versatz, Lastpfad und Querhalt separat belegen",
                    j + 1
                ),
            )
        }
    }
    if let Zweck::Zug(i) = *z {
        let s = &m.staebe[i];
        e.fehlt(
            nah(a, s.anzahl as f64 * fl(s.d))
                && stat.iter().all(|v| v.abs() < 1e-6)
                && d.positionen
                    .iter()
                    .filter(|g| g.zweck == *z)
                    .all(|g| g.d == s.d && g.ueber.is_none()),
            format!(
                "{} · Querschnitt oder Schwerpunkt verändert. Kräfte in STRUCT neu rechnen",
                z.name()
            ),
        )
    }
    Ok(())
}
pub(super) fn rechnen(v: &Eingabe, b: &Basis, i: usize) -> R<Ergebnis> {
    let m = &b.modelle[i];
    let d = &v.details[i];
    let r = &b.regeln;
    let de = b.land == "DE";
    let mut e = Ergebnis::default();
    if !m.konsole {
        e.fehlt(
            false,
            "Wanddicke, Randanschlüsse und Einstufung nach 9.7 fachlich nachweisen",
        )
    }
    if !v.quelle["strutTieDesign"]["planReference"].is_null() {
        e.fehlt(
            false,
            "Lokale Kontur, Ebenenlage und Öffnungen mit dem PLAN-Objekt abgleichen",
        )
    }
    if m.quellen.iter().any(|q| q.schnitt) {
        e.fehlt(
            false,
            "Abgleich des lokalen Schnittwerts mit dem globalen FEM-Stab separat prüfen",
        )
    }
    eisen::grenzen(m, d, &mut e)?;
    check(
        (6000. ..=9000.).contains(&d.dichte) && d.licht > 0. && (1. ..=100.).contains(&d.form_min),
        "Dichte kg/m³, lichten Mindestabstand und Mindestrolle D/Ø angeben",
    )?;
    eisen::bauen(m, d, de, &mut e)?;
    e.fehlt(
        d.stand == d.schluessel(&v.pruefwert),
        "Detailstand noch nicht geprüft",
    );
    e.fehlt(!b.probe, "Synthetische Eingaben ohne Projektgeltung");
    e.fehlt(
        !m.konsole || d.konsole.is_some(),
        "Konsolenbügel und Zusatzkräfte belegen",
    );
    e.fehlt(
        m.konsole || d.konsole.is_none(),
        "Konsolenansatz bei Wandträger entfernen",
    );
    e.fehlt(
        m.oeffnungen.is_empty(),
        "Öffnungen · Randstäbe, Laibung und Aufhängung prüfen",
    );
    e.fehlt(
        d.positionen.iter().all(|g| g.zweck != Zweck::Frei),
        "Freie Zulagen · nur geometrisch geprüft",
    );
    e.fehlt(
        [&d.beleg, &d.regel, &d.stahl, &d.nummer, &d.index]
            .iter()
            .all(|s| da(s)),
        "Plankopf, Material, nationale Fundstelle und Geometriebeleg fehlen",
    );
    let fd = m.fck * r.acc / r.gc;
    let fs = m.fyk / r.gs;
    let model = &v.quelle["strutTieDesign"]["models"][i];
    let mut max = BTreeMap::new();
    for c in arr(&model["cases"])? {
        let fall = c["case"].as_str().ok_or("Fall fehlt")?;
        let x = &c["check"];
        for s in arr(&x["issues"])? {
            e.pruefe(false, format!("{fall} · STRUCT · {s}"))
        }
        for s in arr(&x["open"])? {
            e.fehlt(false, format!("STRUCT · {s}"))
        }
        e.fehlt(
            x["criteriaMet"] == true,
            format!("{fall} · STRUCT-Nachweis offen"),
        );
        e.nachweis.push(format!(
            "{fall} · {} · fcd {fd:.2} / fyd {fs:.2} MPa",
            if m.fem {
                c["source"]["combination"]["factors"].to_string()
            } else {
                c["source"]["basis"].to_string()
            }
        ));
        let mut ties = vec![0usize; m.knoten.len()];
        for (j, s) in m.staebe.iter().enumerate() {
            if s.zug && num(&x["members"][j]["N"])? > 1e-7 {
                ties[s.a] += 1;
                ties[s.b] += 1
            }
        }
        for (j, s) in m.staebe.iter().enumerate() {
            let y = &x["members"][j];
            let force = num(&y["N"])?;
            let n = force.abs();
            e.pruefe(
                n <= 1e-7 || (force > 0.) == s.zug,
                format!("{fall} · S{} · Kraftumkehr", j + 1),
            );
            e.nachweis.push(format!(
                "{fall} · S{} · {} → {} · N {force:.3} kN",
                j + 1,
                m.knoten[s.a].name,
                m.knoten[s.b].name
            ));
            let best = max.entry(j).or_insert((0., fall));
            if n > best.0 {
                *best = (n, fall)
            }
            if s.zug {
                check(
                    nah(num(&y["requiredAs"])?, n * 1000. / fs)
                        && nah(num(&y["As"])?, fl(s.d) * s.anzahl as f64),
                    "STRUCT · Zugfläche abweichend",
                )?;
                verankerung(m, d, r, &mut e, &Zweck::Zug(j), n, fall, de)?
            } else {
                for h in 0..2 {
                    let k = [s.a, s.b][h];
                    let a = s.breite[h];
                    let breite = s.ausbreitung;
                    let spannung = n * 1000. / (a * m.dicke);
                    let limit = fd * (0.6 * r.nu[s.risse]).min(1.);
                    let node = fd * r.knoten[ties[k].min(2)];
                    check(
                        nah(num(&y["stress"][h])?, spannung)
                            && nah(num(&y["limit"])?, limit)
                            && nah(num(&y["nodeLimits"][h])?, node),
                        "STRUCT · Druckgrenzen abweichend",
                    )?;
                    e.pruefe(
                        spannung <= limit.min(node),
                        format!("{fall} · Druckstrebe {} / K{}", j + 1, k + 1),
                    );
                    let u = quer(ein(diff(ort(m, s.a), ort(m, s.b))));
                    e.pruefe(
                        (0..2).all(|l| u[l].abs() * a <= d.knoten[k][l] + 1e-6),
                        format!("K{} · Strebenbreite passt nicht", k + 1),
                    );
                    e.nachweis.push(format!("{fall} · D{} / K{} · σc {spannung:.3} MPa · Grenzwerte Strebe {limit:.3}, Knoten {node:.3} MPa",j+1,k+1));
                    if breite > a + 1e-7 {
                        let (form, t) = if breite <= s.hoehe / 2. {
                            ("6.58", 1. - a / breite)
                        } else {
                            let h = if de { s.hoehe } else { s.h_at };
                            check(h > a, "H bzw. h prüfen")?;
                            ("6.59", 1. - 0.7 * a / h)
                        };
                        let kraft = 0.25 * n * t;
                        let q = arr(&y["splitting"])?
                            .iter()
                            .find(|q| q["end"] == h)
                            .ok_or("Spaltzug fehlt")?;
                        check(
                            q["formula"] == form && nah(num(&q["T"])?, kraft),
                            "Spaltkraft abweichend",
                        )?;
                        e.nachweis
                            .push(format!("{fall} · {form} · Spaltzug {kraft:.3} kN"));
                        verankerung(m, d, r, &mut e, &Zweck::Strebe(j, h), kraft, fall, de)?
                    }
                }
            }
        }
        for (j, k) in m.knoten.iter().enumerate() {
            let y = &x["nodes"][j];
            let lim = fd * r.knoten[ties[j].min(2)];
            check(
                y["ties"] == ties[j] && nah(num(&y["limit"])?, lim),
                "Knotentyp abweichend",
            )?;
            let f = [0usize, 1].map(|h| {
                num(&y["load"][h]).unwrap_or_default() + num(&y["reaction"][h]).unwrap_or_default()
            });
            e.nachweis.push(format!(
                "{fall} · K{} {} · Randkraft {:.3} / {:.3} kN · Grenze {lim:.3} MPa",
                j + 1,
                y["type"],
                f[0],
                f[1]
            ));
            if f[0].hypot(f[1]) <= 1e-7 {
                continue;
            }
            let Some(pl) = &k.pressung else {
                e.fehlt(
                    k.anker && y["anchorOnly"] == true,
                    format!("K{} · Druckfläche fehlt", j + 1),
                );
                continue;
            };
            let p = &y["bearing"];
            let dr = f[0] * pl.normal[0] + f[1] * pl.normal[1];
            let a = [0usize, 1].map(|h| pl.breite[h] - 2. * pl.ex[h].abs());
            check(
                a.iter().all(|&x| x > 0.)
                    && pl.tiefe > 0.
                    && pl.verteilung[1] <= m.dicke
                    && nah(pl.normal[0].hypot(pl.normal[1]), 1.)
                    && nah(dr, num(&p["compression"])?),
                "Druckplatte prüfen",
            )?;
            let scale = (0..2)
                .map(|h| {
                    ((pl.verteilung[h] - 2. * pl.ex[h].abs()) / a[h]).min(1. + pl.tiefe / a[h])
                })
                .fold(3f64, f64::min);
            check(
                scale >= 1. - 1e-8 && nah(scale, num(&p["factor"])?),
                "Flächenausbreitung prüfen",
            )?;
            let mut sicher = true;
            for h in 0..2 {
                let kraft = pl.spaltbedarf[h].max(dr.max(0.) * 0.25 * (1. - 1. / scale));
                check(
                    nah(kraft, num(&p["transverseKN"][h])?),
                    "Querzug abweichend",
                )?;
                let z = Zweck::Knoten(j, h);
                sicher &= pl.spaltbedarf[h] > 0. && flaeche(d, &z) * fs >= kraft * 1000.;
                e.nachweis
                    .push(format!("{fall} · {} · Spaltzug {kraft:.3} kN", z.name()));
                verankerung(m, d, r, &mut e, &z, kraft, fall, de)?
            }
            let fr =
                a[0] * a[1] * (fd * if sicher { scale } else { r.ohne_spalt }).min(lim) / 1000.;
            e.pruefe(
                dr <= fr && dr >= 0.,
                format!("{fall} · K{} · Teilflächenpressung", j + 1),
            );
            e.nachweis.push(format!("{fall} · K{} · Ac0 {:.1} mm² · Spaltbewehrung rechnerisch gedeckt {sicher} · FEd {dr:.2} / min(FRdu, Knotengrenze) {fr:.2} kN",j+1,a[0]*a[1]));
        }
        if let Some(a) = &d.konsole {
            check(
                a.knoten < m.knoten.len()
                    && a.zug < m.staebe.len()
                    && m.staebe[a.zug].zug
                    && a.ac > 0.
                    && a.hc > 0.
                    && a.z > 0.
                    && a.vrd > 0.
                    && (0.01..=5.).contains(&a.k1)
                    && (0.01..=5.).contains(&a.k2)
                    && da(&a.beleg),
                "Konsole · Tragmodell, Geometrie, Faktoren, VRd,c und Fundstelle erforderlich",
            )?;
            let y = &x["nodes"][a.knoten];
            let f = (num(&y["load"][1])? + num(&y["reaction"][1])?).abs();
            let s = &m.staebe[a.zug];
            e.fehlt(
                f > 0.
                    && (s.a == a.knoten || s.b == a.knoten)
                    && a.ac < a.z
                    && (1. ..=2.5).contains(&(a.z / a.ac)),
                "Konsolenansatz und Lasteinleitung prüfen",
            );
            let a0 = ort(m, s.a);
            let b0 = ort(m, s.b);
            e.pruefe(
                nah(a0[1], b0[1])
                    && a.ac <= (a0[0] - b0[0]).abs()
                    && a.hc <= d.rand[3] - d.rand[2]
                    && a.z <= a.hc,
                "Konsolenansatz außerhalb der Geometrie",
            );
            let area = flaeche(d, &Zweck::Zug(a.zug));
            e.nachweis.push(format!("{fall} · Konsolen-Projektregel · ac/hc {:.3}, z/ac {:.3}, Fv {f:.3} / VRd,c {:.3} kN · {}",a.ac/a.hc,a.z/a.ac,a.vrd,a.beleg));
            for (vert, wert) in [
                (false, if a.ac <= 0.5 * a.hc { a.k1 * area } else { 0. }),
                (
                    true,
                    if a.ac >= 0.5 * a.hc && f > a.vrd {
                        a.k2 * f * 1000. / fs
                    } else {
                        0.
                    },
                ),
            ] {
                let z = Zweck::Schlaufe(vert);
                let mut vorh = 0.;
                for g in d.positionen.iter().filter(|g| g.zweck == z) {
                    let p = ort(m, a.knoten);
                    let sign = (ort(m, if s.a == a.knoten { s.b } else { s.a })[0] - p[0]).signum();
                    for j in 0..g.n {
                        let (x, y) = (
                            g.anfang[0] - if vert { j as f64 * g.teilung } else { 0. },
                            g.anfang[1] + if vert { 0. } else { j as f64 * g.teilung },
                        );
                        let q = (x - p[0]) * sign;
                        let ok = if vert {
                            q >= 0. && q <= a.ac && y + g.halb >= p[1] && y - g.halb <= p[1] - a.z
                        } else {
                            y <= p[1] && y >= p[1] - a.z && q - g.halb <= 0. && q + g.halb >= a.ac
                        };
                        if ok {
                            vorh += 2. * fl(g.d)
                        } else {
                            e.pruefe(
                                false,
                                format!("{} · Ring außerhalb der Konsolzone", z.name()),
                            )
                        }
                    }
                }
                e.bedarf(&z, wert, vorh, fall)
            }
        }
    }
    for (j, (n, fall)) in max {
        e.nachweis
            .insert(0, format!("S{} · größtes |N| {n:.3} kN · {fall}", j + 1))
    }
    Ok(e)
}
