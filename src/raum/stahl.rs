//! Bewehrung wird ausschließlich für die Sicht erzeugt. Ein Modellstab enthält
//! Breite und Höhe entlang der lokalen Achsen y und z. Alle Lagen in mm, alle
//! gespeicherten Polylinien in absoluten XYZ-Metern.
use super::*;
use crate::system::R;
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, BTreeSet};

#[derive(Clone, Copy, Debug, Serialize, Deserialize, PartialEq, Eq)]
pub(crate) enum Art {
    Laengs,
    Buegel,
    MinusX,
    MinusY,
    PlusX,
    PlusY,
    Rand,
}
impl Art {
    pub fn gruppe(self) -> usize {
        match self {
            Self::Laengs => 0,
            Self::Buegel => 1,
            Self::MinusX | Self::MinusY => 2,
            Self::PlusX | Self::PlusY => 3,
            Self::Rand => 4,
        }
    }
    pub(super) fn farbe(self) -> Rgb {
        match self {
            Self::Laengs => [33, 92, 155],
            Self::Buegel => [208, 98, 36],
            Self::MinusX => [6, 136, 157],
            Self::MinusY => [25, 80, 119],
            Self::PlusX => [169, 78, 43],
            Self::PlusY => [229, 137, 19],
            Self::Rand => [128, 66, 156],
        }
    }
}
pub(super) const LAGEN: [&str; 5] = ["Längsstäbe", "Bügel", "−n · x / y", "+n · x / y", "Ränder"];
#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
#[serde(deny_unknown_fields)]
pub(crate) struct Stab {
    pub art: Art,
    pub pos: String,
    pub d: f64,
    pub punkte: Vec<Punkt>,
}
#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
#[serde(deny_unknown_fields)]
pub(crate) struct Korb {
    pub id: String,
    pub quelle: String,
    pub staebe: Vec<Stab>,
}
pub(super) fn dot(a: Punkt, b: Punkt) -> f64 {
    a[0] * b[0] + a[1] * b[1] + a[2] * b[2]
}
impl Korb {
    pub fn neu(id: &str, text: &str, aktuell: bool) -> Self {
        Self {
            id: id.into(),
            quelle: format!(
                "STRUCT · {} · {} · schematisch, ohne Verankerung und Biegeradien",
                text,
                if aktuell {
                    "Eingabestand bestätigt"
                } else {
                    "Eingabe offen"
                }
            ),
            staebe: vec![],
        }
    }
    pub fn stab(&mut self, art: Art, pos: String, d: f64, punkte: Vec<Punkt>) -> R<()> {
        if self.staebe.len() >= 60000
            || !(1. ..=100.).contains(&d)
            || !(2..=4096).contains(&punkte.len())
            || punkte
                .iter()
                .flatten()
                .any(|x| !x.is_finite() || x.abs() > 1e9)
            || punkte.windows(2).any(|p| norm(minus(p[0], p[1])) < 1e-8)
        {
            return Err(
                "Stabzahl, Durchmesser oder Raumkoordinaten außerhalb des Anzeigebereichs".into(),
            );
        }
        self.staebe.push(Stab {
            art,
            pos,
            d,
            punkte,
        });
        Ok(())
    }
}
/// Lokale Stabachse einschließlich starrem Versatz.
pub(crate) struct Rahmen {
    start: Punkt,
    pub basis: [Punkt; 3],
    pub laenge: f64,
}
impl Rahmen {
    pub fn neu(t: &Körper) -> R<Self> {
        if t.flaeche
            || t.bogen.is_some()
            || t.stahlprofil.is_some()
            || t.kaltprofil.is_some()
            || t.rolle != Rolle::Tragend
        {
            return Err("Geraden, tragenden Betonstab wählen".into());
        }
        let [a, b] = t.punkte.ok_or("Stabachse fehlt")?;
        let delta = minus(b, a);
        let laenge = norm(delta) * 1000.;
        if !(10. ..=1e6).contains(&laenge) || ![t.b, t.h].iter().all(|v| (0.01..=30.).contains(v)) {
            return Err("Stabachse oder Querschnitt fehlt".into());
        }
        Ok(Self {
            start: plus(a, t.versatz.unwrap_or_default()),
            basis: crate::stabschnitt::achsen(delta),
            laenge,
        })
    }
    pub fn punkt(&self, x: f64, y: f64, z: f64) -> Punkt {
        self.basis
            .iter()
            .zip([x, y, z])
            .fold(self.start, |p, (dir, q)| plus(p, mal(*dir, q * 0.001)))
    }
    pub fn laengs(&self, k: &mut Korb, pos: &str, d: f64, y: f64, z: f64) -> R<()> {
        k.stab(
            Art::Laengs,
            pos.into(),
            d,
            vec![self.punkt(0., y, z), self.punkt(self.laenge, y, z)],
        )
    }
    /// Gitter mit beiderseitiger Endverdichtung. Lageranschlüsse, Haken und
    /// Staffelung ergeben sich erst aus dem verknüpften Detailplan.
    pub fn buegel(
        &self,
        k: &mut Korb,
        pos: &str,
        mitte: [f64; 2],
        masse: [f64; 2],
        c: f64,
        d: f64,
        s: f64,
        ende: Option<(f64, f64)>,
    ) -> R<()> {
        let [u, v] = masse.map(|b| b / 2. - c - d / 2.);
        let a = c + d / 2.;
        if u <= d || v <= d || s < d || s <= 0. || c < 0. || 2. * a >= self.laenge {
            return Err("Bügelabmessung, Abstand und Betondeckung prüfen".into());
        }
        let [y, z] = mitte;
        let (e, ste) = ende.unwrap_or((0., s));
        let e = e.min((self.laenge - 2. * a) * 0.5);
        let mut zuletzt = f64::NEG_INFINITY;
        for (start, stop, schritt) in [
            (a, a + e, ste),
            (a + e, self.laenge - a - e, s),
            (self.laenge - a - e, self.laenge - a, ste),
        ] {
            if stop - start < 1e-6 {
                continue;
            }
            if schritt < d || schritt <= 0. || ((stop - start) / schritt) > 4000. {
                return Err("Bügelteilung prüfen".into());
            }
            let n = ((stop - start) / schritt).ceil() as usize;
            for i in 0..=n {
                let x = start + (stop - start) * i as f64 / n as f64;
                if x - zuletzt < 1e-6 {
                    continue;
                }
                zuletzt = x;
                let r = [[-u, -v], [u, -v], [u, v], [-u, v], [-u, -v]];
                k.stab(
                    Art::Buegel,
                    format!("{pos} · x = {:.3} m", x / 1000.),
                    d,
                    r.map(|[dy, dz]| self.punkt(x, y + dy, z + dz)).to_vec(),
                )?;
            }
        }
        Ok(())
    }
}

impl Szene {
    /// Schlauch um die gelieferte Stabachse. Der Querschnitt wird über die
    /// Tangente paralleltransportiert, auch entlang einer gebogenen Stabform.
    pub(super) fn rohr(&mut self, s: &Stab, id: u32, c: Rgb, n: usize) {
        let ps = &s.punkte;
        let mut u = crate::stabschnitt::achsen(minus(ps[1], ps[0]))[1];
        let r = s.d * 0.0005;
        let mut alt = vec![];
        for (i, &p) in ps.iter().enumerate() {
            let a = if i > 0 {
                einheit(minus(p, ps[i - 1]))
            } else {
                einheit(minus(ps[1], p))
            };
            let b = ps.get(i + 1).map_or(a, |q| einheit(minus(*q, p)));
            let t = if dot(a, b) < -0.99999 {
                a
            } else {
                einheit(plus(a, b))
            };
            let v = kreuz(t, u);
            let v = if norm(v) < 1e-7 {
                crate::stabschnitt::achsen(t)[2]
            } else {
                einheit(v)
            };
            u = einheit(kreuz(v, t));
            let ring = (0..n)
                .map(|j| {
                    let (s, k) = (std::f64::consts::TAU * j as f64 / n as f64).sin_cos();
                    plus(p, plus(mal(u, r * k), mal(v, r * s)))
                })
                .collect::<Vec<_>>();
            for j in 0..n {
                let b = (j + 1) % n;
                if !alt.is_empty() {
                    self.vier([alt[j], alt[b], ring[b], ring[j]], c, id)
                }
                if i == 0 || i + 1 == ps.len() {
                    self.flaechen.push(([p, ring[j], ring[b]], c, id))
                }
            }
            alt = ring;
        }
    }
    pub(super) fn draht(&mut self, t: &Körper, id: u32) -> R<()> {
        let grau = [161, 178, 188];
        let mut rand = |a, b| self.linie(a, b, grau, id, 0.8);
        if t.flaeche {
            let r = crate::polygon::ringe(t)?;
            let n = super::darstellungsrand(&r)?.achsen[2];
            let d = mal(n, t.b / 2.);
            for ring in r {
                for (&p, &q) in ring.iter().zip(ring.iter().cycle().skip(1)) {
                    rand(plus(p, d), plus(q, d));
                    rand(minus(p, d), minus(q, d));
                    rand(plus(p, d), minus(p, d));
                }
            }
        } else {
            let basis = Rahmen::neu(t)?;
            for ring in profil::kontur(t)?.ringe {
                let punkt = |x, [y, z]: [f64; 2]| basis.punkt(x, y * 1000., z * 1000.);
                for (&v, &w) in ring.iter().zip(ring.iter().cycle().skip(1)) {
                    for x in [0., basis.laenge] {
                        rand(punkt(x, v), punkt(x, w))
                    }
                    rand(punkt(0., v), punkt(basis.laenge, v))
                }
            }
        }
        Ok(())
    }
    pub(super) fn bewehrung(&mut self, k: &Raum, d: &Daten, wahl: Option<&str>) {
        let Some(s) = d.stand else { return };
        let sicht = &k.korb;
        let mut quellen = BTreeMap::new();
        let mut probe = BTreeSet::new();
        if !sicht.nur_struct {
            for (plan, aus_probe) in s
                .ansichtsplaene
                .iter()
                .map(|p| (p, false))
                .chain(sicht.probe.iter().map(|p| (p, true)))
            {
                if !plan.aktuell(d.p, s, &k.stand, &sicht.basis) {
                    self.offen.push(format!(
                        "{} · Quelle, Fachwerte oder Stand geändert. Ansichtsplan ausgeblendet.",
                        plan.titel()
                    ));
                    continue;
                }
                for v in &plan.daten().koerbe {
                    // Die explizite Vorschau steht an letzter Stelle. Nie zwei
                    // Bewehrungsstände für denselben Körper übereinanderlegen.
                    if aus_probe {
                        probe.insert(v.id.as_str());
                    }
                    quellen.insert(v.id.as_str(), v);
                }
            }
        }
        let mut ids: BTreeSet<_> = s.stuetzen.keys().map(String::as_str).collect();
        if let Some(b) = &s.betontraeger {
            ids.extend(b.ids())
        }
        if let Some(w) = &s.betonwand {
            ids.extend(w.waende.iter().map(|w| w.id.as_str()))
        }
        ids.extend(quellen.keys().copied());
        if !sicht.nur_struct {
            self.verlegung(k, d, wahl, &probe);
            for v in &k.details.staebe.eisen {
                if !probe.contains(v.teil.as_str()) {
                    ids.remove(v.teil.as_str());
                }
            }
        }
        let veraltet = s.system.bestaetigt != k.stand;
        let run = if veraltet { "" } else { &k.stand };
        let mut daten = vec![];
        let mut count = 0usize;
        for t in &d.system.teile {
            if !ids.remove(t.id.as_str()) || !k.sichtbar(t, wahl) {
                continue;
            }
            let ergebnis = if let Some(&v) = quellen.get(t.id.as_str()) {
                Ok(std::borrow::Cow::Borrowed(v))
            } else {
                let traeger = s
                    .betontraeger
                    .as_ref()
                    .filter(|v| v.ids().any(|id| id == t.id));
                let st = s.stuetzen.get(&t.id);
                let wand = s
                    .betonwand
                    .as_ref()
                    .filter(|a| a.waende.iter().any(|v| v.id == t.id));
                match (traeger, st, wand) {
                    (Some(b), None, None) => b.raumkorb(t, run),
                    (None, Some(a), None) => a.raumkorb(t, run),
                    (None, None, Some(e)) => e
                        .waende
                        .iter()
                        .find(|w| w.id == t.id && w.fenster.is_none())
                        .ok_or_else(|| {
                            "Nur Prüfausschnitte. Ohne Gesamtfeld keine durchgehende Bewehrung."
                                .to_string()
                        })
                        .and_then(|w| wand::korb(e, w, t, run)),
                    _ => Err("Widersprüchliche Bewehrungszuordnung".into()),
                }
                .map(std::borrow::Cow::Owned)
            };
            let korb = match ergebnis {
                Ok(v) => v,
                Err(e) => {
                    self.offen.push(format!("{} · {e}", t.id));
                    continue;
                }
            };
            let n = korb
                .staebe
                .iter()
                .filter(|s| !sicht.aus[s.art.gruppe()])
                .map(|s| s.punkte.len() - 1)
                .sum::<usize>();
            if count.saturating_add(n) > 300000 {
                self.offen.push("Über 300.000 Stabsegmente. Für die vollständige Sicht ein Geschoss oder Bauteil isolieren.".into());
                return;
            }
            count += n;
            daten.push((t, korb));
        }
        self.offen.extend(
            ids.iter()
                .map(|id| format!("{id} · Bauteil im aktuellen Stand nicht vorhanden")),
        );
        let n = if sicht.achsen || count > 30000 {
            0
        } else if count > 9000 {
            6
        } else if count > 2200 {
            8
        } else {
            12
        };
        if n == 0 && count > 0 {
            self.stahltext = "Stabachsen · für Ø isolieren".into()
        }
        if daten.is_empty() && self.stahlzahl == 0 {
            self.offen.push("Träger-, Stützen- oder Wandbewehrung im Nachweis eingeben oder einen passenden Bewehrungsplan öffnen.".into());
        }
        for (t, k) in daten {
            let mut geometrie = vec![];
            let id = self.teil(
                &t.id,
                format!("{} · {}\n{}", t.id, t.geschoss, k.quelle),
                None,
            );
            if !sicht.ohne_rand {
                if let Err(e) = self.draht(t, id) {
                    self.offen.push(format!("{} · {e}", t.id))
                }
            }
            for s in &k.staebe {
                if sicht.aus[s.art.gruppe()] {
                    continue;
                }
                let c = s.art.farbe();
                let info = format!(
                    "{} · {} · Ø {:.1} mm\n{}\n{} → {}",
                    k.id,
                    s.pos,
                    s.d,
                    k.quelle,
                    ort(s.punkte[0]),
                    ort(*s.punkte.last().unwrap())
                );
                let id = self.teil(&k.id, info, None);
                if n > 0 {
                    self.rohr(s, id, c, n)
                }
                for w in s.punkte.windows(2) {
                    self.linie(w[0], w[1], c, id, if n == 0 { 1.5 } else { 0.8 });
                }
                geometrie.extend_from_slice(&s.punkte);
                self.stahlzahl += 1;
                if quellen.contains_key(t.id.as_str()) {
                    self.vergleich += 1;
                    self.planprobe |= probe.contains(t.id.as_str());
                }
            }
            if !geometrie.is_empty() {
                self.namen
                    .push((szene::grenzen(geometrie.into_iter()).0, t.id.clone()));
            }
        }
    }
}

impl Szene {
    pub(super) fn bewehrungstext(&self) -> String {
        if self.stahlzahl == 0 {
            return "Keine sichtbare Bewehrung".into();
        }
        let gruppen = [
            (self.verlegt, "Verlegung im Entwurf"),
            (
                self.vergleich,
                if self.planprobe {
                    "Planvorschau"
                } else {
                    "Planvergleich"
                },
            ),
            (
                self.stahlzahl.saturating_sub(self.vergleich + self.verlegt),
                "schematisch aus Bemessung",
            ),
        ];
        let art = if self.stahlzahl == 1 {
            "Stab"
        } else {
            "Stäbe"
        };
        let mut text = format!("{} {art}", self.stahlzahl);
        for (anzahl, quelle) in gruppen {
            if anzahl == self.stahlzahl {
                text.push_str(" · ");
                text.push_str(quelle);
            } else if anzahl > 0 {
                text.push_str(&format!(" · {anzahl} {quelle}"));
            }
        }
        if !self.stahltext.is_empty() {
            text.push_str(" · ");
            text.push_str(&self.stahltext);
        }
        text
    }
}
