use super::*;
use geometrie::{dachfelder, innen, mitte, nah};
mod kennwerte;
pub(super) const RICHTUNG: [&str; 4] = ["+X", "−X", "+Y", "−Y"];
const CODE: [&str; 4] = ["XP", "XM", "YP", "YM"];
pub(super) const ZONEN: [&str; 11] = ["A", "B", "C", "D", "E", "F", "G", "H", "I", "J", "F tief"];
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub(super) struct Daten {
    pub beleg: String,
    pub grenzen: String,
    pub innenbeleg: String,
    pub projekt: bool,
    pub wirksam: Option<f64>,
    pub faktoren: Faktoren,
    pub richtung: [Richtung; 4],
}
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub(super) struct Richtung {
    pub qp: Option<f64>,
    pub qi: Option<f64>,
    pub zi: Option<f64>,
    pub profil: Option<Profil>,
    pub innen: [Option<f64>; 2],
    pub beleg: String,
    pub varianten: Vec<Variante>,
}
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub(super) struct Variante {
    pub name: String,
    pub werte: BTreeMap<String, Tafel>,
    pub lokal: Vec<Lokal>,
}
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub(super) struct Tafel {
    pub cpe: [Option<f64>; 11],
    pub unterseite: Option<f64>,
}
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub(super) struct Lokal {
    pub id: String,
    pub von: XY,
    pub bis: XY,
    pub cpe: Option<f64>,
    pub name: String,
}
impl Lokal {
    fn aktiv(&self, id: &str, q: XY) -> bool {
        self.id == id && (0..2).all(|a| q[a] > self.von[a] && q[a] < self.bis[a])
    }
}
#[derive(Clone, Debug, Serialize)]
pub(super) struct Druck {
    pub cpe: f64,
    pub cpi: Option<f64>,
    pub unten: Option<f64>,
    pub ze: f64,
    pub zi: f64,
    pub qp_e: f64,
    pub qp_i: f64,
    pub we: f64,
    pub wi: f64,
}
struct Mass {
    a: usize,
    vorzeichen: f64,
    b: f64,
    d: f64,
    h: f64,
    e: f64,
    start: f64,
    quer: XY,
}
impl Mass {
    fn neu(dach: &Dach, grund: f64, r: usize) -> R<Self> {
        let a = r / 2;
        let vorzeichen = if r % 2 == 0 { 1. } else { -1. };
        let b = dach.groesse(1 - a);
        let d = dach.groesse(a);
        let h = dach.oben() - grund;
        let e = b.min(2. * h);
        let start = dach.mass(a)[r % 2];
        let quer = dach.mass(1 - a);
        fordern(h>0.&&h<15.&&h/d<=5.&&b>EPS,
        format!("{} · Gebäudehöhe unter 15 m, h/d ≤ 5 und statisch anwendbarer Strukturbeiwert 1 erforderlich.",dach.name))?;
        Ok(Self {
            a,
            vorzeichen,
            b,
            d,
            h,
            e,
            start,
            quer,
        })
    }
    fn tiefe(&self, q: XY) -> f64 {
        (q[self.a] - self.start) * self.vorzeichen
    }
    fn querabstand(&self, q: XY) -> f64 {
        (q[1 - self.a] - self.quer[0]).min(self.quer[1] - q[1 - self.a])
    }
    fn streifen(&self, d: &Dach) -> [Vec<f64>; 2] {
        let mut v: [Vec<f64>; 2] = [vec![], vec![]];
        let e = self.e;
        v[self.a].extend([
            self.start + self.vorzeichen * e / 10.,
            self.start + self.vorzeichen * e / 2.,
        ]);
        v[1 - self.a].extend([self.quer[0] + e / 4., self.quer[1] - e / 4.]);
        if d.form.sattel() && d.form.achse() == self.a {
            v[self.a].push(d.first + self.vorzeichen * e / 10.);
        }
        v
    }
    fn dachzone(&self, d: &Dach, q: XY) -> usize {
        let l = self.tiefe(q);
        let e = self.e;
        if d.form.sattel() && d.form.achse() == self.a {
            let abstand = (q[self.a] - d.first) * self.vorzeichen;
            if abstand >= 0. {
                return if abstand < e / 10. { 9 } else { 8 };
            }
        }
        if l < e / 10. {
            if self.querabstand(q) >= e / 4. {
                6
            } else if d.form.pult()
                && self.a != d.form.achse()
                && (q[1 - self.a] - mitte(self.quer)) * d.alpha < 0.
            {
                10
            } else {
                5
            }
        } else if l < e / 2. || (d.form.pult() || d.form.sattel()) && d.form.achse() == self.a {
            7
        } else {
            8
        }
    }
    fn wandzone(&self, n: XY, q: XY) -> usize {
        let x = n[self.a] * self.vorzeichen;
        if x < -0.5 {
            3
        } else if x > 0.5 {
            4
        } else if self.tiefe(q) < self.e / 5. {
            0
        } else if self.tiefe(q) < self.e {
            1
        } else {
            2
        }
    }
    fn hoehen(&self) -> Vec<f64> {
        if self.h <= self.b {
            return vec![self.h];
        }
        let mut z = vec![self.b];
        if self.h > 2. * self.b {
            let n = ((self.h - 2. * self.b) / self.b).ceil().clamp(1., 60.) as usize;
            z.extend((1..=n).map(|k| self.b + (self.h - 2. * self.b) * k as f64 / n as f64));
        }
        z.push(self.h);
        z
    }
}

struct Ansatzwind<'a> {
    lage: &'a Richtung,
    variante: &'a Variante,
    innen: f64,
    benutzt: BTreeSet<usize>,
}
impl Ansatzwind<'_> {
    fn druck(
        &mut self,
        d: &Dach,
        id: &str,
        p: XY,
        zone: usize,
        ze: f64,
        auskragend: bool,
    ) -> R<(String, Druck)> {
        let r = self.lage;
        let zi = positiv(r.zi, "Bezugshöhe innen zi [m]")?;
        let (qp_e, mut qp_i) = if let Some(v) = &r.profil {
            fordern(
                r.qp.is_none() && r.qi.is_none(),
                "Profil und direkte Geschwindigkeitsdrücke nicht mischen.",
            )?;
            (v.druck(ze)?, v.druck(zi)?)
        } else {
            (
                positiv(r.qp, "qp außen [kN/m²]")?,
                positiv(r.qi, "qp innen [kN/m²]")?,
            )
        };
        let tafel = self
            .variante
            .werte
            .get(&d.id)
            .ok_or_else(|| format!("{} · Drucktafel fehlt.", d.name))?;
        let mut label = ZONEN[zone].to_string();
        let mut cpe = tafel.cpe[zone];
        let mut lokal = false;
        for (i, u) in self
            .variante
            .lokal
            .iter()
            .enumerate()
            .filter(|(_, u)| u.aktiv(id, p))
        {
            fordern(
                !lokal,
                format!("{id} · Projektdruckfelder überschneiden sich."),
            )?;
            lokal = true;
            self.benutzt.insert(i);
            cpe = u.cpe;
            label = format!("{} · {}", label, u.name);
        }
        let cpe = zahl(cpe, &format!("{} · Zone {label} · cpe", d.name), -20., 20.)?;
        let cpi = (!auskragend).then_some(self.innen);
        let unten = if auskragend {
            label += " · Überstand";
            qp_i = qp_e;
            Some(zahl(
                tafel.unterseite,
                &format!("{} · cpe unter Überstand", d.name),
                -20.,
                20.,
            )?)
        } else {
            None
        };
        let we = qp_e * cpe;
        let wi = qp_i * unten.unwrap_or(self.innen);
        Ok((
            label,
            Druck {
                cpe,
                cpi,
                unten,
                ze,
                zi: if auskragend { ze } else { zi },
                qp_e,
                qp_i,
                we,
                wi,
            },
        ))
    }
}

pub(super) fn bilder(e: &Eingabe, h: &Haus, w: &Daten) -> R<Vec<Bild>> {
    beleg(&w.beleg, &e.land, "Windstandort und Windprofil")?;
    beleg(
        &w.grenzen,
        &e.land,
        "Torsion, Reibung, Dynamik und Druckzonen",
    )?;
    beleg(
        &w.innenbeleg,
        &e.land,
        "Gebäudeöffnungen und gleichzeitiger Innendruck",
    )?;
    if !w.projekt {
        fordern(e.land=="DE"&&e.daecher.len()==1,"DIN-Windtafel nur bei einem rechteckigen Einzelgebäude in DE. Für AT und Anbau Projektzonen erforderlich.")?;
        let d = &e.daecher[0];
        let s = &h.schnitt[0];
        let a = d.groesse(0) * d.groesse(1);
        fordern(nah(geometrie::flaeche(&s.ring).abs(),a)&&nah(geometrie::flaeche(&d.ring).abs(),a),
            "DIN-Windtafel nur bei Rechteck ohne Überstände oder Rücksprünge. Projektzonen erforderlich.")?;
        zahl(
            w.wirksam,
            "Maßgebende Lasteinflussfläche A für cpe,10 [m²]",
            10.,
            1e8,
        )?;
        if d.form.sattel() {
            fordern(
                nah(d.first, mitte(d.mass(d.form.achse()))),
                "Unsymmetrisches Satteldach mit eigenen Projektzonen belegen.",
            )?
        }
    }
    let mut out = vec![];
    for (r, lage) in w.richtung.iter().enumerate() {
        let text = RICHTUNG[r];
        beleg(
            &lage.beleg,
            &e.land,
            &format!("Wind nach {text} · Quelle und Einordnung"),
        )?;
        let unten = zahl(lage.innen[0], "cpi untere Stellung", -10., 10.)?;
        let oben = zahl(lage.innen[1], "cpi obere Stellung", -10., 10.)?;
        fordern(unten <= oben, "Innendruckstellungen aufsteigend angeben.")?;
        let mut innen = vec![unten];
        if !nah(unten, oben) {
            innen.push(oben)
        }
        let masse = e
            .daecher
            .iter()
            .map(|d| Mass::neu(d, h.boden, r))
            .collect::<R<Vec<_>>>()?;
        let bereit;
        let varianten = if w.projekt {
            fordern((1..=12).contains(&lage.varianten.len()),format!("Wind nach {text} · Eine bis zwölf gleichzeitige Außendruckverteilungen belegen."))?;
            &lage.varianten
        } else {
            fordern(
                lage.varianten.is_empty(),
                "Eigene Drucktafeln nur im Projektverfahren verwenden.",
            )?;
            bereit = kennwerte::din(&e.daecher[0], &masse[0])?;
            &bereit
        };
        let mut namen = BTreeSet::new();
        for (j, variante) in varianten.iter().enumerate() {
            fordern(!variante.name.trim().is_empty()&&namen.insert(&variante.name)
                &&variante.werte.len()==e.daecher.len()&&variante.lokal.len()<=40,
                "Außendruckverteilungen eindeutig benennen und alle Dächer zuordnen. Maximal 40 lokale Ergänzungen je Stellung.")?;
            for lokal in &variante.lokal {
                fordern(
                    !lokal.name.trim().is_empty()
                        && (0..2).all(|i| {
                            lokal.von[i] < lokal.bis[i]
                                && lokal.von[i].abs() < 1e5
                                && lokal.bis[i].abs() < 1e5
                        }),
                    "Lokale Druckzone mit Namen und aufsteigenden Grenzen angeben.",
                )?;
            }
            for (k, &cpi) in innen.iter().enumerate() {
                let name = format!("W-{}-{:02}-{}", CODE[r], j + 1, k + 1);
                let mut bild = Bild::neu(
                    name,
                    format!("Wind nach {text} · {} · cpi = {cpi:.3}", variante.name),
                    true,
                );
                bild.rechenweg.push(format!("{} · we = qp(ze) cpe · wi = qp(zi) cpi · w = we − wi. Positiver Wert drückt nach innen. Überstand mit äußerem Unterseitendruck.",quelle(&e.land,true)?));
                bild.rechenweg.push(if w.projekt{"Gekoppelte Projektdrucktafel je Richtung. Zonen im achsparallelen Bezugsrechteck auf die tatsächliche Gebäudehülle beschnitten. Abweichungen gemäß Einzelbeleg.".into()}else{"DIN NA.1 · Tabellen 7.2 bis 7.4 · cpe,10 für die Gesamttragwirkung · keine Korrelationsabminderung.".into()});
                let mut q = Ansatzwind {
                    lage,
                    variante,
                    innen: cpi,
                    benutzt: BTreeSet::new(),
                };
                let mut parallel = 0.;
                let mut quer = 0.;
                for (i, d) in e.daecher.iter().enumerate() {
                    let m = &masse[i];
                    let schnitt = &h.schnitt[i];
                    bild.rechenweg.push(format!("{} · b = {:.4} m · d = {:.4} m · h = {:.4} m · h/d = {:.4} · e = min(b,2h) = {:.4} m",d.name,m.b,m.d,m.h,m.h/m.d,m.e));
                    let mut extra = m.streifen(d);
                    for l in variante.lokal.iter().filter(|l| l.id == d.id) {
                        for a in 0..2 {
                            extra[a].extend([l.von[a], l.bis[a]])
                        }
                    }
                    dachfelder(d, schnitt, &extra, 0, |p, ecken, transfer| {
                        let zone = m.dachzone(d, p);
                        let (label, druck) =
                            q.druck(d, &d.id, p, zone, m.h, !innenpunkt(p, schnitt))?;
                        bild.ergaenzen(Feld {
                            dach: d.id.clone(),
                            bereich: label,
                            bezug: d.id.clone(),
                            ecken,
                            werte: [druck.we - druck.wi; 2],
                            richtung: d.normalkraft(p),
                            transfer,
                            aussen: Some(druck),
                            flaeche: 0.,
                        })
                    })?;
                    if !bild
                        .zonen
                        .iter()
                        .any(|f| f.dach == d.id && matches!(f.transfer, Kanal::Wand { .. }))
                    {
                        return Err(format!("{} · Die Fassadenzonen und ihre Lastweiterleitung fehlen. Ein Dachlastbild allein darf nicht als Gebäudewind angesetzt werden.",d.name));
                    }
                }
                fordern(
                    q.benutzt.len() == variante.lokal.len(),
                    "Lokale Druckzone ohne passende Dach- oder Wandfläche.",
                )?;
                for feld in &bild.zonen {
                    if feld.richtung[r / 2].abs() > 1. - EPS {
                        quer += feld.flaeche
                    } else {
                        parallel += feld.flaeche
                    }
                }
                fordern(
                    quer > 0. && parallel <= 4. * quer + EPS,
                    "Reibung nach 5.3(4) nicht vernachlässigbar. Zusatznachweis erforderlich.",
                )?;
                bild.rechenweg.push(format!("5.3(4) · A∥ einschließlich geneigter Flächen = {parallel:.4} m² ≤ 4 × {quer:.4} m². Strukturbeiwert 1 nur im bestätigten Anwendungsbereich."));
                fordern(
                    bild.druck_max > EPS,
                    "Windstellung ohne resultierende Drücke.",
                )?;
                out.push(bild);
            }
        }
    }
    Ok(out)
}
fn innenpunkt(p: XY, s: &Schnitt) -> bool {
    innen(p, &s.ring)
}
