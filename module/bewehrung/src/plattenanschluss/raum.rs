use super::*;
#[derive(Default, Debug, Serialize, Clone)]
pub(super) struct Abstand {
    pub deckung_mm: Option<f64>,
    pub parallel_mm: Option<f64>,
    pub kreuzung_mm: Option<f64>,
    pub paare: usize,
    pub verworfen: usize,
}
fn min(q: &mut Option<f64>, x: f64) {
    *q = Some(q.map_or(x, |v| v.min(x)))
}
#[derive(Debug, Serialize)]
pub(super) struct Stab {
    pub feld: String,
    pub nummer: usize,
    pub pos: usize,
    pub art: String,
    pub d: f64,
    pub mm: f64,
    pub kg: f64,
    pub welt_m: Vec<Ort>,
}
#[derive(Debug, Serialize)]
pub(super) struct Eisen {
    pub pos: usize,
    pub form: String,
    pub d: f64,
    pub mm: f64,
    pub kg: f64,
    pub lokal_mm: Vec<Ort>,
    pub welt_m: Vec<Ort>,
}
#[derive(Clone)]
pub(super) struct Koerper {
    pub id: String,
    pub d: f64,
    pub licht: f64,
    pub a: Vec<Ort>,
    pub stich: Vec<f64>,
    pub min: Ort,
    pub max: Ort,
}
impl Koerper {
    pub fn neu(id: String, d: f64, licht: f64, welt_m: &[Ort], stich: Vec<f64>) -> Self {
        let a = welt_m.iter().map(|&p| mal(p, 1000.)).collect::<Vec<_>>();
        let min = std::array::from_fn(|j| a.iter().map(|p| p[j]).fold(f64::INFINITY, f64::min));
        let max = std::array::from_fn(|j| a.iter().map(|p| p[j]).fold(f64::NEG_INFINITY, f64::max));
        Self {
            id,
            d,
            licht,
            a,
            stich,
            min,
            max,
        }
    }
}
pub(super) struct Probe {
    koerper: Koerper,
    form: Form,
    welt_m: Vec<Ort>,
    abstand: Abstand,
}
#[derive(Default)]
pub(super) struct Raum {
    pub aufwand: usize,
    obst: Vec<Koerper>,
}
fn vergleich(a: &Koerper, b: &Koerper, m: &mut Abstand, zahl: &mut usize) -> R<()> {
    let rad = (a.d + b.d) * 0.5;
    let licht = a.licht.max(b.licht);
    let boxen = rad + licht + 0.2;
    *zahl += 1;
    if (0..3).any(|i| a.min[i] > b.max[i] + boxen || a.max[i] < b.min[i] - boxen) {
        return Ok(());
    }
    *zahl = zahl.saturating_add(a.stich.len().saturating_mul(b.stich.len()));
    gilt(
        *zahl < 150_000_000,
        "Grenze von 150 Millionen Geometrievergleichen erreicht. Teilbereich verwenden.",
    )?;
    for (i, u) in a.a.windows(2).enumerate() {
        for (j, v) in b.a.windows(2).enumerate() {
            if (0..3).any(|n| {
                u[0][n].min(u[1][n]) > v[0][n].max(v[1][n]) + boxen
                    || v[0][n].min(v[1][n]) > u[0][n].max(u[1][n]) + boxen
            }) {
                continue;
            }
            let x = minus(u[1], u[0]);
            let y = minus(v[1], v[0]);
            let parallel = a.stich[i] == 0.
                && b.stich[j] == 0.
                && dot(x, y).abs() >= (1. - 1e-10) * len(x) * len(y);
            let soll = if parallel { licht } else { 0. };
            let frei = dist(u[0], u[1], v[0], v[1]) - rad - a.stich[i] - b.stich[j];
            m.paare += 1;
            if frei + EPS < soll {
                return Err(format!(
                    "{} und {} · {} · {} mm licht, mindestens {} mm.",
                    a.id,
                    b.id,
                    if parallel {
                        "Parallelabstand"
                    } else {
                        "Durchdringung"
                    },
                    z(frei),
                    z(soll)
                ));
            }
            min(
                if parallel {
                    &mut m.parallel_mm
                } else {
                    &mut m.kreuzung_mm
                },
                frei,
            );
        }
    }
    Ok(())
}
impl Raum {
    pub fn bestand(&mut self, projekt: &mut Projekt, t: &Teil<'_>) -> R<()> {
        let e = &t.e;
        let mut eintragen = |s: Stab, bogen: bool| -> R<()> {
            gilt(
                self.obst.len() < 40_000,
                "Über 40 000 vorhandene Stäbe. Teilbereiche bearbeiten.",
            )?;
            let n = s.welt_m.len() - 1;
            let mut stich = vec![if bogen { 0.025 } else { 0. }; n];
            if bogen && n > 2 {
                stich[0] = 0.;
                stich[n - 1] = 0.;
            }
            self.obst.push(Koerper::neu(
                format!("{} · Pos. {} / Stab {}", s.feld, s.pos, s.nummer),
                s.d,
                t.f.eingabe.min_licht_fuer_mm(s.d),
                &s.welt_m,
                stich,
            ));
            projekt.bestand_kg += s.kg;
            projekt.bestand.push(s);
            Ok(())
        };
        for (i, s) in e.plan.staebe.iter().enumerate() {
            eintragen(
                Stab {
                    feld: t.f.id.clone(),
                    nummer: i + 1,
                    pos: s.pos,
                    art: t.f.lagnamen()[s.lage].into(),
                    d: s.d,
                    mm: s.mm as f64,
                    kg: s.mm as f64 * as_mm2(s.d) * t.f.dichte * 1e-9,
                    welt_m: vec![s.start_m, s.ende_m],
                },
                false,
            )?;
        }
        if let Some(q) = &e.randstahl {
            for (i, s) in q.staebe.iter().enumerate() {
                eintragen(
                    Stab {
                        feld: t.f.id.clone(),
                        nummer: e.plan.staebe.len() + i + 1,
                        pos: s.pos,
                        art: s.form.clone(),
                        d: s.d,
                        mm: s.mm,
                        kg: s.kg,
                        welt_m: s.punkte_m.clone(),
                    },
                    s.rolle_mm.is_some(),
                )?;
            }
        }
        Ok(())
    }
    pub fn pruefe_bestand(&mut self, projekt: &mut Projekt) -> R<()> {
        let mut ordnung = (0..self.obst.len()).collect::<Vec<_>>();
        ordnung.sort_by(|&a, &b| self.obst[a].min[0].total_cmp(&self.obst[b].min[0]));
        let grenze = self
            .obst
            .iter()
            .map(|a| a.d + a.licht + 0.25)
            .fold(0., f64::max)
            + self.obst.iter().map(|a| a.d).fold(0., f64::max);
        let mut abstand = Abstand::default();
        for (i, &n) in ordnung.iter().enumerate() {
            let a = &self.obst[n];
            for &j in &ordnung[i + 1..] {
                let b = &self.obst[j];
                if b.min[0] > a.max[0] + grenze {
                    break;
                }
                if let Err(m) = vergleich(a, b, &mut abstand, &mut self.aufwand) {
                    if projekt.fehlstellen.len() >= 200 {
                        return Err("Mehr als 200 Kollisionen in den Ausgangsbewehrungen. Zuerst gemeinsame Raster und Endabstände korrigieren.".into());
                    }
                    projekt.fehlstellen.push(m);
                }
                gilt(self.aufwand < 150_000_000, "Bestandsvergleich zu groß.")?;
            }
        }
        Ok(())
    }
    pub fn probe(
        &mut self,
        e: &Ergebnis,
        v: &Eingabe,
        f: Form,
        licht: f64,
        id: String,
        partner: Option<&Probe>,
    ) -> R<Probe> {
        gilt(
            f.orte.len() >= 2
                && f.orte.len() <= 500
                && f.laenge() <= v.lieferung_mm + EPS
                && f.orte.iter().flatten().all(|q| q.abs() < 1e7),
            format!("{id} · Lieferlänge, Biegerolle oder Stabgeometrie unzulässig."),
        )?;
        let mut a = Abstand::default();
        a.deckung_mm = Some(e.basis.deckung(&f, v.deckung_mm)?);
        let welt_m = f.orte.iter().map(|&p| e.basis.welt(p)).collect::<Vec<_>>();
        let k = Koerper::neu(id, f.d, licht, &welt_m, f.stich.clone());
        for s in self.obst.iter().chain(partner.map(|p| &p.koerper)) {
            vergleich(&k, s, &mut a, &mut self.aufwand)?;
        }
        Ok(Probe {
            koerper: k,
            form: f,
            welt_m,
            abstand: a,
        })
    }
    pub fn ablehnen(&self, e: &mut Ergebnis) -> R<()> {
        e.abstand.verworfen += 1;
        gilt(
            e.abstand.verworfen <= 25000 && self.aufwand < 150_000_000,
            "Suchbereich oder Datenmenge zu groß. Verlegeabstände und Lage anpassen.",
        )
    }
    pub fn setzen(&mut self, e: &mut Ergebnis, p: Probe, art: &str, dichte: f64) -> usize {
        let Probe {
            mut koerper,
            form: f,
            welt_m,
            abstand: a,
        } = p;
        if let Some(x) = a.deckung_mm {
            min(&mut e.abstand.deckung_mm, x)
        }
        if let Some(x) = a.parallel_mm {
            min(&mut e.abstand.parallel_mm, x)
        }
        if let Some(x) = a.kreuzung_mm {
            min(&mut e.abstand.kreuzung_mm, x)
        }
        e.abstand.paare += a.paare;
        let mm = f.laenge();
        let kg = mm * as_mm2(f.d) * dichte * 1e-9;
        let pos = if let Some(g) = e.liste.iter_mut().find(|q| {
            q.form == art
                && (q.d - f.d).abs() < EPS
                && q.winkel == f.winkel
                && q.gerade_mm.len() == f.gerade.len()
                && q.gerade_mm
                    .iter()
                    .zip(&f.gerade)
                    .all(|(a, b)| (a - b).abs() < EPS)
                && (q.laenge_mm - mm).abs() < EPS
        }) {
            g.anzahl += 1;
            g.kg += kg;
            g.nr
        } else {
            let nr = e.liste.len() + 1;
            e.liste.push(Position {
                nr,
                form: art.into(),
                d: f.d,
                rolle: f.rolle,
                winkel: f.winkel,
                gerade_mm: f.gerade,
                bogen_mm: f.bogen,
                laenge_mm: mm,
                anzahl: 1,
                kg,
            });
            nr
        };
        koerper.id = format!("{} · Pos. {pos} / Stab {}", e.name, e.eisen.len() + 1);
        e.eisen.push(Eisen {
            pos,
            form: art.into(),
            d: f.d,
            mm,
            kg,
            lokal_mm: f.orte,
            welt_m,
        });
        e.kg += kg;
        self.obst.push(koerper);
        pos
    }
}
