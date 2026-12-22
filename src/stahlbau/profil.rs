//! Doppelt symmetrische Querschnitte. Innen wird mit mm gerechnet. Die einzige
//! Umrechnung zur FEM findet in Profil::fem statt. b liegt in y, h in z.
use super::{belegt, gueltig, R};
use serde::{Deserialize, Serialize};
use std::f64::consts::PI;

#[derive(Clone, Copy, Debug, Default, PartialEq, Serialize, Deserialize)]
pub(super) enum Form {
    #[default]
    Voll,
    Walz,
    Geschweisst,
    KastenWarm,
    KastenKalt,
    RohrWarm,
    RohrKalt,
}
impl Form {
    pub(super) const ALLE: [Form; 7] = [
        Self::Voll,
        Self::Walz,
        Self::Geschweisst,
        Self::KastenWarm,
        Self::KastenKalt,
        Self::RohrWarm,
        Self::RohrKalt,
    ];
    pub(super) fn titel(self) -> &'static str {
        match self {
            Self::Voll => "Vollrechteck",
            Self::Walz => "I/H gewalzt",
            Self::Geschweisst => "I/H geschweißt",
            Self::KastenWarm => "Rechteckrohr warmgefertigt",
            Self::KastenKalt => "Rechteckrohr kaltgefertigt",
            Self::RohrWarm => "Rundrohr warmgefertigt",
            Self::RohrKalt => "Rundrohr kaltgefertigt",
        }
    }
    pub(super) fn i(self) -> bool {
        matches!(self, Self::Walz | Self::Geschweisst)
    }
    pub(super) fn rhs(self) -> bool {
        matches!(self, Self::KastenWarm | Self::KastenKalt)
    }
    pub(super) fn chs(self) -> bool {
        matches!(self, Self::RohrWarm | Self::RohrKalt)
    }
}

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Profil {
    pub(super) form: Form,
    pub(super) steg_mm: f64,
    pub(super) gurt_mm: f64,
    pub(super) radius_mm: f64,
    pub(super) innenradius_mm: f64,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub(super) katalog: Option<Katalog>,
}

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub(super) struct Katalog {
    pub(super) quelle: String,
    pub(super) j_cm4: f64,
    pub(super) iw_cm6: f64,
    pub(super) bestaetigt: String,
}

#[derive(Clone, Debug, Serialize)]
pub(super) struct Werte {
    pub form: Form,
    pub b_mm: f64,
    pub h_mm: f64,
    pub a_mm2: f64,
    pub iy_mm4: f64,
    pub iz_mm4: f64,
    pub j_mm4: f64,
    pub iw_mm6: f64,
    pub wy_mm3: f64,
    pub wz_mm3: f64,
    pub wpl_y_mm3: f64,
    pub wpl_z_mm3: f64,
    pub wt_mm3: f64,
    // V / Av,el ist die Betragsgrenze |V| S / (I t) ohne Fließreserve.
    pub av_el_y_mm2: f64,
    pub av_el_z_mm2: f64,
    pub dicke_mm: f64,
    pub torsion: String,
}

#[derive(Clone, Copy)]
struct Integrale {
    a: f64,
    iy: f64,
    iz: f64,
    // Erste Flächenmomente von oberer und rechter Hälfte.
    sy: f64,
    sz: f64,
}

impl Integrale {
    fn rechteck(b: f64, h: f64) -> Self {
        Self {
            a: b * h,
            iy: b * h.powi(3) / 12.,
            iz: h * b.powi(3) / 12.,
            sy: b * h * h / 8.,
            sz: h * b * b / 8.,
        }
    }
    fn ohne(self, k: Self) -> Self {
        Self {
            a: self.a - k.a,
            iy: self.iy - k.iy,
            iz: self.iz - k.iz,
            sy: self.sy - k.sy,
            sz: self.sz - k.sz,
        }
    }
    // Ein Quadrat minus Viertelkreis je Ecke. y und z sind die Abstände der
    // Kreismittelpunkte. Beim Steg liegt das Zwickelstück in Richtung -y.
    fn ecken(&mut self, r: f64, y: f64, z: f64, innen: bool) {
        let a = r * r * (1. - PI / 4.);
        let s = r.powi(3) / 6.;
        let j = r.powi(4) * (1. / 3. - PI / 16.);
        let f = if innen { 1. } else { -1. };
        self.a += 4. * f * a;
        self.iy += 4. * f * (a * z * z + 2. * z * s + j);
        self.iz += 4. * f * (a * y * y - 2. * y * f * s + j);
        self.sy += 2. * f * (a * z + s);
        self.sz += 2. * f * (a * y - f * s);
    }
    fn gerundet(b: f64, h: f64, r: f64) -> Self {
        let mut v = Self::rechteck(b, h);
        v.ecken(r, b / 2. - r, h / 2. - r, false);
        v
    }
}

// Saint-Venant, Rechteck. Die Restglieder der J-Reihe fallen mit n^-5.
// Für die Spannung am langen Rand geht der Beitrag für große n gegen null.
fn massiv(b: f64, h: f64) -> (f64, f64) {
    let (a, t) = (b.max(h), b.min(h));
    let (mut sum, mut rand) = (0., 0.);
    for i in (1..200).step_by(2) {
        let n = i as f64;
        let x = n * PI * a / (2. * t);
        sum += x.tanh() / n.powi(5);
        if x < 50. {
            rand += 1. / (n * n * x.cosh());
        }
    }
    let j = a * t.powi(3) / 3. * (1. - 192. / PI.powi(5) * t / a * sum);
    (j, j / (t * (1. - 8. / PI.powi(2) * rand)))
}

impl Profil {
    pub(super) fn katalog_key(&self, b: f64, h: f64) -> String {
        let mut p = self.clone();
        if let Some(k) = &mut p.katalog {
            k.bestaetigt.clear();
        }
        crate::system::hash(&("EC3/Profil/1", b, h, p))
    }
    fn walz(masse: [f64; 5], j: f64, iw: f64, name: &str) -> Self {
        let [b, h, steg_mm, gurt_mm, radius_mm] = masse;
        let mut p = Self {
            form: Form::Walz,
            steg_mm,
            gurt_mm,
            radius_mm,
            innenradius_mm: 0.,
            katalog: Some(Katalog {
                quelle: format!(
                    "{name} · ArcelorMittal Europe, Sections and Merchant Bars 2026-3, Iₜ und Iω"
                ),
                j_cm4: j,
                iw_cm6: iw,
                bestaetigt: String::new(),
            }),
        };
        let key = p.katalog_key(b / 1000., h / 1000.);
        p.katalog.as_mut().unwrap().bestaetigt = key;
        p
    }
    pub fn ipe300() -> Self {
        Self::walz([150., 300., 7.1, 10.7, 15.], 19.91, 125900., "IPE 300")
    }
    pub fn heb200() -> Self {
        Self::walz([200., 200., 9., 15., 18.], 59.70, 171100., "HE 200 B")
    }

    pub fn fem(&self, b: f64, h: f64) -> R<[f64; 4]> {
        self.werte(b, h).map(|p| {
            [
                p.a_mm2 * 1e-6,
                p.iy_mm4 * 1e-12,
                p.iz_mm4 * 1e-12,
                p.j_mm4 * 1e-12,
            ]
        })
    }

    pub(super) fn werte(&self, breite: f64, hoehe: f64) -> R<Werte> {
        let (b, h) = (breite * 1000., hoehe * 1000.);
        let (tw, tf, r, ri) = (
            self.steg_mm,
            self.gurt_mm,
            self.radius_mm,
            self.innenradius_mm,
        );
        if !gueltig(b, 2., 30000.)
            || !gueltig(h, 2., 30000.)
            || ![tw, tf, r, ri].iter().all(|&x| gueltig(x, 0., 15000.))
        {
            return Err("Breite und Höhe in m sowie Profilmaße in mm prüfen.".into());
        }
        let (k, j, iw, wt, v_y, v_z, dicke, ansatz) = match self.form {
            Form::Voll => {
                if [tw, tf, r, ri].iter().any(|&v| v != 0.) {
                    return Err("Vollrechteck ohne Wanddicken und Eckradien anlegen.".into());
                }
                let k = Integrale::rechteck(b, h);
                let (j, wt) = massiv(b, h);
                (
                    k,
                    j,
                    0.,
                    wt,
                    k.a / 1.5,
                    k.a / 1.5,
                    b.min(h),
                    "Saint-Venant · Rechteckreihe",
                )
            }
            Form::Walz | Form::Geschweisst => {
                if tw < 1.
                    || tf < 1.
                    || tw + 2. * r >= b
                    || 2. * (tf + r) >= h
                    || ri != 0.
                    || (self.form == Form::Geschweisst && r != 0.)
                    || (self.form == Form::Walz && r == 0.)
                {
                    return Err("I/H-Profil prüfen. Steg, zwei Flansche und Walzradien benötigen freie Zwischenräume. Schweißnähte bleiben außerhalb des Bruttoquerschnitts.".into());
                }
                let hw = h - 2. * tf;
                let mut k = Integrale::rechteck(b, h).ohne(Integrale::rechteck(b - tw, hw));
                // Beim Abzug aus dem Hüllrechteck liegen die Ausschnitte am
                // Außenrand. Iz und Sz erhalten daher den zentrierten Steg.
                k.iz = (2. * tf * b.powi(3) + hw * tw.powi(3)) / 12.;
                k.sz = (2. * tf * b.powi(2) + hw * tw.powi(2)) / 8.;
                k.ecken(r, tw / 2. + r, h / 2. - tf - r, true);
                let x = tw / tf;
                let y = r / tf;
                let alpha = -0.042 + 0.2204 * x + 0.1355 * y - 0.0865 * x * y - 0.0725 * x * x;
                let d = ((tf + r).powi(2) + tw * (r + tw / 4.)) / (2. * r + tf);
                let mut j = (2. * b * tf.powi(3) + hw * tw.powi(3)) / 3. + 2. * alpha * d.powi(4)
                    - 0.42 * tf.powi(4);
                let mut iw = tf * b.powi(3) * (h - tf).powi(2) / 24.;
                if let Some(t) = &self.katalog {
                    let jt = t.j_cm4 * 1e4;
                    let iwt = t.iw_cm6 * 1e6;
                    if !belegt(&t.quelle)
                        || !gueltig(jt, j * 0.5, j * 2.)
                        || !gueltig(iwt, iw * 0.5, iw * 2.)
                    {
                        return Err("Quelle, Einheit und Größenordnung der Tabellenwerte J und Iω mit dem Profil abgleichen.".into());
                    }
                    if t.bestaetigt != self.katalog_key(breite, hoehe) {
                        return Err("Iₜ und Iω für die aktuellen Profilmaße und die genannte Quelle bestätigen.".into());
                    }
                    j = jt;
                    iw = iwt;
                } else if !(0.3..=1.5).contains(&x) || y > 2.5 || b < 4. * tf || hw < 3. * tw {
                    return Err(
                        "Bei dieser I/H-Geometrie belegte Torsions- und Wölbkennwerte eintragen."
                            .into(),
                    );
                }
                let wt = j / tw.max(tf);
                let av_y = k.iz * 2. * tf / k.sz;
                let av_z = (k.iy * tw / k.sy).min(k.iy * 4. / (b * h));
                (
                    k,
                    j,
                    iw,
                    wt,
                    av_y,
                    av_z,
                    tw.max(tf),
                    if self.katalog.is_some() {
                        "Iₜ und Iω aus bestätigter Profiltabelle"
                    } else {
                        "SCI P385 B.2 und B.3 · I/H, Näherung"
                    },
                )
            }

            Form::KastenWarm | Form::KastenKalt => {
                // Abgerundetes Außenrechteck minus Innenrechteck. Der mittlere
                // Radius bestimmt den Umfang der Wandmittellinie.
                if tw < 1.
                    || tf != 0.
                    || 2. * (tw + ri) >= b.min(h)
                    || 2. * r >= b.min(h)
                    || r < ri
                    || r < tw
                    || r - ri > tw * 1.5
                    || 2. * tw >= b.min(h)
                {
                    return Err("Rechteckrohr prüfen. Wanddicke, Außenradius und Innenradius mit dem Produktblatt abgleichen.".into());
                }
                let k = Integrale::gerundet(b, h, r).ohne(Integrale::gerundet(
                    b - 2. * tw,
                    h - 2. * tw,
                    ri,
                ));
                let rm = (r + ri) / 2.;
                let am = (b - tw) * (h - tw) - (4. - PI) * rm * rm;
                let u = 2. * (b + h - 2. * tw) - 2. * rm * (4. - PI);
                let j = 4. * am * am * tw / u + u * tw.powi(3) / 3.;
                let wt = j / (tw + 2. * am / u);
                (
                    k,
                    j,
                    0.,
                    wt,
                    k.iz * 2. * tw / k.sz,
                    k.iy * 2. * tw / k.sy,
                    tw,
                    "Rechteckrohr · Mittellinie mit Eckradien nach Produktnorm, Näherung",
                )
            }
            Form::RohrWarm | Form::RohrKalt => {
                if (b - h).abs() > 1e-6
                    || tw < 1.
                    || 2. * tw >= b
                    || tf != 0.
                    || r != 0.
                    || ri != 0.
                {
                    return Err("Für das Rundrohr b = h = Außendurchmesser und eine gültige Wanddicke angeben.".into());
                }
                let di = b - 2. * tw;
                let a = PI * (b * b - di * di) / 4.;
                let i = PI * (b.powi(4) - di.powi(4)) / 64.;
                let s = (b.powi(3) - di.powi(3)) / 12.;
                let av = i * 2. * tw / s;
                (
                    Integrale {
                        a,
                        iy: i,
                        iz: i,
                        sy: s,
                        sz: s,
                    },
                    2. * i,
                    0.,
                    4. * i / b,
                    av,
                    av,
                    tw,
                    "Kreisring · polares Flächenträgheitsmoment",
                )
            }
        };
        if !self.form.i() && self.katalog.is_some() {
            return Err("Tabelleneingabe von Iₜ und Iω ist nur bei I/H möglich.".into());
        }
        if ![k.a, k.iy, k.iz, k.sy, k.sz, j, wt, v_y, v_z]
            .iter()
            .all(|v| v.is_finite() && *v > 0.)
            || k.a > b * h * (1. + 1e-8)
            || j > (k.iy + k.iz) * (1. + 1e-6)
        {
            return Err("Das Profil ergibt unzulässige Querschnittswerte. Maße, Radien und Einheiten prüfen.".into());
        }
        Ok(Werte {
            form: self.form,
            b_mm: b,
            h_mm: h,
            a_mm2: k.a,
            iy_mm4: k.iy,
            iz_mm4: k.iz,
            j_mm4: j,
            iw_mm6: iw,
            wy_mm3: 2. * k.iy / h,
            wz_mm3: 2. * k.iz / b,
            wpl_y_mm3: 2. * k.sy,
            wpl_z_mm3: 2. * k.sz,
            wt_mm3: wt,
            av_el_y_mm2: v_y,
            av_el_z_mm2: v_z,
            dicke_mm: dicke,
            torsion: ansatz.into(),
        })
    }
}

/// Validierte Außen- und Innenkontur in Metern, um dieselbe Stabachse wie in der FEM.
pub(crate) enum Umriss {
    Voll,
    I { steg: f64, gurt: f64, radius: f64 },
    Kasten { wand: f64, aussen: f64, innen: f64 },
    Rund { wand: f64 },
}
impl Profil {
    pub(crate) fn umriss(&self, b: f64, h: f64) -> R<(&'static str, Umriss)> {
        self.werte(b, h)?;
        let wand = self.steg_mm * 0.001;
        let radius = self.radius_mm * 0.001;
        Ok((
            self.form.titel(),
            match self.form {
                Form::Voll => Umriss::Voll,
                Form::Geschweisst | Form::Walz => Umriss::I {
                    steg: wand,
                    gurt: self.gurt_mm * 0.001,
                    radius,
                },
                Form::KastenKalt | Form::KastenWarm => Umriss::Kasten {
                    wand,
                    aussen: radius,
                    innen: self.innenradius_mm * 0.001,
                },
                Form::RohrWarm | Form::RohrKalt => Umriss::Rund { wand },
            },
        ))
    }
}
