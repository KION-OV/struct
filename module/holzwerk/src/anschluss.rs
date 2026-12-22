//! Anschlusskoordinaten in ganzen Millimetern, Z nach oben. Keine Bildschirmkoordinaten.
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
pub type Punkt = [i32; 3];
pub fn plus(a: Punkt, b: Punkt) -> Punkt {
    std::array::from_fn(|i| a[i] + b[i])
}
pub fn hash(v: &impl Serialize) -> String {
    format!("{:x}", Sha256::digest(serde_json::to_vec(v).unwrap()))
}

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
#[serde(deny_unknown_fields)]
pub struct Teil {
    pub id: String,
    pub revision: String,
    pub quelle: String,
    pub ursprung: Punkt,
    pub basis: [Punkt; 3],
    pub mass: Punkt,
    pub faser: Option<Punkt>,
}
impl Teil {
    pub fn richtung(&self, p: Punkt) -> Punkt {
        std::array::from_fn(|i| (0..3).map(|j| self.basis[j][i] * p[j]).sum())
    }
    pub fn lokal(&self, p: Punkt) -> Punkt {
        std::array::from_fn(|i| {
            (0..3)
                .map(|j| (p[j] - self.ursprung[j]) * self.basis[i][j])
                .sum()
        })
    }
    pub fn ort(&self, p: Punkt) -> Punkt {
        plus(self.ursprung, self.richtung(p))
    }
}
#[derive(Clone, Copy, Debug, Serialize, Deserialize, PartialEq)]
#[serde(deny_unknown_fields)]
pub struct Loch {
    pub start: Punkt,
    pub richtung: Punkt,
    pub tiefe: i32,
    pub durchmesser: i32,
}
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Bild {
    pub revision: u32,
    pub bohrungen: [Option<Loch>; 4],
}
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Modell {
    pub teile: [Teil; 3],
    pub stifte: [Loch; 4],
    pub holz: [Option<Loch>; 4],
    pub blech: Bild,
    pub toleranz: i32,
}
#[derive(Debug, PartialEq, Serialize)]
pub struct Befund {
    pub stift: String,
    pub teil: String,
    pub bohrung: String,
    pub status: &'static str,
    pub abstand_quadrat: Option<i64>,
}
impl Modell {
    pub fn muster() -> Self {
        let gerade = [[1, 0, 0], [0, 1, 0], [0, 0, 1]];
        let teil = |id: &str, ursprung, basis, mass, holz: bool| Teil {
            id: id.into(),
            revision: "1".into(),
            quelle: if holz {
                "PLAN P27 · Objekt 1 · Maße synthetisch"
            } else {
                "TIMBER · Beispiel"
            }
            .into(),
            ursprung,
            basis,
            mass,
            faser: holz.then_some([1, 0, 0]),
        };
        let stifte = std::array::from_fn(|i| Loch {
            start: [50 + 90 * (i as i32 % 2), -60, 45 - 90 * (i as i32 / 2)],
            richtung: [0, 1, 0],
            tiefe: 120,
            durchmesser: 12,
        });
        let teile = [
            teil(
                "S-03",
                [0, -80, -210],
                [[0, 0, 1], [0, 1, 0], [-1, 0, 0]],
                [420, 160, 160],
                true,
            ),
            teil("T-08", [0, -60, -100], gerade, [410, 120, 200], true),
            teil("B-08", [0, -5, -80], gerade, [185, 10, 160], false),
        ];
        Self {
            holz: stifte.map(|s| {
                Some(Loch {
                    start: teile[1].lokal(s.start),
                    ..s
                })
            }),
            teile,
            stifte,
            blech: Bild {
                revision: 1,
                bohrungen: [None; 4],
            },
            toleranz: 1,
        }
    }
    pub fn soll(&self, i: usize) -> Loch {
        let s = self.stifte[i];
        let t = &self.teile[2];
        let mut start = t.lokal(s.start);
        start[1] = 0;
        Loch {
            start,
            tiefe: t.mass[1],
            ..s
        }
    }
    pub fn transformation(&self) -> String {
        hash(&self.teile.each_ref().map(|t| (&t.id, t.ursprung, t.basis)))
    }
    pub fn mit_blech(&self, b: Bild) -> Self {
        let mut m = self.clone();
        m.teile[2].revision = b.revision.to_string();
        m.blech = b;
        m
    }
    pub fn gueltig(&self) -> bool {
        let m = Self::muster();
        self.teile[0..2] == m.teile[0..2]
            && self.teile[2]
                == (Teil {
                    revision: self.blech.revision.to_string(),
                    ..m.teile[2].clone()
                })
            && self.stifte == m.stifte
            && self.holz == m.holz
            && (0..=10).contains(&self.toleranz)
            && (1..=9999).contains(&self.blech.revision)
            && self.blech.bohrungen.iter().flatten().all(|b| {
                b.start[1] == 0
                    && (0..=185).contains(&b.start[0])
                    && (0..=160).contains(&b.start[2])
                    && matches!(b.richtung, [0, 1, 0] | [1, 0, 0])
                    && (1..=50).contains(&b.tiefe)
                    && (1..=40).contains(&b.durchmesser)
            })
    }
    pub fn pruefen(&self) -> Vec<Befund> {
        let mut out = vec![];
        for (i, s) in self.stifte.iter().enumerate() {
            for (t, b) in [
                (&self.teile[1], self.holz[i]),
                (&self.teile[2], self.blech.bohrungen[i]),
            ] {
                let mut d = None;
                let status = if let Some(b) = b {
                    let [x, y, z] = t.ort(b.start);
                    let q = (i64::from(x - s.start[0])).pow(2) + (i64::from(z - s.start[2])).pow(2);
                    d = Some(q);
                    if t.richtung(b.richtung) != s.richtung {
                        "Achse falsch"
                    } else if q > i64::from(self.toleranz).pow(2) {
                        "Versetzt"
                    } else if b.durchmesser != s.durchmesser {
                        "Durchmesser"
                    } else if b.tiefe < t.mass[1]
                        || y < s.start[1]
                        || y + t.mass[1] > s.start[1] + s.tiefe
                    {
                        "Tiefe"
                    } else {
                        "Passt"
                    }
                } else {
                    "Daten offen"
                };
                out.push(Befund {
                    stift: format!("ST-{:02}", i + 1),
                    teil: t.id.clone(),
                    bohrung: format!("{}-{:02}", t.id, i + 1),
                    status,
                    abstand_quadrat: d,
                });
            }
        }
        out
    }
    pub fn offen(&self) -> Vec<usize> {
        self.pruefen()
            .chunks_exact(2)
            .enumerate()
            .filter_map(|(i, p)| p.iter().any(|b| b.status != "Passt").then_some(i))
            .collect()
    }
    pub fn liste(&self) -> Vec<(String, String, i32, usize)> {
        let mut l: Vec<_> = self
            .teile
            .iter()
            .enumerate()
            .map(|(i, t)| {
                (
                    t.id.clone(),
                    if i == 2 {
                        self.blech.revision.to_string()
                    } else {
                        t.revision.clone()
                    },
                    t.mass[0],
                    1,
                )
            })
            .collect();
        l.push((
            "ST-01 … ST-04".into(),
            "1".into(),
            self.stifte[0].tiefe,
            self.stifte.len(),
        ));
        l
    }
}
