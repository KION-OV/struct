//! Isolierter Format-2-Integrationsfall. Kein Zugriff auf das persönliche Auftragsregister.
use super::*;
use crate::{
    arbeit,
    bilanz::Rolle,
    entwurf,
    plan::Plan,
    stabschnitt::Raster,
    system::{Kombination, Lager, Last},
};
use rusqlite::params;
use serde_json::json;
use std::io::Write;
use std::sync::atomic::AtomicBool;

#[test]
fn traeger_uebergabe() {
    let root = std::env::temp_dir().join(Plan::neu().bezug.projekt_id);
    fs::create_dir(&root).unwrap();
    let file = root.join("Traeger.kplan");
    let payload=serde_json::to_vec(&json!({"item":{"kind":"line","id":4,"a":{"x":12,"y":8},"b":{"x":18,"y":8},"thick":0.30,"height":0.55,"sill":0.0,"host":0}})).unwrap();
    let project=serde_json::to_vec(&json!({"modelId":"schule","lengthUnit":"m","book":{"meta":{"project":"Synthetischer Schnittgrößentest","uid":"STRUCT-REBAR-TEST","revision":"A"}},"levels":[[4]],"other":[]})).unwrap();
    let img = Image {
        project,
        rows: BTreeMap::from([(
            "UZ-04".into(),
            Row {
                floor: 0,
                local: 4,
                class: "LINE".into(),
                host: None,
                payload,
            },
        )]),
    };
    let db = Connection::open(&file).unwrap();
    db.pragma_update(None, "application_id", APP).unwrap();
    db.pragma_update(None, "user_version", VERSION).unwrap();
    for sql in SCHEMA {
        db.execute_batch(sql).unwrap();
    }
    db.execute("INSERT INTO project VALUES(1,?1)", params![img.project])
        .unwrap();
    db.execute(
        "INSERT INTO objects VALUES('UZ-04',0,4,'LINE',NULL,?1)",
        params![img.rows["UZ-04"].payload],
    )
    .unwrap();
    let content = img.content();
    db.execute(
        "INSERT INTO revisions VALUES(1,'',?1,?2,1,1,0)",
        params![content, digest(1, "", &content, 1, 1, 0)],
    )
    .unwrap();
    drop(db);
    let p = Plan::oeffnen(&file, &AtomicBool::new(false)).unwrap();
    let folder = root.join(".kionov").join("plan");
    fs::create_dir_all(&folder).unwrap();
    let path = folder.join("auftraege-v1.sqlite");
    let register = Connection::open(&path).unwrap();
    register.execute_batch("CREATE TABLE grants (app TEXT, project TEXT, revision TEXT, digest TEXT, model TEXT, op TEXT, focus TEXT, state TEXT)").unwrap();
    register.execute("INSERT INTO grants VALUES('struct',?1,?2,?3,'schule','struct-rebar-test-1',?4,'active')",params![p.bezug.projekt_id,p.bezug.revision,p.bezug.digest,r#"["UZ-04"]"#]).unwrap();
    drop(register);
    let result = std::process::Command::new(std::env::current_exe().unwrap())
        .args([
            "--exact",
            "kplan::traeger_test::rechnen",
            "--ignored",
            "--nocapture",
        ])
        .env("LOCALAPPDATA", &root)
        .env("HOME", &root)
        .env("STRUCT_SCHNITT_KIND", &root)
        .output()
        .unwrap();
    assert!(
        result.status.success(),
        "{} {}",
        String::from_utf8_lossy(&result.stdout),
        String::from_utf8_lossy(&result.stderr)
    );
    let files = ["Traeger.kplan", "Tragwerk.json", "Bericht.json"];
    if let Some(dir) = std::env::var_os("STRUCT_SCHNITT_ORDNER") {
        let dir = Path::new(&dir);
        assert!(dir.is_absolute() && dir.is_dir() && files.iter().all(|n| !dir.join(n).exists()));
        for name in files {
            let mut out = fs::OpenOptions::new()
                .create_new(true)
                .write(true)
                .open(dir.join(name))
                .unwrap();
            out.write_all(&fs::read(root.join(name)).unwrap()).unwrap();
            out.sync_all().unwrap();
        }
    }
    for name in files {
        fs::remove_file(root.join(name)).unwrap();
    }
    fs::remove_file(path).unwrap();
    fs::remove_dir(folder).unwrap();
    fs::remove_dir(root.join(".kionov")).unwrap();
    fs::remove_dir(root).unwrap();
}
#[test]
#[ignore = "Wird durch traeger_uebergabe mit isoliertem PLAN-Register gestartet"]
fn rechnen() {
    let Some(dir) = std::env::var_os("STRUCT_SCHNITT_KIND") else {
        return;
    };
    let dir = Path::new(&dir);
    let p = Plan::oeffnen(&dir.join("Traeger.kplan"), &AtomicBool::new(false)).unwrap();
    let mut stand = entwurf::Stand::neu(&p);
    stand.auftrag = Some(arbeit::auftrag(&p).unwrap());
    stand.markierung = Some("UZ-04".into());
    let s = &mut stand.system;
    s.annahmen="Synthetischer Integrationstest · keine Bemessung oder Freigabe. Gelenkig gelagerter Einfeldträger ohne Eigengewicht.".into();
    let [a, b] = [[12., 8., 3.2], [18., 8., 3.2]];
    let t = &mut s.teile[0];
    t.rolle = Rolle::Tragend;
    t.punkte = Some([a, b]);
    t.gelenke = Some([false; 2]);
    t.versatz = Some([0.; 3]);
    t.material = "Test".into();
    t.e_gpa = 30.;
    t.nu = Some(0.2);
    t.grund = "Synthetische PLAN-Linie als Stab".into();
    t.raster = Some(Raster {
        teilung: 7,
        stationen: vec![1.25],
    });
    s.teilung = 1;
    s.lager = vec![
        Lager {
            ort: a,
            fix: [true, true, true, true, false, false],
            ..Default::default()
        },
        Lager {
            ort: b,
            fix: [false, true, true, false, false, false],
            ..Default::default()
        },
    ];
    s.lasten = vec![
        Last {
            id: "UZ-04".into(),
            fall: "G".into(),
            v: [0., 0., -20.],
            ..Default::default()
        },
        Last {
            id: "UZ-04".into(),
            fall: "Q".into(),
            punkt: Some([14., 8., 3.2]),
            v: [0., 0., -30.],
            ..Default::default()
        },
    ];
    s.kombinationen.push(Kombination {
        name: "K".into(),
        faktoren: BTreeMap::from([("G".into(), 1.35), ("Q".into(), 1.5)]),
    });
    s.pruefer = "Softwaretest".into();
    s.bestaetigt = s.stand(&p);
    let path = dir.join("Tragwerk.json");
    entwurf::speichern(&path, &p, &stand).unwrap();
    let mut geladen = entwurf::lesen(&path, &p).unwrap();
    bedienung(&p, &geladen.system);
    let r = arbeit::erneut(&p, &geladen).unwrap();
    let m = &r["memberResults"][0];
    assert_eq!(m["modelId"], "schule");
    assert_eq!(m["sectionForces"]["schema"], "kionov.member-sections/1");
    assert_eq!(r["designApproved"], false);
    assert_eq!(r["reviewed"], false);
    let nah = |x: f64, y: f64| assert!((x - y).abs() < 1e-7, "{x} ≠ {y}");
    for (j, (name, q, force)) in [("G", 20., 0.), ("Q", 0., 30.), ("K", 27., 45.)]
        .into_iter()
        .enumerate()
    {
        let c = &m["sectionForces"]["cases"][j];
        assert_eq!(c["case"], name);
        let samples = c["samples"].as_array().unwrap();
        assert!(samples.iter().any(|a| a["xM"] == 1.25));
        let sprung: Vec<_> = samples.iter().filter(|a| a["xM"] == 2.).collect();
        assert_eq!(sprung.len(), 2);
        assert_eq!(sprung[0]["side"], "left");
        assert_eq!(sprung[1]["side"], "right");
        let ra = 3. * q + force * 2. / 3.;
        for a in samples {
            let x = a["xM"].as_f64().unwrap();
            let rechts = x > 2. || x == 2. && a["side"] == "right";
            nah(
                a["values"][2].as_f64().unwrap(),
                q * x - ra + if rechts { force } else { 0. },
            );
            nah(
                a["values"][4].as_f64().unwrap(),
                q * x * x / 2. - ra * x + force * (x - 2.).max(0.),
            );
        }
        let x = if q == 0. { 2. } else { (ra - force) / q };
        assert!(samples
            .iter()
            .any(|a| (a["xM"].as_f64().unwrap() - x).abs() < 1e-8));
    }
    assert_eq!(m["sectionExtremes"]["My"]["min"]["case"], "K");
    let getrennt = &m["sectionExtremesByFamily"];
    assert_eq!(getrennt["Freie Fälle"]["My"]["min"]["case"], "G");
    assert_eq!(getrennt["Freie Kombinationen"]["My"]["min"]["case"], "K");
    fs::write(
        dir.join("Bericht.json"),
        serde_json::to_vec_pretty(&r).unwrap(),
    )
    .unwrap();
    for (land, region, basis) in [
        (
            "DE",
            "Bayern",
            "DIN EN 1990:2010-12 + DIN EN 1990/NA:2010-12 + A1:2024-05",
        ),
        (
            "AT",
            "Tirol",
            "ÖNORM EN 1990:2013-03-15 + ÖNORM B 1990-1:2013-01-01",
        ),
    ] {
        use crate::norm::{Aktion, Ansatz, Art};
        let mut neu = geladen.clone();
        let s = &mut neu.system;
        s.kombinationen.clear();
        let quelle="Synthetische Prüfannahme UZ-04 · EN 1990 §6.4.3 und §6.5.3 · keine bestätigten nationalen Werte".to_string();
        s.norm = Some(Ansatz {
            country: land.into(),
            region: region.into(),
            generation: 1,
            basis: basis.into(),
            geltung: "Nur Softwaretest · Hochbau 6.10 · keine bauaufsichtliche Geltung".into(),
            probe: true,
            aktionen: BTreeMap::from([
                (
                    "G".into(),
                    Aktion {
                        art: Art::G,
                        kategorie: "EN 1991-1-1 · ständige Ausbaulast".into(),
                        quelle: quelle.clone(),
                        gamma: [1., 1.35],
                        ..Default::default()
                    },
                ),
                (
                    "Q".into(),
                    Aktion {
                        art: Art::Q,
                        kategorie: "EN 1991-1-1 · Nutzung A, synthetische Punktlast".into(),
                        quelle,
                        gamma: [0., 1.5],
                        psi: Some([0.7, 0.5, 0.3]),
                        alpha: 1.,
                        ..Default::default()
                    },
                ),
            ]),
            ..Default::default()
        });
        s.bestaetigt = s.stand(&p);
        let path = dir.join(format!("{land}.json"));
        entwurf::speichern(&path, &p, &neu).unwrap();
        let mut neu = entwurf::lesen(&path, &p).unwrap();
        let b = arbeit::erneut(&p, &neu).unwrap();
        assert_eq!(b["designBasis"]["run"], b["run"]);
        assert_eq!(b["designBasis"]["country"], land);
        let cases = b["designBasis"]["combinations"].as_array().unwrap();
        assert_eq!(cases.len(), 10);
        for (art, w) in [
            ("ULS_STR", 1.5),
            ("SLS_CHAR", 1.),
            ("SLS_FREQ", 0.5),
            ("SLS_QP", 0.3),
        ] {
            let g = if art == "ULS_STR" { 1.35 } else { 1. };
            let c = cases
                .iter()
                .find(|c| c["kind"] == art && c["factors"]["G"] == g && c["factors"]["Q"] == w)
                .unwrap();
            let j = b["cases"]
                .as_array()
                .unwrap()
                .iter()
                .position(|v| v == &c["case"])
                .unwrap();
            let samples = b["memberResults"][0]["sectionForces"]["cases"][j]["samples"]
                .as_array()
                .unwrap();
            nah(
                samples[0]["values"][2].as_f64().unwrap(),
                -60. * g - 20. * w,
            );
            nah(
                samples.last().unwrap()["values"][2].as_f64().unwrap(),
                60. * g + 10. * w,
            );
            if art == "ULS_STR" {
                let min = &b["memberResults"][0]["sectionExtremesByFamily"][art]["My"]["min"];
                assert_eq!(min["case"], c["case"]);
                nah(min["sample"]["values"][4].as_f64().unwrap(), -512. / 3.);
            }
        }
        neu.system
            .norm
            .as_mut()
            .unwrap()
            .aktionen
            .get_mut("Q")
            .unwrap()
            .alpha = 0.9;
        assert!(arbeit::erneut(&p, &neu).is_err());
        if let Some(ziel) = std::env::var_os("STRUCT_BEMESSUNG_ORDNER") {
            let ziel = Path::new(&ziel);
            assert_eq!(
                fs::read(ziel.parent().unwrap().join("Traeger.kplan")).unwrap(),
                fs::read(dir.join("Traeger.kplan")).unwrap()
            );
            let ziel = ziel.join(land);
            fs::create_dir_all(&ziel).unwrap();
            for (name, data) in [
                (
                    "Traeger.kplan",
                    fs::read(dir.join("Traeger.kplan")).unwrap(),
                ),
                ("Tragwerk.json", fs::read(&path).unwrap()),
                ("Bericht.json", serde_json::to_vec_pretty(&b).unwrap()),
            ] {
                fs::OpenOptions::new()
                    .create_new(true)
                    .write(true)
                    .open(ziel.join(name))
                    .unwrap()
                    .write_all(&data)
                    .unwrap();
            }
        }
        fs::remove_file(path).unwrap();
    }
    geladen.auftrag.as_mut().unwrap()["modelId"] = json!("falsch");
    assert!(arbeit::erneut(&p, &geladen).is_err());
}

fn bedienung(p: &Plan, s: &crate::system::System) {
    use eframe::egui::*;
    let m = s.netz(p).unwrap();
    let l = crate::fem::rechnen(&m, false).unwrap();
    let mut t = s.teile[0].clone();
    assert!(crate::stabschnitt::auswerten(&t, &m, &l, &[1, 0]).is_err());
    let ctx = Context::default();
    crate::design::style(&ctx);
    let mut anzeige = crate::stabschnitt::Anzeige::default();
    let mut fall = 0;
    let mut frame = |events: Vec<Event>| {
        ctx.run(
            RawInput {
                screen_rect: Some(Rect::from_min_size(Pos2::ZERO, vec2(1280., 900.))),
                events,
                ..Default::default()
            },
            |ctx| {
                CentralPanel::default().show(ctx, |ui| {
                    crate::stabschnitt::eingabe(ui, &mut t);
                    anzeige.zeigen(ui, &t, &m, &l, &mut fall);
                });
            },
        )
    };
    for name in ["Station ergänzen", "Minimum "] {
        frame(vec![]);
        let pos = frame(vec![])
            .shapes
            .iter()
            .find_map(|s| match &s.shape {
                Shape::Text(t) if t.galley.text().starts_with(name) => {
                    Some(t.pos + t.galley.size() * 0.5)
                }
                _ => None,
            })
            .unwrap_or_else(|| panic!("Bedienelement fehlt · {name}"));
        frame(vec![Event::PointerMoved(pos)]);
        for pressed in [true, false] {
            frame(vec![Event::PointerButton {
                pos,
                button: PointerButton::Primary,
                pressed,
                modifiers: Modifiers::NONE,
            }]);
        }
    }
    assert_eq!(fall, 2);
    assert_eq!(t.raster.as_ref().unwrap().stationen, vec![1.25, 3.]);
    t.raster.as_mut().unwrap().stationen.push(6.1);
    assert!(crate::stabschnitt::pruefen(&t).is_err());
}
