//! Raumlasten und die Nettozuweisung benutzen exakt die Schnittgeometrie
//! des Lastmanagers. Die Anzeige versetzt nur die Farbflächen zur Außenseite.
use super::*;
use crate::lastmanager::raumfarbe as farbe;
use crate::{
    lastmanager::feld::{Gebiet, Platte},
    system::{Last, R},
};
impl Szene {
    fn raumfeld(
        &mut self,
        pl: &Platte,
        t: &Körper,
        g: &Gebiet,
        nr: u32,
        farbe: Rgb,
        v: Option<Punkt>,
        vorn: bool,
    ) -> R<Punkt> {
        let teile = pl.flaechen(g);
        if teile.is_empty() {
            return Err("Keine Überdeckung von Last und Tragfläche.".into());
        }
        let dz = ((if vorn { t.b.max(0.) * 0.5 } else { 0. }) + 0.002) / pl.neigung();
        let anheben = |p| plus(p, [0., 0., dz]);
        let mut proben = vec![];
        for q in teile {
            let [a, b, c] = q;
            let mitte = mal(plus(plus(a, b), c), 1. / 3.);
            let flaeche = norm(kreuz(minus(b, a), minus(c, a))) * 0.5;
            proben.push((flaeche, mitte));
            self.flaechen.push((q.map(anheben), farbe, nr));
        }
        proben.sort_by(|x, y| y.0.total_cmp(&x.0));
        let a = proben.iter().map(|(f, _)| f).sum::<f64>();
        let c = proben
            .iter()
            .fold([0.; 3], |s, (f, p)| plus(s, mal(*p, f / a)));
        let p = anheben(if g.enthaelt([c[0], c[1]]) && pl.punkt([c[0], c[1]]) {
            c
        } else {
            proben[0].1
        });
        if let Some(v) = v {
            let mut gezeigt = vec![];
            for (_, q) in proben {
                if gezeigt.len() >= 8 {
                    break;
                }
                if gezeigt
                    .iter()
                    .any(|a| norm(minus(*a, q)) < 0.24 * g.flaeche.sqrt())
                {
                    continue;
                }
                gezeigt.push(q);
                self.marke(q, nr, Some(v), [190, 49, 66], "F");
            }
        }
        Ok(p)
    }
    pub(super) fn raumliste(&mut self, k: &Raum, d: &Daten, wahl: Option<&str>) {
        let s = d.system;
        let Some(b) = &s.raumlasten else { return };
        self.lastinfo = Some("Raumzuordnung · Raum anklicken zum Bearbeiten".into());
        for (i, u) in b.raeume.iter().enumerate() {
            if u.ausgenommen {
                continue;
            }
            let farbe = farbe(&u.klasse);
            let Ok(g) = Gebiet::neu(&u.rand) else {
                self.offen.push(format!("{} · Kontur prüfen", u.titel()));
                continue;
            };
            if u.traeger.is_empty() {
                self.offen.push(format!("{} · Platte fehlt", u.titel()));
            }
            for id in &u.traeger {
                let Some(t) = s.teile.iter().find(|t| t.id == *id) else {
                    self.offen.push(format!("{id} · Platte fehlt"));
                    continue;
                };
                if !k.sichtbar(t, wahl) {
                    continue;
                }
                let Ok(pl) = Platte::neu(t) else {
                    self.offen.push(format!("{id} · Empfangsfläche prüfen"));
                    continue;
                };
                let typ = if u.klasse.is_empty() {
                    "offen"
                } else {
                    &u.klasse
                };
                let aufbau = if u.aufbau.is_empty() {
                    "offen"
                } else {
                    &u.aufbau
                };
                let nr=self.detail(id,format!("{} · {}\nAufbau {aufbau} · Nutzung {typ}\nRaumkontur {:.3} m² · Empfänger {id}",u.titel(),u.nutzung,g.flaeche),2,i);
                match self.raumfeld(&pl, t, &g, nr, farbe, None, k.vorn) {
                    Ok(p) => {
                        self.raumfarben.insert(typ.to_string(), farbe);
                        self.beschriftung.push((p, u.nummer.clone(), nr))
                    }
                    Err(e) => self.offen.push(format!("{} · {e}", u.titel())),
                }
            }
        }
    }
    pub(super) fn raumlast(
        &mut self,
        t: &Körper,
        l: &Last,
        id: u32,
        v: Punkt,
        vorn: bool,
    ) -> R<()> {
        let st = l.raum.as_ref().ok_or("Raumbezug fehlt.")?;
        let pl = Platte::neu(t)?;
        let gebiet = Gebiet::neu(&st.kontur)?;
        let farbe = if st.art == crate::norm::Art::G {
            [161, 160, 119]
        } else {
            farbe(&st.herkunft)
        };
        let p = self.raumfeld(&pl, t, &gebiet, id, farbe, Some(v), vorn)?;
        self.beschriftung
            .push((p, format!("{} · {:.2} kN", st.raum, st.gesamt_kn), id));
        Ok(())
    }
}
impl Raum {
    pub(crate) fn zeige_last(&mut self, index: usize, fall: &str, s: &System, wahl: Option<&str>) {
        self.startmodus(Modus::Last, 2);
        self.raumkarte = index != usize::MAX;
        if let Some(i) = s.faelle().iter().position(|v| v == fall) {
            self.basisfall = i
        }
        if self.raumkarte {
            self.solo = false;
            self.finden(wahl.unwrap_or_default(), s, true);
            self.details.suche = Some((2, index, None));
        }
    }
}
