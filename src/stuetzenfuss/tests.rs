use super::*;
use crate::{
    bilanz::Rolle,
    entwurf::{self, Stand},
    fem,
    norm::{Aktion, Ansatz, Art},
    plan::Plan,
    stahlbau,
    system::{Lager, Last},
};

const ID: &str = "SF-01";
const INFO: &str = "Synthetische Rechenkontrolle. Keine Projektgeltung.";
fn nah(x: f64, y: f64) {
    assert!((x - y).abs() <= 1e-6 * (1. + y.abs()), "{x} statt {y}")
}

fn beispiel(de: bool) -> (Plan, Stand, Netz, Lauf) {
    let p = Plan::neu();
    let mut stand = Stand::neu(&p);
    let s = &mut stand.system;
    let (land, region) = if de {
        ("DE", "Bayern")
    } else {
        ("AT", "Tirol")
    };
    let oben = [0., 0., 3.];
    s.name = format!("HE 200 B auf Fußplatte · {land} · Softwarevergleich");
    s.revision = "SF1".into();
    s.teilung = 6;
    s.teile.push(Körper {
        id: ID.into(),
        rolle: Rolle::Tragend,
        punkte: Some(if de { [[0.; 3], oben] } else { [oben, [0.; 3]] }),
        versatz: Some([0.; 3]),
        gelenke: Some([false; 2]),
        b: 0.2,
        h: 0.2,
        stahlprofil: Some(stahlbau::Profil::heb200()),
        material: "S355JR · synthetisch".into(),
        e_gpa: 210.,
        nu: Some(0.3),
        ..Default::default()
    });
    s.lager.push(Lager {
        ort: [0.; 3],
        fix: [true; 6],
        ..Default::default()
    });
    let (n, q) = if de {
        (145., [3.8, -0.4, 0.])
    } else {
        (78., [-3.6, 1.5, 0.])
    };
    s.annahmen=format!("Stahlstütze 3 m, am unteren Knoten starr gelagert. G enthält Eigengewicht. Q ist eine synthetische horizontale Kopflast. {INFO}");
    for (fall, v) in [("G", [0., 0., -n]), ("Q", q)] {
        s.lasten.push(Last {
            id: ID.into(),
            fall: fall.into(),
            v,
            punkt: Some(oben),
            manuelles_gewicht: fall == "G",
            ..Default::default()
        });
    }
    s.norm = Some(Ansatz {
        country: land.into(),
        region: region.into(),
        generation: 1,
        probe: true,
        geltung: INFO.into(),
        basis: if de {
            "DIN EN 1990:2010-12 + DIN EN 1990/NA:2010-12 + A1:2024-05"
        } else {
            "ÖNORM EN 1990:2013-03-15 + ÖNORM B 1990-1:2013-01-01"
        }
        .into(),
        aktionen: BTreeMap::from([
            (
                "G".into(),
                Aktion {
                    art: Art::G,
                    kategorie: "ständig".into(),
                    quelle: INFO.into(),
                    gamma: [1., 1.35],
                    ..Default::default()
                },
            ),
            (
                "Q".into(),
                Aktion {
                    art: Art::Q,
                    kategorie: "A".into(),
                    quelle: INFO.into(),
                    gamma: [0., 1.5],
                    psi: Some([0.7, 0.5, 0.3]),
                    alpha: 1.,
                    ..Default::default()
                },
            ),
        ]),
        ..Default::default()
    });
    s.pruefer = "Softwarevergleich".into();
    s.bestaetigt = s.stand(&p);
    let m = s.netz(&p).unwrap();
    let l = fem::rechnen(&m, false).unwrap();
    let mut v = Fuss::vorschlag(&s.teile[0], land);
    v.gelten = format!("{land} · {region} · Generation 1 · {INFO}");
    v.profil = Stahl {
        sorte: "S355".into(),
        fy_mpa: 355.,
        fu_mpa: 470.,
        bis_mm: 16.,
        zeugnis: INFO.into(),
    };
    v.platte = Stahl {
        sorte: "S355".into(),
        fy_mpa: 335.,
        fu_mpa: 470.,
        bis_mm: 63.,
        zeugnis: INFO.into(),
    };
    v.b_mm = 340.;
    v.l_mm = 420.;
    v.t_mm = 45.;
    v.raster_mm = [140., 300.];
    v.a_gurt_mm = 7.;
    v.a_steg_mm = 6.3;
    v.werte = Parameter {
        gamma_m0: 1.,
        gamma_m2: 1.25,
        beta_w: 0.9,
        min_a_mm: 6.25,
        alpha_cc: 0.85,
        gamma_c: 1.5,
        gamma_s: 1.15,
        gamma_c_anker: 1.5,
        gamma_ms_n: 1.4,
        gamma_ms_v: 1.5,
        ec2: format!("EN 1992-1-1 §§ 2.4, 3.1 und 6.7 · {INFO}"),
        ec3: format!("EN 1993-1-8 §§ 2, 4 und 6 · {INFO}"),
        verankerung: format!("EN 1992-4 Tab. 4.1, ETA-02/0006 Tab. 8 und 9 · {INFO}"),
    };
    v.beton.seiten_mm = if de {
        [430., 430., 510., 510.]
    } else {
        [246., 371., 410., 240.]
    };
    v.beton.rau = true;
    v.beton.spalt_mm2 = [226., 226.];
    v.beton.rissbreite_mm = 0.2;
    v.beton.spalt_beleg = format!("2 Ø 12 je Richtung. wk als Beispiel vorgegeben. {INFO}");
    v.beton.beleg = format!("C30/37 gerissen, rechnerische Bettung 120 N/mm³. {INFO}");
    v.bestandsplan = format!("Zentrische Fußplatte, unabhängiger Kopfbolzensatz. {INFO}");
    v.montage=format!("HPM 20 L in trockener Halle, Montage nach Abbildung 1 der ETA. Annahme vollflächiger, rauer Verguss. {INFO}");
    v.steifigkeit=format!("Idealisierung der starren Platte und gleich steifer Anker. Keine Abstützkräfte im Vergleichsfall. {INFO}");
    v.steif_bestaetigt = true;
    v.randbedingungen = true;
    let b = modell::uebernehmen(&s.teile[0], s, &s.bestaetigt, &m, &l).unwrap();
    v.bestaetigt = v.stand(&b);
    stand.stuetzenfuss = Some(Eingabe {
        stuetzen: BTreeMap::from([(ID.into(), v)]),
    });
    (p, stand, m, l)
}
fn daten(st: &Stand) -> &Fuss {
    &st.stuetzenfuss.as_ref().unwrap().stuetzen[ID]
}
fn ergebnis(st: &Stand, m: &Netz, l: &Lauf) -> Ergebnis {
    let s = &st.system;
    rechnen(daten(st), s, &s.teile[0], &s.bestaetigt, m, l).unwrap()
}
#[test]
fn projektstand_de_at_und_ausgabe() {
    for de in [true, false] {
        let (p, stand, m, l) = beispiel(de);
        let s = &stand.system;
        let r = ergebnis(&stand, &m, &l);
        // Feste Erwartungswerte aus der räumlichen Statik eines Kragarms.
        assert_eq!(r.bezug.ende, if de { "A" } else { "B" });
        assert_eq!(
            r.faelle.len(),
            m.design.iter().filter(|x| x.kind == "ULS_STR").count()
        );
        assert!(r.faelle.len() >= 2);
        let mut abheben = false;
        let mut lokal = false;
        for f in &r.faelle {
            let w = &f.wirkung;
            let g = w.faktoren.get("G").copied().unwrap_or_default();
            let q = w.faktoren.get("Q").copied().unwrap_or_default();
            let (n, u, v) = if de {
                (145., 0.4, 3.8)
            } else {
                (78., -1.5, -3.6)
            };
            for (ist, soll) in
                w.oben
                    .into_iter()
                    .zip([g * n, q * u, q * v, -3. * q * v, 3. * q * u, 0.])
            {
                nah(ist, soll)
            }
            let k = &f.kontakt;
            nah(k.druck_kn - k.zug_kn, n * g);
            nah(k.last_unten[3], -3.045 * q * v);
            nah(k.last_unten[4], 3.045 * q * u);
            let paar = f.stahl.paar.as_ref().unwrap();
            nah(paar.kraft_kn[0] + paar.kraft_kn[1], g * n);
            let hebel = |x: f64| if x >= 0. { 92.5 } else { 150. };
            let [links, rechts] = paar.kraft_kn;
            nah(
                (links * hebel(links) - rechts * hebel(rechts)) / 1000.,
                -3.045 * q * v,
            );
            assert!(f.verankerung.interaktion.is_some());
            for x in k.rest_kn_knm {
                nah(x, 0.)
            }
            if q > 0. && k.zug_kn > TOL {
                abheben = true
            }
            lokal |= f
                .verankerung
                .kanten
                .iter()
                .any(|x| x.art == "Lokaler Betonausbruch");
            assert!(f.pruefungen.len() > 30);
            println!("Prüfwert {} · {} · η {:.6} · {} · p {:.5} · Zug {:.4} · Druck {:.4} · Randfälle {} · offen {:?}",r.bezug.land,w.fall,f.ausnutzung,f.massgebend,k.max_mpa,k.zug_kn,k.druck_kn,f.verankerung.kanten.len(),f.offen);
        }
        assert!(abheben);
        assert_eq!(lokal, !de);
        let v = stand.stuetzenfuss.as_ref().unwrap();
        let data = ausgabe(v, s, &s.bestaetigt, &m, &l);
        assert_eq!(data["coverage"]["blockedCount"], 0);
        assert_eq!(data["coverage"]["partialCount"], 0);
        assert_eq!(data["designApproved"], false);
        assert_eq!(data["members"][0]["memberId"], ID);
        let mut ui_eingabe = stand.stuetzenfuss.clone();
        let mut sicht = Sicht::default();
        let ctx = eframe::egui::Context::default();
        let aus = ctx.run(Default::default(), |ctx| {
            eframe::egui::CentralPanel::default().show(ctx, |ui| {
                sicht.zeigen(ui, s, &mut ui_eingabe, &s.bestaetigt, Some((&m, &l)));
            });
        });
        assert!(!aus.shapes.is_empty());
        assert_eq!(ui_eingabe, stand.stuetzenfuss);
        let st: Stand = serde_json::from_slice(&serde_json::to_vec(&stand).unwrap()).unwrap();
        assert_eq!(stand, st);
        let m2 = st.system.netz(&p).unwrap();
        let l2 = fem::rechnen(&m2, false).unwrap();
        nah(ergebnis(&st, &m2, &l2).ausnutzung, r.ausnutzung);
        if let Some(dir) = std::env::var_os("STRUCT_STUETZENFUSS_ORDNER") {
            let o = std::path::Path::new(&dir);
            let dst = o.join(format!("Stuetzenfuss-{}.json", r.bezug.land));
            assert!(o.is_absolute() && o.is_dir() && !dst.exists());
            entwurf::speichern(&dst, &p, &stand).unwrap();
            assert_eq!(entwurf::lesen(&dst, &p).unwrap(), stand);
        }
    }
}

#[test]
fn druck_dreieck_zug_und_gruppengeometrie() {
    let (_, st, m, l) = beispiel(true);
    let v = daten(&st);
    let r = ergebnis(&st, &m, &l);
    let a = &r.anker;
    let p = &r.aufbau;
    let mut w = r.bezug.wirkungen[0].clone();
    let fl = 340. * 420. - 4. * 22. * 22.;
    w.oben = [100., 0., 0., 0., 0., 0.];
    let k = kontakt::loesen(v, a, p, &w).unwrap();
    nah(k.max_mpa, 100000. / fl);
    nah(k.druckflaeche_mm2, fl);
    nah(k.zug_kn, 0.);
    // Unabhängiger Integrationsvergleich mit halber Druckfläche, linearer
    // Pressung und zwei gleichen Ankern auf der Zugseite. Kein Netzbezug.
    let kt = 210. * 245. / 276.;
    let kc = 0.12;
    let theta = 0.00015;
    let s = 340. * 210. * 210. / 2. - 2. * 22. * 22. * 150.;
    let i = 340. * 210_f64.powi(3) / 3. - 2. * 22. * 22. * (150. * 150. + 22. * 22. / 12.);
    let n = theta * (kc * s - 2. * kt * 150.);
    let mu = -theta * (kc * i + 2. * kt * 150. * 150.) / 1000.;
    w.oben = [n, 0., 0., mu, 0., 0.];
    let k = kontakt::loesen(v, a, p, &w).unwrap();
    nah(k.druckflaeche_mm2, fl / 2.);
    nah(k.max_mpa, theta * 210. * 120.);
    nah(k.neigung[1], theta);
    nah(k.mitte_mm.unwrap()[1], i / s);
    nah(k.anker[0].zug_kn, kt * theta * 150.);
    nah(k.anker[2].zug_kn, 0.);
    // Reiner Zug mit Torsion. Überdeckung der vier Betonkegel und virtuelle
    // Ränder der vier Einzelanker beim rückwärtigen Betonausbruch.
    w.oben = [-80., 0., 0., 0., 0., 2.];
    let k = kontakt::loesen(v, a, p, &w).unwrap();
    nah(k.druck_kn, 0.);
    nah(k.druckflaeche_mm2, 0.);
    for x in &k.anker {
        nah(x.zug_kn, 20.)
    }
    let t: f64 = k
        .anker
        .iter()
        .map(|x| x.ort_mm[0] * x.quer_kn[1] - x.ort_mm[1] * x.quer_kn[0])
        .sum();
    nah(t, 2000.);
    let mut z = Pruefer::default();
    let b = beton::rechnen(v, a, &k, &w, &mut z).unwrap();
    let kegel = &b.gruppen[0];
    nah(kegel.a_mm2, (669. + 140.) * (669. + 300.));
    nah(kegel.psi_ec, 1.);
    nah(
        kegel.rd_kn,
        8.9 * 30_f64.sqrt() * 223_f64.powf(1.5) / 1500. * 809. * 969. / 669_f64.powi(2),
    );
    assert_eq!(b.gruppen.iter().filter(|x| x.virtuell).count(), 4);
    nah(b.spalt_erf_mm2.unwrap(), 92.);
    nah(
        b.interaktion.unwrap(),
        b.eta_n.powf(1.5) + b.eta_v.powf(1.5),
    );
}

#[test]
fn revisionsbindung_und_anwendungsgrenzen() {
    let (_, st, mut m, l) = beispiel(false);
    let v = daten(&st);
    let r = ergebnis(&st, &m, &l);
    let s = &st.system;
    let t = &s.teile[0];
    let mut x = v.clone();
    x.t_mm += 1.;
    assert!(rechnen(&x, s, t, &s.bestaetigt, &m, &l).is_err());
    x = v.clone();
    x.land = "DE".into();
    assert!(modell::pruefen(&x, &r.bezug).is_err());
    x = v.clone();
    x.beton.seiten_mm[3] = 211.;
    assert!(modell::pruefen(&x, &r.bezug).is_err());
    x = v.clone();
    x.beton.rissbreite_mm = 0.31;
    assert!(modell::pruefen(&x, &r.bezug).is_err());
    x = v.clone();
    x.produkt = Produkt::Spreiz(Box::default());
    assert!(modell::pruefen(&x, &r.bezug).is_err());
    x = v.clone();
    x.beton.t_moertel_mm = 30.;
    x.bestaetigt = x.stand(&r.bezug);
    let rr = rechnen(&x, s, t, &s.bestaetigt, &m, &l).unwrap();
    assert!(rr.offen.iter().any(|e| e.contains("Hebelarm")));
    assert!(rr
        .faelle
        .iter()
        .any(|e| e.verankerung.interaktion.is_none()));
    let daten = Eingabe {
        stuetzen: BTreeMap::from([(ID.into(), x.clone())]),
    };
    let bericht = ausgabe(&daten, s, &s.bestaetigt, &m, &l);
    assert_eq!(bericht["coverage"]["partialCount"], 1);
    assert!(bericht["members"][0].get("utilization").is_none());
    // Ein synthetischer Spreizanker durchläuft die abweichende Spaltregel.
    let mut a = r.anker.clone();
    a.kopf_mm2 = 0.;
    a.kopf_d_mm = 0.;
    a.kcr_n = 7.7;
    a.nrkp_kn = 24.;
    a.gamma_inst = 1.2;
    a.name = "Synthetischer Spreizanker".into();
    a.beleg = "ETA nur als Rechenkontrolle".into();
    x = v.clone();
    x.produkt = Produkt::Spreiz(Box::new(a));
    x.bestaetigt = x.stand(&r.bezug);
    let z = rechnen(&x, s, t, &s.bestaetigt, &m, &l).unwrap();
    assert!(z
        .faelle
        .iter()
        .any(|k| k.verankerung.gruppen.iter().any(|x| x.art == "Spalten")));
    m.design[0].factors.clear();
    assert!(rechnen(v, s, t, &s.bestaetigt, &m, &l).is_err());
}
