use super::*;
use std::fs;
fn detail() -> Detail {
    let a = Ende {
        art: DIREKT.into(),
        ueberstand: 900.,
        raum: 1000.,
        sigma: 400.,
        fbd: 2.5,
        min_l: 500.,
        quelle: "Synthetische Prüfannahme zum Anschluss".into(),
        ..Default::default()
    };
    Detail {
        stahl: "B500 Test".into(),
        exposition: "Test XC".into(),
        beleg: "Test für Deckung".into(),
        detail: "Prüfannahme ohne Freigabe".into(),
        deckung: 25.,
        vorhalt: 10.,
        korn: 16.,
        k2: 5.,
        rolle: 32.,
        haken: 80.,
        spalt: 100.,
        schloss: 0.,
        innen: 6. * (1. - 1. / 2f64.sqrt()),
        zwischen: true,
        rueckhalt: 120.,
        anfang: 50.,
        ende: 50.,
        zone_a: 400.,
        zone_b: 400.,
        unten: a.clone(),
        oben: a,
        zy: 300.,
        zz: 300.,
        nu: 0.6,
        cw: 1.,
        rho: 0.0008,
        schub_s: 150.,
        schub_t: 350.,
        schubquelle: "Synthetischer Vergleich".into(),
    }
}
fn manuell() -> Stuetze {
    Stuetze {
        daten: Bemessung {
            id: "S-Test".into(),
            b: 400.,
            h: 400.,
            l: 3200.,
            modell: Modell {
                land: "DE".into(),
                region: "Bayern".into(),
                regel: "Test EC2 1".into(),
                quelle: "Prüffall".into(),
                annahmen: "Synthetisch".into(),
                braced: true,
                l0: [3.2; 2],
                fck: 30.,
                fyk: 500.,
                gamma_c: 1.5,
                gamma_s: 1.15,
                alpha: 0.85,
                grenzen: Grenzen::de(),
                korb: Korb {
                    ny: 3,
                    nz: 3,
                    c: 35.,
                    d: 20.,
                    buegel: 8.,
                    s: 125.,
                    s_ende: 100.,
                    abstand_min: 25.,
                    innen: None,
                },
                ..Default::default()
            },
            lastquelle: "Prüffall".into(),
            faelle: vec![Last {
                name: "K1".into(),
                seite: "rechts".into(),
                n: 862.5,
                vy: 25.,
                vz: 35.,
                ..Default::default()
            }],
        },
        detail: detail(),
        pruefung: "Testprogramm".into(),
        ..Default::default()
    }
}
#[test]
fn achsen_bogen_und_rueckhalt() {
    let p = Plan::neu();
    let mut s = manuell();
    let e = s.rechnen(&p).unwrap();
    assert!(e.fehler.is_empty(), "{:?}", e.fehler);
    assert_eq!(e.pos.len(), 5);
    assert_eq!(e.pos[0].zahl(), 8);
    assert!(gleich(e.pos[0].l, 5000.));
    assert!(gleich(e.pos[0].kg, 40. * PI * 100. * 0.00785));
    assert!(gleich(e.pos[1].bogen, 3.5 * PI * 20.));
    assert!(gleich(e.pos[1].gerade, 4. * (322. - 40.) - 100. + 160.));
    assert_eq!(e.pos[1].zahl() + e.pos[2].zahl(), e.pos[3].zahl());
    assert!(e.vergleich.iter().any(|t| t.contains("297.56")));
    s.detail.schloss = 12.;
    let erweitert = s.rechnen(&p).unwrap();
    assert_eq!(erweitert.pos[1].nr, "L4");
    assert!(gleich(erweitert.kg - e.kg, 4. * fl(12.) * 3130. * 7.85e-6));
    s.detail.schloss = 0.;
    s.detail.zwischen = false;
    assert!(s
        .rechnen(&p)
        .unwrap()
        .fehler
        .iter()
        .any(|q| q.contains("Zwischenstab")));
    s.detail.innen = 0.;
    assert!(s.rechnen(&p).err().unwrap().contains("Überschneidung"));
}
#[test]
fn stoss_und_schub() {
    let p = Plan::neu();
    let mut s = manuell();
    s.daten.modell.korb.ny = 2;
    s.daten.modell.korb.nz = 2;
    s.detail.unten.art = STOSS.into();
    s.detail.unten.stoss = 1600.;
    s.detail.unten.versatz = 20.;
    s.detail.unten.alpha6 = 2.;
    s.daten.faelle[0].vz = 900.;
    let r = s.rechnen(&p).unwrap();
    assert!(r.fehler.iter().any(|t| t.contains("Querkraft")));
    assert!(r.offen.iter().any(|t| t.contains("100-%")));
    assert_eq!(r.pos[0].nr, "L2");
    assert!(gleich(r.pos[0].bis - r.pos[1].von, 1600.));
}
#[test]
fn dialog() {
    let p = Plan::neu();
    let mut e = Eingabe::neu(&p);
    e.liste.push(manuell());
    let mut v = Some(e.clone());
    let mut gui = Sicht::default();
    for (x, y) in [(1440., 900.), (1280., 720.), (720., 620.)] {
        let ctx = eframe::egui::Context::default();
        for seite in 0..5 {
            gui.seite = seite;
            use eframe::egui;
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
                    ctx.memory_mut(|m| m.set_everything_is_visible(true));
                    egui::CentralPanel::default().show(ctx, |ui| {
                        egui::ScrollArea::vertical().show(ui, |ui| gui.zeigen(ui, &p, &mut v));
                    });
                },
            );
            assert!(!out.shapes.is_empty());
            assert_eq!(v.as_ref(), Some(&e));
        }
    }
}
#[test]
fn plan_struct_beide_laender() {
    let Some(root) = std::env::var_os("REBAR_ABGLEICH") else {
        return;
    };
    let root = Path::new(&root).join("Bemessung/Stuetze");
    if !root.exists() {
        return;
    }
    let ziel = std::env::temp_dir().join(format!(
        "REBAR-Stuetze-{}-{}",
        std::process::id(),
        std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap()
            .as_secs()
    ));
    for (gruppe, typ, punkt) in [
        ("", "COLUMN", ""),
        ("Linie", "LINE", "b"),
        ("Kreis", "CIRCLE", "a"),
    ] {
        if !root.join(gruppe).exists() {
            continue;
        }
        for land in ["DE", "AT"] {
            let dir = root.join(gruppe).join(land);
            let path = dir.join("Stuetze.kplan");
            let original = fs::read(&path).unwrap();
            let p = Plan::oeffnen(&path, &std::sync::atomic::AtomicBool::new(false)).unwrap();
            let bytes = fs::read(dir.join("Bericht.json")).unwrap();
            let mut e = eingang::lesen(&p, &bytes).unwrap();
            let original_import = e.clone();
            let s = &mut e.liste[0];
            assert_eq!(s.daten.modell.land, land);
            let referenz = s.referenz.as_ref().unwrap();
            let bericht: Value = serde_json::from_slice(&bytes).unwrap();
            assert_eq!(bericht["syntheticAssumptions"], true);
            assert_eq!(bericht["run"], referenz.run);
            if gruppe.is_empty() {
                assert!(referenz.anker.is_none());
            } else {
                let a = referenz.anker.as_ref().unwrap();
                assert_eq!(a.kind, typ);
                assert_eq!(a.point, punkt);
                assert!(referenz
                    .hinweise
                    .iter()
                    .any(|m| m.contains("nur den Punkt")));
                punktbericht(&p, bericht, a);
            }
            assert_eq!(s.daten.achsen(0.).unwrap().len(), 8);
            assert!(gleich(
                s.daten.faelle.iter().map(|l| l.n).fold(0., f64::max),
                862.5
            ));
            for path in [
                "/columnDesign/planReference/snapshotHash",
                "/memberResults/0/modelId",
                "/columnDesign/members/0/input/korb/d",
                "/columnDesign/run",
                "/columnDesign/members/0/result/geometrie/b_mm",
                "/source/revision",
            ] {
                let mut bad: Value = serde_json::from_slice(&bytes).unwrap();
                *bad.pointer_mut(path).unwrap() = serde_json::json!("unpassend");
                assert!(
                    eingang::lesen(&p, &serde_json::to_vec(&bad).unwrap()).is_err(),
                    "{path}"
                );
            }
            s.detail = detail();
            s.pruefung = "Synthetischer Abgleich · keine Freigabe".into();
            s.daten.modell.korb.s = 125.;
            let q = s.rechnen(&p).unwrap();
            assert!(q.fehler.is_empty(), "{:?}", q.fehler);
            assert!(q.offen.iter().any(|s| s.contains("Neue STRUCT")));
            s.stand = q.stand;
            let aus = ziel.join(gruppe).join(land);
            fs::create_dir_all(&aus).unwrap();
            let stand = crate::entwurf::Stand {
                stuetzenkorb: Some(e.clone()),
                ..Default::default()
            };
            let saved = aus.join("Bewehrung.json");
            crate::entwurf::speichern(&saved, &p, &stand).unwrap();
            let neu = crate::entwurf::lesen(&saved, &p)
                .unwrap()
                .stuetzenkorb
                .unwrap();
            assert_eq!(neu, e);
            rueckweg(&dir, &aus, &p, &neu, &original_import);
            for ext in ["html", "json", "dxf", "csv"] {
                let z = aus.join(format!("Stuetzenplan.{ext}"));
                ausgeben(&z, &p, &neu).unwrap();
                let a = fs::read_to_string(&z).unwrap();
                assert!(a.contains("S1"));
                assert!(a.contains("B4"));
                if ext == "html" {
                    assert!(
                        a.contains("Kontrollmaß 100 mm")
                            && a.contains("Ansicht 1∶50")
                            && a.contains("Querschnitt 1∶5")
                            && !a.contains("-0.000/")
                    );
                }
                assert!(ausgeben(&z, &p, &neu).is_err());
            }
            e.liste[0].detail.haken += 2.;
            assert!(ausgeben(&aus.join("Alt.html"), &p, &e).is_err());
            assert_eq!(original, fs::read(path).unwrap());
            println!("{typ} · {land} · {:.3} kg · {}", q.kg, aus.display());
        }
    }
}
#[test]
fn punktwahl() {
    let mut p = Plan::neu();
    let mut r = Herkunft {
        daten: manuell().daten,
        achse: [[2000, 1000, 0], [2000, 1000, 3200]],
        run: "run".into(),
        ..Default::default()
    };
    p.teile.push(crate::plan::Bauteil {
        art: "Linie".into(),
        a: crate::plan::Pt { x: 1., y: 1. },
        b: crate::plan::Pt { x: 2., y: 1. },
        token: r.daten.id.clone(),
        geschoss: 0,
        bezug: None,
        dicke: 0.,
        hoehe: 0.,
    });
    assert!(eingang::bezug(&p, &r).is_err());
    r.anker = Some(Anker {
        kind: "LINE".into(),
        point: "b".into(),
        xy: [2., 1.],
        run: r.run.clone(),
        assumption: "Bestätigte Idealisierung".into(),
    });
    eingang::bezug(&p, &r).unwrap();
    r.versatz[0] = 1;
    assert!(eingang::bezug(&p, &r).is_err());
    r.versatz[0] = 0;
    p.teile[0].art = "Kreis".into();
    p.teile[0].a.x = 2.;
    p.teile[0].b.x = 2.2;
    r.anker.as_mut().unwrap().kind = "CIRCLE".into();
    assert!(eingang::bezug(&p, &r).is_err());
    r.anker.as_mut().unwrap().point = "a".into();
    eingang::bezug(&p, &r).unwrap();
}

fn punktbericht(p: &Plan, mut r: Value, a: &Anker) {
    let pfad = "/columnDesign/members/0/planAnchor";
    let anker = r.pointer(pfad).unwrap().clone();
    for falsch in [
        Value::Null,
        {
            let mut q = anker.clone();
            q["point"] = serde_json::json!(if a.point == "a" { "b" } else { "a" });
            q
        },
        {
            let mut q = anker.clone();
            q["xyM"][0] = serde_json::json!(a.xy[0] + 0.1);
            q
        },
        {
            let mut q = anker.clone();
            q["assumption"] = serde_json::json!("");
            q
        },
    ] {
        *r.pointer_mut(pfad).unwrap() = falsch;
        assert!(eingang::lesen(p, &serde_json::to_vec(&r).unwrap()).is_err());
    }
}

#[test]
fn optionaler_einzug() {
    let mut k = manuell().daten.modell.korb;
    let alt = serde_json::to_string(&k).unwrap();
    assert!(!alt.contains("innen"));
    assert_eq!(serde_json::from_str::<Korb>(&alt).unwrap(), k);
    k.innen = Some(1.7573593128807152);
    let s = serde_json::to_string(&k).unwrap();
    assert!(s.ends_with(r#","innen":1.7573593128807152}"#));
    assert_eq!(serde_json::from_str::<Korb>(&s).unwrap(), k);
    for text in ["0", "-1", "null", "301"] {
        assert!(serde_json::from_str::<Korb>(&s.replace("1.7573593128807152", text)).is_err());
    }
}

fn rueckweg(dir: &Path, aus: &Path, p: &Plan, alt: &Eingabe, ursprung: &Eingabe) {
    let bisher = dir.join("REBAR/Bewehrung.json");
    if bisher.exists() {
        let geladen = crate::entwurf::lesen(&bisher, p)
            .unwrap()
            .stuetzenkorb
            .unwrap();
        assert_eq!(
            &geladen, alt,
            "Ursprünglicher Entwurf einschließlich Prüfsummen"
        );
        assert_eq!(geladen.liste[0].stand, geladen.liste[0].schluessel(p));
    }
    assert_eq!(alt.liste[0].daten.modell.korb.s, 125.);
    assert_eq!(alt.liste[0].detail.innen, 1.7573593128807152);
    assert!(eingang::abgleich(p, alt, ursprung).is_err());
    // Unveränderte Referenz zum Test der reinen Zusammenführung.
    let mut passend = ursprung.clone();
    passend.liste[0].detail = alt.liste[0].detail.clone();
    passend.liste[0].detail.innen = 0.;
    passend.liste[0].pruefung = "Vorher".into();
    passend.liste[0].stand = passend.liste[0].schluessel(p);
    let vorher = passend.clone();
    let test = eingang::abgleich(p, &passend, ursprung).unwrap();
    assert_eq!(test.liste[0].detail, passend.liste[0].detail);
    assert_eq!(passend, vorher);
    assert!(test.liste[0].stand.is_empty() && test.liste[0].pruefung.is_empty());
    for i in 0..6 {
        let mut falsch = passend.clone();
        let s = &mut falsch.liste[0];
        match i {
            0 => s.detail.schloss = 12.,
            1 => s.detail.oben.art = STOSS.into(),
            2 => s.daten.modell.korb.ny += 1,
            3 => s.daten.faelle[0].n += 1.,
            4 => s.daten.modell.fck += 5.,
            _ => s.detail.innen = 1.,
        }
        assert!(eingang::abgleich(p, &falsch, ursprung).is_err());
    }
    let bericht = dir.join("Abgleich/Bericht.json");
    if !bericht.exists() {
        return;
    }
    let bytes = fs::read(&bericht).unwrap();
    let neu = eingang::lesen(p, &bytes).unwrap();
    let q = &neu.liste[0];
    assert_eq!(q.detail.innen, alt.liste[0].detail.innen);
    assert_eq!(q.daten.modell.korb.innen, Some(q.detail.innen));
    assert_ne!(
        q.daten.modell.bestaetigt,
        ursprung.liste[0].daten.modell.bestaetigt
    );
    let mut v = eingang::abgleich(p, alt, &neu).unwrap();
    let s = &mut v.liste[0];
    assert_eq!(s.detail, alt.liste[0].detail);
    assert!(s.pruefung.is_empty() && s.stand.is_empty());
    let r = s.rechnen(p).unwrap();
    assert!(!r.offen.iter().any(|t| t.contains("Neue STRUCT")));
    assert!(r.vergleich.iter().any(|t| t.contains("STRUCT-Referenz")));
    assert!(r.fehler.is_empty(), "{:?}", r.fehler);
    assert!(gleich(r.kg, alt.liste[0].rechnen(p).unwrap().kg));
    let out = aus.join("Abgleich");
    fs::create_dir_all(&out).unwrap();
    assert!(ausgeben(&out.join("Ungeprueft.json"), p, &v).is_err());
    let s = &mut v.liste[0];
    s.pruefung = "Synthetischer Rückabgleich · keine Freigabe".into();
    s.stand = s.schluessel(p);
    let datei = out.join("Bewehrung.json");
    crate::entwurf::speichern(
        &datei,
        p,
        &crate::entwurf::Stand {
            stuetzenkorb: Some(v.clone()),
            ..Default::default()
        },
    )
    .unwrap();
    assert_eq!(
        crate::entwurf::lesen(&datei, p)
            .unwrap()
            .stuetzenkorb
            .as_ref(),
        Some(&v)
    );
    for ext in ["html", "json", "dxf", "csv"] {
        ausgeben(&out.join(format!("Stuetzenplan.{ext}")), p, &v).unwrap();
    }
}
