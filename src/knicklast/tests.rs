use super::*;
use crate::{
    bilanz::Rolle,
    entwurf::{self, Stand},
    fem,
    norm::{Aktion, Ansatz, Art},
    plan::Plan,
    system::{Körper, Lager, Last},
};
use std::{collections::BTreeMap, f64::consts::PI};

const E: f64 = 210e6;
const L: f64 = 4.;
const P: f64 = 2000.;
const B: f64 = 0.2;
const I: f64 = B * B * B * B / 12.;
fn nah(ist: f64, soll: f64, rel: f64) {
    assert!(
        (ist - soll).abs() <= soll.abs() * rel,
        "{ist:.12} statt {soll:.12} · relativ {rel}"
    );
}
fn grund() -> Netz {
    let mut m = Netz::default();
    m.faelle = vec!["Druck".into(), "Zug".into(), "Null".into()];
    m.material.insert("S".into(), [E, 0.3]);
    m
}
fn lager(m: &mut Netz, i: usize, fix: [bool; 6]) {
    m.lager.insert(i);
    m.fix.insert(i, fix);
}
fn pruefen(m: &Netz, l: &Lauf, i: usize, innen: usize) -> Ergebnis {
    let e = Eingabe {
        fall: m.faelle[i].clone(),
        innen,
        ..Eingabe::default()
    };
    rechnen(
        &e,
        m,
        e.index(m, l).unwrap(),
        &l.faelle[i],
        l.anzahl,
        &AtomicBool::new(false),
    )
    .unwrap()
}
fn erster(r: &Ergebnis) -> f64 {
    r.vorwaerts.faktor.unwrap_or_else(|| {
        panic!(
            "{} · {} Formen · {} Iterationen",
            r.vorwaerts.hinweis,
            r.positiv.len(),
            r.anwendungen
        )
    })
}

#[test]
fn euler_gelenke_einspannung_lastumkehr_und_mechanismus() {
    let mut m = grund();
    let a = m.knoten([0.; 3]);
    let b = m.knoten([L, 0., 0.]);
    m.staebe.push((a, b, B, B, "S".into()));
    m.frei.insert(0, [true, true]);
    lager(&mut m, a, [true; 6]);
    lager(&mut m, b, [false, true, true, true, true, true]);
    m.lasten = vec![(b, 0, -P, 0), (b, 0, P, 1)];
    let l = fem::rechnen(&m, false).unwrap();
    let mass = E * I / (P * L * L);
    let roh = pruefen(&m, &l, 0, 0);
    nah(erster(&roh), 12. * mass, 1e-10);
    let r = pruefen(&m, &l, 0, 6);
    nah(erster(&r), PI * PI * mass, 1e-9);
    nah(r.positiv[1].faktor, PI * PI * mass, 1e-9);
    assert!(r.positiv[0].rest < 1e-9 && r.negativ.is_empty());
    assert!(r.positiv[0].u.iter().all(|u| norm(*u) < 1e-8));
    nah(
        norm(geometrie::stabweg(&m, &r.positiv[0], 0, 0.5)),
        1.,
        1e-9,
    );
    // Beide Knotenwege sind null. Der innere Stabweg muss im Raum
    // trotzdem zehn Prozent der Modelldiagonale erreichen.
    let formen = crate::raum::Satz::Knick {
        key: "Euler",
        fall: "Druck",
        aktiv: 0,
        positiv: &r.positiv,
        negativ: &r.negativ,
    };
    nah(crate::raum::eulerausschlag(&m, &l, formen), 0.1 * L, 1e-8);
    let zug = pruefen(&m, &l, 1, 6);
    assert!(zug.vorwaerts.faktor.is_none());
    nah(zug.rueckwaerts.faktor.unwrap(), -PI * PI * mass, 1e-9);
    let null = pruefen(&m, &l, 2, 4);
    assert!(null.positiv.is_empty() && null.negativ.is_empty());
    let fehl = Eingabe {
        fall: "Druck".into(),
        ..Eingabe::default()
    };
    assert!(rechnen(
        &fehl,
        &m,
        0,
        &l.faelle[1],
        l.anzahl,
        &AtomicBool::new(false)
    )
    .is_err());
    assert!(rechnen(&fehl, &m, 0, &l.faelle[0], l.anzahl, &AtomicBool::new(true)).is_err());
    // Richtungswechsel innerhalb eines einzelnen Elements. Das Nulldurchgangs-
    // Lastbild ist antisymmetrisch und hat paarweise gleiche Eigenwertbeträge.
    let mut gemischt = m.clone();
    gemischt.lasten = vec![(b, 0, P, 0)];
    gemischt
        .linien
        .insert("S".into(), vec![[-2. * P / L, 0., 0.], [0.; 3], [0.; 3]]);
    let lauf = fem::rechnen(&gemischt, false).unwrap();
    let wechsel = pruefen(&gemischt, &lauf, 0, 4);
    nah(wechsel.bezugszustand.stab_n_kn[0][0], -P, 1e-10);
    nah(wechsel.bezugszustand.stab_n_kn[0][1], P, 1e-10);
    nah(
        erster(&wechsel),
        -wechsel.rueckwaerts.faktor.unwrap(),
        1e-10,
    );
    m.frei.clear();
    let fest = fem::rechnen(&m, false).unwrap();
    nah(erster(&pruefen(&m, &fest, 0, 6)), 4. * PI * PI * mass, 1e-5);
    m.fix.get_mut(&a).unwrap()[3] = false;
    m.fix.get_mut(&b).unwrap()[3] = false;
    let fehler = fem::rechnen(&m, false).err().unwrap();
    assert!(fehler.contains("instabil"));
}

fn wurzel(mut a: f64, mut b: f64, f: impl Fn(f64) -> f64) -> f64 {
    assert!(f(a) > 0. && f(b) < 0.);
    for _ in 0..70 {
        let c = (a + b) * 0.5;
        if f(c) > 0. {
            a = c;
        } else {
            b = c;
        }
    }
    (a + b) * 0.5
}

#[test]
fn verschieblicher_zweistuetzenrahmen_und_starrer_ausleger() {
    // Gleiche Kopfauslenkung und Kopfdrehung. Die Riegelbiegung und die
    // gegensinnige Längenänderung der Stützen wirken als Federn in Reihe.
    let mut m = grund();
    let d = 3.;
    let mut oben = vec![];
    for y in [0., d] {
        let mut a = m.knoten([0., y, 0.]);
        lager(&mut m, a, [true; 6]);
        for i in 1..=10 {
            let b = m.knoten([L * i as f64 / 10., y, 0.]);
            lager(&mut m, b, [false, false, true, true, true, false]);
            m.staebe.push((a, b, B, B, "S".into()));
            a = b;
        }
        m.lasten.push((a, 0, -P, 0));
        oben.push(a);
    }
    m.staebe.push((oben[0], oben[1], B, B, "S".into()));
    let l = fem::rechnen(&m, false).unwrap();
    let r = pruefen(&m, &l, 0, 2);
    let k = 6. * E * I / d;
    let rho = k / (1. + 4. * k * L / (E * B * B * d * d)) * L / (E * I);
    let u = wurzel(PI * 0.5, PI, |x| x * x.cos() + rho * x.sin());
    nah(erster(&r), u * u * E * I / (L * L * P), 1e-6);
    assert!(r.dimension > 104 && r.positiv.len() == 3 && r.anwendungen > 0);
    nah(r.positiv[0].u[oben[0]][1], r.positiv[0].u[oben[1]][1], 1e-6);
    let mut m = grund();
    let a = m.knoten([0.; 3]);
    let b = m.knoten([L, 0., 0.]);
    let c = m.knoten([L + 1., 0., 0.]);
    lager(&mut m, a, [true; 6]);
    m.staebe.push((a, b, B, B, "S".into()));
    m.arme.push(fem::Arm {
        id: "R".into(),
        ziel: "S".into(),
        bezug: b,
        ende: c,
        vektor: [1., 0., 0.],
    });
    m.lasten.push((c, 0, -P, 0));
    let l = fem::rechnen(&m, false).unwrap();
    let r = pruefen(&m, &l, 0, 4);
    let u = wurzel(0., PI * 0.5, |x| x.cos() - x * x.sin() / L);
    nah(erster(&r), u * u * E * I / (P * L * L), 1e-8);
    assert!(r.positiv[0].arbeit[2] > 0.);
}

#[test]
fn einachsig_gedrueckte_quadratplatte() {
    let d = 0.04;
    let druck = 200.;
    let soll = 4. * PI * PI * E * d * d * d / (12. * (1. - 0.3 * 0.3) * L * L * druck);
    for dreieck in [false, true] {
        let mut vorher = f64::INFINITY;
        for k in [10, 18] {
            let mut m = grund();
            let h = L / k as f64;
            for i in 0..=k {
                for j in 0..=k {
                    let p = m.knoten([i as f64 * h, j as f64 * h, 0.]);
                    let rand = i == 0 || i == k || j == 0 || j == k;
                    if rand {
                        lager(&mut m, p, [i == 0, j == 0, true, false, false, false]);
                    }
                    if i == k {
                        m.lasten.push((
                            p,
                            0,
                            -druck * h * if j == 0 || j == k { 0.5 } else { 1. },
                            0,
                        ));
                    }
                    if i > 0 && j > 0 {
                        let [a, b, c, d0] = [p - k - 2, p - 1, p, p - k - 1];
                        if dreieck {
                            m.schalen.push((vec![a, b, c], d, "S".into()));
                            m.schalen.push((vec![a, c, d0], d, "S".into()));
                        } else {
                            m.schalen.push((vec![a, b, c, d0], d, "S".into()));
                        }
                    }
                }
            }
            m.rahmen
                .insert("S".into(), [[1., 0., 0.], [0., 1., 0.], [0., 0., 1.]]);
            let l = fem::rechnen(&m, false).unwrap();
            let r = pruefen(&m, &l, 0, 0);
            let a = erster(&r);
            let fehler = (a / soll - 1.).abs();
            println!("Platte · Dreieck {dreieck} · {k} · {a:.8} · Differenz {fehler:.6} · {} Matrixanwendungen",r.anwendungen);
            assert!(fehler < vorher);
            vorher = fehler;
            nah(r.positiv[0].arbeit[1], 1., 1e-7);
            for n in r.bezugszustand.membran_kn_m.iter().flatten() {
                nah(n[0], -druck, 1e-8);
            }
        }
        assert!(vorher < 0.06, "Feines Netz, relativer Fehler {vorher}");
    }
}

#[test]
fn projektstand_de_at_und_ausgabe() {
    for land in ["DE", "AT"] {
        let p = Plan::neu();
        let mut stand = Stand::neu(&p);
        let s = &mut stand.system;
        let de = land == "DE";
        let probe = "Synthetischer Vergleich mit der Eulerlast. Keine Projektgeltung.";
        let top = [0., 0., L];
        let id = "K-01";
        s.name = format!(
            "Knicklast · {} · {land} · Softwarevergleich",
            if de { "Gelenkstütze" } else { "Kragstütze" }
        );
        s.revision = "KL1".into();
        s.teilung = 4;
        s.teile.push(Körper {
            id: id.into(),
            rolle: Rolle::Tragend,
            punkte: Some([[0.; 3], top]),
            versatz: Some([0.; 3]),
            gelenke: Some([de; 2]),
            b: 0.15,
            h: 0.3,
            stahlprofil: Some(crate::stahlbau::Profil::ipe300()),
            material: "S355JR · Prüfwert".into(),
            e_gpa: 210.,
            nu: Some(0.3),
            ..Default::default()
        });
        s.lager.push(Lager {
            ort: [0.; 3],
            fix: [true; 6],
            ..Default::default()
        });
        if de {
            s.lager.push(Lager {
                ort: top,
                fix: [true, true, false, false, false, false],
                ..Default::default()
            });
        }
        let last = if de { 150. } else { 50. };
        s.lasten.push(Last {
            id: id.into(),
            fall: "G".into(),
            v: [0., 0., -last],
            punkt: Some(top),
            manuelles_gewicht: true,
            ..Default::default()
        });
        s.annahmen=format!("Ideale Stütze, {last} kN zentrischer Druck einschließlich am Kopf konzentriertem Eigengewicht. {probe}");
        s.norm = Some(Ansatz {
            country: land.into(),
            region: if de { "Bayern" } else { "Tirol" }.into(),
            basis: if de {
                "DIN EN 1990:2010-12 + DIN EN 1990/NA:2010-12 + A1:2024-05"
            } else {
                "ÖNORM EN 1990:2013-03-15 + ÖNORM B 1990-1:2013-01-01"
            }
            .into(),
            generation: 1,
            geltung: probe.into(),
            probe: true,
            aktionen: BTreeMap::from([(
                "G".into(),
                Aktion {
                    art: Art::G,
                    kategorie: "ständig".into(),
                    quelle: probe.into(),
                    gamma: [1., 1.35],
                    ..Default::default()
                },
            )]),
            ..Default::default()
        });
        s.pruefer = "Softwarevergleich".into();
        s.bestaetigt = s.stand(&p);
        let m = s.netz(&p).unwrap();
        let l = fem::rechnen(&m, false).unwrap();
        let fall = m
            .design
            .iter()
            .find(|f| f.kind == "ULS_STR" && f.factors["G"] > 1.)
            .unwrap();
        let e = Eingabe {
            fall: fall.case.clone(),
            norm: if de { Ausgabe::DE2022 } else { Ausgabe::AT2017 },
            ..Eingabe::default()
        };
        let a = ausgabe(&e, s, &s.bestaetigt, &m, &l);
        assert!(a.get("blocked").is_none(), "{:?}", a["blocked"]);
        let q = m.querschnitte[id];
        let soll = PI * PI * E * q[1].min(q[2])
            / ((if de { L } else { 2. * L }).powi(2) * last * fall.factors["G"]);
        nah(a["alphaCr"].as_f64().unwrap(), soll, 1e-7);
        assert_eq!(a["designApproved"], false);
        assert!(a["comparison"]["open"].is_string());
        assert!(e.bezugsdaten(s, &s.bestaetigt, &m).is_err());
        let mut projekt = s.clone();
        projekt.norm.as_mut().unwrap().probe = false;
        let mut v = e.clone();
        v.vergleich = true;
        v.geltung = probe.into();
        v.fundstelle = probe.into();
        v.netzpruefung = probe.into();
        let key = projekt.stand(&p);
        projekt.bestaetigt = key.clone();
        let mut netz = projekt.netz(&p).unwrap();
        let r = pruefen(&netz, &l, v.index(&netz, &l).unwrap(), v.innen);
        v.bestaetigung = v.stand(&key);
        assert!(v.einordnung(&projekt, &key, &netz, &r).is_ok());
        assert!(v.einordnung(&projekt, "geändert", &netz, &r).is_err());
        netz.design
            .iter_mut()
            .find(|x| x.case == v.fall)
            .unwrap()
            .factors
            .clear();
        assert!(v.einordnung(&projekt, &key, &netz, &r).is_err());
        stand.knicklast = Some(e);
        assert_eq!(
            stand,
            serde_json::from_slice(&serde_json::to_vec(&stand).unwrap()).unwrap()
        );
        if let Some(dir) = std::env::var_os("STRUCT_KNICKLAST_ORDNER") {
            let o = std::path::Path::new(&dir);
            let dst = o.join(format!("Knicklast-{land}.json"));
            assert!(o.is_absolute() && o.is_dir() && !dst.exists());
            entwurf::speichern(&dst, &p, &stand).unwrap();
            assert_eq!(entwurf::lesen(&dst, &p).unwrap(), stand);
        }
    }
}
