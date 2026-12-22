//! Lesende Erkennung, getrennt von der fachlichen Annahme der Ergebnisse.
use super::*;
use crate::{
    anschluss::{Anschluss, Stelle},
    fem::{norm, Punkt},
    system::{kreuz, minus, plus},
};
mod eingabe;
mod kopplung;
#[derive(Default)]
pub(super) struct Vorrat {
    lauf: String,
    sohlen: Vec<String>,
    verbindung: Option<R<Vec<kopplung::Vorschlag>>>,
}
#[cfg(test)]
mod tests;

#[derive(Default, Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub(super) struct Konzept {
    beleg: String,
    material: String,
    e_gpa: f64,
    nu: Option<f64>,
    wichte: f64,
    stuetze: f64,
    leicht_bis: f64,
    trennwand: f64,
    treppe: f64,
    fenster: f64,
    tuer: f64,
    aufbau: f64,
    fall: String,
    /// Fingerabdruck der zuletzt automatisch befüllten Gruppen. Jede
    /// zwischenzeitliche Einzelbearbeitung hat Vorrang.
    automatisch: BTreeMap<String, String>,
    eingabestand: String,
    sohle: Option<Sohle>,
    abstand: Option<f64>,
    auslassen: BTreeSet<String>,
}
#[derive(Default, Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
struct Sohle {
    id: String,
    wert: crate::bettung::Bettung,
    fuehrung: bool,
    grund: String,
}

impl Konzept {
    fn stand(&self) -> String {
        hash(&(
            &self.beleg,
            &self.material,
            self.e_gpa,
            self.nu,
            self.wichte,
            self.stuetze,
            self.leicht_bis,
            self.trennwand,
            self.treppe,
            self.fenster,
            self.tuer,
            self.aufbau,
            &self.fall,
        ))
    }
    pub(super) fn aktuell(&self) -> bool {
        self.eingabestand == self.stand()
    }
    fn zuordnen(&self, t: &Bauteil) -> Ansatz {
        let mut a = start(t);
        if a.art == Art::Einzel || a.art == Art::Ohne {
            return a;
        }
        if t.art == "Wand"
            && t.fach.rolle == Rolle::Offen
            && Art::Fest.passt(t)
            && t.dicke > 0.
            && self.leicht_bis > 0.
            && t.dicke <= self.leicht_bis + 1e-8
        {
            a.art = Art::Fest;
        }
        let mut fehlt = false;
        if matches!(a.art, Art::Schale | Art::Stab) {
            let passend = t.fach.material.as_ref().is_none_or(|m| {
                m.trim().is_empty() || m.trim().eq_ignore_ascii_case(self.material.trim())
            });
            if passend {
                if a.material.is_empty() {
                    a.material = self.material.trim().into();
                }
                if t.fach.e_gpa.is_none() {
                    a.e_gpa = self.e_gpa;
                }
                if t.fach.wichte.is_none() {
                    a.wichte = self.wichte;
                }
                if t.fach.nu.is_none() {
                    if let Some(q) = self.nu {
                        a.nu = q
                    } else {
                        fehlt = true
                    }
                }
            } else if t.fach.nu.is_none() {
                fehlt = true
            }
            if let Some(b) = &mut a.stab {
                if b.hoehe_m == 0. && t.art == "Stütze" {
                    b.hoehe_m = self.stuetze;
                }
            }
        }
        if t.fach.wichte.is_none() && a.art == Art::Fest {
            a.wichte = self.trennwand;
        }
        a.g = match a.art {
            Art::Treppe => self.treppe,
            Art::Fuellung if t.art == "Fenster" => self.fenster,
            Art::Fuellung => self.tuer,
            Art::Aufbau => self.aufbau,
            _ => 0.,
        };
        if !self.fall.is_empty() {
            a.fall_g = self.fall.trim().to_owned();
        }
        if !fehlt && self.beleg.trim().len() >= 8 {
            a.beleg = self.beleg.trim().to_owned();
            if a.art == Art::Fest && t.fach.rolle == Rolle::Offen {
                a.beleg.push_str(&format!(
                    " Leichte Wand bis einschließlich {:.3} m als Linienlast.",
                    self.leicht_bis
                ));
            }
        }
        a
    }
    pub(super) fn verbinden(&self, p: &Plan, s: &mut System) -> R<Vec<String>> {
        let mut result = Vec::new();
        if let Some(b) = &self.sohle {
            result.extend(b.anwenden(p, s)?);
        }
        if let Some(d) = self.abstand {
            if !(1e-6..=5.).contains(&d) || !(8..=2048).contains(&self.beleg.trim().len()) {
                return Err("Für Versatzarme eine zulässige Länge in m und die konstruktive Grundlage angeben.".into());
            }
            let v = kopplung::suchen(s, d)?;
            let mut n = 0;
            for k in v {
                let key = k.key();
                let frei = self.auslassen.contains(&key);
                if let Some(a) = k.arm.as_ref().filter(|_| !frei) {
                    s.arme.push(a.clone());
                    n += 1;
                }
                result.push(format!(
                    "{}{}",
                    k.info,
                    if frei { " · nicht übernommen" } else { "" }
                ));
            }
            if n > 0 {
                s.anker()?;
                let grund = format!(
                    "{n} starre Versatzarme bis {d:.4} m · Kraft und Moment am Bezugsknoten. {}",
                    self.beleg.trim()
                );
                s.annahmen.push(' ');
                s.annahmen.push_str(&grund);
                result.push(grund);
            } else {
                result.push("Keine zusätzlichen eindeutigen Versatzarme im Suchbereich.".into());
            }
        }
        Ok(result)
    }
}
impl Vorlage {
    pub(super) fn erkennen(&mut self, p: &Plan, s: &System) -> String {
        let neu = self.konzept.is_none();
        let k = self.konzept.get_or_insert_with(Konzept::default);
        let mut dinge = BTreeMap::new();
        let (mut tragend, mut zuordnung, mut offen, mut manuell) = (0, 0, 0, 0);
        for (id, g) in &mut self.gruppen {
            let Some(t) = g
                .ids
                .first()
                .and_then(|i| p.index(i))
                .and_then(|j| p.teile.get(j))
            else {
                continue;
            };
            let sign = hash(&(&g.ansatz, g.gewaehlt));
            let frei = match k.automatisch.get(id) {
                Some(a) => a == &sign,
                None => !g.gewaehlt && g.ansatz == start(t),
            };
            if frei {
                g.ansatz = k.zuordnen(t);
                g.gewaehlt = g.ansatz.art != Art::Einzel && g.ansatz.pruefen(t).is_ok();
                dinge.insert(id.clone(), hash(&(&g.ansatz, g.gewaehlt)));
            } else {
                manuell += g.ids.len()
            }
            if matches!(g.ansatz.art, Art::Schale | Art::Stab) {
                tragend += g.ids.len()
            }
            if g.gewaehlt {
                zuordnung += g.ids.len()
            } else {
                offen += g.ids.len()
            }
        }
        k.automatisch = dinge;
        k.eingabestand = k.stand();
        let geschuetzt = p.teile.len().saturating_sub(zuordnung + offen);
        let skizze = self.skizze(p, s);
        if neu && !self.fuss.wand && !self.fuss.stab {
            if let Some(h) = skizze
                .teile
                .iter()
                .filter(|t| t.rolle == Rolle::Tragend)
                .flat_map(Körper::eckpunkte)
                .map(|p| p[2])
                .min_by(f64::total_cmp)
            {
                self.fuss.hoehe = h;
            }
        }
        format!("{} Ebenen · {tragend} mögliche Tragglieder · {zuordnung} schlüssige Gruppenzuordnungen · {offen} offen oder zurückgestellt. {manuell} manuell eingestellte Positionen beibehalten, {geschuetzt} weitere außerhalb der Gruppen. Die erste 3D-Ansicht zeigt die Geometrie aller Vorschläge. Erst die gemeinsame Vorschau berücksichtigt Auswahl, Lasten und Lager.",p.geschosse.len())
    }
    pub(super) fn skizze(&self, p: &Plan, s: &System) -> System {
        self.koerper(p, s, false)
    }
    fn koerper(&self, p: &Plan, s: &System, gewaehlt: bool) -> System {
        let mut q = System::quelle(p);
        q.regeln(p);
        let mut r = s.clone();
        let mut zuordnung = BTreeMap::new();
        for g in self.gruppen.values().filter(|g| !gewaehlt || g.gewaehlt) {
            for id in &g.ids {
                zuordnung.insert(id.as_str(), &g.ansatz);
            }
        }
        let quelle = q
            .teile
            .into_iter()
            .map(|t| (t.id.clone(), t))
            .collect::<BTreeMap<_, _>>();
        for t in &mut r.teile {
            let Some(a) = zuordnung.get(t.id.as_str()) else {
                continue;
            };
            let Some(u) = quelle.get(&t.id) else { continue };
            match a.art {
                Art::Stab | Art::Schale => {
                    if p.index(&t.id)
                        .is_none_or(|i| p.teile[i].fach.rolle == Rolle::Nichttragend)
                    {
                        continue;
                    }
                    let alte_bettung = t.bettung.clone();
                    *t = u.clone();
                    t.bettung = alte_bettung;
                    t.rolle = Rolle::Tragend;
                    if let Some(b) = &a.stab {
                        t.h = b.hoehe_m;
                        t.gelenke = Some(b.gelenke);
                        t.versatz = Some(b.versatz);
                    }
                    t.grund = format!("Geometrievorschlag · {} · {}", a.art.name(), a.beleg);
                }
                Art::Einzel => {}
                _ => {
                    if t.rolle != Rolle::Tragend {
                        t.rolle = Rolle::Nichttragend;
                    }
                }
            }
        }
        // q.regeln dient nur der Bauteilgeometrie. Zufällige Einspannungen
        // am tiefsten Punkt werden niemals aus q in den Entwurf kopiert.
        r.bestaetigt.clear();
        r
    }
}

fn kann_sohle(p: &Plan, s: &System) -> Vec<String> {
    let mut ids = s
        .teile
        .iter()
        .filter(|t| {
            !t.gesperrt
                && t.rolle == Rolle::Tragend
                && t.flaeche
                && t.bogen.is_none()
                && !s.profile.contains_key(&t.id)
                && p.index(&t.id)
                    .is_some_and(|j| matches!(p.teile[j].art.as_str(), "Gründung" | "Decke"))
        })
        .filter_map(|t| {
            let v = t.eckpunkte();
            let z = v.first()?[2];
            v.iter()
                .all(|a| (a[2] - z).abs() < 1e-7)
                .then_some((z, t.id.clone()))
        })
        .collect::<Vec<_>>();
    ids.sort_by(|x, y| x.0.total_cmp(&y.0).then(x.1.cmp(&y.1)));
    ids.into_iter().map(|a| a.1).collect()
}
impl Sohle {
    fn anwenden(&self, p: &Plan, s: &mut System) -> R<Vec<String>> {
        let b = &self.wert;
        if !(0.001..=1e7).contains(&b.ks)
            || !(8..=2048).contains(&b.quelle.trim().len())
            || b.setzung_mm.is_some_and(|x| !(0.0001..=1e5).contains(&x))
            || b.grenze_kpa.is_some_and(|x| !(0.001..=1e8).contains(&x))
        {
            return Err(
                "Bettung · Modul, Gutachten und gegebenenfalls positive Grenzwerte belegen.".into(),
            );
        }
        if b.nur_druck && s.iteration.is_none() {
            return Err("Bettung nur auf Druck benötigt die kontrollierte nichtlineare Berechnung. Zuerst Lastschritte und Toleranzen einstellen.".into());
        }
        if !s.lager.is_empty()
            || !s.linienlager.is_empty()
            || !s.auflagerflaechen.is_empty()
            || s.teile.iter().any(|t| t.bettung.is_some())
        {
            return Err("Bestehende Auflager oder Bettungen · Ergänzungen im Einzelmodell prüfen, zweiten Gesamtansatz abwählen.".into());
        }
        if !kann_sohle(p, s).contains(&self.id) {
            return Err(
                "Eine waagrechte tragende Gründungsplatte aus der aktuellen Auswahl wählen.".into(),
            );
        }
        let mut meldung = vec![format!(
            "{} · Bettungsmodul {:.3} MN/m³ · {} · {}",
            self.id,
            b.ks,
            if b.nur_druck {
                "nur Druck"
            } else {
                "zweiseitig linear"
            },
            b.quelle
        )];
        let t = s
            .teile
            .iter_mut()
            .find(|t| t.id == self.id)
            .ok_or("Gründung fehlt.")?;
        let e = t.eckpunkte();
        t.bettung = Some(b.clone());
        if self.fuehrung {
            if !(8..=2048).contains(&self.grund.trim().len()) {
                return Err("Die tatsächliche Abtragung horizontaler Kräfte und des Torsionsmoments begründen.".into());
            }
            let a = *e
                .iter()
                .min_by(|a, b| a[0].total_cmp(&b[0]).then(a[1].total_cmp(&b[1])))
                .ok_or("Plattenecke fehlt.")?;
            let c = *e
                .iter()
                .max_by(|b, c| norm(minus(**b, a)).total_cmp(&norm(minus(**c, a))))
                .ok_or("Zweite Plattenecke fehlt.")?;
            let d = minus(c, a);
            let richtung = usize::from(d[0].abs() >= d[1].abs());
            if norm(d) < 1e-4 {
                return Err("Platte ohne wirksamen horizontalen Hebelarm.".into());
            }
            let mut fix = [false; 6];
            fix[0] = true;
            fix[1] = true;
            s.lager.push(crate::system::Lager {
                ort: a,
                fix,
                ..Default::default()
            });
            fix = [false; 6];
            fix[richtung] = true;
            s.lager.push(crate::system::Lager {
                ort: c,
                fix,
                ..Default::default()
            });
            meldung.push(format!("Horizontale Halterung in X und Y bei {a:.4?} m, {} bei {c:.4?} m. Drehungen frei. {}",["X","Y"][richtung],self.grund));
        } else {
            meldung.push("Noch keine horizontale Halterung. Seitlichen Lastabtrag vor der Berechnung gesondert ansetzen.".into())
        }
        for g in &meldung {
            s.annahmen.push(' ');
            s.annahmen.push_str(g);
        }
        Ok(meldung)
    }
}
