use super::*;
pub(super) const ZEIT: [u32; 6] = [30, 60, 90, 120, 180, 240];
// diskrete b/a-Paare in mm, kein Extrapolieren
const B: &[&[(u32, u32)]] = &[
    &[(80, 25), (120, 20), (160, 15), (200, 15)],
    &[(120, 40), (160, 35), (200, 30), (300, 25)],
    &[(150, 55), (200, 45), (300, 40), (400, 35)],
    &[(200, 65), (240, 60), (300, 55), (500, 50)],
    &[(240, 80), (300, 70), (400, 65), (600, 60)],
    &[(280, 90), (350, 80), (500, 75), (700, 70)],
];
const D: &[&[(u32, u32)]] = &[
    &[(80, 15), (160, 12)],
    &[(120, 25), (200, 12)],
    &[(150, 35), (250, 25)],
    &[(200, 45), (300, 35), (450, 35), (500, 30)],
    &[(240, 60), (400, 50), (550, 50), (600, 40)],
    &[(280, 75), (500, 60), (650, 60), (700, 50)],
];
// dritte Zahl = Mindeststabzahl für das jeweilige Paar
const C: [[&[(u32, u32, u32)]; 6]; 4] = [
    [
        &[(200, 25, 4)],
        &[(200, 25, 4)],
        &[(200, 31, 4), (300, 25, 4)],
        &[(250, 40, 4), (350, 35, 4)],
        &[(350, 45, 8)],
        &[(350, 61, 8)],
    ],
    [
        &[(200, 25, 4)],
        &[(200, 36, 4), (300, 31, 4)],
        &[(300, 45, 4), (400, 38, 4)],
        &[(350, 45, 8), (450, 40, 8)],
        &[(350, 63, 8)],
        &[(450, 75, 8)],
    ],
    [
        &[(200, 32, 4), (300, 27, 4)],
        &[(250, 46, 4), (350, 40, 4)],
        &[(350, 53, 4), (450, 40, 8)],
        &[(350, 57, 8), (450, 51, 8)],
        &[(450, 70, 8)],
        &[],
    ],
    [
        &[(155, 25, 4)],
        &[(155, 25, 4)],
        &[(155, 25, 4)],
        &[(175, 35, 4)],
        &[(230, 55, 4)],
        &[(295, 70, 4)],
    ],
];
const W: [[(u32, u32); 6]; 4] = [
    [
        (100, 10),
        (110, 10),
        (120, 20),
        (150, 25),
        (180, 40),
        (230, 55),
    ],
    [
        (120, 10),
        (120, 10),
        (140, 10),
        (160, 25),
        (200, 45),
        (250, 55),
    ],
    [
        (120, 10),
        (130, 10),
        (140, 25),
        (160, 35),
        (210, 50),
        (270, 60),
    ],
    [
        (120, 10),
        (140, 10),
        (170, 25),
        (220, 35),
        (270, 55),
        (350, 60),
    ],
];
#[derive(Default, Serialize, Debug)]
pub(super) struct Soll {
    pub flansch: u32,
    pub flansch_a: u32,
    pub tabelle: &'static str,
    pub stufe: f64,
    pub minimum: u32,
    pub paar: u32,
    pub achse: u32,
    pub rand: u32,
    pub steg: u32,
    pub staebe: u32,
}
impl Nachweis {
    pub(super) fn soll(&self, e: &Eingabe, i: usize, mu: f64, n: usize) -> R<Soll> {
        let mut z = Soll::default();
        let ei = [60, 80, 100, 120, 150, 175][i];
        let b = self.b;
        match self.typ {
            Rippe | RippeFest => {
                let frei: &[&[(u32, u32)]] = &[
                    &[(80, 15)],
                    &[(100, 35), (120, 25), (200, 15)],
                    &[(120, 45), (160, 40), (250, 30)],
                    &[(160, 60), (190, 55), (300, 40)],
                    &[(220, 75), (260, 70), (410, 60)],
                    &[(280, 90), (350, 75), (500, 70)],
                ];
                let fest: &[&[(u32, u32)]] = &[
                    &[(80, 10)],
                    &[(100, 25), (120, 15), (200, 10)],
                    &[(120, 35), (160, 25), (250, 15)],
                    &[(160, 45), (190, 40), (300, 30)],
                    &[(310, 60), (600, 50)],
                    &[(450, 70), (700, 60)],
                ];
                let a = if self.typ == Rippe {
                    z.tabelle = "5.10";
                    frei[i]
                } else {
                    z.tabelle = "5.11";
                    fest[i]
                };
                z.minimum = a[0].0;
                (z.paar, z.achse) = *a
                    .iter()
                    .rev()
                    .find(|&&(w, _)| b >= w as f64)
                    .unwrap_or(&a[0]);
                z.rand = z.achse + 10;
                z.flansch = ei.max(80);
                z.flansch_a = [10, 10, 15, 20, 30, 40][i];
            }
            Balken | Durchlaufbalken => {
                let d = self.typ.durch();
                z.tabelle = if d { "5.6" } else { "5.5" };
                let a = if d { D[i] } else { B[i] };
                z.steg = match e.web.as_str() {
                    "WA" => [80, 100, 110, 130, 150, 170],
                    "WB" => [80, 80, 100, 120, 150, 170],
                    "WC" => [80, 100, 100, 120, 140, 160],
                    _ => return Err("Stegklasse WA, WB oder WC wählen".into()),
                }[i];
                if d && i >= 3 && !self.endmoment && self.ved.unwrap_or(0.) > 2. * self.vrd / 3. {
                    z.steg = z.steg.max([220, 380, 480][i - 3]);
                    z.tabelle = "5.6 + 5.7"
                }
                z.minimum = a[0].0.max(z.steg);
                let &(w, v) = a
                    .iter()
                    .rev()
                    .find(|&&(w, _)| {
                        let w = w.max(z.steg) as f64;
                        b >= w && (self.seiten != 4 || self.h >= w && self.h * b >= 2. * w * w)
                    })
                    .unwrap_or(&a[0]);
                z.paar = w.max(z.steg);
                z.achse = v;
                z.rand = v + if b <= a[if d { 1 } else { 2 }].0 as f64 {
                    10
                } else {
                    0
                };
            }
            Stuetze => {
                z.tabelle = "5.2a";
                let k = if self.seiten == 1 {
                    3
                } else if mu <= 0.2 {
                    0
                } else if mu <= 0.5 {
                    1
                } else {
                    2
                };
                z.stufe = [0.2, 0.5, 0.7, 0.7][k];
                let a = C[k][i];
                if a.is_empty() {
                    return Err(
                        "Tabelle 5.2a enthält kein Wertepaar für diese Ausnutzung und Dauer".into(),
                    );
                }
                z.minimum = a[0].0;
                (z.paar, z.achse, z.staebe) = *a
                    .iter()
                    .rev()
                    .find(|&&(w, _, r)| b.min(self.h) >= w as f64 && n >= r as usize)
                    .unwrap_or(&a[0]);
            }
            Wand => {
                z.tabelle = "5.4";
                z.stufe = if mu <= 0.35 { 0.35 } else { 0.7 };
                (z.minimum, z.achse) = W[(mu > 0.35) as usize * 2 + (self.seiten == 2) as usize][i];
                if self.stoss {
                    z.minimum = z.minimum.max(140);
                    z.achse = z.achse.max(25)
                }
            }
            Trennwand => {
                z.tabelle = "5.3";
                z.minimum = if self.stoss { ei.max(120) } else { ei }
            }
            Platte | Durchlaufplatte | Flachdecke => {
                z.tabelle = "5.8";
                z.minimum = if self.ei { ei } else { 0 };
                let ein = [10, 20, 30, 40, 55, 65][i];
                z.achse = if self.typ == Flachdecke {
                    z.tabelle = "5.9";
                    z.minimum = [150, 180, 200, 200, 200, 200][i];
                    if self.umlagerung.unwrap_or(100.) > 15. {
                        ein
                    } else {
                        [10, 15, 25, 35, 45, 50][i]
                    }
                } else if self.typ == Durchlaufplatte || self.vier && self.ly <= 1.5 * self.lx {
                    [10, 10, 15, 20, 30, 40][i]
                } else if self.vier && self.ly <= 2. * self.lx {
                    [10, 15, 20, 25, 40, 50][i]
                } else {
                    ein
                };
            }
            Offen => return Err("Bauteilart wählen".into()),
        }
        Ok(z)
    }
}
