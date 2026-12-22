use super::*;
use crate::{
    bilanz::Rolle,
    entwurf::Stand,
    plan::Bezug,
    system::{Körper, Lager, Last},
};
use std::path::PathBuf;
mod grenoble;
mod nist;
mod spear;
pub(super) fn plan(id: &str) -> Plan {
    let id = format!("struct-local-referenz-{id}");
    Plan::lokaler_stand(Bezug {
        digest: hash(&id),
        projekt_id: id,
        revision: "Lokale Rekonstruktion 1".into(),
        beispiel: false,
    })
}
fn speichern(name: &str, p: &Plan, s: &Stand) {
    if let Some(dir) = std::env::var_os("STRUCT_VERGLEICHE") {
        let path = PathBuf::from(dir).join(format!("{name}.json"));
        assert!(!path.exists());
        crate::entwurf::speichern(&path, p, s).unwrap();
        let q = crate::entwurf::lokal(&path).unwrap();
        let stand = crate::entwurf::lesen(&path, &q).unwrap();
        assert_eq!(&stand, s);
    }
}
pub(crate) fn balken() -> (Plan, Stand) {
    let p = plan("kraftsprung");
    let mut stand = Stand::neu(&p);
    let s = &mut stand.system;
    s.name = "Kontrolle am Kragarm".into();
    s.teilung = 1;
    s.revision = "V1".into();
    s.pruefer = "Lokale Rechenprobe".into();
    s.annahmen = "Einzelfall am Stab. Keine Freigabe.".into();
    s.teile.push(Körper {
        id: "B".into(),
        geschoss: "EG".into(),
        rolle: Rolle::Tragend,
        punkte: Some([[0.; 3], [4., 0., 0.]]),
        versatz: Some([0.; 3]),
        gelenke: Some([false; 2]),
        b: 0.20,
        h: 0.4,
        e_gpa: 30.,
        material: "Prüfmaterial".into(),
        nu: Some(0.20),
        ..Default::default()
    });
    s.lager.push(Lager {
        ort: [0.; 3],
        fix: [true; 6],
        ..Default::default()
    });
    s.lasten.push(Last {
        fall: "P".into(),
        id: "B".into(),
        punkt: Some([2., 0., 0.]),
        v: [0., 0., -8.],
        ..Default::default()
    });
    s.bestaetigt = s.stand(&p);
    let b = Bindung::neu(s, &p, None, &s.bestaetigt).unwrap();
    let mut q = Serie::neu(&b);
    q.art = Art::Handrechnung;
    q.name = "Kragarm".into();
    q.urheber = "Vergleich".into();
    q.dokument = "Synthetische Kontrollaufgabe".into();
    q.verfahren = "Freischnitt links und rechts von P".into();
    q.abgrenzung = "Lineare Statik des Kragarms".into();
    q.grundlage = "Numerische Gleichheit".into();
    let gr = Some(Ziel {
        absolut: 1e-7,
        prozent: 0.,
    });
    for (seite, wert) in [(Seite::Links, -8.), (Seite::Rechts, 0.)] {
        q.punkte.push(Punktwert {
            zeichen: format!("{seite:?}"),
            fall: "P".into(),
            ort: Ort::Stab,
            name: "B".into(),
            komponente: "Vz".into(),
            einheit: "kN".into(),
            seite: Some(seite),
            station_m: Some(2.),
            achsen: Some(crate::stabschnitt::achsen([4., 0., 0.])),
            wert: Some(wert),
            ziel: gr,
            ..Default::default()
        });
    }
    q.punkte.push(Punktwert {
        zeichen: "M am Fuß".into(),
        fall: "P".into(),
        ort: Ort::Auflager,
        punkt_m: Some([0.; 3]),
        komponente: "My".into(),
        einheit: "kNm".into(),
        wert: Some(-16.),
        ziel: gr,
        ..Default::default()
    });
    q.punkte.push(Punktwert {
        zeichen: "Weg".into(),
        fall: "P".into(),
        ort: Ort::Weg,
        name: "B".into(),
        punkt_m: Some([3., 0., 0.]),
        komponente: "uz".into(),
        einheit: "mm".into(),
        wert: Some(-8. * 4. * 7. / (6. * 32000.) * 1000.),
        ziel: gr,
        ..Default::default()
    });
    q.zuordnung = q.schluessel();
    stand.referenzen.push(q);
    (p, stand)
}
#[test]
fn kraftsprung_und_fremdwert() {
    let (p, mut s) = balken();
    let d = crate::arbeit::erneut(&p, &s).unwrap();
    let a = &d["referenceComparison"]["series"][0]["comparison"];
    assert_eq!(a["reviewedMapping"], true, "{a}");
    assert_eq!(a["exceeded"], 0, "{a}");
    assert_eq!(a["compared"], 4);
    let q = &mut s.referenzen[0];
    let b = datei::tabelle(q)
        .unwrap()
        .replace(";;;\r\n", ";0,2;0;1\r\n");
    assert_eq!(datei::ergaenzen(q, &b).unwrap().punkte[2].wert, Some(0.2));
    assert!(datei::ergaenzen(q, &b.replace("Vz;", "Vy;")).is_err());
    q.punkte[1].wert = Some(-8.);
    q.punkte[0].achsen.as_mut().unwrap()[2][2] *= -1.;
    let d = crate::arbeit::erneut(&p, &s).unwrap();
    let a = &d["referenceComparison"]["series"][0]["comparison"];
    assert_eq!(a["reviewedMapping"], false);
    assert_eq!(a["exceeded"], 1);
    assert!(a["rows"][0]["within"].is_null());
    s.system.revision = "V2".into();
    s.system.bestaetigt = s.system.stand(&p);
    let d = crate::arbeit::erneut(&p, &s).unwrap();
    assert_eq!(
        d["referenceComparison"]["series"][0]["comparison"]["compared"],
        0
    );
}
