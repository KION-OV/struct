//! Bezugspunkt im realen Profil und Nennspannungsübertragung am Rissort.
//! Tabellenbedingungen bleiben zusammen mit der Rechnung im Bericht.
use super::*;

pub(super) const SIGMA: [u16; 14] = [160, 140, 125, 112, 100, 90, 80, 71, 63, 56, 50, 45, 40, 36];
pub(super) const TAU: [u16; 2] = [100, 80];
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub(super) enum Fall {
    #[default]
    Offen,
    Walzblech,
    Walzprofil,
    Nahtlos,
    SchnittGeschliffen,
    Brennschnitt,
    LaengsVoll,
    LaengsKehl,
    LaengsAnsatz,
    LaengsHand,
    QuerBlech,
    QuerVoll,
    QuerWulst,
    Rippe,
    Hals,
    Rohrstoss,
    Kastenstoss,
    SchraubeZug,
    SchraubenSchaft,
    Belegt,
}
impl Fall {
    pub const ALLE: [Self; 20] = [
        Self::Offen,
        Self::Walzblech,
        Self::Walzprofil,
        Self::Nahtlos,
        Self::SchnittGeschliffen,
        Self::Brennschnitt,
        Self::LaengsVoll,
        Self::LaengsKehl,
        Self::LaengsAnsatz,
        Self::LaengsHand,
        Self::QuerBlech,
        Self::QuerVoll,
        Self::QuerWulst,
        Self::Rippe,
        Self::Hals,
        Self::Rohrstoss,
        Self::Kastenstoss,
        Self::SchraubeZug,
        Self::SchraubenSchaft,
        Self::Belegt,
    ];
    pub fn titel(self) -> &'static str {
        match self {
            Self::Offen => "Kerbfall wählen",
            Self::Walzblech => "8.1 · 1 · Gewalztes Blech oder Flachstahl",
            Self::Walzprofil => "8.1 · 2 · Walzprofil",
            Self::Nahtlos => "8.1 · 3 · Nahtloses Rohr",
            Self::SchnittGeschliffen => "8.1 · 4 · Überarbeiteter Brennschnitt",
            Self::Brennschnitt => "8.1 · 5 · Brennschnitt",
            Self::LaengsVoll => "8.2 · 1 · Mechanisierte Längsnaht, durchgeschweißt",
            Self::LaengsKehl => "8.2 · 2 · Mechanisierte Längskehlnaht",
            Self::LaengsAnsatz => "8.2 · 3 · Mechanisierte Längsnaht mit Ansatz",
            Self::LaengsHand => "8.2 · 5 · Längsnaht von Hand",
            Self::QuerBlech => "8.3 · 1 · Querstoß im Blech",
            Self::QuerVoll => "8.3 · 3 · Vollstoß im Walzprofil, geschliffen",
            Self::QuerWulst => "8.3 · 6 · Vollstoß im Walzprofil, Nahtüberhöhung",
            Self::Rippe => "8.4 · 1 · Längsrippe",
            Self::Hals => "8.5 · 8 · Schubfluss im Halsnahtpaar",
            Self::Rohrstoss => "8.6 · 3 · Vollstoß im Rundrohr",
            Self::Kastenstoss => "8.6 · 4 · Vollstoß im Rechteckrohr",
            Self::SchraubeZug => "8.1 · 14 · Gewinde unter Zug",
            Self::SchraubenSchaft => "8.1 · 15 · Schraubenschaft unter Schub",
            Self::Belegt => "Weitere Nennspannungsklasse mit Einzelnachweis",
        }
    }
    pub fn bedingung(self) -> &'static str {
        match self{
            Self::Offen=>"Prüfort, Beanspruchungsrichtung und Fertigung müssen zum Kerbfall passen.",
            Self::Walzblech|Self::Walzprofil|Self::Nahtlos=>"Gewalzte Ränder bzw. nahtloses Profil belegen. Kantenschäden und Fehlstellen ausschleifen, Übergänge glätten. Schub nach 8.1 Nr. 6/7.",
            Self::SchnittGeschliffen=>"Maschineller Brennschnitt nachbearbeitet, Randkerben entfernt, Kanten gebrochen, Schleifrichtung parallel zur Beanspruchung. Ecken und Schweißreparaturen prüfen.",
            Self::Brennschnitt=>"Schnittqualität und Riefen nach EN 1090 belegen. Innenkanten ausrunden oder kf ansetzen. Keine mit Schweißgut gefüllten Fehlstellen.",
            Self::LaengsVoll=>"Beidseitig durchgeschweißt, vollmechanisch ohne Ansatzstellen. Reparaturen samt Prüfung dokumentieren.",
            Self::LaengsKehl=>"Durchgehende, vollmechanisierte Kehlnähte ohne Ansatzstellen. Reparaturen, Gurtplattenenden und Nahtschub gesondert beurteilen.",
            Self::LaengsAnsatz=>"Durchgehende, vollmechanisierte Doppelkehlnähte oder beidseitig durchgeschweißte Nähte mit Ansatzstellen.",
            Self::LaengsHand=>"Durchgehende handgeschweißte Kehl-, HV- oder DHV-Naht. Passung und vollständige Wurzelerfassung belegen.",
            Self::QuerBlech=>"Beidseitig geschweißte Stumpfnaht ohne Badsicherung, ZFP, entferntes An- und Auslaufstück. Naht und Ränder in Kraftrichtung bündig schleifen.",
            Self::QuerVoll=>"Gleiche Profile ohne Maßversatz und Freischnitte. Beidseitige Schweißung ohne Badsicherung, ZFP, An- und Auslaufstücke entfernt. In Kraftrichtung bündig geschliffen.",
            Self::QuerWulst=>"Vollstoß ohne Freischnitte oder Badsicherung. Beidseitige Schweißung mit ZFP. Überhöhung höchstens 10 % der Nahtbreite, weicher Übergang, An- und Auslaufstücke entfernt und Kanten geschliffen.",
            Self::Rippe=>"Längsrippe mit Dicke kleiner als Höhe. Länge L in Beanspruchungsrichtung am tatsächlichen Anschluss messen.",
            Self::Hals=>"Durchgehende, gleiche Kehlnähte am Steg-Flansch-Übergang. Nur der Längsschub in den beiden Kehlen wird ausgewertet. Querzug, Grundwerkstoff und Nahtenden separat prüfen.",
            Self::Rohrstoss|Self::Kastenstoss=>"Wand bis 12,5 mm. Durchgeschweißter Stumpfstoß in Wannenlage, Überhöhung höchstens 10 % der Nahtdicke, weicher Übergang. Fehlergrenzen gemäß EN 1090 nachweisen. Keine Höherstufung.",
            Self::SchraubeZug=>"Gerolltes oder geschnittenes Gewinde. Lokales Modell am Spannungsquerschnitt einschließlich Abstützkräften, Biegung und Vorspannung belegen. Keine Öffnungs- oder Steifigkeitswechsel.",
            Self::SchraubenSchaft=>"Ein- oder zweischnittig, Gewinde außerhalb der Scherfläche, Schub am Schaft. Bei Lastumkehr nur Passschrauben. Sonst Güte 5.6, 8.8 oder 10.9.",
            Self::Belegt=>"Tabellennummer, Zeile, Rissort, kₛ und Beanspruchungsrichtung dokumentieren. Nur Nennspannungsklassen mit Standardkurve und üblicher Interaktion. Keine Hauptspannungs-, Versuchs- oder Strukturspannungsklassen.",
        }
    }
    pub fn ungeschweisst(self) -> bool {
        matches!(
            self,
            Self::Walzblech
                | Self::Walzprofil
                | Self::Nahtlos
                | Self::SchnittGeschliffen
                | Self::Brennschnitt
        )
    }
    pub fn lokal(self) -> bool {
        matches!(
            self,
            Self::SchraubeZug | Self::SchraubenSchaft | Self::Belegt
        )
    }
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub(super) struct Kerbe {
    pub fall: Fall,
    pub quelle: String,
    pub qualitaet: String,
    pub wetterfest: bool,
    pub druck: bool,
    pub waerme: String,
    pub laenge_mm: f64,
    pub dicke_mm: f64,
    pub hoehe_mm: f64,
    pub a_mm: f64,
    pub d_mm: f64,
    pub pass: bool,
    pub klasse: [u16; 2],
    pub ks: Spannung,
    pub kf: Spannung,
    pub konzentration: String,
    pub projekt: bool,
    pub schub_y: bool,
    pub modell: String,
    pub matrix: [Kraefte; 2],
    pub schlank: String,
}
impl Default for Kerbe {
    fn default() -> Self {
        Self {
            fall: Fall::Offen,
            quelle: String::new(),
            qualitaet: String::new(),
            wetterfest: false,
            druck: false,
            waerme: String::new(),
            laenge_mm: 0.,
            dicke_mm: 0.,
            hoehe_mm: 0.,
            a_mm: 0.,
            d_mm: 0.,
            pass: false,
            klasse: [0, 0],
            ks: [1.; 2],
            kf: [1.; 2],
            konzentration: String::new(),
            projekt: false,
            schub_y: false,
            modell: String::new(),
            matrix: [[0.; 6]; 2],
            schlank: String::new(),
        }
    }
}
#[derive(Debug, Serialize)]
pub(super) struct Schnitt {
    pub profil: &'static str,
    pub b_mm: f64,
    pub h_mm: f64,
    pub steg_mm: f64,
    pub gurt_mm: f64,
    pub radius_mm: f64,
    pub a_mm2: f64,
    pub iy_mm4: f64,
    pub iz_mm4: f64,
    pub dicke_mm: f64,
    pub kerbfall: &'static str,
    pub anforderungen: &'static str,
    pub formel: &'static str,
    pub klasse: [u16; 2],
    pub ks: Spannung,
    pub kf: Spannung,
    pub druck: bool,
    pub einfluss: [Kraefte; 2],
    pub ungeprueft: Vec<usize>,
    pub schlank: bool,
}

fn innen(q: &Brandprofil, y: f64, z: f64) -> bool {
    let (b, h, r, tw, tf) = (q.b_mm / 2., q.h_mm / 2., q.radius_mm, q.steg_mm, q.gurt_mm);
    if y > b + TOL || z > h + TOL {
        return false;
    }
    if q.i_profil {
        z >= h - tf - TOL
            || y <= tw / 2. + TOL
            || (z > h - tf - r
                && y < tw / 2. + r
                && (y - tw / 2. - r).hypot(z - h + tf + r) >= r - TOL)
    } else if q.rund {
        let rho = y.hypot(z);
        rho <= b + TOL && rho >= b - tw - TOL
    } else if q.hohl {
        let abstand = |x: f64, z0: f64, r0: f64| {
            let dx = y - x + r0;
            let dz = z - z0 + r0;
            dx.max(0.).hypot(dz.max(0.)) + dx.max(dz).min(0.) - r0
        };
        abstand(b, h, r) <= TOL && abstand(b - tw, h - tw, q.innenradius_mm) >= -TOL
    } else {
        true
    }
}

// Q(z) = erstes Flächenmoment oberhalb |z|. Die beiden Walzzwickel
// werden analytisch über ihren Kreisbogen integriert.
fn schub_i(q: &Brandprofil, z: f64) -> f64 {
    let (h, b, tf, tw, r) = (q.h_mm / 2., q.b_mm, q.gurt_mm, q.steg_mm, q.radius_mm);
    let oben = h - tf;
    if z > oben + TOL {
        return 1000. * (h * h - z * z).max(0.) / (2. * q.iy_mm4);
    }
    let start = oben - r;
    let mut moment = b * tf * (h - tf / 2.) + tw * (oben * oben - z * z).max(0.) / 2.;
    let mut breite = tw;
    if r > 0. {
        let t = (z - start).clamp(0., r);
        let bogen = |a: f64| (r * r - a * a).max(0.).sqrt();
        let integral = |a: f64| {
            r * (start * a + a * a / 2.) - start * (a * bogen(a) + r * r * (a / r).asin()) / 2.
                + bogen(a).powi(3) / 3.
        };
        moment += 2. * (integral(r) - integral(t));
        breite += 2. * (r - bogen(t));
    }
    1000. * moment / (q.iy_mm4 * breite)
}

fn schlank(q: &Brandprofil, fy: f64) -> bool {
    let e = (235. / fy).sqrt();
    if q.rund {
        q.b_mm / q.steg_mm > 90. * e * e
    } else if q.hohl {
        (q.b_mm.max(q.h_mm) - 2. * (q.steg_mm + q.innenradius_mm)) / q.steg_mm > 42. * e
    } else if q.i_profil {
        (q.b_mm - q.steg_mm - 2. * q.radius_mm) / (2. * q.gurt_mm) > 14. * e
            || (q.h_mm - 2. * (q.gurt_mm + q.radius_mm)) / q.steg_mm > 42. * e
    } else {
        false
    }
}

fn klasse(k: &Kerbe, q: &Brandprofil) -> R<([u16; 2], Spannung)> {
    use Fall::*;
    let mut ks = [1.; 2];
    let profil = q.form == "I/H gewalzt";
    let blech = q.form == "Vollrechteck";
    let geschweisst = q.form == "I/H geschweißt";
    let mut klasse = match k.fall {
        Offen => return Err("Tatsächlichen Rissort und zutreffenden Kerbfall auswählen.".into()),
        Walzblech if blech => [160, 100],
        Walzprofil if profil => [160, 100],
        Nahtlos if q.hohl => [160, 100],
        SchnittGeschliffen if blech || geschweisst => [140, 0],
        Brennschnitt if blech || geschweisst => [125, 0],
        LaengsVoll | LaengsKehl if geschweisst => [125, 0],
        LaengsAnsatz if geschweisst => [112, 0],
        LaengsHand if geschweisst => [100, 0],
        QuerBlech | QuerVoll | QuerWulst if if k.fall == QuerBlech { blech } else { profil } => {
            // Konservativ mit größter Dicke im gesamten Profilstoß.
            ks[0] = (25. / q.dicke_mm).min(1.).powf(0.2);
            [if k.fall == QuerWulst { 90 } else { 112 }, 0]
        }
        Rippe if !q.hohl => {
            if !bereich(k.laenge_mm, 1., 1e5)
                || !bereich(k.hoehe_mm, 1., 1e4)
                || !bereich(k.dicke_mm, 1., k.hoehe_mm)
                || k.dicke_mm >= k.hoehe_mm
            {
                return Err("Länge, Höhe und Dicke der Längsrippe prüfen. Dicke muss kleiner als die Höhe sein.".into());
            }
            [
                if k.laenge_mm <= 50. {
                    80
                } else if k.laenge_mm <= 80. {
                    71
                } else if k.laenge_mm <= 100. {
                    63
                } else {
                    56
                },
                0,
            ]
        }
        Hals if geschweisst => {
            if !bereich(k.a_mm, 3., q.steg_mm.min(q.gurt_mm)) {
                return Err("Wirksame Kehlnahtdicke a beider Halsnähte in mm prüfen.".into());
            }
            [0, 80]
        }
        Rohrstoss if q.rund && q.dicke_mm <= 12.5 => [71, 0],
        Kastenstoss if q.hohl && !q.rund && q.dicke_mm <= 12.5 => [56, 0],
        SchraubeZug => {
            if !bereich(k.d_mm, 3., 200.) {
                return Err("Gewindenenndurchmesser in mm angeben.".into());
            }
            ks[0] = (30. / k.d_mm).min(1.).powf(0.25);
            [50, 0]
        }
        SchraubenSchaft => [0, 100],
        Belegt => {
            if (k.klasse[0] != 0 && !SIGMA.contains(&k.klasse[0]))
                || (k.klasse[1] != 0 && !TAU.contains(&k.klasse[1]))
                || k.klasse == [0, 0]
                || k.ks.iter().any(|&x| !bereich(x, 0.01, 1.))
            {
                return Err("Nennspannungsklasse aus der Norm und zugehörigen Größenbeiwert 0 < kₛ ≤ 1 belegen.".into());
            }
            ks = k.ks;
            k.klasse
        }
        _ => {
            return Err(format!(
                "{} passt nicht zum Modellprofil {} oder zum zulässigen Dickenbereich.",
                k.fall.titel(),
                q.form
            ))
        }
    };
    if k.wetterfest {
        if !k.fall.ungeschweisst() {
            return Err("Abstufung für wetterfesten Stahl hier nur nach Tabelle 8.1 Nr. 1 bis 5 vorgesehen.".into());
        }
        klasse[0] = match klasse[0] {
            160 => 140,
            140 => 125,
            125 => 112,
            _ => return Err("Abstufung fehlt.".into()),
        }
    }
    Ok((klasse, ks))
}

pub(super) fn pruefen(d: &Detail, t: &Körper) -> R<Schnitt> {
    use Fall::*;
    if t.rolle != crate::bilanz::Rolle::Tragend
        || t.flaeche
        || t.bogen.is_some()
        || t.verhalten.is_some()
        || t.punkte.is_none()
        || !bereich(t.e_gpa, 190., 220.)
        || !belegt(&d.werkstoff)
        || !bereich(d.fy_mpa, 150., 460.)
    {
        return Err("Geraden, linear tragenden Stahlstab mit bestätigtem Stahlprofil und belegtem fy (150 bis 460 MPa) zuordnen.".into());
    }
    let q = t
        .stahlprofil
        .as_ref()
        .ok_or("Das FEM-Profil fehlt.")?
        .brandwerte(t.b, t.h, d.fy_mpa)?;
    if !bereich(d.bis_mm, q.dicke_mm, 1e4) {
        return Err(format!(
            "Streckgrenze für die maßgebende Dicke von {:.2} mm belegen.",
            q.dicke_mm
        ));
    }
    let k = &d.kerbe;
    let (klasse, ks) = klasse(k, &q)?;
    if !belegt(&k.quelle)
        || !belegt(&k.qualitaet)
        || !belegt(&k.konzentration)
        || k.kf.iter().any(|&x| !bereich(x, 1., 100.))
    {
        return Err("Detail, Ausführung und zusätzliche Spannungskonzentrationen mit Quelle belegen. kf mindestens 1.".into());
    }
    if k.druck && (!belegt(&k.waerme) || klasse[0] == 0 || matches!(k.fall, SchraubeZug | Belegt)) {
        return Err("Für den Druckanteil nur ungeschweißte oder nachweislich spannungsarm geglühte Bauteile nach 7.2.1 ansetzen.".into());
    }
    let y = d.y_mm.abs();
    let z = d.z_mm.abs();
    if !bereich(y, 0., 1e5) || !bereich(z, 0., 1e5) {
        return Err("Prüfpunkt y, z in mm angeben.".into());
    }
    let transfer = k.projekt || k.fall.lokal();
    if k.schub_y && !transfer && (q.i_profil || q.hohl) {
        return Err("Die vereinfachte Schubverteilung für Vy gilt nur am Vollrechteck. Für das aktuelle Profil ein örtliches Modell belegen.".into());
    }
    let grenze = q.h_mm / 2. - q.gurt_mm;
    let laengs = matches!(
        k.fall,
        LaengsVoll | LaengsKehl | LaengsAnsatz | LaengsHand | Hals
    );
    if !transfer && laengs && ((z - grenze).abs() > TOL || y > q.steg_mm / 2. + TOL) {
        return Err(format!("Steg-Flansch-Übergang bei |z| = {grenze:.3} mm und |y| ≤ {:.3} mm wählen oder örtliches Übertragungsmodell belegen.",q.steg_mm/2.));
    }
    if !transfer && !innen(&q, y, z) {
        return Err("Der Prüfort liegt außerhalb des tatsächlichen Stahlquerschnitts.".into());
    }
    let schlank = schlank(&q, d.fy_mpa);
    if schlank && (!transfer || !belegt(&k.schlank)) {
        return Err("Klasse 4 bei Druck möglich. Örtliches Modell und Nachweis nach EN 1993-1-5 einschließlich Blech- und Stegblechatmen unter häufigen Lasten belegen.".into());
    }
    let mut ungeprueft = vec![];
    let mut sigma = [0.; 6];
    let mut tau = [0.; 6];
    let formel = if transfer {
        if !belegt(&k.modell)
            || k.matrix.iter().flatten().any(|&x| !bereich(x, -1e6, 1e6))
            || (0..2).any(|j| (klasse[j] == 0) != k.matrix[j].iter().all(|&x| x == 0.))
        {
            return Err("Belegtes lineares Detailmodell erforderlich. Je aktiver Klasse eine signierte Einflusszeile angeben. Unbelegte Komponenten dürfen nicht entfallen.".into());
        }
        [sigma, tau] = k.matrix;
        "Örtliches Modell. σ und τ je als signierte Summe der sechs gleichzeitigen Stabkräfte mal Einflusszahl. kf separat."
    } else if k.fall == Hals {
        ungeprueft.extend([1, 3]);
        let s = q.b_mm * q.gurt_mm * (q.h_mm - q.gurt_mm) / 2.;
        tau[2] = 1000. * s / (q.iy_mm4 * 2. * k.a_mm);
        "Längsschub in zwei gleichen Halsnähten. τ∥ = Vz · SFlansch / (Iy · 2a)"
    } else {
        sigma[0] = 1000. / q.a_mm2;
        sigma[4] = 1e6 * d.z_mm / q.iy_mm4;
        sigma[5] = -1e6 * d.y_mm / q.iz_mm4;
        ungeprueft.push(3);
        if q.hohl {
            ungeprueft.extend([1, 2]);
            "Hohlprofil. σ = N/A + My·z/Iy − Mz·y/Iz. Für veränderlichen Schub ist ein örtliches Modell nötig."
        } else if q.i_profil {
            ungeprueft.push(1);
            // In den Flanschauskragungen kann auch ein Schubfluss quer
            // zum Steg auftreten. Aus Vz*S/(Iy*b) folgt dieser Anteil nicht.
            if y > q.steg_mm / 2. + TOL || (z > grenze + TOL && y > TOL) {
                ungeprueft.push(2);
            }
            tau[2] = schub_i(&q, z);
            "I/H. σ = N/A + My·z/Iy − Mz·y/Iz. τ = Vz·S(z)/(Iy·b(z)) mit Walzradien, am Übergang stegseitig."
        } else if k.schub_y {
            tau[1] = 1500. / q.a_mm2 * (1. - (2. * y / q.b_mm).powi(2)).max(0.);
            ungeprueft.push(2);
            "Vollrechteck. σ = N/A + My·z/Iy − Mz·y/Iz. τ = 1,5·Vy/A·(1−4y²/b²)."
        } else {
            tau[2] = 1500. / q.a_mm2 * (1. - (2. * z / q.h_mm).powi(2)).max(0.);
            ungeprueft.push(1);
            "Vollrechteck. σ = N/A + My·z/Iy − Mz·y/Iz. τ = 1,5·Vz/A·(1−4z²/h²)."
        }
    };
    Ok(Schnitt {
        profil: q.form,
        b_mm: q.b_mm,
        h_mm: q.h_mm,
        steg_mm: q.steg_mm,
        gurt_mm: q.gurt_mm,
        radius_mm: q.radius_mm,
        a_mm2: q.a_mm2,
        iy_mm4: q.iy_mm4,
        iz_mm4: q.iz_mm4,
        dicke_mm: q.dicke_mm,
        kerbfall: k.fall.titel(),
        anforderungen: k.fall.bedingung(),
        formel,
        klasse,
        ks,
        kf: k.kf,
        druck: k.druck,
        einfluss: [sigma, tau],
        ungeprueft,
        schlank,
    })
}
