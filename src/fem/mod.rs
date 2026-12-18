//! Gemeinsame lineare FEM für Fachmodelle und P27. Keine Bemessung.
mod arm;
pub use arm::Arm;
mod dreieck;
pub(crate) use dreieck::eckwerte;
mod element;
mod netz;
mod solver;
pub use netz::{aufbauen, Netz};
pub(crate) use solver::{knickbasis, profilfaktor, Knickbasis};
pub use solver::{mit_abbruch, rechnen, Fall, Lauf};
pub type Punkt = [f64; 3];
fn abzug(a: Punkt, b: Punkt) -> Punkt {
    std::array::from_fn(|i| a[i] - b[i])
}
pub fn norm(v: Punkt) -> f64 {
    (v[0] * v[0] + v[1] * v[1] + v[2] * v[2]).sqrt()
}
fn kreuz([x, y, z]: Punkt, [i, j, k]: Punkt) -> Punkt {
    [y * k - z * j, z * i - x * k, x * j - y * i]
}
#[cfg(test)]
mod tests {
    use super::*;
    use serde::Deserialize;
    #[derive(Deserialize)]
    struct Referenz {
        points: Vec<Punkt>,
        bars: Vec<netz::Achse>,
        faces: Vec<netz::Feld>,
        fixed: Vec<usize>,
        displacements_mm: Vec<Punkt>,
        reactions: Vec<[f64; 6]>,
        stats: serde_json::Value,
    }
    fn pruefe(n: usize) {
        let s = match n {
            2 => include_str!("../../beispiele/FEM-2.json"),
            4 => include_str!("../../beispiele/FEM-4.json"),
            6 => include_str!("../../beispiele/FEM-6.json"),
            _ => unreachable!(),
        };
        let r: Referenz = serde_json::from_str(s).unwrap();
        let m: Netz = aufbauen(n, false).unwrap();
        let k: Lauf = rechnen(&m, false).unwrap();
        let out: Fall = k.kombinieren(1., 1.).unwrap();
        let nah = |x: f64, y: f64, tol: f64| {
            assert!(
                (x - y).abs() < tol,
                "Netz {n} · {x} statt {y}, Toleranz {tol}"
            )
        };
        assert_eq!(m.punkte.len(), r.points.len());
        assert_eq!(m.staebe, r.bars);
        assert_eq!(m.schalen, r.faces);
        assert_eq!(m.lager.iter().copied().collect::<Vec<_>>(), r.fixed);
        assert_eq!(k.anzahl, r.stats["equations"].as_u64().unwrap() as usize);
        assert_eq!(out.spitze().0, r.stats["maxId"].as_u64().unwrap() as usize);
        nah(out.spitze().1, r.stats["maxMm"].as_f64().unwrap(), 1e-7);
        assert_eq!(out.u.len(), r.displacements_mm.len());
        for i in 0..m.punkte.len() {
            for j in 0..3 {
                nah(m.punkte[i][j], r.points[i][j], 1e-8);
                nah(out.u[i][j], r.displacements_mm[i][j], 1e-6);
            }
        }
        assert_eq!(out.lager.len(), r.reactions.len());
        for j in 0..6 {
            nah(out.last[j], r.stats["load"][j].as_f64().unwrap(), 1e-6);
            nah(
                out.reaktion[j],
                r.stats["reaction"][j].as_f64().unwrap(),
                1e-6,
            );
            for (i, f) in out.lager.iter().enumerate() {
                nah(f[j], r.reactions[i][j], 1e-6);
            }
        }
        assert_eq!(
            out.my.len(),
            r.stats["uz04My_kNm"].as_array().unwrap().len()
        );
        for (i, m) in out.my.iter().enumerate() {
            for (j, v) in m.iter().enumerate() {
                nah(*v, r.stats["uz04My_kNm"][i][j].as_f64().unwrap(), 1e-5);
            }
        }
        if n == 6 {
            let ids: Vec<_> = m.staebe.iter().filter(|s| s.4 == "UZ-04").collect();
            assert_eq!(ids.len(), 6);
            assert!((out.u[ids[3].0][2] + 0.110).abs() < 0.001);
        }
        assert!(out.fehler < 1e-5);
    }
    #[test]
    fn referenz_fe02() {
        pruefe(2)
    }
    #[test]
    fn referenz_fe04() {
        pruefe(4)
    }
    #[test]
    fn referenz_fe06() {
        pruefe(6)
    }
}
