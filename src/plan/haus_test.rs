//! Ausschließlich in diesem Test erzeugte Format-2-Datei ohne structure-Felder.
use super::*;
use crate::{
    bilanz::Rolle,
    plan::Plan,
    system::{Last, System},
};
use rusqlite::params;
use serde_json::json;
#[test]
fn haus_mit_keller_treppe_und_dach() {
    let datei = std::env::temp_dir().join(format!("struct-{}.kplan", Plan::neu().bezug.projekt_id));
    let db = Connection::open(&datei).unwrap();
    db.pragma_update(None, "application_id", APP).unwrap();
    db.pragma_update(None, "user_version", VERSION).unwrap();
    for stmt in SCHEMA {
        db.execute_batch(stmt).unwrap()
    }
    let token = format!("k{:040x}", 17);
    let mut other = vec![];
    for (slot, kind) in [
        ("storey/0", "BUILDINGSTOREY"),
        ("storey/1", "BUILDINGSTOREY"),
        ("slab/0", "SLAB"),
        ("slab/1", "SLAB"),
        ("floor/0", "COVERING"),
        ("floor/1", "COVERING"),
        ("stair/0", "STAIR"),
        ("roof", "ROOF"),
        ("roof-slab", "SLAB"),
    ] {
        other.push(
            json!({"slot":slot,"kind":kind,"token":if slot=="slab/1"{token.as_str()}else{slot}}),
        );
    }
    let plate = |finish: f64| json!({"outline":[{"x":0,"y":0},{"x":6,"y":0},{"x":6,"y":5},{"x":0,"y":5}],"slab":0.2,"finish":finish,"top":if finish>0.{0.015}else{0.},"screed":if finish>0.{0.06}else{0.}});
    let floor = json!({"clear":3,"plate":plate(0.1),"plan":{"items":[]}});
    let mut kopf = json!({"book":{"meta":{"project":"Testhaus","uid":"STRUCT-TEST","revision":"A"},"house":{"levels":[floor,floor],"roof":plate(0.),"datum":{"ground":1,"offset":0.25},"active":1,"stairs":[{"lower":0,"start":{"x":1,"y":2.5},"end":{"x":5,"y":2.5},"width":0.8,"margin":0.1,"rises":17,"covered":4}]}},"levels":[[1],[2]],"other":other});
    let mut bild = Image {
        project: vec![],
        rows: Default::default(),
    };
    for local in 1..=2 {
        let payload=serde_json::to_vec(&json!({"item":{"kind":"wall","id":local,"a":{"x":0,"y":0},"b":{"x":6,"y":0},"thick":0.25,"height":3,"sill":0,"host":0},"parameters":{"wall":{"origin":{"x":0,"y":0},"tangent":{"x":1,"y":0},"normal":{"x":0,"y":1},"length":6}}})).unwrap();
        let key = format!("item/{local}");
        db.execute(
            "INSERT INTO objects VALUES(?1,?2,?3,'WALL',NULL,?4)",
            params![key, local - 1, local, payload],
        )
        .unwrap();
        bild.rows.insert(
            key,
            Row {
                floor: local - 1,
                local,
                class: "WALL".into(),
                host: None,
                payload,
            },
        );
    }
    let mut parent = String::new();
    let mut schreiben = |kopf: &serde_json::Value, n: u64| {
        bild.project = serde_json::to_vec(kopf).unwrap();
        db.execute(
            "INSERT OR REPLACE INTO project VALUES(1,?1)",
            params![bild.project],
        )
        .unwrap();
        let content = bild.content();
        let w = if n == 1 { 2 } else { 0 };
        let key = digest(n, &parent, &content, 2, w, 0);
        db.execute(
            "INSERT INTO revisions VALUES(?1,?2,?3,?4,2,?5,0)",
            params![n, parent, content, key, w],
        )
        .unwrap();
        parent = key;
    };
    let stop = Flag::new(false);
    schreiben(&kopf, 1);
    let vorher = fs::read(&datei).unwrap();
    let p = Plan::oeffnen(&datei, &stop).unwrap();
    assert_eq!(p.ebenen, ["1. UG", "EG"]);
    assert_eq!(p.teile.len(), 8);
    let mut s = System::quelle(&p);
    s.regeln(&p);
    assert!((s.hoehen["1. UG"] + 3.05).abs() < 1e-8);
    assert!((p.geschosse[0].mitte + 3.25).abs() < 1e-8);
    assert!((p.geschosse[1].oben - 3.35).abs() < 1e-8);
    let j = p.index(&token).unwrap();
    assert_eq!(s.teile[j].aussparungen.len(), 1);
    assert_eq!(&s.teile[j].aussparungen[0][0][..2], &[2., 2.]);
    assert_eq!(s.teile[0].kontur[2][2], s.teile[j].kontur[0][2]);
    s.lasten.push(Last {
        fall: "Q".into(),
        id: token.clone(),
        v: [0., 0., -3.],
        ..Default::default()
    });
    assert!(s.netz(&p).is_err());
    for t in &mut s.teile {
        if t.id == "stair/0" {
            t.rolle = Rolle::Nichttragend;
        }
        if t.rolle == Rolle::Tragend {
            t.material = "Test".into();
            t.e_gpa = 30.;
            t.nu = Some(0.2);
        }
    }
    let m = s.netz(&p).unwrap();
    let lauf = crate::fem::rechnen(&m, false).unwrap();
    assert!((lauf.faelle[0].reaktion[2] - 81.).abs() < 1e-5);
    assert_eq!(fs::read(&datei).unwrap(), vorher);
    s.teile[j].gesperrt = true;
    s.teile[j].b = 0.23;
    kopf["book"]["house"]["levels"][1]["plate"]["slab"] = json!(0.24);
    kopf["book"]["volumes"] =
        json!({"forms":{"1":{"key":"W","lean":0.08,"bow":0.1,"end_depth":0.26,"end_height":3.2}}});
    kopf["book"]["decken"] = json!({"liste":{"9":{"id":9,"ebene":1,"unterkante":-0.32,"typ":{"schichten":[{"rolle":"unterdecke","stoff":"P","dicke":0.02},{"rolle":"tragschicht","stoff":"B","dicke":0.2}]},"kontur":plate(0.)["outline"],"oeffnungen":[{"kontur":plate(0.)["outline"],"schichten":[0]},{"kontur":[{"x":1,"y":1},{"x":2,"y":1},{"x":2,"y":2}],"schichten":[1]}]}}});
    schreiben(&kopf, 2);
    assert!(p.aktuell().is_err());
    let neu = Plan::oeffnen(&datei, &stop).unwrap();
    let v = s.fortschreiben(&p, &neu);
    let decke = &v.teile[neu.index("lokal/STRUCT-TEST/decke/9").unwrap()];
    assert_eq!(decke.aussparungen.len(), 1);
    assert!((decke.kontur[0][2] - 0.05).abs() < 1e-8);
    assert!(decke.offen.contains("Doppelansatz"));
    assert!(v.teile[neu.index("item/1").unwrap()]
        .offen
        .contains("BIM-10"));
    assert_eq!(v.teile[j].id, token);
    assert_eq!(v.teile[j].b, 0.23);
    assert!(!v.teile[j].offen.is_empty());
    assert!((v.hoehen["1. UG"] + 3.09).abs() < 1e-8);
    assert!(v.netz(&neu).is_err());
    crate::ideal::profilfall(&neu);
    kopf["book"]["volumes"] = json!({"forms":{"1":{"key":"1","bow":0.,"lean":0.,"head":{"roof":"R","gap":0.}}},"bodies":[{"id":"R","kind":"roof","level":"1","z":0.2,"depth":0.2,"pitch":0.25_f64.atan().to_degrees(),"angle":90.,"ridge":0.5,"cuts":[],"ring":[{"x":-1.,"y":-2.},{"x":15.,"y":-2.},{"x":15.,"y":2.},{"x":-1.,"y":2.}]}]});
    schreiben(&kopf, 3);
    let dach = Plan::oeffnen(&datei, &stop).unwrap();
    let system = crate::ideal::dachfall(&dach);
    kopf["book"]["volumes"]["forms"]["1"]["head"]["gap"] = json!(0.08);
    schreiben(&kopf, 4);
    let spalt = Plan::oeffnen(&datei, &stop).unwrap();
    let fort = system.fortschreiben(&dach, &spalt);
    assert!(fort.netz(&spalt).err().unwrap().contains("Quelle geändert"));
    crate::ideal::spaltfall(&spalt);
    kopf["other"][3]["token"] = json!("item/1");
    schreiben(&kopf, 5);
    assert!(Plan::oeffnen(&datei, &stop).is_err());
    drop(db);
    fs::remove_file(datei).unwrap();
}
