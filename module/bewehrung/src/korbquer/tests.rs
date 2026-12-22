use super::*;
use std::fs;
fn beispiel(s: &Stuetze) -> Eingabe {
    let beleg = "Synthetische Prüfannahme, kein Ausführungsbeleg".to_string();
    let a = Anschluss {
        beleg: beleg.clone(),
        breite: 520.,
        hoehe: 550.,
        versatz: [0., 0.],
        stirn: 35.,
        fctd: 1.2,
        eta1: 1.,
        quer: 1.,
        querhalt_kn: 5.,
    };
    Eingabe {
        profil: s.daten.modell.regel.clone(),
        beleg: format!("{} · EC2 6.2.3/6.3, 8.3–8.5, 9.2, 9.5", beleg),
        laengs: beleg.clone(),
        cot: 2.,
        cot_max: 2.5,
        nu_t: 0.52,
        tef: 110.,
        ring: true,
        naht_kn: 22.,
        schluss: format!("{} · keine Verfahrenszulassung", beleg),
        rolle_min: 32.,
        haken_min: 80.,
        sigma_zug: 300.,
        halter_kn: 3.,
        enden: [a.clone(), a],
    }
}
#[test]
fn korbquer_tangente() {
    assert!(haltepunkt([0., 0.], 20., 0., PI, [0., 6.], 20., 8.));
    assert!(!haltepunkt([0., 0.], 20., 0., PI, [0., -6.], 20., 8.));
    assert!(!haltepunkt([0., 0.], 20., 0., PI, [0., 0.], 20., 8.));
}
#[test]
fn korbquer_abgleich() {
    let Some(root) = std::env::var_os("REBAR_ABGLEICH") else {
        return;
    };
    let root = Path::new(&root).join("Bemessung/Stuetze");
    let mut ready = Vec::new();
    for typ in ["", "Linie", "Kreis"] {
        for land in ["DE", "AT"] {
            let dir = root.join(typ).join(land);
            let path = dir.join("Stuetze.kplan");
            let dir = dir.join("Abgleich");
            let p = Plan::oeffnen(&path, &std::sync::atomic::AtomicBool::new(false)).unwrap();
            let mut stand = crate::entwurf::lesen(&dir.join("REBAR/Bewehrung.json"), &p).unwrap();
            let alt = stand.stuetzenkorb.take().unwrap();
            let altplan: Value =
                serde_json::from_slice(&fs::read(dir.join("REBAR/Stuetzenplan.json")).unwrap())
                    .unwrap();
            let mut test = altplan.clone();
            let key = test.as_object_mut().unwrap().remove("returnHash").unwrap();
            assert_eq!(hash(&test), key);
            assert_eq!(alt.liste[0].stand, alt.liste[0].schluessel(&p));
            assert_eq!(serde_json::to_value(&alt).unwrap(), altplan["input"]);
            assert_eq!(
                serde_json::to_value(alt.liste[0].rechnen(&p).unwrap()).unwrap(),
                altplan["results"][0]
            );
            let orig = eingang::lesen(&p, &fs::read(dir.join("Bericht.json")).unwrap()).unwrap();
            assert!(orig.liste[0].referenz.as_ref().unwrap().schief.is_none());
            let file = fs::read(dir.join("Schief.json")).unwrap();
            let imp = eingang::lesen(&p, &file).unwrap();
            let mut neu = eingang::abgleich(&p, &alt, &imp).unwrap();
            let s = &mut neu.liste[0];
            assert!(s.stand.is_empty());
            assert_eq!(s.daten.faelle.len(), 64);
            s.quer = Some(beispiel(s));
            s.quer.as_mut().unwrap().ring = false;
            let z = s.rechnen(&p).unwrap();
            assert!(z
                .fehler
                .iter()
                .any(|a| a.contains("anliegenden Längsstabs")));
            if land == "DE" {
                assert!(z.fehler.iter().any(|a| a.contains("Grenze")))
            }
            s.quer.as_mut().unwrap().ring = true;
            s.detail.zy = 260.;
            s.detail.zz = 260.;
            s.detail.spalt = 0.;
            s.detail.detail =
                "Synthetischer geschweißter Ring mit versetzter Naht · keine Freigabe".into();
            s.detail.schubquelle =
                "Synthetischer Hebelarm 260 mm für beide Achsen · keine Normvorgabe".into();
            s.pruefung =
                "Synthetischer Vergleich · nationale Anwendbarkeit und Anschlüsse offen".into();
            s.stand = s.schluessel(&p);
            let e = s.rechnen(&p).unwrap();
            assert!(e.fehler.is_empty(), "{typ} {land} {:?}", e.fehler);
            assert_eq!(
                e.vergleich
                    .iter()
                    .filter(|x| x.contains("η radial"))
                    .count(),
                4
            );
            assert_eq!(
                e.vergleich
                    .iter()
                    .filter(|x| x.contains("η Druck V+T"))
                    .count(),
                64
            );
            let ring = e.pos.iter().find(|p| p.nr == "B1").unwrap();
            assert!(gleich(ring.l, 4. * 282. + 40. * PI));
            assert!(dist(ring.plan[0], *ring.plan.last().unwrap()) < 1e-6);
            assert!(e.vergleich.iter().any(|x| x.contains("L1.8")));
            if land == "DE" && typ.is_empty() {
                let mut gui = super::super::Sicht::default();
                let basis = super::super::Eingabe {
                    plan: Some(p.bezug.clone()),
                    modell: p.modell.clone(),
                    liste: vec![s.clone()],
                };
                let mut stand = Some(basis.clone());
                for (w, h) in [(1440., 900.), (1280., 720.), (720., 620.)] {
                    use eframe::egui;
                    let ctx = egui::Context::default();
                    for page in [1, 4] {
                        gui.seite = page;
                        let r = ctx.run(
                            egui::RawInput {
                                screen_rect: Some(egui::Rect::from_min_size(
                                    egui::Pos2::ZERO,
                                    egui::vec2(w, h),
                                )),
                                ..Default::default()
                            },
                            |ctx| {
                                egui::CentralPanel::default().show(ctx, |ui| {
                                    egui::ScrollArea::vertical()
                                        .show(ui, |ui| gui.zeigen(ui, &p, &mut stand));
                                });
                            },
                        );
                        assert!(!r.shapes.is_empty());
                        assert_eq!(stand.as_ref(), Some(&basis));
                    }
                }
                let mut t = s.clone();
                t.referenz = None;
                t.daten.faelle.truncate(1);
                let a = &mut t.daten.faelle[0];
                a.vy = 0.;
                a.vz = 0.;
                a.mt = 1.;
                let res = t.rechnen(&p).unwrap();
                let ak = (400. - 2. * (53. + t.detail.innen)).powi(2);
                let al = 1e6 / (2. * ak) * 4. * ak.sqrt() * 2. / (500. / 1.15);
                assert!(res.fehler.is_empty(), "{:?}", res.fehler);
                assert!(res
                    .vergleich
                    .iter()
                    .any(|s| s.contains(&format!("Asl,T {al:.2}"))));
                t.daten.faelle[0].mt = 200.;
                let r = t.rechnen(&p).unwrap();
                assert!(r.fehler.iter().any(|x| x.contains("Druckstrebe V+T")));
                t.daten.faelle[0].mt = 1.;
                t.quer.as_mut().unwrap().enden[0].versatz[0] = 250.;
                assert!(t
                    .rechnen(&p)
                    .unwrap()
                    .fehler
                    .iter()
                    .any(|x| x.contains("Anschlussraum")));
                let mut doc: Value = serde_json::from_slice(&file).unwrap();
                let c = &mut doc["columnDesign"]["members"][0]["biaxialSection"]["cases"][0];
                c["eta_radial"] = Value::from(0.);
                assert!(eingang::lesen(&p, &serde_json::to_vec(&doc).unwrap()).is_err());
                doc["columnDesign"]["members"][0]["biaxialSection"]["cases"][0] =
                    serde_json::json!({"fall":"ULS_STR-002","blocked":"Test-Sperre"});
                let gesperrt = eingang::lesen(&p, &serde_json::to_vec(&doc).unwrap()).unwrap();
                let warn = eingang::abgleich(&p, &alt, &gesperrt).unwrap();
                assert!(warn.liste[0]
                    .rechnen(&p)
                    .unwrap()
                    .fehler
                    .iter()
                    .any(|x| x.contains("Test-Sperre")));
            }
            stand.stuetzenkorb = Some(neu);
            ready.push((dir, p, stand))
        }
    }
    for (dir, p, stand) in ready {
        let out = dir.join("Quer");
        let out = if std::env::var_os("REBAR_QUER_BEISPIELE").is_some() && !out.exists() {
            out
        } else {
            std::env::temp_dir().join(format!(
                "REBAR-Quer-{}",
                std::time::SystemTime::now()
                    .duration_since(std::time::UNIX_EPOCH)
                    .unwrap()
                    .as_nanos()
            ))
        };
        fs::create_dir(&out).unwrap();
        let save = out.join("Bewehrung.json");
        crate::entwurf::speichern(&save, &p, &stand).unwrap();
        let neu = crate::entwurf::lesen(&save, &p)
            .unwrap()
            .stuetzenkorb
            .unwrap();
        assert_eq!(stand.stuetzenkorb.as_ref(), Some(&neu));
        for ext in ["html", "json", "dxf", "csv"] {
            ausgeben(&out.join(format!("Stuetzenplan.{ext}")), &p, &neu).unwrap()
        }
        let h = fs::read_to_string(out.join("Stuetzenplan.html")).unwrap();
        assert!(
            h.contains("Naht B1") && h.contains("geneigte Druckzone") && h.contains("ULS_STR-008")
        );
        let mut v: Value =
            serde_json::from_slice(&fs::read(out.join("Stuetzenplan.json")).unwrap()).unwrap();
        let key = v.as_object_mut().unwrap().remove("returnHash").unwrap();
        assert_eq!(hash(&v), key)
    }
}
