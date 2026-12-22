//! Vollständig vorhandene rechteckige Ausschnitte in einer vertikalen
//! Wandschale. Die Dreiecke stammen aus der Nettofläche mit allen Löchern.
use super::*;
use crate::{
    polygon::{dot, ringe, Rand},
    system::{einheit, kreuz, minus, plus},
};

const Z: Punkt = [0., 0., 1.];
pub(super) struct Bild {
    pub start: Punkt,
    pub x: Punkt,
    pub l: f64,
    pub h: f64,
    pub rand: Vec<Vec<[f64; 2]>>,
    pub netto: f64,
    dreiecke: Vec<[[f64; 2]; 3]>,
}
impl Bild {
    pub fn neu(w: &Körper) -> R<Self> {
        let r = ringe(w)?;
        let form = Rand::neu(&r, &[], &[])?;
        if form.achsen[2][2].abs() > 1e-8 {
            return Err("Lotrechte Schale für Mauerwerk erforderlich.".into());
        }
        let x = einheit(kreuz(Z, form.achsen[2]));
        let p = r[0][0];
        let lo = r[0].iter().map(|q| dot(minus(*q, p), x)).fold(0., f64::min);
        let mut start = plus(p, x.map(|v| v * lo));
        start[2] = r[0].iter().map(|q| q[2]).fold(p[2], f64::min);
        let ort = |q| [dot(minus(q, start), x), q[2] - start[2]];
        let rand = r
            .iter()
            .map(|k| k.iter().copied().map(ort).collect::<Vec<_>>())
            .collect::<Vec<_>>();
        let [l, h] = [0usize, 1].map(|i| rand[0].iter().map(|q| q[i]).fold(0., f64::max));
        if l < 1e-6 || h < 1e-6 {
            return Err("Wandhöhe und Länge prüfen.".into());
        }
        let dreiecke = form
            .dreiecke
            .iter()
            .map(|k| k.map(|j| ort(form.punkte[j])))
            .collect();
        Ok(Self {
            start,
            x,
            l,
            h,
            rand,
            dreiecke,
            netto: form.netto,
        })
    }
    pub fn kasten(&self, q: Option<&Pfeiler>) -> [f64; 4] {
        q.map_or([0., self.l, 0., self.h], |v| v.bereich_m)
    }
    pub fn flaeche(&self, g: [f64; 4]) -> R<f64> {
        let [a, b, c, d] = g;
        if !(a >= -1e-8
            && b <= self.l + 1e-8
            && b - a > 1e-5
            && c >= -1e-8
            && d <= self.h + 1e-8
            && d - c > 1e-5)
        {
            return Err("Pfeilergrenzen innerhalb der Wand in aufsteigender Folge angeben.".into());
        }
        let soll = (b - a) * (d - c);
        let ist = self
            .dreiecke
            .iter()
            .map(|t| {
                let p = crate::betonwand::netz::clip(t.to_vec(), g);
                if p.len() < 3 {
                    return 0.;
                }
                let [x, y] = p[0];
                p[1..]
                    .windows(2)
                    .map(|w| {
                        ((w[0][0] - x) * (w[1][1] - y) - (w[0][1] - y) * (w[1][0] - x)).abs() * 0.5
                    })
                    .sum::<f64>()
            })
            .sum::<f64>();
        if (ist - soll).abs() > 1e-8 * soll.max(0.01) {
            return Err(format!("Öffnung oder freier Rand im Rechteck. Vorhanden {ist:.6} von {soll:.6} m². Lückenlosen Pfeiler eingrenzen."));
        }
        Ok(ist)
    }
    // Freie volle Höhen auf die waagerechte Achse projizieren. Auch
    // einspringende Türen in der Außenkontur werden dabei ausgespart.
    pub fn vorschlaege(&self) -> Vec<[f64; 4]> {
        let mut x = self.rand.iter().flatten().map(|p| p[0]).collect::<Vec<_>>();
        x.sort_by(f64::total_cmp);
        x.dedup_by(|a, b| (*a - *b).abs() < 1e-8);
        let mut teile = Vec::<[f64; 4]>::new();
        if x.len() > 160 {
            return teile;
        }
        for r in x.windows(2) {
            let g = [r[0], r[1], 0., self.h];
            if self.flaeche(g).is_err() {
                continue;
            }
            if let Some(f) = teile.last_mut().filter(|v| (v[1] - r[0]).abs() < 1e-8) {
                f[1] = r[1];
            } else {
                teile.push(g);
            }
        }
        teile
    }
}
