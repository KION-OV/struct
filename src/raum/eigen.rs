//! Darstellung berechneter Eigenformen aus den Fachseiten. Kein zusätzlicher
//! Löser und keine Gleichsetzung normierter Bewegungen mit statischen Wegen.
use super::*;
use crate::knicklast::Form;
use serde_json::Value;
use std::collections::BTreeSet;

pub(crate) enum Satz<'a> {
    Knick {
        key: &'a str,
        fall: &'a str,
        aktiv: usize,
        positiv: &'a [Form],
        negativ: &'a [Form],
    },
    Modal {
        key: &'a str,
        daten: &'a [Value],
        aktiv: usize,
        raum: bool,
        offen: Option<&'a str>,
    },
}
impl<'a> Satz<'a> {
    pub(crate) fn modal(key: &'a str, daten: &'a Value, aktiv: usize, raum: bool) -> Option<Self> {
        let moden = daten["modes"].as_array()?;
        if moden.is_empty() || moden.iter().any(|q| !q["translationXYZ"].is_array()) {
            return None;
        }
        Some(Self::Modal {
            key,
            daten: moden,
            aktiv,
            raum,
            offen: daten["block"].as_str(),
        })
    }
    fn name(&self) -> &'static str {
        match self {
            Self::Knick { .. } => "Knickform",
            Self::Modal { daten, .. }
                if daten.first().is_some_and(|x| x["measurement"] == true) =>
            {
                "Messvergleich"
            }
            Self::Modal { raum: true, .. } => "EC8 · XYZ",
            Self::Modal { .. } => "EC8 · XY",
        }
    }
    fn key(&self) -> &str {
        match self {
            Self::Knick { key, .. } | Self::Modal { key, .. } => key,
        }
    }
    fn aktiv(&self) -> usize {
        match self {
            Self::Knick { aktiv, .. } | Self::Modal { aktiv, .. } => *aktiv,
        }
    }
    fn len(&self) -> usize {
        match self {
            Self::Knick {
                positiv, negativ, ..
            } => positiv.len() + negativ.len(),
            Self::Modal { daten, .. } => daten.len(),
        }
    }
    fn knick(&self, index: usize) -> Option<&'a Form> {
        if let Self::Knick {
            positiv, negativ, ..
        } = *self
        {
            positiv.iter().chain(negativ).nth(index)
        } else {
            None
        }
    }
    fn titel(&self, index: usize) -> String {
        let n = index + 1;
        if let Some(q) = self.knick(index) {
            return format!("{n} · α {:+.5}", q.faktor);
        }
        if let Self::Modal { daten, raum, .. } = self {
            if let Some(q) = daten[index]["relativeToFirst"]
                .as_f64()
                .filter(|_| daten[index]["frequencyHz"].is_null())
            {
                return format!("{n} · {q:.5} × f₁");
            }
            if let Some(hz) = daten[index][if *raum { "frequencyHz" } else { "hz" }].as_f64() {
                return format!("{n} · {hz:.5} Hz");
            }
        }
        format!("Form {n}")
    }
    fn vektoren(&self, index: usize) -> Result<Vec<Punkt>, String> {
        if let Some(q) = self.knick(index) {
            return Ok(q.u.clone());
        }
        let Self::Modal { daten, .. } = self else {
            return Err("Eigenform fehlt".into());
        };
        let m = daten.get(index).ok_or("Mode fehlt")?;
        serde_json::from_value(m["translationXYZ"].clone())
            .map_err(|_| "Knotenwege der Mode sind unvollständig".into())
    }
    fn bezug(&self, index: usize) -> String {
        if let Self::Knick { fall, .. } = self {
            let q = self.knick(index).unwrap();
            format!(
                "Bezug {fall} · Rest {:.2e} · {}",
                q.rest,
                if q.faktor < 0. {
                    "Lastumkehr"
                } else {
                    "elastische Verzweigung"
                }
            )
        } else {
            "Massennormierte Knotenform · Stäbe zwischen den Knoten gerade dargestellt".into()
        }
    }
}
#[derive(Default)]
pub(super) struct Auswahl {
    stand: String,
    satz: usize,
    index: usize,
    anteil: f64,
    minus: bool,
    ohne_bezug: bool,
}
impl Auswahl {
    pub fn bildtitel(&self, d: &Daten) -> String {
        let r = &d.formen[self.satz];
        format!(
            "{} · {} · Ausschlag {:.1} %",
            r.name(),
            r.titel(self.index),
            self.anteil
        )
    }
    pub fn code(&self, d: &Daten) -> String {
        format!(
            "{}|{}|{}|{}|{}",
            d.formen[self.satz].key(),
            self.index,
            self.anteil,
            self.minus,
            self.ohne_bezug
        )
    }
    pub fn aktualisieren(&mut self, d: &Daten, seite: usize) -> bool {
        if d.formen.is_empty() {
            self.stand.clear();
            return false;
        }
        let mut stand = String::new();
        for r in &d.formen {
            stand.push_str(&format!("{}|{}|{}", r.key(), r.aktiv(), r.name()));
        }
        stand.push_str(&format!("|{seite}"));
        if self.stand == stand {
            return false;
        }
        let passende = d.formen.iter().position(|f| {
            matches!(
                (seite, f),
                (8, Satz::Modal { .. }) | (18, Satz::Knick { .. })
            )
        });
        self.satz = passende.unwrap_or_else(|| self.satz.min(d.formen.len() - 1));
        let f = &d.formen[self.satz];
        self.index = f.aktiv().min(f.len() - 1);
        self.stand = stand;
        if self.anteil <= 0. {
            self.anteil = 7.;
        }
        passende.is_some()
    }
    pub fn menue(&mut self, ui: &mut Ui, d: &Daten) {
        if d.formen.len() > 1 {
            ComboBox::from_id_salt("eigen-art")
                .selected_text(d.formen[self.satz].name())
                .width(109.)
                .show_ui(ui, |ui| {
                    for (i, r) in d.formen.iter().enumerate() {
                        if ui.selectable_value(&mut self.satz, i, r.name()).changed() {
                            self.index = r.aktiv().min(r.len() - 1)
                        }
                    }
                });
        } else {
            ui.label(d.formen[self.satz].name());
        }
        let r = &d.formen[self.satz];
        ComboBox::from_id_salt("eigenform")
            .selected_text(r.titel(self.index))
            .width(148.)
            .show_ui(ui, |ui| {
                for i in 0..r.len() {
                    ui.selectable_value(&mut self.index, i, r.titel(i));
                }
            })
            .response
            .on_hover_text(r.bezug(self.index));
        ui.menu_button("Ausschlag", |ui| {
            ui.set_max_width(320.);
            ui.label(r.bezug(self.index));
            ui.add(Slider::new(&mut self.anteil, 0.5..=30.).suffix(" %"));
            ui.small(
                "Maximaler Ausschlag als Anteil der Modelldiagonale. Vorzeichen frei wählbar.",
            );
            ui.checkbox(&mut self.minus, "Richtung umkehren");
            ui.checkbox(&mut self.ohne_bezug, "Ausgangslage ausblenden");
        });
    }
}
const GRAU: Rgb = [164, 182, 193];
impl Szene {
    pub(super) fn eigen(
        &mut self,
        k: &Raum,
        d: &Daten,
        wahl: Option<&str>,
        m: &Netz,
    ) -> Result<(), String> {
        let e = &k.eigen;
        let satz = &d.formen[e.satz];
        let index = e.index;
        let u = satz.vektoren(index)?;
        let knick = satz.knick(index);
        if u.len() != m.punkte.len() || u.iter().flatten().any(|x| !x.is_finite()) {
            return Err("Eigenform passt nicht zum Netz".into());
        }
        if let Satz::Modal { offen: Some(x), .. } = satz {
            self.offen.push((*x).into());
        }
        let peak = if knick.is_some() {
            1.
        } else {
            u.iter().map(|&v| norm(v)).fold(0., f64::max)
        };
        if !peak.is_finite() || peak < 1e-14 {
            return Err("Eigenform ohne auswertbaren Ausschlag".into());
        }
        let (_, diam) = szene::grenzen(m.punkte.iter().copied());
        let faktor = diam * e.anteil * 0.01 * (if e.minus { -1. } else { 1. }) / peak;
        let q = |j: usize| plus(m.punkte[j], mal(u[j], faktor));
        let titel = format!(
            "{} · {}\n{}",
            satz.name(),
            satz.titel(index),
            satz.bezug(index)
        );
        let sichtbar: BTreeSet<_> = d
            .system
            .teile
            .iter()
            .filter(|t| k.sichtbar(t, wahl))
            .map(|t| t.id.as_str())
            .collect();
        let mut knoten = BTreeSet::<usize>::new();
        let mut namen = BTreeSet::new();
        self.bereich = Some([0., 1.]);
        for (i, (ids, _, id)) in m.schalen.iter().enumerate() {
            if !sichtbar.contains(id.as_str()) {
                continue;
            }
            knoten.extend(ids);
            if namen.insert(id) {
                self.namen.push((q(ids[0]), id.clone()))
            }
            let info = format!("{id} · Schale {i}\n{titel}");
            let key = self.teil(id, info, None);
            for j in 1..ids.len() - 1 {
                let [a, b, c] = [ids[0], ids[j], ids[j + 1]];
                let mitte3 = mal(plus(q(a), plus(q(b), q(c))), 1. / 3.);
                for (x, y, z) in [(a, b, c), (b, c, a), (c, a, b)] {
                    self.vier(
                        [q(x), mitte(q(x), q(y)), mitte3, mitte(q(x), q(z))],
                        szene::betrag(norm(u[x]) / peak),
                        key,
                    );
                }
            }
            for (&a, &b) in ids.iter().zip(ids.iter().cycle().skip(1)) {
                if !e.ohne_bezug {
                    self.linie(m.punkte[a], m.punkte[b], GRAU, key, 0.65)
                }
                self.linie(q(a), q(b), szene::DUNKEL, key, 0.7);
            }
            if k.achsen {
                if let Some(b) = m.basis(i, id) {
                    self.basis(q(ids[0]), *b, key)
                }
            }
        }
        let fein = knick.is_some();
        let schritte = if fein { 32 } else { 2 };
        for (i, (a, b, _, _, id)) in m.staebe.iter().enumerate() {
            if !sichtbar.contains(id.as_str()) {
                continue;
            }
            let (a, b) = (*a, *b);
            knoten.extend([a, b]);
            let key = self.teil(id, format!("{id} · E{i} · K{a} → K{b}\n{titel}"), None);
            if !e.ohne_bezug {
                self.linie(m.punkte[a], m.punkte[b], GRAU, key, 1.3)
            }
            let dx = minus(m.punkte[b], m.punkte[a]);
            let mut vorher = q(a);
            for n in 1..=schritte {
                let t = n as f64 / schritte as f64;
                let v = knick.map_or_else(
                    || plus(u[a], mal(minus(u[b], u[a]), t)),
                    |f| f.stabweg(m, i, t),
                );
                let hier = plus(plus(m.punkte[a], mal(dx, t)), mal(v, faktor));
                self.linie(vorher, hier, szene::betrag(norm(v) / peak), key, 3.);
                if n * 2 == schritte {
                    if namen.insert(id) {
                        self.namen.push((hier, id.clone()))
                    }
                    if k.achsen {
                        self.basis(hier, crate::stabschnitt::achsen(dx), key)
                    }
                }
                vorher = hier;
            }
        }
        for arm in &m.arme {
            if knoten.contains(&arm.ende) || knoten.contains(&arm.bezug) {
                let id = self.teil(
                    &arm.id,
                    format!("Starrarm · {} → {}", arm.id, arm.ziel),
                    None,
                );
                self.linie(q(arm.bezug), q(arm.ende), [221, 109, 32], id, 2.);
                knoten.extend([arm.bezug, arm.ende]);
            }
        }
        for j in knoten {
            let mut info = format!(
                "K{j} · {}\n{titel}\nRelative Richtung und Länge {:.6?}",
                ort(m.punkte[j]),
                mal(u[j], 1. / peak)
            );
            if let Some(q) = knick {
                info.push_str(&format!("\nDrehung {:.6?} je m", q.drehung[j]));
            }
            let key = self.teil("", info, None);
            self.marke(q(j), key, None, szene::betrag(norm(u[j]) / peak), "·");
            if !k.ohne_lager && m.lager.contains(&j) {
                self.marke(
                    m.punkte[j],
                    key,
                    None,
                    [0, 135, 105],
                    szene::lagerzeichen(m, j),
                );
            }
        }
        Ok(())
    }
}

#[cfg(test)]
pub(crate) fn eulerausschlag(m: &Netz, l: &Lauf, formen: Satz<'_>) -> f64 {
    let p = Plan::neu();
    let mut system = System::quelle(&p);
    system.teile.push(Körper {
        id: m.staebe[0].4.clone(),
        rolle: Rolle::Tragend,
        ..Default::default()
    });
    let d = Daten {
        gesamt: None,
        formen: vec![formen],
        stand: None,
        system: &system,
        p: &p,
        netz: Some(m),
        lauf: Some(l),
        probe: None,
        fall: 0,
        vorschau: false,
    };
    let mut k = Raum::default();
    k.modus = Modus::Eigen;
    assert!(k.eigen.aktualisieren(&d, 18));
    k.eigen.anteil = 10.;
    let z = Szene::neu(&k, &d, None, "");
    assert!(z.offen.is_empty());
    z.linien
        .iter()
        .flat_map(|x| x.0)
        .map(|[_, y, z]| f64::hypot(y, z))
        .fold(0., f64::max)
}

/// Referenz ohne gespeicherte Verschiebungsvektoren. Auswertung nur mit
/// dem zugehörigen, aktuell berechneten Eigenproblem.
#[derive(Clone, Debug, PartialEq, serde::Serialize, serde::Deserialize)]
#[serde(deny_unknown_fields)]
pub(super) struct Merker {
    art: String,
    key: String,
    index: usize,
    anteil: f64,
    minus: bool,
    ohne_bezug: bool,
}
impl Merker {
    pub fn gueltig(&self) -> bool {
        (0.5..=30.).contains(&self.anteil) && !self.key.is_empty()
    }
    pub fn position(&self, d: &Daten) -> crate::system::R<usize> {
        d.formen
            .iter()
            .position(|f| f.key() == self.key && self.art == f.name() && self.index < f.len())
            .ok_or_else(|| "Passende Eigenform im Fachbereich zuerst berechnen.".into())
    }
}
impl Auswahl {
    pub fn merken(&self, d: &Daten) -> crate::system::R<Merker> {
        let form = d.formen.get(self.satz).ok_or("Keine Eigenform geladen")?;
        Ok(Merker {
            art: form.name().into(),
            key: form.key().into(),
            index: self.index,
            anteil: self.anteil,
            minus: self.minus,
            ohne_bezug: self.ohne_bezug,
        })
    }
    pub fn wiederherstellen(&mut self, v: &Merker, d: &Daten) -> crate::system::R<()> {
        self.satz = v.position(d)?;
        self.index = v.index;
        self.anteil = v.anteil;
        self.minus = v.minus;
        self.ohne_bezug = v.ohne_bezug;
        Ok(())
    }
}
