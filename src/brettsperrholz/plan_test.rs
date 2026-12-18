//! Eigenständiger synthetischer PLAN-Datensatz. PLAN führt eine tragende
//! Produktschicht. Die Lamellen sind im zugehörigen Systemaufbau prüfbar.
use super::*;
use rusqlite::params;
use serde_json::json;
pub(crate) fn quelle(path: &Path) {
    let ring = json!([{"x":0.,"y":0.},{"x":2.8,"y":0.},{"x":2.8,"y":2.4},{"x":0.,"y":2.4}]);
    let platte = json!({"outline":ring,"slab":0.2,"finish":0.,"top":0.,"screed":0.});
    let project=serde_json::to_vec(&json!({
        "lengthUnit":"m","modelId":"KLH-5s-140","levels":[[]],"other":[{"kind":"SLAB","token":"CLT-01","slot":"decke/1"},
            {"kind":"BUILDINGSTOREY","token":"EG","slot":"storey/0"},{"kind":"SLAB","token":"B","slot":"slab/0"},
            {"kind":"ROOF","token":"R","slot":"roof"},{"kind":"SLAB","token":"D","slot":"roof-slab"}],
        "book":{"meta":{"project":"KLH 5s 140 DL · synthetischer Rechenvergleich","uid":"STRUCT-BRETTSperrholz-01","revision":"R1"},
                "house":{"levels":[{"clear":4.,"plate":platte,"plan":{"items":[]}}],"roof":platte,"active":0,"datum":{"ground":0,"offset":0.}},
                "decken":{"liste":{"1":{"id":1,"ebene":0,"unterkante":2.93,
                    "typ":{"schichten":[{"rolle":"tragschicht","stoff":"KLH 5s 140 DL","dicke":0.14}]},
                    "kontur":ring,"oeffnungen":[]}}}}
    })).unwrap();
    let img = Image {
        project,
        rows: BTreeMap::new(),
    };
    let db = Connection::open(path).unwrap();
    db.pragma_update(None, "application_id", APP).unwrap();
    db.pragma_update(None, "user_version", VERSION).unwrap();
    for sql in SCHEMA {
        db.execute_batch(sql).unwrap();
    }
    db.execute("INSERT INTO project VALUES(1,?1)", params![img.project])
        .unwrap();
    let content = img.content();
    db.execute(
        "INSERT INTO revisions VALUES(1,'',?1,?2,0,0,0)",
        params![content, digest(1, "", &content, 0, 0, 0)],
    )
    .unwrap();
}
