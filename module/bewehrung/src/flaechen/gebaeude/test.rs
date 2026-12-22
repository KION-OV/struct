use super::*;
use std::fs;
#[test]
#[ignore = "Benötigt die STRUCT-Berichte zum PLAN-Referenzhaus"]
fn uebergabe_haus() {
    let root = std::env::var_os("REBAR_HAUS").unwrap();
    let ordner = std::env::var("REBAR_HAUS_ZIEL").ok();
    for land in ["DE", "AT"] {
        let dir = Path::new(&root).join(land);
        let p = Plan::oeffnen(&dir.join("Haus.kplan"), &AtomicBool::new(false)).unwrap();
        let data = fs::read(dir.join("Bericht.json")).unwrap();
        let mut r = import::lesen(&data, &p).unwrap();
        assert_eq!(r.felder.len(), 25, "{:?}", r.offen);
        assert!(r.offen.is_empty());
        let f = &mut r.felder;
        let mut gruppen = 0;
        for i in 0..f.len() {
            if !leer(&f[i]) {
                continue;
            }
            let x = &mut f[i];
            x.eingabe = ec2::pruefeingabe(land, x.eingabe.wand);
            if !x.eingabe.wand {
                x.eingabe.stab_mm = [16.; 4];
                x.eingabe.teilung_mm = [100.; 4];
            }
            x.eingabe.wand_teststand(x.dicke_mm);
            x.dichte = 7850.;
            x.stahl = "B500B · Testannahme".into();
            x.betrachter = "Synthetische Eingabe zum Softwarevergleich".into();
            x.bestaetigt = x.stand();
            let ids = f
                .iter()
                .filter(|v| leer(v) && gleich(&f[i], v))
                .map(|v| v.id.clone())
                .collect::<BTreeSet<_>>();
            if !ids.is_empty() {
                kopieren(f, i, &ids, false).unwrap();
                assert!(kopieren(f, i, &ids, false).is_err());
                bestaetigen(&p, f, &ids).unwrap();
            }
            gruppen += 1;
        }
        let mut alle = vec![];
        let mut probleme = vec![];
        for x in f.iter() {
            assert_eq!(x.stand(), x.bestaetigt);
            match x.rechnen() {
                Ok(q) => alle.push(q),
                Err(e) => probleme.push(format!("{} · {e}", titel(x, &p))),
            }
        }
        assert!(probleme.is_empty(), "{probleme:?}");
        eprintln!("{land} · {gruppen} Gruppen · {} Flächen · {} Kombinationselemente · {} Stäbe · {:.2} kg · {} Überschreitungen · {} offen",f.len(),f.iter().map(|x|x.lasten.len()).sum::<usize>(),alle.iter().map(Ergebnis::anzahl).sum::<usize>(),alle.iter().map(Ergebnis::kg).sum::<f64>(),alle.iter().map(Ergebnis::fehlerzahl).sum::<usize>(),alle.iter().map(|q|q.offen.len()).sum::<usize>());
        assert_eq!(gruppen, 4);
        let mut gruende = BTreeMap::new();
        for (f, e) in f.iter().zip(&alle) {
            for h in &e.nachweis.fehler {
                *gruende.entry((f.eingabe.wand, h.clone())).or_insert(0usize) += 1;
            }
        }
        eprintln!("{gruende:?}");
        let mut falsch = f
            .iter()
            .find(|f| !f.eingabe.wand && f.ringe_mm.len() > 1)
            .unwrap()
            .clone();
        let bezug = falsch.herkunft.as_ref().unwrap().quelle.clone();
        falsch.ringe_mm[1][0][0] += 10.;
        assert!(planplatte(&p, &falsch, &bezug).is_err());
        if let Some(ref sub) = ordner {
            assert!(sub.chars().all(|c| c.is_ascii_alphanumeric() || c == '-'));
            let ziel = dir.join(sub);
            assert!(!ziel.exists() && ziel.is_absolute());
            fs::create_dir(&ziel).unwrap();
            let datei = ziel.join("Bewehrung.json");
            let stand = crate::entwurf::Stand {
                flaechen: r.felder,
                ..Default::default()
            };
            crate::entwurf::speichern(&datei, &p, &stand).unwrap();
            let ab = crate::entwurf::lesen(&datei, &p).unwrap();
            assert_eq!(ab, stand);
            let aus = ab.flaechen.iter().zip(&alle).collect::<Vec<_>>();
            for ext in ["html", "json", "csv", "dxf"] {
                let z = ziel.join(format!("Flaechenplan.{ext}"));
                ausgabe::speichern(&z, &p, &aus).unwrap();
                eprintln!("{ext} · {} Bytes", fs::metadata(z).unwrap().len());
            }
        }
    }
}
