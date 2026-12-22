use super::kern::{loesen, Gesetz};
use super::*;

fn nah(x: f64, y: f64, tol: f64) {
    assert!((x - y).abs() <= tol, "{x:.12} statt {y:.12}");
}
fn last(element: usize, art: &str, werte: [f64; 8]) -> Last {
    Last {
        feld: None,
        element,
        art: art.into(),
        fall: format!("<Last & {art}>"),
        werte,
    }
}
fn kontrollfaelle() -> Vec<Last> {
    vec![
        last(2, GZT, [0., -15., 14., 21., -12., 4., 11., 7.]),
        last(2, SELTEN, [0., -10., 9., 14., -8., 3., 7., 6.]),
        last(2, DAUER, [0., -8., 5., 12., -7., 2., 6., 4.]),
    ]
}

#[test]
fn reine_scheibenkraefte_analytisch() {
    let v = pruefeingabe("DE", false);
    let q = v.querschnitt(240., "DE", "Bayern").unwrap();
    let n = 250.;
    let s = n * 1000. / (2. * q.a[0]);
    let z = loesen(
        &q,
        [n, 0., 0., 0., 0., 0., 0., 0.],
        q.a,
        Gesetz::Gzt(q.fcd),
        None,
    )
    .unwrap();
    nah(z.sigma_s[0], s, 1e-5);
    nah(z.sigma_s[2], s, 1e-5);
    nah(z.druck(), 0., 1e-6);
    // Bei reinem Schub und symmetrischer Bewehrung ist die Druckstrebe
    // um 45° gedreht. Querkraft und Normalgleichgewicht liefern p und σs.
    let p = 2. * n / (q.h - 4. * q.a[0] / 1000.);
    let e = 2. * (1. - (1. - p / q.fcd_feld).sqrt());
    for t in [-n, n] {
        let k = [0., 0., t, 0., 0., 0., 0., 0.];
        let z = loesen(&q, k, q.a, Gesetz::Gzt(q.fcd_feld), None).unwrap();
        for a in z.sigma_s {
            nah(a, s, 1e-5);
        }
        nah(z.u[2], t.signum() * 2. * (s / 200. + e), 1e-6);
        nah(z.sigma_c(), p, 1e-5);
    }
}

#[test]
fn unabhängige_faserintegration_bei_biegung() {
    let v = pruefeingabe("DE", false);
    let q = v.querschnitt(240., "DE", "Bayern").unwrap();
    let n = 200_000;
    let mut norm = 0.;
    let mut moment = 0.;
    let f = |r: f64| {
        let e = (1. + 2.8 * r).min(0.);
        q.fcd * (e + 0.25 * e * e)
    };
    for i in 0..n {
        let z = q.h * ((i as f64 + 0.5) / n as f64 - 0.5);
        let kraft = f(2. * z / q.h) * q.h / n as f64;
        norm += kraft;
        moment += kraft * z;
    }
    for i in 0..4 {
        let z = q.r[i] * q.h / 2.;
        let t = q.a[i] / 1000.;
        let steel = if i % 2 == 0 {
            (200. * (1. + 2.8 * q.r[i])).clamp(-q.fyd, q.fyd)
        } else {
            0.
        };
        // Streifen in der Stahllage mit der Simpsonregel herausrechnen.
        let mut kraft = steel * t;
        let mut m = kraft * z;
        for (dz, w) in [(-t / 2., 1.), (0., 4.), (t / 2., 1.)] {
            let last = t / 6. * w * f((z + dz) * 2. / q.h);
            kraft -= last;
            m -= last * (z + dz);
        }
        norm += kraft;
        moment += m;
    }
    let k = [norm, 0., 0., moment / 1000., 0., 0., 0., 0.];
    let l = loesen(&q, k, q.a, Gesetz::Gzt(q.fcd), None).unwrap();
    nah(l.u[0], 1., 1e-5);
    nah(l.u[3], 2.8, 1e-5);
    nah(l.sigma_s[0], q.fyd, 1e-5);
}

#[test]
fn vier_lagen_beide_laender_und_lastrichtungen() {
    for (land, region) in [("DE", "Bayern"), ("AT", "Tirol")] {
        for wand in [false, true] {
            let v = pruefeingabe(land, wand);
            let faelle = kontrollfaelle();
            let e = rechnen(&v, 240., land, region, &faelle).unwrap();
            assert!(e.fehler.is_empty(), "{:?}", e.fehler);
            assert!(e.ohne_bedarf.is_empty(), "{:?}", e.offen);
            assert!(e.je_element[&2].iter().all(|&x| x > 0.));
            assert!(e.spitzen.keys().any(|k| k.contains("Riss")));
            assert!(e.spitzen.keys().any(|k| k.contains("Querkraft")));
            let html = bericht(&e);
            assert!(!html.contains("<Last"));
            assert!(html.contains("&lt;Last &amp; ULS_STR&gt;"));
            let serial = serde_json::to_string(&v).unwrap();
            let gleich: Eingabe = serde_json::from_str(&serial).unwrap();
            assert_eq!(v, gleich);
            let mut spiegel = faelle.clone();
            for f in &mut spiegel {
                for i in 3..6 {
                    f.werte[i] *= -1.;
                }
            }
            let e2 = rechnen(&gleich, 240., land, region, &spiegel).unwrap();
            assert!(e2.ohne_bedarf.is_empty(), "{:?}", e2.offen);
            for j in 0..4 {
                nah(e.je_element[&2][j], e2.je_element[&2][j ^ 2], 0.01);
            }
        }
    }
}

#[test]
fn bezug_und_fehlende_nachweise() {
    let mut v = pruefeingabe("AT", false);
    let mut f = kontrollfaelle();
    assert!(rechnen(&v, 240., "DE", "Bayern", &f).is_err());
    assert!(rechnen(&v, 240., "AT", "Salzburg", &f).is_err());
    assert!(rechnen(&v, 250., "AT", "Tirol", &f).is_err());
    f.push(last(4, DAUER, [0.; 8]));
    let e = rechnen(&v, 240., "AT", "Tirol", &f).unwrap();
    assert!(e.ohne_bedarf.contains(&4));
    assert!(!e.je_element.contains_key(&4));
    f.push(f[0].clone());
    assert!(rechnen(&v, 240., "AT", "Tirol", &f).is_err());
    f.pop();
    v.rand_mm += 1.;
    assert!(rechnen(&v, 240., "AT", "Tirol", &f).is_err());
    v.zuordnen("DE", "Bayern");
    assert!(v.quelle.is_empty());
    assert!(v.daten(240., "DE", "Bayern").is_err());
    v.korndurchmesser = 22.;
    v.stab_mm[2] = 32.;
    assert_eq!(v.min_licht_mm(), 32.);
    assert_eq!(v.min_licht_fuer_mm(12.), 27.);
}

#[test]
fn mindeststahl_schub_ueberlast_und_ausmitte() {
    let v = pruefeingabe("DE", true);
    let f = [last(0, GZT, [0., -900., 0., 0., 0., 0., 500., 0.])];
    let e = rechnen(&v, 240., "DE", "Bayern", &f).unwrap();
    assert!(e.fehler.iter().any(|s| s.contains("Querkraft")));
    assert!(e.spitzen.values().any(|s| s.rechenwerte[4].abs() == 18.));
    let f = [last(0, GZT, [0., 0., 0., 0., 1000., 0., 0., 0.])];
    let e = rechnen(&v, 240., "DE", "Bayern", &f).unwrap();
    assert!(e.ohne_bedarf.contains(&0));
    assert!(e.je_element.is_empty());
    assert!(bericht(&e).contains("Ansatz offen"));
}

#[test]
fn tatsaechliche_teilung_und_lichte_weite() {
    let v = pruefeingabe("DE", false);
    let f = kontrollfaelle();
    let rechnen = |s: [Option<f64>; 4]| rechnen_mit_raster(&v, 240., "DE", "Bayern", &f, s);
    let mut raster = [Some(120.); 4];
    let e = rechnen(raster).unwrap();
    assert_eq!(v.teilung_mm, [125.; 4]);
    nah(e.vorhanden[0].unwrap(), 300. * std::f64::consts::PI, 1e-8);
    assert!(!e.je_element.is_empty());
    assert_eq!(e.eingabe, v);
    assert!(bericht(&e).contains("Raster 120 mm"));
    raster[1] = None;
    let e = rechnen(raster).unwrap();
    assert!(e.je_element.is_empty() && e.ohne_bedarf.contains(&2));
    assert_eq!(e.vorhanden[1], None);
    assert!(e.offen.iter().any(|t| t.contains("Nur eine Achse")));
    raster[1] = Some(31.);
    let e = rechnen(raster).unwrap();
    assert!(e.je_element.is_empty() && e.fehler.iter().any(|t| t.contains("Lichter Abstand")));
    raster[1] = Some(125.1);
    assert!(rechnen(raster).is_err());
}

#[test]
fn kritische_schalenfaelle() {
    // Drei synthetische, nahezu einachsig und schräg beanspruchte
    // Schalenstreifen aus dem Abgleich eines Felds mit Öffnung.
    let mut v = pruefeingabe("DE", false);
    let mut saetze = vec![];
    for (id, werte) in [
        (
            4,
            [
                0.,
                0.,
                0.,
                13.420914332123301,
                8.861422614873835,
                0.7584905410903926,
                -2.151702287490339,
                -5.640404778479657,
            ],
        ),
        (
            21,
            [
                0.,
                0.,
                0.,
                13.578561092733962,
                2.4848130889212747,
                -0.31648281571652975,
                -4.224806625958417,
                12.215625111811658,
            ],
        ),
        (
            71,
            [
                0.,
                0.,
                0.,
                20.52909054605745,
                15.983718733082856,
                4.7400674691402775,
                -16.11815863804381,
                8.358269808322019,
            ],
        ),
    ] {
        for art in [GZT, SELTEN, HAEUFIG, DAUER] {
            saetze.push(last(id, art, werte));
        }
    }
    let mut raster = [Some(122.4375), Some(122.95), Some(122.4375), Some(122.95)];
    let plan = std::env::var_os("KIONOV_SCHALEN_KONTROLLE");
    if let Some(path) = &plan {
        let json: serde_json::Value =
            serde_json::from_slice(&std::fs::read(path).unwrap()).unwrap();
        let m = &json["members"][0];
        v = serde_json::from_value(m["input"]["eingabe"].clone()).unwrap();
        saetze = serde_json::from_value(m["input"]["lasten"].clone()).unwrap();
        raster = serde_json::from_value(m["result"]["plan"]["abstand_mm"].clone()).unwrap();
        assert!(v.synthetisch);
        assert_eq!(m["input"]["winkel_grad"].as_f64(), Some(0.));
        assert_eq!(m["input"]["dicke_mm"].as_f64(), Some(240.));
    }
    let q = v.querschnitt(240., &v.land, &v.region).unwrap();
    let mut qr = q.clone();
    for a in 0..4 {
        qr.a[a] = stahlflaeche(v.stab_mm[a], raster[a].unwrap());
    }
    let mut fehler = vec![];
    let mut rest = 0_f64;
    for f in &saetze {
        let g = match f.art.as_str() {
            GZT => Gesetz::Gzt(q.fcd_feld),
            SELTEN => Gesetz::Gzg(v.ecm / 1000.),
            _ => Gesetz::Gzg(v.ecm / 1000. / (1. + v.phi_eff)),
        };
        for p in [&q, &qr] {
            match loesen(p, f.werte, p.a, g, None) {
                Err(e) => fehler.push(format!("{} / {} / {:.4} / {e}", f.element, f.fall, p.a[0])),
                Ok(l) => rest = rest.max(l.fehler),
            }
        }
    }
    let result = rechnen_mit_raster(&v, 240., &v.land, &v.region, &saetze, raster).unwrap();
    assert!(
        fehler.is_empty(),
        "{} Restfälle bei {} Sätzen.\n{}",
        fehler.len(),
        saetze.len(),
        fehler.join("\n")
    );
    assert!(result.ohne_bedarf.is_empty(), "{:?}", result.offen);
    assert!(
        !result
            .offen
            .iter()
            .any(|t| t.contains("Gleichgewicht nicht belegt")
                || t.contains("Kräftegleichgewicht nicht bestätigt")),
        "{:?}",
        result.offen
    );
    let schraeg = &result.spitzen["GZG · Unten · Schrägrissvergleich"];
    if plan.is_none() {
        assert!(schraeg.ausnutzung > 1.);
        assert!(result
            .fehler
            .iter()
            .any(|s| s.contains("Schrägrissvergleich")));
    }
    println!("{} · {} Sätze · {} Elemente · Rest maximal {:.6} kN/m · Schrägriss {} / {} mit η = {:.6} · {} Überschreitungen",
        v.land,saetze.len(),result.je_element.len(),rest,schraeg.eingang.element,schraeg.eingang.fall,schraeg.ausnutzung,result.fehler.len());
}

#[test]
fn bedienung_erhaelt_bestaetigte_eingabe() {
    let mut v = pruefeingabe("DE", false);
    let alt = v.clone();
    let e = rechnen(&v, 240., "DE", "Bayern", &kontrollfaelle()).unwrap();
    for (w, h) in [(1440., 900.), (1280., 720.), (720., 620.), (330., 600.)] {
        let ctx = egui::Context::default();
        let input = egui::RawInput {
            screen_rect: Some(egui::Rect::from_min_size(
                egui::Pos2::ZERO,
                egui::vec2(w, h),
            )),
            ..Default::default()
        };
        let aus = ctx.run(input, |ctx| {
            egui::CentralPanel::default().show(ctx, |ui| {
                egui::ScrollArea::vertical().show(ui, |ui| {
                    zeigen(ui, &mut v, 240., "DE", "Bayern");
                    anzeigen(ui, &e);
                });
            });
        });
        assert!(!aus.shapes.is_empty());
        assert_eq!(v, alt);
    }
}
