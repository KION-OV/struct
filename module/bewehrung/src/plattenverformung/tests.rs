use super::*;

#[test]
fn anhang_b_und_zeitversetzte_belastung() {
    let mut zweite = last(14.);
    zweite.fall = "G+Q".into();
    let lasten = [last(8.), zweite];
    let k = kontext(&lasten);
    let mut v = vorgabe("DE", "Bayern", "G", true);
    let e = rechnen(&v, &k, &BTreeMap::new()).unwrap();
    let t = &e.zeit;
    nah(t.h0_mm, 240.);
    nah(t.kh, 0.81);
    nah(t.phi_rh, 1.4319918293900393);
    nah(t.beta_h, 615.5360847414145);
    nah(t.phi_ausbau, 1.0340572489665987);
    nah(t.phi_ende_0, 1.8880231515570762);
    nah(t.phi_ende_a, 1.4288058958651106);
    nah(t.ecd0 * 1000., 0.3620942640862215);
    nah(t.schwinden[0] * 1000., 0.17104128220284524);
    nah(t.schwinden[1] * 1000., 0.3409262573412157);
    let q = &e.streifen[0].faelle[1];
    let erwarte = |ec: f64| {
        1e6 * 4700_f64.powi(2)
            / (8.
                * (1000. * 240_f64.powi(3) / 12. * ec
                    + 2. * (ES - ec) * PI * 36. * 10. * 80_f64.powi(2)))
    };
    nah(
        q.extrem[2].w_mm,
        8. * erwarte(t.e_eff[1]) + 6. * erwarte(t.e_eff[2]),
    );
    nah(
        q.extrem[3].w_mm,
        q.extrem[2].w_mm - 8. * erwarte(t.e_eff[0]),
    );
    v.klima.endwert = true;
    let ende = rechnen(&v, &k, &BTreeMap::new()).unwrap();
    assert!(ende.zeit.phi_ende_0 > t.phi_ende_0 && ende.zeit.schwinden[1] > t.schwinden[1]);
    v.klima.ta = 27.;
    assert!(rechnen(&v, &k, &BTreeMap::new()).is_err());
}
#[test]
fn stationsprofil_punktlast_und_freie_breite() {
    let lasten = [last(10.)];
    let mut k = kontext(&lasten);
    let mut v = vorgabe("DE", "Bayern", "G", true);
    let s = &mut v.streifen[0];
    s.konstant = false;
    s.profil = vec![Profil {
        fall: "G".into(),
        punkte: vec![
            Station {
                x_mm: 0.,
                werte: last(0.).werte,
            },
            Station {
                x_mm: 2350.,
                werte: last(10.).werte,
            },
            Station {
                x_mm: 4700.,
                werte: last(0.).werte,
            },
        ],
    }];
    let e = rechnen(&v, &k, &BTreeMap::new()).unwrap();
    let f = &e.streifen[0].faelle[0];
    let ei = 1000. * 240_f64.powi(3) / 12. * 33000.
        + 2. * (ES - 33000.) * PI * 36. * 10. * 80_f64.powi(2);
    nah(f.extrem[0].w_mm, 10e6 * 4700_f64.powi(2) / (12. * ei));
    nah(f.extrem[0].x_mm, 2350.);
    k.ringe.push(vec![
        [1700., 1100.],
        [2050., 1100.],
        [2050., 1450.],
        [1700., 1450.],
    ]);
    let e = rechnen(&v, &k, &BTreeMap::new()).unwrap();
    assert!(e.streifen[0].faelle.is_empty());
    let q = &e.streifen[0].luecken[0];
    nah(q.beton_mm[0], 750.);
    v.streifen[0].profil[0].punkte.pop();
    assert!(rechnen(&v, &k, &BTreeMap::new()).is_err());
}
#[test]
fn dreiecke_gleichzeitige_werte_und_kein_ausgleich_bei_luecke() {
    let mut zweite = last(15.);
    zweite.element = 1;
    let lasten = [last(5.), zweite];
    let mut k = kontext(&lasten);
    k.netz = vec![
        (0, [[0., 0.], [5000., 0.], [5000., 4000.]]),
        (1, [[0., 0.], [5000., 4000.], [0., 4000.]]),
    ];
    let mut v = vorgabe("DE", "Bayern", "G", true);
    v.streifen[0].konstant = false;
    let e = rechnen(&v, &k, &BTreeMap::new()).unwrap();
    let f = &e.streifen[0].faelle[0];
    for p in &f.schnitte {
        let breite = (0.8 * (150. + p.x_mm) - 350.).clamp(0., 900.);
        nah(p.werte[3], 15. - 10. * breite / 900.);
    }
    // Erste Teilfläche: M=5+4(X²-X+Y-Y²), X=x/5000, Y=y/4000.
    // Die analytische Schnittintegration enthält im Übergang einen
    // kubischen Anteil, den ein linearer Ansatz übersehen würde.
    let mut mit_feld = lasten.clone();
    mit_feld[0].feld = Some(Box::new([[1., 0., 0., 0., 0.], [0.; 5]]));
    k.lasten = &mit_feld;
    let e = rechnen(&v, &k, &BTreeMap::new()).unwrap();
    let mut teilschnitt = false;
    for p in &e.streifen[0].faelle[0].schnitte {
        let x = (p.x_mm + 150.) / 5000.;
        let b = (4000. * x - 350.).clamp(0., 900.);
        teilschnitt |= b > 0. && b < 900.;
        let y = (350. + 0.5 * b) / 4000.;
        let y2 = y * y + (b / 4000.).powi(2) / 12.;
        nah(
            p.werte[3],
            15. + b / 900. * (-10. + 4. * (x * x - x + y - y2)),
        );
    }
    assert!(teilschnitt);
    let zu_wenig = [last(5.)];
    k.lasten = &zu_wenig;
    assert!(rechnen(&v, &k, &BTreeMap::new()).is_err());
    k.lasten = &lasten;
    k.netz[1].1[1][0] = 4800.;
    let e = rechnen(&v, &k, &BTreeMap::new()).unwrap();
    assert!(e.streifen[0].faelle.is_empty() && !e.streifen[0].luecken.is_empty());
    k.netz[1].1[1][0] = 5100.;
    let e = rechnen(&v, &k, &BTreeMap::new()).unwrap();
    assert!(e.streifen[0].faelle.is_empty());
}
#[test]
fn egui_und_bericht_sicher_bei_gebundenem_stand() {
    let lasten = [last(32.)];
    let k = kontext(&lasten);
    let mut v = vorgabe("DE", "Bayern", "G", true);
    v.streifen[0].name = "<unzulässiges Element>".into();
    let e = rechnen(&v, &k, &BTreeMap::new()).unwrap();
    let html = bericht(&e);
    assert!(
        !html.contains("<unzulässiges")
            && html.contains("&lt;unzulässiges")
            && html.contains("<svg")
    );
    let mut opt = Some(v.clone());
    let ctx = egui::Context::default();
    let _ = ctx.run(Default::default(), |ctx| {
        egui::CentralPanel::default().show(ctx, |ui| {
            zeigen(
                ui, &mut opt, k.land, k.region, true, k.h, &k.ringe, k.lasten, true, k.gzg,
            );
            anzeigen(ui, &e);
        });
    });
    assert_eq!(opt, Some(v));
}
const HINWEIS: &str = "Synthetische Eingabe zur Softwareprüfung. Keine Projektfestlegung.";
pub(crate) fn vorgabe(land: &str, region: &str, vor: &str, manuell: bool) -> Eingabe {
    let streifen = |name: &str, a: P, b: P, breite: f64| Streifen {
        name: name.into(),
        a,
        b,
        breite,
        randbeleg: HINWEIS.into(),
        einachsig: manuell,
        grenze_mm: 12.,
        ausbau_mm: 6.,
        kriterium: Some(Kriterium {
            beleg: HINWEIS.into(),
            empfindlich: true,
            trennwaende: true,
            k: if land == "AT" { 1.0 } else { 0. },
            obergrenze: if land == "AT" { 30. } else { 0. },
            ..Default::default()
        }),
        konstant: manuell,
        ..Default::default()
    };
    let mut aus = vec![streifen("X · Süd", [150., 800.], [4850., 800.], 900.)];
    if !manuell {
        aus.push(streifen("Y · West", [850., 150.], [850., 3850.], 1100.));
        aus.push(streifen(
            "X · Öffnung",
            [150., 2000.],
            [4850., 2000.],
            1000.,
        ));
    }
    Eingabe {
        land: land.into(),
        region: region.into(),
        norm: norm(land == "DE").into(),
        nachweis: HINWEIS.into(),
        vor: vor.into(),
        spitze: None,
        klima: zeit::Klima {
            rh: 70.,
            temperatur: 20.,
            ts: 7.,
            t0: 28.,
            ta: 120.,
            t: 50. * 365.25,
            beidseitig: true,
            abgleich: HINWEIS.into(),
            ..Default::default()
        },
        streifen: aus,
    }
}
fn kontext(lasten: &[Last]) -> Kontext<'_> {
    let staebe = (0..4)
        .flat_map(|lage| {
            (0..40).map(move |i| {
                let p = 50. + 100. * i as f64;
                let (a, b) = if lage % 2 == 0 {
                    ([40., p], [4960., p])
                } else {
                    ([p, 40.], [p, 3960.])
                };
                Stab {
                    a,
                    b,
                    d: 12.,
                    lage,
                    pos: lage + 1,
                }
            })
        })
        .collect();
    Kontext {
        land: "DE",
        region: "Bayern",
        h: 240.,
        eben: true,
        fck: 30.,
        fyk: 500.,
        gzg: [33000., 2.9, 2.9, 1.5],
        lagen: [
            [12., 100., 40.],
            [12., 100., 52.],
            [12., 100., 40.],
            [12., 100., 52.],
        ],
        ringe: vec![vec![[0., 0.], [5000., 0.], [5000., 4000.], [0., 4000.]]],
        netz: vec![],
        staebe,
        lasten,
    }
}
fn last(m: f64) -> Last {
    Last {
        feld: None,
        art: QP.into(),
        fall: "G".into(),
        element: 0,
        werte: [0., 0., 0., m, 0., 0., 0., 0.],
    }
}
fn nah(a: f64, b: f64) {
    assert!(
        (a - b).abs() < 1e-8 * a.abs().max(b.abs()).max(1.),
        "{a} gegen {b}"
    );
}
#[test]
fn konstanter_schnitt_handrechnung_und_kragarm() {
    let lasten = [last(10.)];
    let k = kontext(&lasten);
    let mut v = vorgabe("DE", "Bayern", "G", true);
    let bedarf = BTreeMap::from([(0, [560.; 4])]);
    let e = rechnen(&v, &k, &bedarf).unwrap();
    let q = &e.streifen[0];
    assert!(q.luecken.is_empty() && q.geometrie.is_some());
    let f = &q.faelle[0];
    let stahl = PI * 36. * 10.;
    let erwarte = |ec: f64| {
        10e6 * 4700_f64.powi(2)
            / (8. * (1000. * 240_f64.powi(3) / 12. * ec + 2. * (ES - ec) * stahl * 80_f64.powi(2)))
    };
    nah(q.bereiche[0].as_mm2_m[0], stahl);
    nah(f.extrem[0].w_mm, erwarte(33000.));
    nah(f.extrem[1].w_mm, erwarte(e.zeit.e_eff[0]));
    nah(f.extrem[2].w_mm, erwarte(e.zeit.e_eff[1]));
    nah(f.extrem[3].w_mm, f.extrem[2].w_mm - f.extrem[1].w_mm);
    nah(f.extrem[2].x_mm, 2350.);
    nah(f.extrem[4].w_mm, 0.);
    let s = &mut v.streifen[0];
    s.system = System::Kragarm;
    s.verdrehung_mrad = [0., 1.];
    s.setzung_links = [0., 2.];
    s.ueberhoehung = 1.;
    let e = rechnen(&v, &k, &bedarf).unwrap();
    let f = &e.streifen[0].faelle[0];
    let w = f.kurve.last().unwrap().w;
    nah(w[0], -4. * erwarte(33000.));
    nah(w[2], -4. * erwarte(e.zeit.e_eff[1]) + 4.7 - 1.);
    nah(w[3], w[2] - w[1]);
    nah(w[5], w[2] + 2.);
    nah(w[6], w[3] + 2.);
}
#[test]
fn riss_und_schwinden_mit_verlegten_lagen() {
    let lasten = [last(65.)];
    let mut k = kontext(&lasten);
    let v = vorgabe("DE", "Bayern", "G", true);
    let e = rechnen(&v, &k, &BTreeMap::new()).unwrap();
    let a = &e.streifen[0].faelle[0];
    let p = a.schnitte[0].dauer.unwrap();
    let x = p.ende.x_ii.unwrap();
    let alpha = ES / e.zeit.e_eff[1];
    let stahl = PI * 36. * 10.;
    nah(
        0.5 * 1000. * x * x + (alpha - 1.) * stahl * (x - 40.),
        alpha * stahl * (200. - x),
    );
    assert!(p.ende.zeta > 0.5 && p.ende.i_ii.unwrap() < p.ende.i_i && p.ende.schwinden > 0.);
    nah(
        p.ende.zeta_aktuell,
        1. - 0.5 * (p.ende.mcr_knm_m.unwrap() / 65.).powi(2),
    );
    nah(
        p.ausbau.zeta,
        1. - 0.5 * (p.ausbau.mcr_knm_m.unwrap() / 65.).powi(2),
    );
    nah(p.ende.zeta_vorher, p.ausbau.zeta);
    nah(p.ende.zeta, p.ausbau.zeta.max(p.ende.zeta_aktuell));
    assert!(!e.offen.iter().any(|q| q.contains("Entlastung")));
    k.staebe.retain(|s| s.lage != 2);
    let e2 = rechnen(&v, &k, &BTreeMap::new()).unwrap();
    assert!(e2.streifen[0].faelle[0].extrem[2].w_mm > a.extrem[2].w_mm);
}
