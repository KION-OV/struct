//! Räumliche Last- und Reaktionssymbole. Der Pfeilkopf zeigt die Kraftrichtung,
//! bei Momenten gibt der Umlauf den Drehsinn um die Vektorachse an.
use super::*;

pub(super) fn raeumlich(m: &szene::Marke) -> bool {
    matches!(m.symbol, "F" | "R" | "M") && m.v.is_some_and(|v| norm(v) > 1e-12)
}
impl Szene {
    pub(super) fn vektoren(&mut self, skala: f64) {
        // Auf sehr dichten FE-Netzen bleiben überlagerte 2D-Pfeile verfügbar.
        if self.marken.iter().filter(|m| raeumlich(m)).count() > 12000 {
            self.pfeile_vorn = true;
            return;
        }
        let mut maximum = [0_f64; 2];
        for m in self.marken.iter().filter(|m| raeumlich(m)) {
            let i = usize::from(m.symbol == "M");
            maximum[i] = maximum[i].max(norm(m.v.unwrap()));
        }
        let l = self.mass * 0.105 * skala;
        self.pfeillaenge = l;
        for i in 0..self.marken.len() {
            let m = &self.marken[i];
            if !raeumlich(m) {
                continue;
            }
            let (v, p, c, id) = (m.v.unwrap(), m.p, m.farbe, m.id);
            let d = einheit(v);
            let faktor = norm(v) / maximum[usize::from(m.symbol == "M")];
            let lang = l * (0.25 + 0.75 * faktor);
            if m.symbol == "M" {
                let [_, u, w] = crate::stabschnitt::achsen(d);
                let r = 0.36 * lang;
                let bogen = |a: f64| plus(p, plus(mal(u, r * a.cos()), mal(w, r * a.sin())));
                let mut a = bogen(0.);
                for j in 1..=24 {
                    let alpha = j as f64 * std::f64::consts::PI / 15.;
                    let b = bogen(alpha);
                    self.linie(a, b, c, id, 2.1);
                    if j == 24 {
                        let t = plus(mal(u, -alpha.sin()), mal(w, alpha.cos()));
                        self.kegel(plus(b, mal(t, 0.5 * r)), t, 0.55 * r, c, id);
                    }
                    a = b;
                }
                // Vektorpfeil für die Momentenachse, auch in Kantenansicht.
                let a = plus(p, mal(d, lang * 0.58));
                self.linie(p, a, c, id, 1.3);
                self.kegel(a, d, lang * 0.14, c, id);
            } else {
                let (a, b) = if m.symbol == "R" {
                    (p, plus(p, mal(d, lang)))
                } else {
                    (minus(p, mal(d, lang)), p)
                };
                self.linie(a, b, c, id, 2.);
                self.kegel(b, d, (lang * 0.29).min(l * 0.19), c, id);
            }
        }
    }
    fn kegel(&mut self, spitze: Punkt, d: Punkt, h: f64, c: Rgb, id: u32) {
        let [_, u, w] = crate::stabschnitt::achsen(d);
        let o = minus(spitze, mal(d, h));
        let v = |i: usize| {
            let (s, k) = (i as f64 * std::f64::consts::TAU / 10.).sin_cos();
            plus(o, plus(mal(u, 0.36 * h * k), mal(w, 0.36 * h * s)))
        };
        for i in 0..10 {
            let (a, b) = (v(i), v(i + 1));
            self.flaechen
                .extend([([a, b, spitze], c, id), ([b, a, o], c, id)]);
        }
    }
}
