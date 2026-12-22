//! Erst­risszustände von Rechteckstreifen nach 7.3.2(2), (7.1) und (7.2).
use super::bedienung::{text, zahl};
use super::*;

#[derive(Clone, Copy, PartialEq, Debug, Default, Serialize, Deserialize)]
enum Zustand {
    #[default]
    Zentrisch,
    Minus,
    Plus,
}

#[derive(Clone, Copy, PartialEq, Debug, Default, Serialize, Deserialize)]
enum Ursprung {
    #[default]
    Vorgabe,
    Innen,
    Aussen,
}

#[derive(Clone, Copy, PartialEq, Debug, Default, Serialize, Deserialize)]
enum Alter {
    #[default]
    Nachweis,
    Frueh,
    Offen,
}

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
struct Fruehbeleg {
    tag: f64,
    festigkeit: String,
    rissabschluss: String,
    baubeschreibung: String,
    ausschreibung: String,
    ausfuehrung: String,
}
impl Fruehbeleg {
    fn pruefen(&self) -> R<()> {
        if !(0.0..=28.0).contains(&self.tag)
            || self.tag == 0.
            || [
                &self.festigkeit,
                &self.rissabschluss,
                &self.baubeschreibung,
                &self.ausschreibung,
                &self.ausfuehrung,
            ]
            .iter()
            .any(|e| e.trim().len() < 3 || e.len() > 2048)
        {
            return Err("Für fctm(t) den sicheren Abschluss der Rissbildung bis Tag 28, die Festigkeit und die Fundstellen in Baubeschreibung, Ausschreibung und Ausführungsunterlagen belegen.".into());
        }
        Ok(())
    }
}

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub(super) struct Fall {
    name: String,
    y: bool,
    art: Zustand,
    quelle: Ursprung,
    alter: Alter,
    n_kn_m: f64,
    k: f64,
    fct_eff: f64,
    sigma_s: f64,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    fruehbeleg: Option<Fruehbeleg>,
}

#[derive(Clone, Debug, Serialize)]
pub(super) struct Wert {
    fall: String,
    y: bool,
    art: Zustand,
    wirkung: String,
    fct_eff: f64,
    n_kn_m: f64,
    zughoehe_mm: f64,
    kc: f64,
    k: f64,
    sigma_s: f64,
    as_mm2_m: [f64; 4],
}

impl Wert {
    pub fn quelle(&self) -> String {
        let j = usize::from(self.y);
        let seite = match self.art {
            Zustand::Zentrisch => "zentrischer Zug",
            Zustand::Minus => "Biegezug −Z",
            Zustand::Plus => "Biegezug +Z",
        };
        format!("{} · {} · {} · {} · N = {} kN/m · fct,eff = {} MPa · hct = {} mm · kc = {} · k = {} · σs = {} MPa · As,min −Z / +Z = {} / {} mm²/m",
            self.fall,["X","Y"][j],seite,self.wirkung,dez(self.n_kn_m),dez(self.fct_eff),dez(self.zughoehe_mm),
            dez(self.kc),dez(self.k),dez(self.sigma_s),dez(self.as_mm2_m[j]),dez(self.as_mm2_m[j+2]))
    }
}

impl Fall {
    fn wert(&self, de: bool, h: f64, fctm: f64, fy: f64) -> R<Wert> {
        if self.name.trim().is_empty()
            || self.name.len() > 512
            || !(1.0..=fy).contains(&self.sigma_s)
        {
            return Err(
                "Zwang · Benannten Erstrissfall und zulässige Stahlspannung bis fyk angeben."
                    .into(),
            );
        }
        let (k, herkunft) = match self.quelle {
            Ursprung::Vorgabe if (0.25..=1.).contains(&self.k) => (self.k, "Projektwert"),
            Ursprung::Innen if de => (
                0.8 * (1. - 0.35 * ((h.min(1000.) - 300.) / 500.).clamp(0., 1.)),
                "innerer Zwang",
            ),
            Ursprung::Aussen if de => (1., "äußerer Zwang"),
            _ => {
                return Err(format!(
                    "{} · Faktor k und Herkunft für den nationalen Anhang prüfen.",
                    self.name
                ))
            }
        };
        let (ft, alter) = match self.alter {
            Alter::Nachweis if (0.1..=8.).contains(&self.fct_eff) && (!de || self.fct_eff>=3.) => {
                (self.fct_eff, "belegte Zugfestigkeit")
            }
            Alter::Frueh if de && (0.1..=fctm).contains(&self.fct_eff) => {
                self.fruehbeleg.as_ref().ok_or("DIN-NA/A1 · Der Nachweis zum frühen Rissabschluss fehlt.")?.pruefen()?;
                (self.fct_eff,"fctm(t) · Rissabschluss innerhalb der ersten 28 Tage")
            }
            Alter::Offen if de => (fctm.max(3.), "Zeitpunkt unbestimmt"),
            _ if de => return Err(format!("{} · DIN-NA/A1 · mindestens 3 MPa ansetzen oder den frühen Abschluss der Rissbildung mit fctm(t) belegen.",self.name)),
            _ => {
                return Err(format!(
                    "{} · Wirksame Zugfestigkeit zum Risszeitpunkt fehlt.",
                    self.name
                ))
            }
        };
        let (ht, kc, n) = match self.art {
            Zustand::Zentrisch => (h, 1., ft * h),
            Zustand::Minus | Zustand::Plus => {
                let n = self.n_kn_m;
                // Druck ist im Tragwerk negativ, in (7.4) positiv.
                let sigma = -n / h;
                if !n.is_finite() || n.abs() > 1e6 || sigma <= -0.5 * ft {
                    return Err(format!("{} · Für Biegezug muss ein Rand unter Druck bleiben. Bei vollständig gezogenem Querschnitt zentrischen Zug oder einen gesonderten Nachweis wählen.",self.name));
                }
                let stern = h.min(1000.);
                let k1 = if sigma >= 0. {
                    1.5
                } else {
                    2. * stern / (3. * h)
                };
                let kc = (0.4 * (1. - sigma / (k1 * h / stern * ft))).min(1.);
                if kc <= 0. {
                    return Err(format!(
                        "{} · Der angesetzte Druck erfordert einen gesonderten Erstrissnachweis.",
                        self.name
                    ));
                }
                // Am Erstriss beträgt die Zugrandspannung fct,eff.
                // Die Mittenspannung bestimmt die Neigung der Geraden.
                (h * ft / (2. * (ft + sigma)), kc, n)
            }
        };
        let ae = kc * k * ft * ht * 1000. / self.sigma_s;
        let mut a = [0.; 4];
        let j = usize::from(self.y);
        match self.art {
            Zustand::Zentrisch => {
                a[j] = ae / 2.;
                a[j + 2] = ae / 2.;
            }
            Zustand::Minus => a[j] = ae,
            Zustand::Plus => a[j + 2] = ae,
        }
        Ok(Wert {
            fall: self.name.clone(),
            y: self.y,
            art: self.art,
            wirkung: match self.fruehbeleg.as_ref().filter(|_|de && self.alter==Alter::Frueh){
                Some(b)=>format!("{herkunft} · {alter} · Tag {} · Festigkeit {} · Rissabschluss {} · Baubeschreibung {} · Ausschreibung {} · Ausführung {}",dez(b.tag),b.festigkeit,b.rissabschluss,b.baubeschreibung,b.ausschreibung,b.ausfuehrung),
                None=>format!("{herkunft} · {alter}"),
            },
            fct_eff: ft,
            n_kn_m: n,
            zughoehe_mm: ht,
            kc,
            k,
            sigma_s: self.sigma_s,
            as_mm2_m: a,
        })
    }
}

pub(super) fn rechnen(v: &Eingabe, h: f64) -> R<(Vec<Wert>, [f64; 4])> {
    if v.rissfaelle.len() > 64 {
        return Err("Höchstens 64 Erstrissfälle pro Fläche.".into());
    }
    let mut namen = BTreeSet::new();
    let mut faelle = vec![];
    let mut mindest = v.zusatzprofil;
    for z in &v.rissfaelle {
        if !namen.insert(z.name.trim()) {
            return Err("Erstrissfälle eindeutig benennen.".into());
        }
        let w = z.wert(v.land == "DE", h, v.fctm, v.fyk)?;
        for (m, x) in mindest.iter_mut().zip(w.as_mm2_m) {
            *m = m.max(x);
        }
        faelle.push(w);
    }
    Ok((faelle, mindest))
}

pub(super) fn zeigen(ui: &mut egui::Ui, v: &mut Eingabe, h: f64) {
    ui.label("Ein Meter breiter Rechteckstreifen. Je Lage gilt der größte Wert aus den einzelnen Erstrissfällen und den zusätzlichen Untergrenzen.");
    ui.small("Kombinierte Einwirkungen in einem Erstrissfall zusammenfassen. Die zulässige Stahlspannung passend zur Rissbreite und zum Stabdurchmesser belegen.");
    let de = v.land == "DE";
    let mut entfernen = None;
    for (i, z) in v.rissfaelle.iter_mut().enumerate() {
        ui.push_id(("erstriss", i), |ui| {
            ui.group(|ui| {
                text(ui, "Erstrissfall und Fundstelle", &mut z.name);
                ui.horizontal_wrapped(|ui| {
                    ui.selectable_value(&mut z.y, false, "X");
                    ui.selectable_value(&mut z.y, true, "Y");
                    ui.separator();
                    ui.selectable_value(&mut z.art, Zustand::Zentrisch, "Zentrischer Zug");
                    ui.selectable_value(&mut z.art, Zustand::Minus, "Biegezug −Z");
                    ui.selectable_value(&mut z.art, Zustand::Plus, "Biegezug +Z");
                });
                if z.art != Zustand::Zentrisch {
                    zahl(
                        ui,
                        "Begleitende Normalkraft [kN/m], Zug positiv",
                        &mut z.n_kn_m,
                        1.,
                    );
                }
                if de {
                    ui.horizontal_wrapped(|ui| {
                        ui.selectable_value(&mut z.quelle, Ursprung::Vorgabe, "k angeben");
                        ui.selectable_value(&mut z.quelle, Ursprung::Innen, "Innerer Zwang");
                        ui.selectable_value(&mut z.quelle, Ursprung::Aussen, "Äußerer Zwang");
                    });
                    ui.horizontal_wrapped(|ui| {
                        ui.selectable_value(&mut z.alter, Alter::Nachweis, "fct,eff angeben");
                        ui.selectable_value(&mut z.alter, Alter::Frueh, "Früher Rissabschluss mit Beleg");
                        ui.selectable_value(&mut z.alter, Alter::Offen, "Zeitpunkt offen");
                    });
                }
                if z.quelle == Ursprung::Vorgabe {
                    zahl(ui, "k für die Spannungsverteilung", &mut z.k, 0.01);
                }
                if matches!(z.alter,Alter::Nachweis|Alter::Frueh) {
                    zahl(ui, "fct,eff [MPa] beim Erstriss", &mut z.fct_eff, 0.1);
                }
                if de && z.alter==Alter::Frueh{
                    let b=z.fruehbeleg.get_or_insert_with(Default::default);
                    ui.label("DIN EN 1992-1-1/NA/A1 · 7.3.2(2) · Abgeminderte Festigkeit für den Einzelfall belegen und der Ausführung rechtzeitig mitteilen.");
                    zahl(ui,"Rissbildung sicher abgeschlossen bis Tag",&mut b.tag,1.);
                    text(ui,"Nachweis für fctm(t)",&mut b.festigkeit);
                    text(ui,"Nachweis für den Rissabschluss",&mut b.rissabschluss);
                    text(ui,"Fundstelle in der Baubeschreibung",&mut b.baubeschreibung);
                    text(ui,"Fundstelle in der Ausschreibung",&mut b.ausschreibung);
                    text(ui,"Fundstelle in den Ausführungsunterlagen",&mut b.ausfuehrung);
                }
                zahl(ui, "Zulässige Stahlspannung [MPa]", &mut z.sigma_s, 5.);
                match z.wert(de, h, v.fctm, v.fyk) {
                    Ok(w) => {
                        ui.label(w.quelle());
                    }
                    Err(t) => {
                        ui.colored_label(crate::design::WARNUNG, t);
                    }
                }
                if ui.button("Erstrissfall entfernen").clicked() {
                    entfernen = Some(i);
                }
            })
        });
    }
    if let Some(i) = entfernen {
        v.rissfaelle.remove(i);
    }
    if v.rissfaelle.len() < 64 && ui.button("Erstrissfall ergänzen").clicked() {
        v.rissfaelle.push(Fall::default());
    }
}

pub(super) fn frueh(v: &Eingabe) -> bool {
    v.rissfaelle.iter().any(|z| z.alter == Alter::Frueh)
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn zug_biegezug_und_zwangsursache() {
        let mut v = pruefeingabe("DE", false);
        v.rissfaelle.push(Fall {
            name: "Wandfuß".into(),
            quelle: Ursprung::Aussen,
            alter: Alter::Offen,
            sigma_s: 300.,
            ..Default::default()
        });
        v.rissfaelle.push(Fall {
            name: "Temperatur".into(),
            art: Zustand::Plus,
            quelle: Ursprung::Innen,
            alter: Alter::Frueh,
            fct_eff: 1.45,
            fruehbeleg: Some(Fruehbeleg {
                tag: 5.,
                festigkeit: "Testkurve".into(),
                rissabschluss: "Rechenbeispiel".into(),
                baubeschreibung: "BB1".into(),
                ausschreibung: "LV1".into(),
                ausfuehrung: "AP1".into(),
            }),
            y: true,
            sigma_s: 200.,
            ..Default::default()
        });
        let (_, m) = rechnen(&v, 240.).unwrap();
        assert_eq!(m[0], 1200.);
        assert_eq!(m[1], 0.);
        assert_eq!(m[2], 1200.);
        assert!((m[3] - 278.4).abs() < 1e-8);
        v.stand = v.signatur(240.);
        let z = super::super::rechnen(
            &v,
            240.,
            "DE",
            "Bayern",
            &[Last {
                feld: None,
                art: GZT.into(),
                fall: "N".into(),
                element: 0,
                werte: [0.; 8],
            }],
        )
        .unwrap();
        assert_eq!(z.je_element[&0][0], 1200.);
        assert!(z.fehler.iter().any(|e| e.contains("Mindestbewehrung")));
        let frueh = &mut v.rissfaelle[1];
        frueh.fruehbeleg.as_mut().unwrap().tag = 29.;
        assert!(frueh.wert(true, 240., 2.9, 500.).is_err());
        frueh.fruehbeleg = None;
        assert!(frueh.wert(true, 240., 2.9, 500.).is_err());
        frueh.alter = Alter::Nachweis;
        assert!(frueh.wert(true, 240., 2.9, 500.).is_err());
        frueh.fct_eff = 3.;
        assert!(frueh.wert(true, 240., 2.9, 500.).is_ok());
    }
}
