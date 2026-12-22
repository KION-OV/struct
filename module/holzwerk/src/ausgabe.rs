use crate::{anschluss::hash, plan::Plan, planauftrag, werk::*};
use serde_json::{json, Value};
use std::{
    fs,
    io::{Read, Write},
    path::{Path, PathBuf},
    process::{Command, Stdio},
};
pub fn daten(path: &Path) -> Result<Vec<u8>, String> {
    let f = fs::File::open(path).map_err(|e| e.to_string())?;
    if !f.metadata().map_err(|e| e.to_string())?.is_file() {
        return Err("Reguläre Datei auswählen.".into());
    }
    let mut bytes = vec![];
    f.take(16 * 1024 * 1024 + 1)
        .read_to_end(&mut bytes)
        .map_err(|e| e.to_string())?;
    if bytes.len() > 16 * 1024 * 1024 {
        return Err("Datei größer als 16 MiB.".into());
    }
    Ok(bytes)
}
pub fn schreiben(path: &Path, ext: &str, bytes: &[u8]) -> Result<(), String> {
    if !path
        .extension()
        .is_some_and(|x| x.eq_ignore_ascii_case(ext))
    {
        return Err(format!("Neuer Dateiname mit .{ext} erforderlich."));
    }
    let mut f = fs::OpenOptions::new()
        .create_new(true)
        .write(true)
        .open(path)
        .map_err(|e| e.to_string())?;
    f.write_all(bytes)
        .and_then(|_| f.sync_all())
        .map_err(|e| e.to_string())?;
    drop(f);
    if fs::read(path).map_err(|e| e.to_string())? != bytes {
        return Err("Abweichende Datei beim Wiederlesen.".into());
    }
    Ok(())
}
pub fn auftrag(p: &Plan) -> Result<Value, String> {
    p.aktuell()?;
    let b = &p.bezug;
    let r = planauftrag::auftrag("timber", &b.projekt_id, &b.revision, &b.digest)?;
    for id in r["focus"].as_array().ok_or("Auswahl fehlt")? {
        if p.index(id.as_str().ok_or("Kennung fehlt")?)
            .is_none_or(|i| p.teile[i].raum.lokal)
        {
            return Err(format!("Unbekanntes PLAN-Objekt {id}"));
        }
    }
    Ok(r)
}
pub fn rueckgabe(w: &Werk, p: &Plan) -> Result<Value, String> {
    let r = w
        .auftrag
        .as_ref()
        .ok_or("PLAN-Auftrag zuerst übernehmen.")?;
    if &auftrag(p)? != r {
        return Err("PLAN-Auftrag geändert.".into());
    }
    let m = &w.projekt;
    if m.gruppen.iter().flat_map(|g| &g.teile).any(|t| {
        t.plan_id.as_ref().is_some_and(|id| {
            p.index(id)
                .is_none_or(|i| t.planraum.as_ref() != Some(&p.teile[i].raum))
        })
    }) {
        return Err("PLAN-Lage nicht aktuell. Teil neu zuordnen.".into());
    }
    if m.gruppen.is_empty()
        || r["focus"].as_array().unwrap().iter().any(|id| {
            !m.gruppen
                .iter()
                .flat_map(|g| &g.teile)
                .any(|t| t.plan_id.as_deref() == id.as_str())
        })
    {
        return Err("Alle fokussierten PLAN-Teile einer Gruppe zuordnen.".into());
    }
    if m.gruppen
        .iter()
        .flat_map(|g| &g.teile)
        .filter_map(|t| t.plan_id.as_ref())
        .any(|id| p.index(id).is_none())
    {
        return Err("Unbekannter Objektbezug.".into());
    }
    planauftrag::rueckgabe(
        r,
        &p.bezug.digest,
        json!({"unit":"mm","frame":"local-XYZ-Zup","assemblies":m.gruppen,"toolChecks":m.werkzeugpruefung(),"findingsByConnector":m.funde(),"unchecked":m.fehler(p),"review":w.text,"workshopBlocked":true,"transformHash":hash(&m.gruppen)}),
    )
}
pub fn export(w: &Werk, p: &Plan, path: &Path) -> Result<(), String> {
    let v = rueckgabe(w, p)?;
    if Some(&v) != w.rueckgabe.as_ref() {
        return Err("Rückgabe nicht aktuell.".into());
    }
    if path.exists()
        || !path
            .extension()
            .is_some_and(|x| x.eq_ignore_ascii_case("json"))
    {
        return Err("Einen freien Dateinamen mit .json wählen.".into());
    }
    let mut db = rusqlite::Connection::open(
        planauftrag::register()?.with_file_name("timber-ergebnisse.sqlite"),
    )
    .map_err(|e| e.to_string())?;
    db.execute_batch(
        "CREATE TABLE IF NOT EXISTS results (op TEXT PRIMARY KEY, digest TEXT NOT NULL)",
    )
    .map_err(|e| e.to_string())?;
    let db = db.transaction().map_err(|e| e.to_string())?;
    let op = v["request"]["operationId"]
        .as_str()
        .ok_or("Vorgang fehlt")?;
    let h = hash(&v);
    db.execute("INSERT OR IGNORE INTO results VALUES (?1,?2)", [op, &h])
        .map_err(|e| e.to_string())?;
    let alt: String = db
        .query_row("SELECT digest FROM results WHERE op=?1", [op], |r| r.get(0))
        .map_err(|e| e.to_string())?;
    if alt != h {
        return Err("Vorgang bereits anders belegt. Neuen Auftrag in PLAN erteilen.".into());
    }
    schreiben(path, "json", &serde_json::to_vec_pretty(&v).unwrap())?;
    db.commit()
        .map_err(|e| format!("Datei geschrieben, Vorgang nicht gespeichert. {e}"))
}
fn zelle(s: &str) -> String {
    let s = s.replace(['\n', '\r', '\t'], " ").replace('"', "\"\"");
    let schutz = if s.trim_start().starts_with(['=', '+', '-', '@']) {
        "'"
    } else {
        ""
    };
    format!("\"{schutz}{s}\"")
}
pub fn csv(m: &Projekt, stand: &str) -> String {
    let mut out=String::from("\u{feff}Stand;Projekt;Gruppe;Revision Gruppe;Position;Revision Teil;Art;Material oder Typ;Anzahl;L mm;B mm;H mm;D mm;Start XYZ mm;Richtung XYZ;Rotation XYZ Grad;Faser lokal;PLAN oder Quelle;Teile\r\n");
    let befunde = m.werkzeugpruefung();
    for g in &m.gruppen {
        let kopf = format!(
            "{};{};{};{}",
            zelle(stand),
            zelle(&m.name),
            zelle(&g.id),
            zelle(&g.revision)
        );
        for t in &g.teile {
            for f in befunde
                .iter()
                .filter(|f| f.gruppe == g.id && f.teil == t.id)
            {
                out += &format!(
                    "{kopf};{};{};Werkzeugprüfung;{};0;;;;;;;;;{};{}\r\n",
                    zelle(&f.vorgang),
                    zelle(&t.revision),
                    zelle(&f.text()),
                    zelle(&serde_json::to_string(&f).unwrap()),
                    zelle(&t.id)
                );
            }
            if let Some(text) = t.wand_bericht() {
                out += &format!(
                    "{kopf};{};{};Wandzuschnitt;{};0;;;;;;;;;{};{}\r\n",
                    zelle(&t.id),
                    zelle(&t.revision),
                    zelle(&text),
                    zelle(t.plan_id.as_deref().unwrap_or_default()),
                    zelle(&t.id)
                );
            }
            if m.menge_offen(t) {
                out += &format!(
                    "{kopf};{};{};Menge offen;PLAN-Bezug prüfen;;;;;;;;;;{};{}\r\n",
                    zelle(&t.id),
                    zelle(&t.revision),
                    zelle(t.plan_id.as_deref().unwrap_or_default()),
                    zelle(&t.id)
                );
                continue;
            }
            let [l, b, h] = t.mass;
            out += &format!(
                "{kopf};{};{};Teil;{};1;{l};{b};{h};;{:?};;{:?};{};{};\r\n",
                zelle(&t.id),
                zelle(&t.revision),
                zelle(&t.material),
                t.einbau(),
                t.drehung,
                if t.holz {
                    format!("{:?}", t.faser)
                } else {
                    String::new()
                },
                zelle(t.plan_id.as_deref().unwrap_or("TIMBER"))
            );
            let form=serde_json::to_string(&json!({"formbeleg":t.formbeleg,"aufspannungen":t.aufspannungen,"kontur":t.form,"plan_m":t.planraum,"versatz_mm":t.ursprung,"ersatzZ_mm":t.ersatz_z})).unwrap();
            out += &format!(
                "{kopf};{};{};Profil und Zuschnitt;{};1;;;;;;;;;;{};{}\r\n",
                zelle(&t.id),
                zelle(&t.revision),
                zelle(&form),
                zelle("TIMBER"),
                zelle(&t.id)
            );
            for r in &t.form.abtrag {
                let [l, b, h] = r.mass;
                out += &format!(
                    "{kopf};{};{};{};;1;{l};{b};{h};;{:?};;;;TIMBER;{}\r\n",
                    zelle(&r.id),
                    zelle(&t.revision),
                    if r.schlitz { "Schlitz" } else { "Ausklinkung" },
                    r.start,
                    zelle(&t.id)
                );
            }
            for b in &t.bohrungen {
                let art = if b.sack {
                    "Sackbohrung lokal"
                } else {
                    "Bohrung lokal"
                };
                let a = &b.achse;
                out += &format!(
                    "{kopf};{};{};{art};;1;{};;;{};{:?};{:?};;;{};{}\r\n",
                    zelle(&b.id),
                    zelle(&t.revision),
                    a.laenge,
                    a.durchmesser,
                    a.start,
                    a.richtung,
                    zelle(&b.quelle),
                    zelle(&t.id)
                );
            }
        }
        for s in &g.stifte {
            let a = &s.achse;
            out += &format!(
                "{kopf};{};{};Stift;{};1;{};;;{};{:?};{:?};;;;{}\r\n",
                zelle(&s.id),
                zelle(&s.revision),
                zelle(&s.typ),
                a.laenge,
                a.durchmesser,
                a.start,
                a.richtung,
                zelle(&s.teile.join(", "))
            );
        }
    }
    out
}
pub fn pruefpaket(w: &Werk, p: &Plan) -> Result<Vec<u8>, String> {
    p.aktuell()?;
    let m = &w.projekt;
    if !m.begrenzt()
        || !m.sperren(p).is_empty()
        || m.nachweis.trim().is_empty()
        || m.pruefer.trim().is_empty()
    {
        return Err("Offene Punkte, Prüfperson und Fachnachweise klären.".into());
    }

    let mut zuschnitte = vec![];
    for g in &m.gruppen {
        for t in &g.teile {
            if let Some(text) = t.wand_bericht() {
                zuschnitte.push(json!({"group":g.id,"part":t.id,"revision":t.revision,"source":t.plan_id,"corners":t.profil().into_iter().map(|q|t.stirn(q)).collect::<Vec<_>>(),"installed":t.einbau(),"angles":t.drehung,"cuts":t.form.abtrag,"description":text}));
            }
        }
    }
    let status = format!("Werkstatt · nur mit gültiger Signatur · {}", hash(m));
    let v = json!({"purpose":"KIONOV.timber/workshop/1","source":p.bezug,"unit":"mm","project":m,"toolChecks":m.werkzeugpruefung(),"findings":m.funde(),"wallCuts":zuschnitte,"partsCsv":csv(m,&status),"digest":hash(m)});
    serde_json::to_vec_pretty(&v).map_err(|e| e.to_string())
}
fn schluessel(p: &Plan) -> PathBuf {
    let root = if cfg!(windows) {
        "C:/Program Files/KIONOV/timber/freigaben"
    } else {
        "/etc/kionov/timber/freigaben"
    };
    Path::new(root).join(format!("{}.pem", hash(&p.bezug.projekt_id)))
}
pub fn key(p: &Plan) -> String {
    schluessel(p).display().to_string()
}
// Ein bereits ausgegebener Revisionsname darf lokal keine andere Geometrie erhalten.
fn registrieren(db: &rusqlite::Connection, p: &Plan, m: &Projekt) -> Result<(), String> {
    db.execute_batch(
        "CREATE TABLE IF NOT EXISTS versionen (kennung TEXT PRIMARY KEY, digest TEXT NOT NULL)",
    )
    .map_err(|e| e.to_string())?;
    for g in &m.gruppen {
        let binden = |typ: &str, id: &str, rev: &str, digest: String| -> Result<(), String> {
            let k = hash(&(&p.bezug.projekt_id, &g.id, typ, id, rev));
            db.execute(
                "INSERT OR IGNORE INTO versionen VALUES (?1,?2)",
                [&k, &digest],
            )
            .map_err(|e| e.to_string())?;
            let alt: String = db
                .query_row("SELECT digest FROM versionen WHERE kennung=?1", [k], |r| {
                    r.get(0)
                })
                .map_err(|e| e.to_string())?;
            if alt != digest {
                return Err(format!(
                    "{typ} {id} · {rev} bereits anders ausgegeben. Neue Revision vergeben."
                ));
            }
            Ok(())
        };
        for t in &g.teile {
            binden("Teil", &t.id, &t.revision, hash(t))?;
        }
        for s in &g.stifte {
            binden("Stift", &s.id, &s.revision, hash(s))?;
        }
        binden("Gruppe", &g.id, &g.revision, hash(g))?;
    }
    Ok(())
}
pub fn freigabe(w: &Werk, p: &Plan, sig: &Path, ziel: &Path) -> Result<String, String> {
    let bytes = pruefpaket(w, p)?;
    let key = schluessel(p);
    let s = signatur(&key, sig, &bytes)?;
    if pruefpaket(w, p)? != bytes {
        return Err("Stand gewechselt.".into());
    }
    if daten(sig)? != s {
        return Err("Signatur geändert.".into());
    }
    let root = planauftrag::register()?
        .parent()
        .ok_or("Verzeichnis fehlt")?
        .with_file_name("timber");
    fs::create_dir_all(&root).map_err(|e| e.to_string())?;
    let mut db =
        rusqlite::Connection::open(root.join("werkstatt.sqlite")).map_err(|e| e.to_string())?;
    let tx = db.transaction().map_err(|e| e.to_string())?;
    registrieren(&tx, p, &w.projekt)?;
    let id = hash(&w.projekt);
    let packet = json!({"status":"Werkstattfreigabe","signedUtf8":std::str::from_utf8(&bytes).unwrap(),"signatureHex":s.iter().map(|x|format!("{x:02x}")).collect::<String>(),"digest":id});
    let packet_bytes = serde_json::to_vec_pretty(&packet).unwrap();
    tx.execute_batch(
        "CREATE TABLE IF NOT EXISTS pakete (id TEXT PRIMARY KEY, paket BLOB NOT NULL)",
    )
    .map_err(|e| e.to_string())?;
    tx.execute(
        "INSERT OR IGNORE INTO pakete VALUES (?1,?2)",
        rusqlite::params![hash(&packet), &packet_bytes],
    )
    .map_err(|e| e.to_string())?;
    if ziel
        .extension()
        .is_some_and(|x| x.eq_ignore_ascii_case("csv"))
    {
        let signed: Value = serde_json::from_slice(&bytes).map_err(|e| e.to_string())?;
        let liste = signed["partsCsv"]
            .as_str()
            .ok_or("Signierte Stückliste fehlt.")?;
        schreiben(ziel, "csv", liste.as_bytes())?;
    } else {
        schreiben(ziel, "json", &packet_bytes)?;
    }
    tx.commit()
        .map_err(|e| format!("Datei geschrieben, Registereintrag fehlgeschlagen. {e}"))?;
    Ok(id)
}
fn signatur(key: &Path, sig: &Path, bytes: &[u8]) -> Result<Vec<u8>, String> {
    if !key.is_file() {
        return Err(format!(
            "Kein autorisierter Projektschlüssel unter {}",
            key.display()
        ));
    }
    let s = daten(sig)?;
    if s.len() > 16384 || s.is_empty() {
        return Err("Signatur ungültig.".into());
    }
    let openssl = if cfg!(windows) {
        "C:/Program Files/Git/usr/bin/openssl.exe"
    } else {
        "/usr/bin/openssl"
    };
    let mut cmd = Command::new(openssl);
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        cmd.creation_flags(0x08000000);
    }
    let mut child = cmd
        .args(["dgst", "-sha256", "-verify"])
        .arg(&key)
        .arg("-signature")
        .arg(sig)
        .stdin(Stdio::piped())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .spawn()
        .map_err(|e| e.to_string())?;
    let result = child.stdin.take().unwrap().write_all(&bytes);
    if !child.wait().map_err(|e| e.to_string())?.success() || result.is_err() || daten(sig)? != s {
        return Err("Signatur fehlt, ist ungültig oder der Stand hat gewechselt.".into());
    }
    Ok(s)
}
#[cfg(test)]
mod tests {
    use super::*;
    use crate::entwurf;
    fn pruefe_testvektor(path: &Path) {
        if !Path::new(if cfg!(windows) {
            "C:/Program Files/Git/usr/bin/openssl.exe"
        } else {
            "/usr/bin/openssl"
        })
        .is_file()
        {
            return;
        }
        let key = path.with_extension("pem");
        let sig = path.with_extension("sig");
        schreiben(&key,"pem",b"-----BEGIN PUBLIC KEY-----\nMFkwEwYHKoZIzj0CAQYIKoZIzj0DAQcDQgAEXKLNj278Y4kgxzphpjhc9EnldUgP\nS7xiWLgOD/rn+hJ7OXi6onmkXlP5+p/jiR9II9eCvW0GL4iNpiD+aO987g==\n-----END PUBLIC KEY-----\n").unwrap();
        schreiben(
            &sig,
            "sig",
            &[
                48, 68, 2, 32, 2, 214, 22, 128, 234, 224, 221, 128, 124, 59, 193, 12, 70, 240, 108,
                83, 58, 16, 162, 66, 139, 149, 37, 17, 197, 106, 110, 228, 255, 2, 32, 228, 2, 32,
                75, 91, 91, 36, 185, 15, 211, 173, 37, 168, 59, 106, 222, 61, 57, 51, 110, 129,
                208, 205, 179, 38, 107, 139, 166, 2, 30, 77, 133, 105, 96, 23,
            ],
        )
        .unwrap();
        assert!(signatur(&key, &sig, b"KIONOV.timber Test").is_ok());
        assert!(signatur(&key, &sig, b"KIONOV.timber neu").is_err());
        fs::remove_file(key).unwrap();
        fs::remove_file(sig).unwrap();
    }
    #[test]
    fn werkprojekt_mit_gedrehtem_teil() {
        let p = Plan::neu();
        let mut d = entwurf::Stand::neu(&p);
        let w = &mut d.werk;
        let a = Achse {
            start: [10., 10., 0.],
            richtung: [0., 0., 1.],
            laenge: 25.,
            durchmesser: 8.,
        };
        let s = Stift {
            id: "A".into(),
            typ: "Stahl".into(),
            revision: "1".into(),
            achse: a.clone(),
            teile: vec!["R".into(), "L".into()],
        };
        let werkzeug = crate::werkzeug::Werkzeug {
            schritt: crate::werkzeug::maschine::schritt(1),
            kennung: "D8".into(),
            durchmesser: 8.,
            ausladung: 28.,
            halter_d: 16.,
            halter_l: 30.,
            anfahrt: 10.,
            abstand: 1.,
            zugang: "Start".into(),
            vor_montage: Some(true),
        };
        let teil = Teil {
            aufspannungen: vec![crate::werkzeug::maschine::muster()],
            id: "R".into(),
            revision: "2".into(),
            material: "Holz".into(),
            holz: true,
            faser: [1., 0., 0.],
            mass: [30., 30., 20.],
            lage_bestaetigt: true,
            bohrbild_vollstaendig: true,
            bohrungen: vec![Bohrung {
                werkzeug: Some(werkzeug.clone()),
                sack: false,
                id: "1".into(),
                quelle: "Messung".into(),
                achse: Achse {
                    laenge: 20.,
                    ..a.clone()
                },
            }],
            ..Default::default()
        };
        let mut l = Teil {
            id: "L".into(),
            ursprung: [30., 0., 20.],
            drehung: [0., 0., 90.],
            mass: [30., 30., 5.],
            bohrungen: vec![],
            ..teil.clone()
        };
        l.aufspannungen[0].park = [10., 20., 40.];
        l.aufspannungen[0].zustellung = [0., 0., -1.];
        l.aufspannungen[0].zonen[0].min = [-10., 10., 1.];
        l.aufspannungen[0].zonen[0].mass = [10., 10., 3.];
        let (_, _, b) = l.schnitt(&a).unwrap();
        assert!(norm(sub(b.start, [10., 20., 0.])) < 1e-8);
        l.bohrungen.push(Bohrung {
            werkzeug: Some(werkzeug),
            sack: false,
            id: "G".into(),
            quelle: "Test".into(),
            achse: Achse {
                start: b.ende(),
                richtung: [0., 0., -1.],
                ..b
            },
        });
        let g = Gruppe {
            id: "K".into(),
            revision: "b".into(),
            teile: vec![teil, l],
            stifte: vec![s],
            toleranz: Some(0.5),
        };
        w.projekt = Projekt {
            name: "<Test>".into(),
            gruppen: vec![g],
            pruefer: "Testperson".into(),
            nachweis: "Test".into(),
        };
        assert!(
            w.projekt.sperren(&p).is_empty(),
            "{:?}",
            w.projekt.sperren(&p)
        );
        let mut versuch = w.clone();
        let s = &mut versuch.projekt.gruppen[0].teile[0].aufspannungen[0];
        s.nullpunkt = [100., 30., 50.];
        s.drehung = [0., 0., 90.];
        s.park = [90., 0., 30.];
        s.zonen[0].min = [80., 20., 55.];
        assert!(
            versuch.projekt.sperren(&p).is_empty(),
            "{:?}",
            versuch.projekt.sperren(&p)
        );
        let s = &mut versuch.projekt.gruppen[0].teile[0].aufspannungen[0];
        s.zonen.push(crate::werkzeug::maschine::Zone {
            id: "Pratze".into(),
            min: [88., 19., 8.],
            mass: [4., 2., 8.],
        });
        let f = &versuch.projekt.werkzeugpruefung()[0];
        assert!(
            f.maschine
                .stellen
                .iter()
                .any(|x| x.grund.contains("Werkzeug an Spannzone Pratze")
                    && (x.maschine[1] - 14.).abs() < 0.001),
            "{f:?}"
        );
        assert!(pruefpaket(&versuch, &p).is_err());
        let s = &mut versuch.projekt.gruppen[0].teile[0].aufspannungen[0];
        s.zonen.pop();
        s.max[2] = 69.;
        assert!(versuch.projekt.werkzeugpruefung()[0]
            .maschine
            .stellen
            .iter()
            .any(|x| (x.maschine[2] - 70.).abs() < 1e-6));
        assert!(pruefpaket(&versuch, &p).is_err());
        versuch.projekt.gruppen[0].teile[0].aufspannungen[0].max[2] = 70.;
        assert!(pruefpaket(&versuch, &p).is_ok());
        let packet = pruefpaket(w, &p).unwrap();
        let mut probe = w.clone();
        probe.projekt.gruppen[0].teile[0].bohrungen[0].werkzeug = None;
        assert!(pruefpaket(&probe, &p).is_err());
        assert!(csv(&probe.projekt, "Entwurf").contains("Werkzeugdaten fehlen"));
        let db = rusqlite::Connection::open_in_memory().unwrap();
        registrieren(&db, &p, &w.projekt).unwrap();
        assert!(crate::bericht::bericht(w, &p).contains("&lt;Test&gt;"));
        assert!(csv(&w.projekt, "Entwurf").contains("Bohrung lokal"));
        let path = std::env::temp_dir().join(format!("{}.json", p.bezug.projekt_id));
        pruefe_testvektor(&path);
        let ctx = eframe::egui::Context::default();
        crate::design::style(&ctx);
        let mut editor = crate::werk_ui::Editor::default();
        let _ = ctx.run(Default::default(), |c| {
            eframe::egui::CentralPanel::default().show(c, |ui| editor.ui(ui, w, &p, None));
        });
        assert_eq!(pruefpaket(w, &p).unwrap(), packet);
        w.verlauf.push(w.projekt.clone());
        w.projekt.gruppen[0].teile[1].bohrungen[0].achse.richtung = [1., 0., 0.];
        assert_eq!(w.projekt.funde()[1].status, "Achse falsch");
        assert!(pruefpaket(w, &p).is_err());
        assert!(registrieren(&db, &p, &w.projekt).is_err());
        entwurf::speichern(&path, &p, &d).unwrap();
        let p2 = entwurf::eigen(&path).unwrap().unwrap();
        assert_eq!(entwurf::lesen(&path, &p2).unwrap(), d);
        fs::remove_file(path).unwrap();
    }
}
