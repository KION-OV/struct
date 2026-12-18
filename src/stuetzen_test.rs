//! Isolierter Prüfstand für die Übergabe rechteckiger Stützen an REBAR.
use super::*;
use crate::{
    arbeit,
    bilanz::Rolle,
    entwurf,
    norm::{Aktion, Ansatz, Art},
    plan::Plan,
    system::{Lager, Last},
};
use rusqlite::params;
use serde_json::json;
use std::io::Write;
use std::sync::atomic::AtomicBool;

fn referenz(path: &Path, klasse: &str) {
    let (a, b, breite, hoehe) = match klasse {
        "COLUMN" => (2., 2., 0.4, 3.2),
        "LINE" => (0., 2., 0., 0.),
        "CIRCLE" => (2., 2.2, 0., 0.),
        _ => unreachable!(),
    };
    let payload=serde_json::to_vec(&json!({"item":{"kind":klasse.to_ascii_lowercase(),"id":1,"a":{"x":a,"y":1.},"b":{"x":b,"y":1.},"thick":breite,"height":hoehe,"sill":0.0,"host":0},"parameters":"drawing"})).unwrap();
    let projekt = if klasse == "COLUMN" {
        "STRUCT-REBAR-STUETZE".to_owned()
    } else {
        format!("STRUCT-REBAR-PUNKT-{klasse}")
    };
    let project=serde_json::to_vec(&json!({"modelId":"Feld-S1","lengthUnit":"m","book":{"meta":{"project":"Stütze S1 · synthetischer Softwaretest","uid":projekt,"revision":"R1"}},"levels":[[1]],"other":[]})).unwrap();
    let img = Image {
        project,
        rows: BTreeMap::from([(
            "S1".into(),
            Row {
                floor: 0,
                local: 1,
                class: klasse.into(),
                host: None,
                payload,
            },
        )]),
    };
    let db = Connection::open(path).unwrap();
    db.pragma_update(None, "application_id", APP).unwrap();
    db.pragma_update(None, "user_version", VERSION).unwrap();
    for sql in SCHEMA {
        db.execute_batch(sql).unwrap();
    }
    db.execute("INSERT INTO project VALUES(1,?1)", params![img.project])
        .unwrap();
    db.execute(
        "INSERT INTO objects VALUES('S1',0,1,?1,NULL,?2)",
        params![klasse, img.rows["S1"].payload],
    )
    .unwrap();
    let content = img.content();
    db.execute(
        "INSERT INTO revisions VALUES(1,'',?1,?2,1,1,0)",
        params![content, digest(1, "", &content, 1, 1, 0)],
    )
    .unwrap();
}

#[test]
fn stuetzenkorb_aus_plan() {
    pruefen("COLUMN", "STRUCT_KORB_ORDNER");
    pruefen("LINE", "STRUCT_LINIE_ORDNER");
    pruefen("CIRCLE", "STRUCT_KREIS_ORDNER");
}
fn pruefen(klasse: &str, ausgabe: &str) {
    let root = std::env::temp_dir().join(Plan::neu().bezug.projekt_id);
    fs::create_dir(&root).unwrap();
    let file = root.join("Stuetze.kplan");
    referenz(&file, klasse);
    let p = Plan::oeffnen(&file, &AtomicBool::new(false)).unwrap();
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
        let mut stand = entwurf::Stand::neu(&p);
        stand.markierung = Some("S1".into());
        let s = &mut stand.system;
        s.annahmen="Synthetische Schnittstellenprüfung. Stützenfuß eingespannt, Kopf horizontal gehalten. Eigengewicht in der Kopflast zusammengefasst. Keine Projektwerte.".into();
        s.teilung = 4;
        let t = &mut s.teile[0];
        assert_eq!(t.id, "S1");
        let a = [2., 1., 0.];
        let b = [2., 1., 3.2];
        t.rolle = Rolle::Tragend;
        t.punkte = Some([a, b]);
        t.versatz = Some([0.; 3]);
        t.gelenke = Some([false; 2]);
        t.b = 0.4;
        t.h = 0.4;
        t.grund = "Senkrechte Stütze, quadratischer Querschnitt gemäß Testannahme.".into();
        t.material = "C30/37".into();
        t.e_gpa = 33.;
        t.nu = Some(0.2);
        t.offen.clear();
        if klasse != "COLUMN" {
            use crate::planpunkt::{Punkt, Zuordnung};
            t.planpunkt=Some(Zuordnung{punkt:if klasse=="LINE"{Punkt::Ende}else{Punkt::Mitte},annahme:"Synthetische Prüfung. Nur Grundrissposition aus der PLAN-Zeichnung, 3,20 m Höhe und 400 × 400 mm Querschnitt manuell vorgegeben.".into()});
            let mut defekt = t.clone();
            defekt.punkte.as_mut().unwrap()[0][0] += 0.01;
            assert!(defekt
                .planpunkt
                .as_ref()
                .unwrap()
                .pruefen(&defekt, &p)
                .is_err());
            defekt = t.clone();
            defekt.planpunkt.as_mut().unwrap().annahme.clear();
            assert!(defekt
                .planpunkt
                .as_ref()
                .unwrap()
                .pruefen(&defekt, &p)
                .is_err());
        }
        s.lager = vec![
            Lager {
                ort: a,
                fix: [true; 6],
                ..Default::default()
            },
            Lager {
                ort: b,
                fix: [true, true, false, false, false, false],
                ..Default::default()
            },
        ];
        s.lasten = vec![
            Last {
                id: "S1".into(),
                fall: "G".into(),
                punkt: Some(b),
                v: [0., 0., -500.],
                moment: Some([20., 50., 0.]),
                ..Default::default()
            },
            Last {
                id: "S1".into(),
                fall: "Q".into(),
                punkt: Some(b),
                v: [0., 0., -125.],
                moment: Some([-10., 20., 0.]),
                ..Default::default()
            },
        ];
        let quelle = "Prüfwerte zur Schnittstellenkontrolle. Nur für Softwaretests.".to_owned();
        s.norm = Some(Ansatz {
            country: land.into(),
            region: region.into(),
            generation: 1,
            basis: basis.into(),
            geltung: "Synthetische Lasten und Faktoren, keine Projektgeltung".into(),
            probe: true,
            aktionen: BTreeMap::from([
                (
                    "G".into(),
                    Aktion {
                        art: Art::G,
                        kategorie: "ständig".into(),
                        quelle: quelle.clone(),
                        gamma: [1., 1.35],
                        ..Default::default()
                    },
                ),
                (
                    "Q".into(),
                    Aktion {
                        art: Art::Q,
                        kategorie: "Nutzung A · Test".into(),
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
        s.pruefer = "Softwaretest".into();
        s.bestaetigt = s.stand(&p);
        stand.stuetzen.insert(
            "S1".into(),
            crate::druckglied::tests::fuer_plan(land, region, &s.bestaetigt),
        );
        let opt = std::env::var_os(ausgabe);
        let dir = opt
            .as_ref()
            .map(std::path::PathBuf::from)
            .unwrap_or_else(|| root.clone())
            .join(land);
        assert!(dir.is_absolute());
        fs::create_dir_all(&dir).unwrap();
        let entwurf = dir.join("Tragwerk.json");
        assert!(!entwurf.exists());
        entwurf::speichern(&entwurf, &p, &stand).unwrap();
        let gelesen = entwurf::lesen(&entwurf, &p).unwrap();
        assert_eq!(stand, gelesen);
        let b = arbeit::erneut(&p, &gelesen).unwrap();
        let q = &b["columnDesign"]["planReference"];
        assert_eq!(q["run"], b["run"]);
        assert_eq!(q["modelId"], "Feld-S1");
        assert_eq!(
            q["snapshotHash"],
            crate::planauftrag::snapshot(
                &p.bezug.projekt_id,
                "Feld-S1",
                &p.bezug.revision,
                &p.bezug.digest
            )
        );
        let m = &b["columnDesign"]["members"][0];
        if klasse != "COLUMN" {
            assert_eq!(m["planAnchor"]["kind"], klasse);
            assert_eq!(m["planAnchor"]["run"], b["run"]);
            assert_eq!(m["planAnchor"]["xyM"], json!([2., 1.]));
            assert_eq!(
                m["planAnchor"]["point"],
                if klasse == "CIRCLE" { "a" } else { "b" }
            );
        } else {
            assert!(m.get("planAnchor").is_none())
        }
        let cases = m["result"]["faelle"]
            .as_array()
            .unwrap_or_else(|| panic!("{m}"));
        assert!(cases
            .iter()
            .any(|c| (c["n_ed_kn"].as_f64().unwrap() - 862.5).abs() < 1e-5));
        assert!(b["columnDesign"]["designApproved"] == false && b["syntheticAssumptions"] == true);
        if opt.is_some() {
            for (name, data) in [
                ("Stuetze.kplan", fs::read(&file).unwrap()),
                ("Bericht.json", serde_json::to_vec_pretty(&b).unwrap()),
            ] {
                let mut out = fs::OpenOptions::new()
                    .create_new(true)
                    .write(true)
                    .open(dir.join(name))
                    .unwrap();
                out.write_all(&data).unwrap();
            }
        } else {
            fs::remove_file(entwurf).unwrap();
            fs::remove_dir(dir).unwrap();
        }
    }
    fs::remove_file(file).unwrap();
    fs::remove_dir(root).unwrap();
}
