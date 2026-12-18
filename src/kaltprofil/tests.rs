use super::*;
#[test]
fn profil_fem_und_spiegelung() {
    let mut p = Profil {
        quelle: "Synthetische Querschnittsvorgabe für die Rechenkontrolle".into(),
        ..Default::default()
    };
    assert!(p.fem(0., 0.15).is_err());
    let a = p.fem(0.05, 0.15).unwrap();
    p.gespiegelt = true;
    let b = p.fem(0.05, 0.15).unwrap();
    for (u, v) in a.into_iter().zip(b) {
        assert!(u > 0. && (u - v).abs() <= u * 1e-8);
    }
}
