//! Platten, Rand- und Feldbefestigung. Die Nagelberechnung verwendet
//! sämtliche einschnittigen Johansen-Modi ohne Ansatz einer Seilwirkung.
use super::*;

#[derive(Clone, Debug, Serialize)]
pub(super) struct Reihe {
    pub start_mm: f64,
    pub ende_mm: f64,
    pub anzahl: usize,
    pub schritt_mm: f64,
}
impl Reihe {
    fn neu(l: f64, ende: f64, s: f64) -> R<Self> {
        let n = ((l - 2. * ende + EPS) / s).floor();
        if !ok(n, 1., 2000.) {
            return Err("Entlang jeder Platte mindestens zwei Befestiger mit ausreichendem Endabstand vorsehen.".into());
        }
        let a = 0.5 * (l - n * s);
        Ok(Self {
            start_mm: a,
            ende_mm: l - a,
            anzahl: n as usize + 1,
            schritt_mm: s,
        })
    }
}
#[derive(Clone, Debug, Serialize)]
pub(super) struct PlatteWert {
    pub seite: usize,
    pub feuchte: Feuchte,
    pub d_mm: f64,
    pub eindringen_mm: f64,
    pub s_mm: f64,
    pub t_mm: f64,
    pub g_mpa: f64,
    pub fv_mpa: f64,
    pub ft_min_mpa: f64,
    pub my_rk_nmm: Option<f64>,
    pub fh_mpa: Option<[f64; 2]>,
    pub johansen_a_b_c_d_e_f_kn: Option<[f64; 6]>,
    pub modus: String,
    pub f_rk_kn: f64,
    pub kser_n_mm: f64,
    pub minimum_s_ende_rand_platte_mm: [f64; 4],
    pub maximum_rand_mitte_mm: [f64; 2],
    pub reihen: [Reihe; 3],
    pub anzahl: usize,
    pub beul_faktor: f64,
    pub k_schub: f64,
}
#[derive(Clone, Debug, Serialize)]
pub(super) struct Daten {
    pub b_mm: f64,
    pub h_mm: f64,
    pub x_mm: Vec<f64>,
    pub hebel_mm: f64,
    pub licht_mm: f64,
    pub c_i: f64,
    pub additiv: f64,
    pub seiten: Vec<PlatteWert>,
}

fn johansen(t: f64, p: f64, a: f64, b: f64, m: f64, d: f64) -> [f64; 6] {
    let beta = b / a;
    let r = p / t;
    let gelenk = |s: f64, x: f64, y: f64| {
        let k = y / x;
        1.05 * x * s * d / (2. + k)
            * ((2. * k * (1. + k) + 4. * k * (2. + k) * m / (x * d * s * s)).sqrt() - k)
    };
    [
        a * t * d,
        b * p * d,
        a * t * d / (1. + beta)
            * ((beta + 2. * beta * beta * (1. + r + r * r) + beta.powi(3) * r * r).sqrt()
                - beta * (1. + r)),
        gelenk(t, a, b),
        gelenk(p, b, a),
        1.15 * (2. * beta / (1. + beta)).sqrt() * (2. * m * a * d).sqrt(),
    ]
    .map(|x| x * 0.001)
}

impl Seite {
    fn material(&self, w: &Wand, de: bool) -> R<Feuchte> {
        if self.art == Platte::Offen
            || self.bezeichnung.trim().is_empty()
            || !beleg(&self.quelle)
            || !ok(self.rho_k, 100., 1400.)
            || !ok(self.rho_m, self.rho_k, 1500.)
            || !ok(
                self.dicke_mm,
                if de && self.art != Platte::Sperrholz {
                    8.
                } else {
                    6.
                },
                100.,
            )
            || [self.fv, self.ft_min].iter().any(|&v| !ok(v, 0.1, 150.))
            || !ok(self.g, 20., 30000.)
            || self.art == Platte::Osb2 && w.nk != 1
        {
            return Err("OSB/2 nur in NK 1. OSB/3, OSB/4 oder geeignetes Sperrholz mit Festigkeit, Dicke und Produktbeleg eintragen.".into());
        }
        if !de {
            let z = self
                .at
                .ok_or("Österreichische kmod- und kdef-Werte der Beplankung belegen.")?;
            z.pruefen()?;
            return Ok(z);
        }
        if self.at.is_some() {
            return Err("AT-Plattenwerte im deutschen Ansatz entfernen.".into());
        }
        Ok(match self.art {
            Platte::Osb2 => Feuchte {
                kmod: [0.3, 0.45, 0.65, 0.85, 1.1],
                kdef: 2.25,
            },
            Platte::Sperrholz => Feuchte {
                kmod: [0.6, 0.7, 0.8, 0.9, 1.1],
                kdef: if w.nk == 1 { 0.8 } else { 1. },
            },
            _ if w.nk == 1 => Feuchte {
                kmod: [0.4, 0.5, 0.7, 0.9, 1.1],
                kdef: 1.5,
            },
            _ => Feuchte {
                kmod: [0.3, 0.4, 0.55, 0.7, 0.9],
                kdef: 2.25,
            },
        })
    }
    fn wert(
        &self,
        j: usize,
        w: &Wand,
        t: &Tafel,
        n: &National,
        b: f64,
        h: f64,
        licht: f64,
        de: bool,
    ) -> R<PlatteWert> {
        let feuchte = self.material(w, de)?;
        let nagel = matches!(self.vbm, ArtV::Drahtnagel | ArtV::Profilnagel);
        let d = self.d;
        let p = self.laenge - self.dicke_mm;
        if !self.buendig
            || self.vorbohren && !ok(self.bohrer_mm, 0.01, d)
            || !self.vorbohren && self.bohrer_mm != 0.
            || self.vorbohren && de && nagel && !ok(self.bohrer_mm, 0.6 * d, 0.8 * d)
        {
            return Err("Nur bündige Köpfe. Den Vorbohrdurchmesser belegen, bei deutschen Nagelanschlüssen 0,6 d bis 0,8 d.".into());
        }
        if (d > 6. || self.vorbohren) && (w.netto_rahmen >= 1. || t.netto_pfosten >= 1.) {
            return Err("Bei Bohrungen oder d > 6 mm geschwächte Querschnitte in Rähm, Schwelle und Ständern berücksichtigen.".into());
        }
        if self.vbm == ArtV::Offen
            || self.produkt.trim().is_empty()
            || !beleg(&self.v_beleg)
            || !ok(d, 1.5, if nagel { 8. } else { 16. })
            || !ok(self.kopf, if nagel { 2. * d } else { d }, 60.)
            || !ok(
                p,
                if self.vbm == ArtV::Drahtnagel {
                    8. * d
                } else {
                    6. * d
                },
                w.tiefe_mm,
            )
            || !ok(self.s_mm, 1., 200.)
            || !ok(self.s_mitte_mm, 0., 300.)
            || !ok(self.f_rk_kn, 0., 80.)
            || !ok(self.kser_n_mm, 0., 100000.)
            || self.zusatz.iter().any(|&z| !ok(z, 0., 500.))
        {
            return Err("Befestiger, Produktnachweis, Kopf, Länge, Eindringtiefe und Abstände vollständig prüfen.".into());
        }
        let mut min = self.zusatz;
        let mut max = if nagel { 150_f64 } else { 200. };
        let (mut my, mut fh, mut modi) = (None, None, None);
        let (mut rk, mut kser) = (self.f_rk_kn, self.kser_n_mm);
        let mut modus = "Produktnachweis".to_string();
        if nagel {
            let rho = w.holz.rho_k;
            // Die strengere Dicke nach (8.19) gilt hier ohne Erleichterung.
            if !self.vorbohren
                && (rho > 500.
                    || w.holz.douglasie
                    || w.tiefe_mm + EPS < (14. * d).max((13. * d - 30.) * rho / 200.))
            {
                return Err("Nagellöcher vorbohren oder für diese Holzart und Holzdicke ein passendes Produkt wählen.".into());
            }
            let a = if self.art == Platte::Sperrholz {
                0.11 * self.rho_k * d.powf(-0.3)
            } else {
                65. * d.powf(-0.7) * self.dicke_mm.powf(0.1)
            };
            let b_h = 0.082
                * rho
                * if self.vorbohren {
                    1. - 0.01 * d
                } else {
                    d.powf(-0.3)
                };
            let m = if self.vbm == ArtV::Drahtnagel {
                if !ok(self.fu, 600., 2000.) || self.my_rk != 0. {
                    return Err("Runder glatter Drahtnagel · fu ≥ 600 N/mm² und kein zusätzliches Produktmoment erforderlich.".into());
                }
                0.3 * self.fu * d.powf(2.6)
            } else {
                if !ok(self.my_rk, 1., 1e6) || self.fu != 0. {
                    return Err(
                        "Profilnagel · charakteristisches Fließmoment aus Produktbeleg verwenden."
                            .into(),
                    );
                }
                self.my_rk
            };
            let werte = johansen(self.dicke_mm, p, a, b_h, m, d);
            let (i, &f) = werte
                .iter()
                .enumerate()
                .min_by(|a, b| a.1.total_cmp(b.1))
                .unwrap();
            if !pos(rk) || f <= rk {
                rk = f;
                modus = format!("8.6 {}", ["a", "b", "c", "d", "e", "f"][i])
            }
            if !pos(kser) {
                let rho_m = (self.rho_m * w.holz.rho_m).sqrt();
                kser = rho_m.powf(1.5)
                    * if self.vorbohren {
                        d / 23.
                    } else {
                        d.powf(0.8) / 30.
                    }
            }
            my = Some(m);
            fh = Some([a, b_h]);
            modi = Some(werte);
            // 14 d vermeidet eine unverminderte Anrechnung zu enger Nagelreihen.
            // Bei ρk > 420 wird die ungünstigste a1-Anforderung aus Tabelle 8.2 geprüft.
            let (a1, a3, a4) = if self.vorbohren {
                (5., 7., 3.)
            } else if rho <= 420. {
                (if d < 5. { 10. } else { 12. }, 10., 5.)
            } else {
                (15., 15., 7.)
            };
            let platte = if de || self.art == Platte::Sperrholz {
                3. * d
            } else {
                if !pos(self.zusatz[3]) {
                    return Err("Randabstand der OSB-Platte aus österreichischer Anwendung oder Produktnachweis ergänzen.".into());
                }
                self.zusatz[3]
            };
            min[0] = min[0].max((0.85_f64 * a1).max(14.) * d);
            min[1] = min[1].max(a3 * d);
            min[2] = min[2].max(a4 * d);
            min[3] = min[3].max(platte);
            if de {
                max = max.min(40. * d)
            }
        } else if !pos(rk)
            || !pos(kser)
            || min.iter().any(|&z| !pos(z))
            || self.fu != 0.
            || self.my_rk != 0.
        {
            return Err("Für Schrauben Scherwiderstand je Fuge, Verschiebungsmodul und alle vier Mindestabstände aus ETA einschließlich Reihenwirkung angeben.".into());
        }
        let max_mitte = (2. * self.s_mm)
            .min(300.)
            .min(if nagel && de { 80. * d } else { 300. });
        if !ok(self.s_mm, min[0], max)
            || !t.mitte_mm.is_empty() && !ok(self.s_mitte_mm, min[0], max_mitte)
        {
            return Err(format!("Randabstand in der Reihe {:.1} bis {max:.1} mm, Abstand am Zwischenständer bis {max_mitte:.1} mm erforderlich.",min[0]));
        }
        let a = self.kante_mm;
        let rechts = t.rand_mm.min(w.rahmen_mm[0]).min(w.rahmen_mm[1]) - min[2];
        if !ok(a, min[2].max(min[3]), rechts) || !t.mitte_mm.is_empty() && 0.5 * t.innen_mm < min[2]
        {
            return Err("Umlaufenden Randstreifen der Beplankung und beidseitige Randabstände im Holz prüfen.".into());
        }
        let frei = h - w.rahmen_mm.iter().sum::<f64>();
        // Geschlossener Umfang mit gemeinsamem Eckbefestiger. Eigene Teilung
        // auf den Zwischenständern. Keine Schattenreihe im Rähm oder am Fuß.
        let r1 = Reihe::neu(b, a.max(min[1]), self.s_mm)?;
        let r2 = Reihe::neu(h, a, self.s_mm)?;
        if r1.start_mm > t.rand_mm - min[2] + EPS
            || r2.start_mm > w.rahmen_mm[0].min(w.rahmen_mm[1]) - min[2] + EPS
            || r2.start_mm + self.s_mm + EPS < w.rahmen_mm[0].max(w.rahmen_mm[1]) + min[1]
            || r2.anzahl < 4
        {
            return Err("Die geschlossene Randreihe passt nicht zur Rippengeometrie. Abstand, Mindestabstand der Randachse und Breiten der Randhölzer anpassen.".into());
        }
        let r3 = if t.mitte_mm.is_empty() {
            Reihe {
                start_mm: 0.,
                ende_mm: 0.,
                anzahl: 0,
                schritt_mm: 0.,
            }
        } else {
            Reihe::neu(frei, min[1], self.s_mitte_mm)?
        };
        if r1.start_mm > self.s_mm + EPS
            || r2.start_mm > self.s_mm + EPS
            || r3.start_mm > self.s_mitte_mm + EPS
        {
            return Err(
                "Endabstand in der Reihe ist größer als der angesetzte Befestigungsabstand.".into(),
            );
        }
        if licht > 100. * self.dicke_mm + EPS {
            return Err(
                "Lichter Ständerabstand / Dicke > 100. Gesonderten Schubbeulnachweis führen."
                    .into(),
            );
        }
        let anzahl = 2 * (r1.anzahl + r2.anzahl - 2) + t.mitte_mm.len() * r3.anzahl;
        if !pos(rk) || !pos(kser) {
            return Err("Unbrauchbarer Befestigerwiderstand oder Verschiebungsmodul.".into());
        }
        Ok(PlatteWert {
            seite: j,
            feuchte,
            d_mm: d,
            eindringen_mm: p,
            s_mm: self.s_mm,
            t_mm: self.dicke_mm,
            g_mpa: self.g,
            fv_mpa: self.fv,
            ft_min_mpa: self.ft_min,
            my_rk_nmm: my,
            fh_mpa: fh,
            johansen_a_b_c_d_e_f_kn: modi,
            modus,
            f_rk_kn: rk,
            kser_n_mm: kser,
            minimum_s_ende_rand_platte_mm: min,
            maximum_rand_mitte_mm: [max, max_mitte],
            reihen: [r1, r2, r3],
            anzahl,
            beul_faktor: (n.beulgrenze * self.dicke_mm / licht).min(1.),
            k_schub: n.scherfaktor[usize::from(t.seiten.iter().all(Option::is_some))],
        })
    }
}
pub(super) fn vorbereiten(
    w: &Wand,
    t: &Tafel,
    n: &National,
    g: &Geometrie,
    breite: f64,
    de: bool,
) -> R<Daten> {
    let h = 1000. * g.grenzen[3];
    let b = (t.bis_m - t.von_m) * 1000.;
    let stiel = h - w.rahmen_mm.iter().sum::<f64>();
    if !t.durchgehend || !beleg(&t.beleg) || !ok(b + EPS, h / 4., 150000.) || stiel <= 100. {
        return Err("Geschlossene, an allen Rändern schubsteif befestigte Vollhöhenplatte ohne Stöße mit b ≥ h/4 und freier Ständerhöhe erforderlich.".into());
    }
    if !ok(t.rand_mm, 30., 0.49 * b)
        || !ok(t.netto_pfosten, 0.1, 1.)
        || t.innen_zug_rd_kn
            .is_some_and(|x| !ok(x, 0.001, 1e6) || t.mitte_mm.is_empty())
        || t.mitte_mm.len() > 120
        || t.knick_rand_mm.iter().any(|&l| !ok(l, 10., 60000.))
        || !t.mitte_mm.is_empty()
            && (!ok(t.innen_mm, 25., 0.5 * b)
                || t.knick_innen_mm.iter().any(|&l| !ok(l, 10., 60000.)))
    {
        return Err("Randständer, Nettoanteil, Zwischenständer und freie Knicklängen in beiden Richtungen prüfen.".into());
    }
    let mut xx = vec![0.5 * t.rand_mm];
    xx.extend(&t.mitte_mm);
    xx.push(b - 0.5 * t.rand_mm);
    let mut licht = 0_f64;
    for (i, p) in xx.windows(2).enumerate() {
        let a = if i == 0 { t.rand_mm } else { t.innen_mm };
        let c = if i + 2 == xx.len() {
            t.rand_mm
        } else {
            t.innen_mm
        };
        let ab = p[1] - p[0] - (a + c) * 0.5;
        if !pos(ab) {
            return Err("Ständerachsen aufsteigend ab linker Tafelkante anordnen. Überlappungen sind unzulässig.".into());
        }
        licht = licht.max(ab);
    }
    for (i, z) in t.enden.iter().enumerate() {
        if !z.direkt
            || ![z.zug_rd_kn, z.druck_rd_kn, z.k_kn_mm]
                .iter()
                .all(|&x| ok(x, 0.001, 1e6))
            || !ok(z.kdef, 0., 20.)
            || !beleg(&z.beleg)
        {
            return Err(format!("{} fehlt die bestätigte direkte Endverankerung mit Zug- und Druckwiderstand, Steifigkeit und Quelle.",if i==0{"Links"}else{"Rechts"}));
        }
    }
    let a = &t.winkel;
    if !(1..=500).contains(&a.anzahl)
        || !ok(a.kdef, 0., 20.)
        || !beleg(&a.beleg)
        || ![a.rd_kn[0], a.rd_kn[1], a.k_kn_mm, t.kopf_rd_kn]
            .iter()
            .all(|&x| ok(x, 0.001, 1e6))
    {
        return Err(
            "Schubwinkel beider Lastrichtungen und Kopfübergang vollständig belegen.".into(),
        );
    }
    let mut seiten = vec![];
    for (i, z) in t.seiten.iter().enumerate() {
        if let Some(q) = z {
            seiten.push(
                q.wert(i, w, t, n, b, h, licht, de)
                    .map_err(|e| format!("Seite {} · {e}", i + 1))?,
            )
        }
    }
    if seiten.is_empty() {
        return Err("Mindestens eine aussteifende Beplankung erforderlich.".into());
    }
    if w.tiefe_mm + seiten.iter().map(|p| p.t_mm).sum::<f64>() > breite + EPS {
        return Err("Rippentiefe und beide Beplankungen überschreiten die Wanddicke.".into());
    }
    if seiten.iter().map(|p| p.eindringen_mm).sum::<f64>() > w.tiefe_mm + EPS {
        return Err("Gegenüberliegende Befestiger überschneiden sich im Holz. Eine versetzte Befestigung erfordert einen gesonderten Nachweis.".into());
    }
    let additiv = if let [Some(a), Some(b)] = &t.seiten {
        if a == b {
            1.
        } else if t.aehnlich {
            0.75
        } else {
            0.5
        }
    } else {
        0.
    };
    let x_mm = xx.iter().map(|&x| 1000. * t.von_m + x).collect();
    Ok(Daten {
        b_mm: b,
        h_mm: h,
        x_mm,
        hebel_mm: b - t.rand_mm,
        licht_mm: licht,
        c_i: (2. * b / h).min(1.),
        additiv,
        seiten,
    })
}
