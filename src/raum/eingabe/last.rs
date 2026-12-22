//! Eine manuelle Last korrigieren, ohne die Ursprungszeile während des
//! Zeichnens zu verändern. Regeln, Lastmodelle und Gewichte bleiben im Fachformular.
use super::*;

pub(super) struct Aenderung {
    pub index: usize,
    pub ursprung: Last,
    pub kopie: bool,
    pub anfang: bool,
}
impl Eingabe {
    fn laden(&mut self, j: usize, l: &Last, kopie: bool) {
        let art = if l.punkt.is_some() {
            Art::Kraft
        } else if l.linie.is_some() {
            Art::Strecke
        } else {
            Art::Verteilt
        };
        self.beginnen(art, "");
        self.ziel = Some(l.id.clone());
        self.v = l.v;
        self.fall = l.fall.clone();
        self.lokal = l.lokal;
        self.moment = l.moment.unwrap_or_default();
        self.mit_moment = l.moment.is_some();
        if let Some(q) = &l.linie {
            self.faktor_b = q.faktor_b;
            self.aufnehmen(q.a);
            self.aufnehmen(q.b);
        }
        if let Some(p) = l.punkt {
            self.aufnehmen(p);
        }
        self.korrektur = Some(Aenderung {
            index: j,
            ursprung: l.clone(),
            kopie,
            anfang: false,
        });
    }
    pub(super) fn zuordnen(&self, mut wert: Last, s: &System) -> Result<Auftrag, String> {
        let Some(q) = &self.korrektur else {
            return Ok(Auftrag::Kraft(wert));
        };
        if s.lasten.get(q.index) != Some(&q.ursprung) {
            return Err(
                "Die Last wurde zwischenzeitlich geändert. Abbrechen und erneut öffnen.".into(),
            );
        }
        if wert.id != q.ursprung.id {
            return Err(format!(
                "Für die Korrektur das ursprüngliche Bauteil {} auswählen.",
                q.ursprung.id
            ));
        }
        wert.quelle = q.ursprung.quelle.clone();
        if q.kopie {
            if s.lasten.contains(&wert) {
                return Err(
                    "Diese Last gibt es schon. Für eine Kopie Fall, Lage oder Betrag ändern."
                        .into(),
                );
            }
            Ok(Auftrag::Kraft(wert))
        } else {
            Ok(Auftrag::Korrektur(q.index, wert))
        }
    }
    pub(super) fn korrekturleiste(&mut self, ui: &mut Ui) {
        let Some(q) = &mut self.korrektur else { return };
        let alt = &q.ursprung;
        ui.label(format!(
            "{} · {} · bisher {}",
            if q.kopie { "Kopie" } else { "Änderung" },
            kurz(&alt.id),
            alt.fall
        ));
        if self.art == Art::Strecke && self.punkte.len() == 2 {
            ui.label("Mit dem nächsten Punkt setzen");
            ui.selectable_value(&mut q.anfang, true, "Anfang");
            ui.selectable_value(&mut q.anfang, false, "Ende");
        }
        if !q.ursprung.quelle.is_empty() {
            ui.small(format!("Quelle {}", q.ursprung.quelle));
        }
    }
    pub(super) fn bisher(&self, p: &Painter, at: &impl Fn(Punkt) -> Pos2) {
        let Some(q) = &self.korrektur else { return };
        let kreis = |ort: Punkt| {
            p.circle_stroke(at(ort), 5.5, Stroke::new(1.3_f32, SUB));
        };
        if let Some(alt) = q.ursprung.punkt {
            kreis(alt);
        }
        if let Some(v) = &q.ursprung.linie {
            kreis(v.a);
            kreis(v.b);
            p.line_segment([at(v.a), at(v.b)], Stroke::new(1.3_f32, SUB));
        }
    }
}
impl Raum {
    pub(crate) fn lastwerkzeuge(
        &mut self,
        ui: &mut Ui,
        s: &mut System,
        j: usize,
        wahl: &mut Option<String>,
    ) {
        let Some(l) = s.lasten.get(j) else { return };
        if self.entwurf.aktiv() {
            return;
        }
        if l.eigengewicht
            || l.manuelles_gewicht
            || l.thermisch
            || l.modell.is_some()
            || l.raum.is_some()
            || l.gewichtshoehe.is_some()
            || !l.brandbeleg.is_empty()
        {
            return;
        }
        let mut neu = None;
        let mut weg = false;
        ui.horizontal_wrapped(|ui|{
            if ui.button("In 3D ändern").on_hover_text("Angriffspunkt oder Strecke neu setzen. Die Vorschau lässt sich mit Esc verwerfen.").clicked(){neu=Some(false)}
            if ui.button("Kopie zeichnen").clicked(){neu=Some(true)}
            ui.menu_button("Entfernen …",|ui|{
                ui.set_width(220.);
                ui.label(format!("Last auf {} aus {} entfernen?",kurz(&l.id),l.fall));
                ui.small("Anschließend Einwirkungen und Kombinationen prüfen.");
                if ui.button("Last entfernen").clicked(){weg=true;ui.close_menu();}
            });
        });
        if let Some(kopie) = neu {
            let id = l.id.clone();
            *wahl = Some(id.clone());
            self.finden(&id, s, false);
            self.entwurf.laden(j, l, kopie);
            self.gross = true;
            self.aus = false;
        } else if weg {
            s.lasten.remove(j);
            self.hinweis.clear();
            self.auswahl = None;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn lastvorschau_ersetzt_genau_eine_zeile_und_schuetzt_die_quelle() {
        let p = Plan::neu();
        let mut s = System::quelle(&p);
        s.name = "Lastkorrektur".into();
        s.revision = "A".into();
        let mut w = None;
        let mut e = Eingabe::default();
        e.beginnen(Art::Stab, "T");
        e.aufnehmen([0.; 3]);
        e.aufnehmen([5., 0., 0.]);
        e.auftrag(&s, None).unwrap().anwenden(&mut s, &mut w);
        let id = w.as_deref().unwrap();
        s.lasten.push(Last {
            fall: "G".into(),
            id: id.into(),
            quelle: id.into(),
            v: [0., 0., -4.],
            punkt: Some([3., 0., 0.]),
            ..Default::default()
        });
        let key = s.stand(&p);
        let mut k = Raum {
            modus: Modus::Achsen,
            ..Default::default()
        };
        k.entwurf.laden(0, &s.lasten[0], false);
        k.entwurf.aufnehmen([2., 0., 0.]);
        k.entwurf.v[2] = -7.;
        k.entwurf.mit_moment = true;
        k.entwurf.moment[0] = 1.25;
        let ctx = Context::default();
        crate::design::style(&ctx);
        let _ = ctx.run(
            RawInput {
                screen_rect: Some(Rect::from_min_size(Pos2::ZERO, vec2(920., 680.))),
                ..Default::default()
            },
            |ctx| {
                CentralPanel::default().show(ctx, |ui| {
                    k.entwurf.leiste(ui, &s, w.as_deref());
                });
            },
        );
        let daten = Daten {
            gesamt: None,
            stand: None,
            system: &s,
            p: &p,
            netz: None,
            lauf: None,
            probe: None,
            fall: 0,
            formen: vec![],
            vorschau: false,
        };
        let z = Szene::neu(&k, &daten, w.as_deref(), "");
        assert_eq!(z.marken.iter().filter(|a| a.symbol == "F").count(), 1);
        assert!(z
            .marken
            .iter()
            .any(|a| a.symbol == "F" && a.v == Some([0., 0., -7.]) && a.p == [2., 0., 0.]));
        assert!(z
            .marken
            .iter()
            .any(|a| a.symbol == "M" && a.v == Some([1.25, 0., 0.])));
        assert_eq!(s.stand(&p), key);
        let mut andere = s.clone();
        andere.lasten[0].fall = "R".into();
        assert!(k.entwurf.auftrag(&andere, w.as_deref()).is_err());
        let quelle = s.lasten[0].quelle.clone();
        let auftrag = k.entwurf.auftrag(&s, w.as_deref()).unwrap();
        k.entwurf.abbrechen();
        assert!(k.entwurf.vorschau.is_none());
        assert_eq!(s.stand(&p), key);
        assert_eq!(auftrag.anwenden(&mut s, &mut w), Some(Ziel::Last(0)));
        assert_eq!(s.lasten.len(), 1);
        assert_eq!(s.lasten[0].quelle, quelle);
        assert_eq!(s.lasten[0].punkt, Some([2., 0., 0.]));
        e.laden(0, &s.lasten[0], true);
        assert!(e.auftrag(&s, w.as_deref()).is_err());
        e.fall = "Q".into();
        let auftrag = e.auftrag(&s, w.as_deref()).unwrap();
        assert_eq!(auftrag.anwenden(&mut s, &mut w), Some(Ziel::Last(1)));
        assert_eq!(s.lasten[1].fall, "Q");
        assert_eq!(s.lasten[0].fall, "G");
    }
}
