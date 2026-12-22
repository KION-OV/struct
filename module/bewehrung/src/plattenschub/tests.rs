use super::*;
use crate::{entwurf, plan::Plan};
use std::path::Path;
fn muster(de: bool) -> Eingabe {
    Eingabe {
        ausgabe: if de { DE } else { AT }.into(),
        beleg: "Synthetische Prüfannahmen 6.2 und 9.3.2 · keine Projektgeltung".into(),
        breite: 2000.,
        cot: 1.,
        lbd: 600.,
        zugbeleg: "Prüfannahme lbd 600 mm · geometrischer Abgleich".into(),
        at: (!de).then_some(At {
            nu1: 0.528,
            alpha: 1.,
            cot_min: 1.,
            cot_max: 2.5,
            z: 0.9,
            rho0: 0.,
            rho1: 0.0009,
            hmin: 200.,
            sl: 0.75,
            st: 1.5,
            sl_mm: 300.,
            st_mm: 600.,
            bh: 5.,
        }),
        ..Default::default()
    }
}
#[test]
fn handvergleich() {
    let f = Feld {
        land: "DE".into(),
        eingabe: ec2::pruefeingabe("DE", false),
        dicke_mm: 240.,
        ..Default::default()
    };
    let v = muster(true);
    let m = Modell {
        f: &f,
        v: &v,
        regel: f.eingabe.schubwerte(),
        lagen: ec2::lagen(&f.eingabe, 240.).unwrap(),
    };
    let l = Last {
        feld: None,
        element: 1,
        fall: "K".into(),
        art: "ULS_STR".into(),
        werte: [0., 0., 0., 0., 0., 0., 200., 150.],
    };
    let w = m.richtung(&l, [0.; 4], 0., "X", None);
    let nah = |a: f64, b: f64| assert!((a - b).abs() < 1e-6, "{a} statt {b}");
    nah(w.d, 199.);
    nah(w.z, 134.);
    nah(w.vrc, 199. * 0.035 * 8f64.sqrt() * 30f64.sqrt());
    nah(w.vmax, 134. * 17. * 0.75 / 2.);
    nah(w.bedarf, 3432.8358208955224);
    nah(w.min, 0.6 * 0.16 * 2.9 / 500. * 1e6);
    nah(w.s_l, 168.);
    nah(w.s_t, 240.);
    let a = m.richtung(&l, [0.; 4], 0.75f64.atan(), "Q", None);
    nah(a.v, 250.);
    nah(a.s_l, 120.);
}
fn zone() -> Zone {
    Zone {
        name: "Z1".into(),
        oben: true,
        start: 43. + 16.5 * 11914. / 120.,
        n: 4,
        s: 11914. / 120.,
        quer: 2400.,
        paare: 3,
        d: 8.,
        rolle: 32.,
        haken: 70.,
        rolle_min: 32.,
        haken_min: 70.,
        beleg: "Synthetische Geometrieprobe · Haken und Biegerolle ohne Projektgeltung".into(),
        ..Default::default()
    }
}
fn ablegen(ordner: &Path, plan: &Plan, s: &entwurf::Stand, detail: bool) {
    std::fs::create_dir_all(ordner).unwrap();
    let ziel = ordner.join("Bewehrung.json");
    entwurf::speichern(&ziel, plan, s).unwrap();
    let stand = entwurf::lesen(&ziel, plan).unwrap();
    assert!(&stand == s);
    let daten = stand
        .flaechen
        .iter()
        .map(|f| f.rechnen().unwrap())
        .collect::<Vec<_>>();
    let paare = stand.flaechen.iter().zip(&daten).collect::<Vec<_>>();
    for (f, e) in &paare {
        let q = e.plattenschub.as_ref().unwrap();
        assert_eq!(
            q.zeilen.len(),
            f.lasten.iter().filter(|l| l.art == "ULS_STR").count()
        );
        assert_eq!(q.elemente.len(), f.netz.len());
        assert!(!q.spitzen.is_empty());
        if detail {
            assert_eq!(q.staebe.len(), 12);
            let b = &q.staebe[0];
            assert!((b.mm - (140. + 200. + 7914. / 80. + 60. * PI)).abs() < 1e-5);
            let mut bad = (*f).clone();
            bad.plattenschub.as_mut().unwrap().zonen[0].start = 43. + 16. * 11914. / 120.;
            assert!(bad.rechnen().is_err());
            bad.bestaetigt = bad.stand();
            assert!(bad.rechnen().err().unwrap().contains("Konflikt"));
            for (w, h) in [(1440., 900.), (1280., 720.), (720., 620.)] {
                let ctx = eframe::egui::Context::default();
                let mut edit = (*f).clone();
                let result = ctx.run(
                    eframe::egui::RawInput {
                        screen_rect: Some(eframe::egui::Rect::from_min_size(
                            eframe::egui::Pos2::ZERO,
                            eframe::egui::vec2(w, h),
                        )),
                        ..Default::default()
                    },
                    |c| {
                        eframe::egui::CentralPanel::default().show(c, |ui| {
                            zeigen(ui, &mut edit);
                            anzeigen(ui, q);
                        });
                    },
                );
                assert!(!result.shapes.is_empty());
                assert_eq!(edit.stand(), f.stand());
            }
        }
    }
    for ext in ["html", "csv", "json", "dxf"] {
        let name = ordner.join(format!("Flaechenplan.{ext}"));
        super::super::ausgabe::speichern(&name, plan, &paare).unwrap();
        let data = std::fs::read_to_string(&name).unwrap();
        if ext == "html" {
            assert!(data.contains("Plattenschub") && data.contains("Querkraft"))
        }
        if detail && ext == "csv" {
            assert_eq!(data.matches("Schubbügel").count(), 12)
        }
        if detail && ext == "dxf" {
            assert!(data.contains("_SCHUB_P"))
        }
        if ext == "json" {
            assert!(data.contains("\"plattenschub\""))
        }
    }
}
#[test]
fn gebaeude() {
    let Some(w) = std::env::var_os("REBAR_ABGLEICH") else {
        return;
    };
    let root = Path::new(&w).join("Bemessung");
    let ziel = if std::env::var("REBAR_SCHUB_BEISPIELE").as_deref() == Ok("1") {
        root.join("Plattenschub")
    } else {
        std::env::temp_dir().join(format!("REBAR-Schub-{}", std::process::id()))
    };
    for netz in ["N2", "R075"] {
        for land in ["DE", "AT"] {
            let pfad = root.join("Gebaeude").join(netz).join(land);
            let plan = Plan::oeffnen(
                &pfad.join("Haus.kplan"),
                &std::sync::atomic::AtomicBool::new(false),
            )
            .unwrap();
            let mut stand = entwurf::lesen(&pfad.join("REBAR/Bewehrung.json"), &plan).unwrap();
            stand.flaechen.retain(|f| !f.eingabe.wand);
            assert_eq!(stand.flaechen.len(), 4);
            for f in &mut stand.flaechen {
                assert_eq!(f.bestaetigt, f.stand());
                f.plattenschub = Some(muster(land == "DE"));
                f.bestaetigt = f.stand()
            }
            let out = ziel.join(netz).join(land);
            let target = |d: std::path::PathBuf| {
                if d.join("Bewehrung.json").exists() {
                    std::env::temp_dir().join(format!(
                        "Schub-{}-{netz}-{land}-{}",
                        std::process::id(),
                        d.file_name().unwrap().to_string_lossy()
                    ))
                } else {
                    d
                }
            };
            if netz == "N2" {
                let mut variante = stand.clone();
                variante.flaechen.truncate(1);
                let f = &mut variante.flaechen[0];
                f.plattenschub.as_mut().unwrap().zonen.push(zone());
                f.bestaetigt = f.stand();
                assert!(f.rechnen().err().unwrap().contains("Deckung"));
                f.eingabe.deckung_mm = [52.; 2];
                f.eingabe.wand_teststand(f.dicke_mm);
                f.bestaetigt = f.stand();
                ablegen(&target(out.join("Buegel")), &plan, &variante, true)
            }
            ablegen(&target(out), &plan, &stand, false)
        }
    }
}
