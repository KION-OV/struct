pub(super) use crate::fem::biegelinie::{wert, Linie};
#[cfg(test)]
mod tests {
    use super::super::*;
    use super::*;
    #[test]
    fn feldweg_am_einzelnen_fem_element_mit_endfreigaben() {
        let mut m = Netz::default();
        let l = 6.;
        m.knoten([0.; 3]);
        m.knoten([l, 0., 0.]);
        m.staebe.push((0, 1, 0.2, 0.4, "B".into()));
        m.material.insert("B".into(), [30e6, 0.2]);
        m.faelle = vec!["G".into(), "Q".into()];
        m.linien
            .insert("B".into(), vec![[0., 0., -12.], [0., 3., 0.]]);
        m.lager.extend([0, 1]);
        m.fix.insert(0, [true, true, true, true, false, false]);
        m.fix.insert(1, [false, true, true, false, false, false]);
        let p = Plan::neu();
        let mut s = System::quelle(&p);
        s.teile.push(Körper {
            id: "B".into(),
            rolle: Rolle::Tragend,
            ..Default::default()
        });
        for frei in [false, true] {
            m.frei.insert(0, [frei; 2]);
            let lauf = crate::fem::rechnen(&m, false).unwrap();
            let d = Daten {
                gesamt: None,
                formen: vec![],
                stand: None,
                system: &s,
                p: &p,
                netz: Some(&m),
                lauf: Some(&lauf),
                probe: None,
                fall: 0,
                vorschau: false,
            };
            let mut k = Raum::default();
            k.modus = Modus::U(3);
            // Geschlossene Lösung bei Gleichlast. Beide Endverschiebungen sind null.
            let soll = |q: f64, b: f64, h: f64| {
                1000. * 5. * q * l.powi(4) / (384. * 30e6 * (b * h.powi(3) / 12.))
            };
            for (fall, j, w) in [(0, 2, soll(-12., 0.2, 0.4)), (1, 1, soll(3., 0.4, 0.2))] {
                let f = &lauf.faelle[fall];
                let linie = Linie::neu(&m, f, fall, 0).unwrap();
                assert!((linie.u(0.5)[j] - w).abs() < 1e-8);
                assert!((linie.maximum() - w.abs()).abs() < 1e-8);
                assert!(linie.innen(0).iter().any(|t| (t - 0.5).abs() < 1e-8));
                assert_eq!(f.u[0], [0.; 3]);
                assert!(norm(f.u[1]) < 1e-10);
            }
            let z = Szene::neu(&k, &d, None, "G");
            assert_eq!(z.biegelinien, 1);
            let min = k
                .spitzen
                .suche(&d, &m, &lauf, k.modus, 0, None, false)
                .min
                .unwrap();
            assert!((min.ort[0] - 3.).abs() < 1e-8);
            assert!((min.wert - soll(-12., 0.2, 0.4)).abs() < 1e-8);
            assert!((z.bereich.unwrap()[0] - min.wert).abs() < 1e-8);
            let (q, x, j) = z.zahlen[0];
            assert!((q[0] - 3.).abs() < 1e-8 && (x - min.wert).abs() < 1e-8);
            assert_eq!(z.objekt(j).unwrap().id, "B");
            // Dieselbe innere Station muss in der Hülle anklickbar sein.
            k.huellenstart(&m, &s.stand(&p), "betrag", None).unwrap();
            k.szene = Szene::neu(&k, &d, None, "");
            assert_eq!(k.szene.biegelinien, 1);
            let auszug = k.szene.auszug.as_ref().unwrap();
            assert!(auszug.feldstellen > 0);
            assert_eq!(auszug.anzahl - auszug.feldstellen, m.punkte.len());
            let (_, h, hit) = k
                .szene
                .zahlen
                .iter()
                .copied()
                .find(|(q, _, _)| (q[0] - 3.).abs() < 1e-8)
                .unwrap();
            assert!((h - min.wert).abs() < 1e-8);
            assert_eq!(k.szene.objekt(hit).unwrap().massgebend, Some(0));
            k.fall = 1;
            k.bildwahl(hit, &mut None, true);
            assert_eq!(k.fall, 0);
            assert!(k.huelle.aktiv.is_none());
            k.modus = Modus::Netz;
            k.weg_lager = true;
            let netz = Szene::neu(&k, &d, Some("B"), "");
            assert!(netz
                .lastinfo
                .as_deref()
                .is_some_and(|t| t.contains("Lager")));
            assert_eq!(netz.beschriftung.len(), 1);
            let mut falsch = lauf.faelle[0].clone();
            falsch.enden[0][8] += 1.;
            assert!(Linie::neu(&m, &falsch, 0, 0).is_none());
        }
    }
}
