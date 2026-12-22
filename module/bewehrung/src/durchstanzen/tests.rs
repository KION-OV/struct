use super::*;
fn rechteck(x: f64, y: f64, b: f64, h: f64) -> Vec<P> {
    vec![[x, y], [x + b, y], [x + b, y + h], [x, y + h]]
}
fn kontext<'a>(r: &'a [Vec<P>], f: &'a [String]) -> Kontext<'a> {
    Kontext {
        land: "DE",
        region: "Bayern",
        dicke_mm: 240.,
        ringe_mm: r,
        lagen: [
            [12., 150., 30.],
            [12., 150., 42.],
            [16., 125., 32.],
            [16., 125., 48.],
        ],
        faelle: f,
    }
}
fn daten() -> Eingabe {
    let st = Stuetze {
        name: "<A & B>".into(),
        form: "Rechteck".into(),
        lage: "Innen".into(),
        cx: 300.,
        cy: 300.,
        as_x: 1500.,
        as_y: 1500.,
        detail: "Synthetische Verankerung".into(),
        deckung: 25.,
        lasten: vec![Last {
            fall: "K1".into(),
            quelle: "Prüfannahme <Last>".into(),
            v: 500.,
            mx: Some(0.),
            my: Some(0.),
            q: Some(0.),
            flaeche: 0.,
            beta: 1.1,
            kx: 0.6,
            ky: 0.6,
        }],
        reihen: [80., 200., 320.]
            .map(|radius| Reihe {
                radius,
                anzahl: 12,
                phi: 10.,
            })
            .to_vec(),
        ..Default::default()
    };
    Eingabe {
        ausgabe: "Synthetisch · Test DIN NA 2013".into(),
        generation: 1,
        fck: 30.,
        fyk: 500.,
        gamma_c: 1.5,
        gamma_s: 1.15,
        alpha_cc: 0.85,
        stuetzen: vec![st],
        ..Default::default()
    }
}
#[test]
fn innen_buegel_und_revision() {
    let r = [rechteck(-4000., -4000., 8000., 8000.)];
    let f = ["K1".into()];
    let mut k = kontext(&r, &f);
    let mut v = daten();
    v.stand = stand(&v, &k);
    let json = serde_json::to_string(&v).unwrap();
    let mut v: Eingabe = serde_json::from_str(&json).unwrap();
    let e = rechnen(&v, &k).unwrap();
    assert!(e.fehler.is_empty(), "{:?}", e.fehler);
    let b = bericht(&e);
    assert!(
        b.contains("&lt;A &amp; B&gt;")
            && !b.contains("<Last>")
            && b.contains("uout")
            && b.contains("0.740")
    );
    assert_eq!(e.bilder[0].punkte.len(), 36);
    let g = Gebiet::neu(&k, &v.stuetzen[0], 200.).unwrap();
    let schnitt = g.schnitt(400.).unwrap();
    assert!((schnitt.u - (1200. + 800. * PI)).abs() < 0.07);
    assert!((schnitt.area - (0.09 + 0.48 + 0.16 * PI)).abs() < 0.00006);
    v.stuetzen[0].lasten[0].mx = Some(300.);
    assert!(rechnen(&v, &k).is_err());
    v.stand = stand(&v, &k);
    assert!(!rechnen(&v, &k).unwrap().fehler.is_empty());
    let mut duenn = daten();
    k.dicke_mm = 190.;
    duenn.stuetzen[0].lasten[0].v = 200.;
    duenn.stuetzen[0].reihen = [60., 145.]
        .map(|radius| Reihe {
            radius,
            phi: 6.,
            anzahl: 20,
        })
        .to_vec();
    duenn.stand = stand(&duenn, &k);
    assert!(rechnen(&duenn, &k)
        .unwrap()
        .fehler
        .iter()
        .any(|m| m.contains("200 mm")));
    k.dicke_mm = 250.;
    assert!(rechnen(&v, &k).is_err());
}
#[test]
fn freier_rand_ecke_kreis_und_schatten() {
    let v = daten();
    let mut s = v.stuetzen[0].clone();
    let f = ["K1".into()];
    for (x, y, u, rang) in [
        (-150., -3000., 900. + 400. * PI, 1),
        (-150., -150., 600. + 200. * PI, 2),
        (-600., -3000., 1800. + 400. * PI, 1),
    ] {
        let r = [rechteck(x, y, 6000., 6000.)];
        let k = kontext(&r, &f);
        let g = Gebiet::neu(&k, &s, 200.).unwrap();
        let z = g.schnitt(400.).unwrap();
        assert_eq!(z.rang, rang);
        assert!((z.u - u).abs() < 0.05, "{}", z.u);
    }
    s.form = "Kreis".into();
    let r = [
        rechteck(-4000., -4000., 8000., 8000.),
        rechteck(250., -40., 220., 80.),
        rechteck(650., -20., 80., 40.),
    ];
    let k = kontext(&r, &f);
    let g = Gebiet::neu(&k, &s, 200.).unwrap();
    let z = g.schnitt(400.).unwrap();
    assert!((z.brutto - 1100. * PI).abs() < 0.1 && z.u < z.brutto - 260.);
    assert!((z.area - (0.55 * 0.55 * PI - 0.0176)).abs() < 0.00011);
}
#[test]
fn at_ohne_ndp_gesperrt_und_ausgabe() {
    let r = [rechteck(-4000., -4000., 8000., 8000.)];
    let f = ["K1".into()];
    let mut k = kontext(&r, &f);
    k.land = "AT";
    k.region = "Tirol";
    let mut v = daten();
    v.ausgabe = "AT · synthetische Faktoren".into();
    v.stand = stand(&v, &k);
    assert!(rechnen(&v, &k).is_err());
    v.at = Some(Oesterreich {
        crdc: 0.12,
        vmin: 0.035,
        rho_max: 0.02,
        beta_min: 1.1,
        vmax_rand: 3.,
        vmax_u1: 1.5,
        k_out: 1.5,
        fyd_eff: 300.,
        phi_d: 0.05,
        kappa1: 1.,
        kappa2: 1.,
        s0_min: 0.3,
    });
    v.stuetzen[0].lasten[0].v = 400.;
    v.stuetzen[0].reihen.clear();
    v.stand = stand(&v, &k);
    let e = rechnen(&v, &k).unwrap();
    assert!(e.fehler.is_empty() && bericht(&e).contains("Anschnitt"));
    v.stuetzen[0].lasten[0].q = Some(10.);
    v.stuetzen[0].lasten[0].flaeche = 5.;
    v.stand = stand(&v, &k);
    assert!(rechnen(&v, &k).is_err());
}

#[test]
fn editor_und_plan_in_drei_groessen() {
    let r = [rechteck(-4000., -4000., 8000., 8000.)];
    let f = ["K1".into()];
    let k = kontext(&r, &f);
    let mut v = daten();
    v.stand = stand(&v, &k);
    let e = rechnen(&v, &k).unwrap();
    let mut eingabe = Some(v.clone());
    let ctx = egui::Context::default();
    for (x, y) in [(1440., 900.), (1280., 720.), (720., 620.)] {
        let screen_rect = Some(egui::Rect::from_min_size(
            egui::Pos2::ZERO,
            egui::vec2(x, y),
        ));
        let out = ctx.run(
            egui::RawInput {
                screen_rect,
                ..Default::default()
            },
            |ctx| {
                egui::CentralPanel::default().show(ctx, |ui| {
                    egui::ScrollArea::vertical().show(ui, |ui| {
                        zeigen(ui, &mut eingabe, &k);
                        anzeigen(ui, &e);
                    });
                });
            },
        );
        assert!(!out.shapes.is_empty());
        assert_eq!(eingabe.as_ref(), Some(&v));
    }
}
