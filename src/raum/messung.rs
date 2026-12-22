//! Einen realen FE-Ort beim Fallwechsel verfolgen. Gespeichert werden
//! Kennung, Netzbezug und Ort. Die Zahlen kommen immer aus dem aktuellen Lauf.
use super::*;
use crate::{
    stabschnitt,
    system::{hash, R},
};
use extrem::Ort;
use serde::{Deserialize, Serialize};

#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub(super) enum Stelle {
    Knoten(usize),
    Schale(usize),
    Schnitt(usize, f64), // Element und Station ab Bauteilanfang
    Ende(usize, bool),   // ausschließlich Endwerte, B = true
    Feld(usize, f64),    // Element und x/L
    Reaktion(usize),     // Knotennummer, nicht Index in der Lagerliste
    Boden(usize),
}
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub(super) struct Merker {
    stelle: Stelle,
    netz: String,
    achse: usize,
}
fn netzcode(m: &Netz) -> String {
    hash(&(&m.punkte, &m.staebe, &m.schalen, &m.lager))
}
impl Merker {
    pub fn passt(&self, modus: Modus, nur_knoten: bool, enden: bool) -> bool {
        self.achse < 6 && self.stelle.passt(modus, nur_knoten, enden)
    }
    pub fn laden(&self, d: &Daten, modus: Modus) -> R<Messung> {
        let m = d.netz.ok_or("Netz für die Messstelle fehlt.")?;
        if self.netz != netzcode(m) {
            return Err(
                "Die FE-Zuordnung der Messstelle hat sich geändert. Nur die Kamera verwenden."
                    .into(),
            );
        }
        let liste = self.stelle.lesen(d, modus, self.achse)?;
        Ok(Messung {
            stelle: Some(self.stelle),
            liste,
            modus: Some((modus, self.achse)),
            ..Default::default()
        })
    }
    pub fn achse(&self) -> usize {
        self.achse
    }
}
fn entlang(p: &[Punkt], a: usize, b: usize, t: f64) -> Punkt {
    plus(p[a], mal(minus(p[b], p[a]), t))
}
fn stabtext(v: [f64; 6]) -> String {
    let [n, vy, vz, mt, my, mz] = v;
    format!("N {n:.5} · Vy {vy:.5} · Vz {vz:.5} kN\nMt {mt:.5} · My {my:.5} · Mz {mz:.5} kNm")
}
impl Stelle {
    fn passt(self, modus: Modus, nur_knoten: bool, enden: bool) -> bool {
        match (self, modus) {
            (Self::Knoten(_), Modus::U(_) | Modus::Drehung(_))
            | (Self::Schale(_), Modus::Schale(_))
            | (Self::Ende(_, _), Modus::Stab(_))
            | (Self::Reaktion(_), Modus::Reaktion)
            | (Self::Boden(_), Modus::Sohldruck | Modus::Setzung) => true,
            (Self::Feld(_, t), Modus::U(_)) => !nur_knoten && (0. ..=1.).contains(&t),
            (Self::Schnitt(_, x), Modus::Stab(_)) => !enden && x.is_finite() && x >= 0.,
            _ => false,
        }
    }
    pub(super) fn lesen(self, d: &Daten, modus: Modus, achse: usize) -> R<Vec<Ort>> {
        let m = d.netz.ok_or("Netz fehlt")?;
        let l = d.lauf.ok_or("Gesamtlauf fehlt")?;
        if !self.passt(modus, false, false)
            || achse >= 6
            || l.faelle.is_empty()
            || l.faelle.len() != m.faelle.len()
        {
            return Err("Fall oder Messgröße nicht zugeordnet.".into());
        }
        let boden = if modus.boden() {
            Some(boden::netz(d.system, m)?)
        } else {
            None
        };
        let reihe = if let Self::Schnitt(i, _) = self {
            let name = &m.staebe.get(i).ok_or("Stab fehlt")?.4;
            let ids = m
                .staebe
                .iter()
                .enumerate()
                .filter_map(|(j, a)| (&a.4 == name).then_some(j))
                .collect::<Vec<_>>();
            let t = d
                .system
                .teile
                .iter()
                .find(|t| t.id == *name)
                .ok_or("Bauteil fehlt")?;
            Some(stabschnitt::auswerten(t, m, l, &ids)?)
        } else {
            None
        };
        let lager = if let Self::Reaktion(i) = self {
            Some(m.lager.iter().position(|&q| q == i).ok_or("Lager fehlt")?)
        } else {
            None
        };
        let mut liste = Vec::with_capacity(m.faelle.len());
        for (fall, f) in l.faelle.iter().enumerate() {
            let q = match (self, modus) {
                (Self::Knoten(i), Modus::U(_) | Modus::Drehung(_)) => {
                    let ort = *m.punkte.get(i).ok_or("Knoten fehlt")?;
                    let u = f.u[i];
                    let phi = f.drehung[i];
                    let wert = match modus {
                        Modus::U(j) => biegelinie::wert(u, j),
                        Modus::Drehung(j) => phi[j],
                        _ => unreachable!(),
                    };
                    Ort {
                        wert,
                        fall,
                        ort,
                        u,
                        id: None,
                        text: format!("K{i}"),
                        info: format!("u XYZ {u:.6?} mm\nφ XYZ {phi:.7?} rad"),
                    }
                }
                (Self::Feld(i, t), Modus::U(j)) => {
                    let &(a, b, _, _, ref name) = m.staebe.get(i).ok_or("Stab fehlt")?;
                    let linie = biegelinie::Linie::neu(m, f, fall, i)
                        .ok_or("Kein belegter Feldweg für diese Stelle.")?;
                    let u = linie.u(t);
                    Ort {
                        wert: biegelinie::wert(u, j),
                        fall,
                        id: Some(name.clone()),
                        ort: entlang(&m.punkte, a, b, t),
                        u,
                        text: format!("{name} · E{i} · {:.5} m ab K{a}", t * linie.laenge),
                        info: format!("Feldweg · u XYZ {u:.6?} mm"),
                    }
                }
                (Self::Schale(i), Modus::Schale(j)) => schalen::lesen(m, f, i, j)
                    .ok_or("Schale oder Vergleichswert fehlt.")?
                    .ort(m, f, fall, i, j),
                (Self::Schnitt(i, x), Modus::Stab(j)) => {
                    let (a, b, _, _, name) = &m.staebe[i];
                    let h = &reihe.as_ref().unwrap().cases[fall];
                    if h.case != m.faelle[fall] {
                        return Err("Schnitt und globaler Fall weichen ab.".into());
                    }
                    let station = h
                        .samples
                        .iter()
                        .find(|s| s.element_index == i && s.x_m == x)
                        .ok_or("Station fehlt im zugehörigen Fall.")?;
                    let start = h.samples.iter().find(|s| s.element_index == i).unwrap().x_m;
                    let len = norm(minus(m.punkte[*a], m.punkte[*b]));
                    let t = ((x - start) / len).clamp(0., 1.);
                    let seite = match station.side {
                        "left" => "von links",
                        "right" => "von rechts",
                        _ => "im Element",
                    };
                    Ort {
                        wert: station.values[j],
                        fall,
                        id: Some(name.clone()),
                        ort: entlang(&m.punkte, *a, *b, t),
                        u: entlang(&f.u, *a, *b, t),
                        text: format!("{name} · E{i} · x = {x:.5} m · {seite}"),
                        info: stabtext(station.values),
                    }
                }
                (Self::Ende(i, ende), Modus::Stab(j)) => {
                    let &(a, b, _, _, ref name) = m.staebe.get(i).ok_or("Stab fehlt")?;
                    let k = if ende { b } else { a };
                    let v = std::array::from_fn(|n| {
                        if ende {
                            f.enden[i][6 + n]
                        } else {
                            -f.enden[i][n]
                        }
                    });
                    Ort {
                        wert: v[j],
                        fall,
                        id: Some(name.clone()),
                        ort: m.punkte[k],
                        u: f.u[k],
                        text: format!(
                            "{name} · E{i} · {}",
                            if ende {
                                "B · von links"
                            } else {
                                "A · von rechts"
                            }
                        ),
                        info: stabtext(v),
                    }
                }
                (Self::Reaktion(i), Modus::Reaktion) => {
                    let r = f.lager[lager.unwrap()];
                    Ort {
                        wert: r[achse],
                        fall,
                        id: None,
                        ort: m.punkte[i],
                        u: f.u[i],
                        text: format!("Lager K{i}"),
                        info: format!(
                            "Global · R XYZ {:.5?} kN\nM XYZ {:.5?} kNm",
                            &r[..3],
                            &r[3..]
                        ),
                    }
                }
                (Self::Boden(i), _) => {
                    let k = boden
                        .as_ref()
                        .and_then(|b| b.get(&i))
                        .ok_or("Bettung fehlt")?;
                    let v = k
                        .wert(f, modus, m.familie(fall))
                        .ok_or("Bettungsreaktion widersprüchlich")?;
                    Ort {
                        wert: v.wert,
                        fall,
                        id: Some(k.name.into()),
                        ort: m.punkte[i],
                        u: f.u[i],
                        text: format!("{} · K{i}", k.name),
                        info: k.info(&v, modus),
                    }
                }
                _ => return Err("Messstelle nicht für diese Ansicht verfügbar.".into()),
            };
            if !q.wert.is_finite() || q.u.iter().chain(q.ort.iter()).any(|x| !x.is_finite()) {
                return Err("Ungültige Zahl am Messpunkt.".into());
            }
            liste.push(q);
        }
        Ok(liste)
    }
}

#[derive(Default)]
pub(super) struct Messung {
    stelle: Option<Stelle>,
    liste: Vec<Ort>,
    modus: Option<(Modus, usize)>,
    filter: String,
}
impl Messung {
    pub fn merken(&self, d: &Daten) -> Option<Merker> {
        Some(Merker {
            stelle: self.stelle?,
            netz: netzcode(d.netz?),
            achse: self.modus?.1,
        })
    }
    pub fn anwaehlen(&mut self, stelle: Option<Stelle>) {
        *self = Self {
            stelle,
            ..Default::default()
        };
    }
}
impl Raum {
    pub(super) fn messmenue(&mut self, ui: &mut Ui, d: &Daten, index: &mut usize) {
        let (Some(m), Some(stelle)) = (d.netz, self.messung.stelle) else {
            return;
        };
        if !stelle.passt(self.modus, self.nur_knoten, self.enden) {
            return;
        }
        ui.menu_button("Messstelle", |ui| {
            ui.set_width(ui.ctx().screen_rect().width().min(348.) - 18.);
            if self.modus == Modus::Reaktion {
                ui.horizontal_wrapped(|ui| {
                    for (i, k) in extrem::LAGER.iter().enumerate() {
                        ui.selectable_value(&mut self.spitzen.reaktion, i, *k);
                    }
                });
            }
            if self.messung.modus != Some((self.modus, self.spitzen.reaktion)) {
                ui.ctx().request_repaint();
                return;
            }
            let liste = &self.messung.liste;
            let Some(q) = liste.get(*index) else { return };
            ui.strong(&q.text);
            ui.label(ort(q.ort));
            ui.label(format!(
                "{} · {:.6} · {}",
                m.faelle[q.fall],
                q.wert,
                self.spitzen.einheit(self.modus)
            ));
            ui.small(&q.info);
            ui.separator();
            ui.add(
                TextEdit::singleline(&mut self.messung.filter)
                    .hint_text("Fall oder Gruppe filtern")
                    .desired_width(f32::INFINITY),
            );
            let wort = self.messung.filter.trim().to_lowercase();
            let zeilen: Vec<_> = liste
                .iter()
                .filter_map(|o| {
                    let fall = &m.faelle[o.fall];
                    let gruppe = m.familie(o.fall);
                    let name = if gruppe.is_empty() {
                        fall.clone()
                    } else {
                        format!("{fall} · {gruppe}")
                    };
                    (wort.is_empty() || name.to_lowercase().contains(&wort)).then_some((o, name))
                })
                .collect();
            if zeilen.is_empty() {
                ui.small("Kein Fall passt zum Filter.");
                return;
            }
            ui.small(format!(
                "{} von {} Fällen · Bereich der Liste",
                zeilen.len(),
                liste.len()
            ));
            let min = zeilen
                .iter()
                .min_by(|a, b| a.0.wert.total_cmp(&b.0.wert))
                .unwrap();
            let max = zeilen
                .iter()
                .max_by(|a, b| a.0.wert.total_cmp(&b.0.wert))
                .unwrap();
            ui.horizontal_wrapped(|ui| {
                for (typ, (p, n)) in [("Min", min), ("Max", max)] {
                    if ui
                        .button(format!("{typ}   {:.5}", p.wert))
                        .on_hover_text(n)
                        .clicked()
                    {
                        *index = p.fall;
                        ui.close_menu();
                    }
                }
            });
            ScrollArea::vertical()
                .max_height(207.)
                .id_salt("messfaelle")
                .show(ui, |ui| {
                    for (p, n) in zeilen {
                        if ui
                            .selectable_label(p.fall == *index, format!("{:.6}   ·   {n}", p.wert))
                            .on_hover_text(&p.info)
                            .clicked()
                        {
                            *index = p.fall;
                            ui.close_menu();
                        }
                    }
                });
        })
        .response
        .on_hover_text("Fälle und Kombinationen an genau dieser Stelle vergleichen");
    }
    pub(super) fn messwert(&mut self, d: &Daten, wahl: Option<&str>) {
        let Some(stelle) = self.messung.stelle else {
            return;
        };
        if !stelle.passt(self.modus, self.nur_knoten, self.enden)
            || d.lauf.is_none()
            || d.p.bezug.beispiel
            || d.vorschau
            || d.probe.is_some()
        {
            self.messung = Default::default();
            self.spitzen.pin = None;
            return;
        }
        let code = (self.modus, self.spitzen.reaktion);
        if self.messung.modus != Some(code) {
            self.spitzen.pin = None;
            match stelle.lesen(d, self.modus, self.spitzen.reaktion) {
                Ok(liste) => {
                    self.messung.liste = liste;
                    self.messung.modus = Some(code);
                }
                Err(e) => {
                    self.messung = Default::default();
                    self.hinweis = format!("Messstelle · {e}");
                    return;
                }
            }
        }
        let Some(q) = self.messung.liste.get(d.fall) else {
            self.messung = Default::default();
            self.spitzen.pin = None;
            self.hinweis = "Die Messstelle hat in diesem Fall keinen Wert.".into();
            return;
        };
        let p = plus(q.ort, mal(q.u, self.szene.faktor * 0.001));
        let sichtbar =
            q.id.as_deref()
                .is_none_or(|id| wahl == Some(id) && self.sicht.glas.as_deref() != Some(id))
                && bild::abstand(p, self.schnitt) >= -1e-8
                && self.sicht.box3d.is_none_or(|[lo, hi]| {
                    (0..3).all(|j| p[j] >= lo[j] - 1e-8 && p[j] <= hi[j] + 1e-8)
                });
        if !sichtbar {
            self.messung = Default::default();
            self.spitzen.pin = None;
            self.hinweis.clear();
            return;
        }
        if self.spitzen.pin.as_ref().is_none_or(|v| v.fall != d.fall) {
            if !self.szene.obj.iter().any(|o|o.stelle==Some(stelle)
                || matches!((o.stelle,stelle),(Some(Stelle::Feld(i,_)),Stelle::Feld(j,_)) if i==j)) {
                self.messung=Default::default();
                self.spitzen.pin=None;
                self.hinweis.clear();
                return;
            }
            self.spitzen.pin = Some(q.clone());
            self.sprungtext(d);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn messmarke_verfolgt_den_physikalischen_schnitt_und_sperrt_geaendertes_netz() {
        let p = Plan::neu();
        let mut s = System::quelle(&p);
        s.name = "Messstelle · Kragarm".into();
        s.revision = "A".into();
        s.teile.push(Körper {
            id: "A".into(),
            rolle: Rolle::Tragend,
            gesperrt: true,
            punkte: Some([[0.; 3], [4., 0., 0.]]),
            versatz: Some([0.; 3]),
            gelenke: Some([false; 2]),
            nu: Some(0.2),
            e_gpa: 30.,
            b: 0.25,
            h: 0.4,
            material: "Test".into(),
            ..Default::default()
        });
        s.lager.push(crate::system::Lager {
            ort: [0.; 3],
            fix: [true; 6],
            ..Default::default()
        });
        for (fall, last) in [("G", -5.), ("Q", -8.)] {
            s.lasten.push(crate::system::Last {
                fall: fall.into(),
                id: "A".into(),
                v: [0., 0., last],
                punkt: Some([4., 0., 0.]),
                ..Default::default()
            })
        }
        let m = s.netz(&p).unwrap();
        let l = crate::fem::rechnen(&m, false).unwrap();
        let mut d = Daten {
            gesamt: None,
            stand: None,
            system: &s,
            p: &p,
            netz: Some(&m),
            lauf: Some(&l),
            probe: None,
            fall: 0,
            formen: vec![],
            vorschau: false,
        };
        let mut k = Raum {
            modus: Modus::Stab(4),
            ..Default::default()
        };
        k.szene = Szene::neu(&k, &d, Some("A"), &m.faelle[0]);
        let stelle = k
            .szene
            .obj
            .iter()
            .filter_map(|t| t.stelle)
            .find(|p| matches!(p,Stelle::Schnitt(_,x) if *x==0.))
            .unwrap();
        k.messung.anwaehlen(Some(stelle));
        k.messwert(&d, Some("A"));
        let check = |k: &Raum, i: usize| {
            let pin = k.spitzen.pin.as_ref().unwrap();
            assert_eq!(pin.fall, i);
            assert_eq!(pin.ort, [0.; 3]);
            let moment = if m.faelle[i] == "G" { 20. } else { 32. };
            assert!((pin.wert.abs() - moment).abs() < 1e-6);
            assert!(k.hinweis.contains(&m.faelle[i]));
        };
        check(&k, 0);
        let mut speicher: Merker =
            serde_json::from_slice(&serde_json::to_vec(&k.messung.merken(&d).unwrap()).unwrap())
                .unwrap();
        d.fall = 1;
        k.spitzen.pin = None;
        k.szene = Szene::neu(&k, &d, Some("A"), &m.faelle[1]);
        k.messwert(&d, Some("A"));
        check(&k, 1);
        k.messung = speicher.laden(&d, k.modus).unwrap();
        assert_eq!(k.messung.liste.len(), 2);
        speicher.netz.push('0');
        assert!(speicher.laden(&d, k.modus).is_err());
        k.schnitt = Some((0, -1., false));
        k.messwert(&d, Some("A"));
        assert!(k.spitzen.pin.is_none() && k.messung.stelle.is_none());
        let mut k = Raum {
            modus: Modus::Stab(4),
            ..Default::default()
        };
        let key = s.stand(&p);
        assert!(k
            .huellenstart(&m, &key, "max", Some("ULS_EQU".into()))
            .is_err());
        k.huellenstart(&m, &key, "betrag", Some("Freie Fälle".into()))
            .unwrap();
        k.szene = Szene::neu(&k, &d, None, "");
        let probe = k
            .szene
            .zahlen
            .iter()
            .find(|q| k.szene.objekt(q.2).unwrap().stelle == Some(stelle))
            .unwrap();
        assert!((probe.1.abs() - 32.).abs() < 1e-6);
        let ziel = probe.0;
        let gewinner = k.szene.objekt(probe.2).unwrap().massgebend.unwrap();
        assert_eq!(m.faelle[gewinner], "Q");
        let a = k.szene.auszug.as_ref().unwrap();
        let spitze = if a.min.wert.abs() > a.max.wert.abs() {
            a.min
        } else {
            a.max
        };
        assert_eq!(spitze.id, probe.2);
        assert_eq!(spitze.fall, gewinner);
        assert!((spitze.wert.abs() - 32.).abs() < 1e-6);
        let mut reaktion = Raum {
            modus: Modus::Reaktion,
            ..Default::default()
        };
        let pruefe_lager = |k: &Raum| {
            let z = Szene::neu(k, &d, None, &m.faelle[d.fall]);
            let a = z.auszug.as_ref().unwrap();
            assert_eq!(a.anzahl, 1);
            a.max.wert.abs()
        };
        let kraft = if m.faelle[d.fall] == "G" { 5. } else { 8. };
        assert!((pruefe_lager(&reaktion) - kraft).abs() < 1e-6);
        reaktion.spitzen.reaktion = 4;
        assert!((pruefe_lager(&reaktion) - 4. * kraft).abs() < 1e-6);
        reaktion.schnitt = Some((0, -1., false));
        assert!(Szene::neu(&reaktion, &d, None, "").auszug.is_none());
        k.fall = 1 - gewinner;
        // Echte Bildschirmprojektion und derselbe Klickpfad wie im Raumfenster.
        let ctx = Context::default();
        crate::design::style(&ctx);
        let mut wahl = None;
        let mut zeige = |k: &mut Raum, events: Vec<Event>| {
            let mut start = Pos2::ZERO;
            let _ = ctx.run(
                RawInput {
                    screen_rect: Some(Rect::from_min_size(Pos2::ZERO, vec2(760., 540.))),
                    events,
                    ..Default::default()
                },
                |ctx| {
                    CentralPanel::default().show(ctx, |ui| {
                        start = ui.next_widget_position();
                        k.zeichnen(ui, &mut wahl, 480., false, false);
                    });
                },
            );
            let bild = k.bild.as_ref().unwrap();
            start + bild.cam.screen(welt(ziel, k.szene.mitte)).to_vec2() / bild.ss as f32
        };
        let pos = zeige(&mut k, vec![]);
        for pressed in [true, false] {
            zeige(
                &mut k,
                vec![
                    Event::PointerMoved(pos),
                    Event::PointerButton {
                        pos,
                        button: PointerButton::Primary,
                        pressed,
                        modifiers: Default::default(),
                    },
                ],
            );
        }
        assert_eq!(k.fall, gewinner);
        assert!(k.huelle.aktiv.is_none());
        assert_eq!(k.messung.stelle, Some(stelle));
        assert_eq!(wahl.as_deref(), Some("A"));
        d.fall = k.fall;
        k.szene = Szene::neu(&k, &d, wahl.as_deref(), &m.faelle[k.fall]);
        k.messwert(&d, wahl.as_deref());
        check(&k, gewinner);
        assert_eq!(s.stand(&p), key);
    }
}
