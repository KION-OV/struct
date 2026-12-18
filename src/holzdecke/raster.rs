//! Gleichförmiges, parallel verlegtes Balkenfeld. Zwischen den Balken
//! minimiert eine durchlaufende Querschicht ihre Biegeenergie. Längs wird
//! eine Sinusreihe mit Schubnachgiebigkeit und ohne Rotationsmasse verwendet.
use super::*;
mod punkt;
#[derive(Clone, Copy)]
struct Daten {
    n: usize,
    l: f64,
    b: f64,
    s: f64,
    ei: f64,
    ga: f64,
    mu: f64,
    dq: f64,
    ursprung: Punkt,
    ex: Punkt,
    ey: Punkt,
}
impl Daten {
    fn k(self, p: usize) -> f64 {
        let q2 = (p as f64 * PI / self.l).powi(2);
        self.ei * q2 * q2 / (1. + self.ei * q2 / self.ga)
    }
    fn hz(self, p: usize, lambda: f64) -> f64 {
        ((self.k(p) + lambda) / self.mu).sqrt() / (2. * PI)
    }
    fn ort(self, x: f64, y: f64) -> Punkt {
        std::array::from_fn(|i| self.ursprung[i] + self.ex[i] * x + self.ey[i] * y)
    }
}

fn geometrie(
    v: &Decke,
    beams: &[Balken],
    m: &Netz,
    fem: &Dynamik,
    mass: &system::Massen,
    dq: f64,
) -> R<Daten> {
    let a = &beams[0];
    let h = &a.holz.bezug;
    let [ex, ey, _] = crate::stabschnitt::achsen(minus(a.ende, a.anfang));
    let d = Daten {
        n: beams.len(),
        l: h.laenge_m,
        b: v.breite_m,
        s: v.breite_m / beams.len() as f64,
        ei: h.ei_nm2,
        ga: h.kga_n,
        mu: a.qg_n_m / G,
        dq,
        ursprung: a.anfang,
        ex,
        ey,
    };
    if d.n > 64 {
        return Err("Das gleichmäßige Balkenfeld unterstützt bis zu 64 Balken. Für größere Felder ein überprüftes Ersatzmodell wählen.".into());
    }
    if v.modell == Modell::Balkenfeld && (!pos(dq) || v.lastbreite_m > d.l) {
        return Err("0 < EI quer < EI längs und eine wirksame örtliche Lastbreite bis zur Spannweite einhalten.".into());
    }
    let mut ids = BTreeSet::<usize>::new();
    for (i, u) in beams.iter().enumerate() {
        let q = &u.holz.bezug;
        let y = minus(u.anfang, d.ursprung);
        if !q.einfeld
            || !gleich(skalar(y, ex), 0.)
            || !gleich(skalar(y, ey), d.s * i as f64)
            || !gleich(skalar(minus(u.ende, u.anfang), ex), d.l)
            || !gleich(q.laenge_m, d.l)
            || !gleich(q.ei_nm2, d.ei)
            || !gleich(q.kga_n, d.ga)
            || !gleich(u.qg_n_m, a.qg_n_m)
            || d.s < q.b_m - EPS
        {
            return Err(format!("{} · Gleichmäßige parallele Einfeldträger mit gleichen Steifigkeiten und Massen, gleichem Anfang und halbem Achsabstand zum Rand erforderlich.",q.id));
        }
        let mut vorher = 0.;
        for (j, &k) in u.knoten.iter().enumerate() {
            let ende = j == 0 || j + 1 == u.knoten.len();
            if !ids.insert(k)
                || m.fix.get(&k).is_some_and(|p| p[2]) != ende
                || !ende && m.lager.contains(&k)
            {
                return Err(format!("{} · Nur vertikal gehaltene, getrennte Balkenenden und freie Feldknoten im Zusatzmodell zulässig.",q.id));
            }
            let x = skalar(minus(m.punkte[k], u.anfang), ex);
            if j > 0 && x <= vorher + EPS {
                return Err("Reihenfolge der FEM-Knoten entlang der Balken prüfen.".into());
            }
            vorher = x;
            if !ende {
                let soll = 1e6 * x * x * (d.l - x).powi(2) / (3. * d.ei * d.l);
                if fem
                    .nachgiebigkeiten_mm_kn
                    .get(&k)
                    .is_none_or(|&ist| !gleich(ist, soll))
                {
                    return Err(format!("{} · Die Nachgiebigkeit an Knoten {k} passt nicht zur gelenkigen Einfeldlagerung. Einspannungen oder Kopplungen prüfen.",q.id));
                }
            }
        }
    }
    if m.staebe
        .iter()
        .any(|(i, j, _, _, id)| !v.staebe.contains(id) && (ids.contains(i) || ids.contains(j)))
        || m.schalen
            .iter()
            .any(|(p, ..)| p.iter().any(|k| ids.contains(k)))
        || m.arme
            .iter()
            .any(|a| ids.contains(&a.bezug) || ids.contains(&a.ende))
    {
        return Err("Weitere Stäbe, Platten oder Kopplungen am Balkenfeld sind bereits im FEM-Modell enthalten. Im Gesamtmodell ohne ergänzte Querschicht rechnen.".into());
    }
    if !gleich(mass.gekoppelt_kg, d.mu * d.l * d.n as f64) {
        return Err("Zusätzliche konzentrierte Massen sind mit der gleichförmigen Balkennäherung nicht vereinbar.".into());
    }
    Ok(d)
}

struct Quer {
    station: Vec<f64>,
    zweiter: Matrix,
    steifigkeit: Matrix,
}
/// H M = R w für die zweite Ableitung des natürlichen kubischen Splines
/// mit festen Endwerten bei y = −s/2 und b−s/2. Energie Dq Rᵀ H⁻¹ R.
fn quer(d: Daten) -> R<Quer> {
    let n = d.n;
    let station = (0..n + 2)
        .map(|i| {
            if i == 0 {
                -0.5 * d.s
            } else if i == n + 1 {
                d.b - 0.5 * d.s
            } else {
                (i - 1) as f64 * d.s
            }
        })
        .collect::<Vec<_>>();
    let mut r = vec![vec![0.; n]; n];
    let mut diagonal = vec![0.; n];
    let mut neben = vec![0.; n];
    for i in 0..n {
        let a = station[i + 1] - station[i];
        let b = station[i + 2] - station[i + 1];
        diagonal[i] = (a + b) / 3.;
        r[i][i] = -1. / a - 1. / b;
        if i > 0 {
            r[i][i - 1] = 1. / a;
            neben[i] = a / 6.
        }
        if i + 1 < n {
            r[i][i + 1] = 1. / b
        }
    }
    let mut z = r.clone();
    for i in 1..n {
        let p = neben[i] / diagonal[i - 1];
        diagonal[i] -= p * neben[i];
        for j in 0..n {
            z[i][j] -= p * z[i - 1][j]
        }
    }
    if !diagonal.iter().all(|v| pos(*v)) {
        return Err("Ungültiges Querfeld des Splines.".into());
    }
    for i in (0..n).rev() {
        for j in 0..n {
            if i + 1 < n {
                z[i][j] -= neben[i + 1] * z[i + 1][j]
            }
            z[i][j] /= diagonal[i];
        }
    }
    let mut k = vec![vec![0.; n]; n];
    for i in 0..n {
        for j in 0..n {
            k[i][j] = d.dq * (0..n).map(|p| r[p][i] * z[p][j]).sum::<f64>();
        }
    }
    z.insert(0, vec![0.; n]);
    z.push(vec![0.; n]);
    Ok(Quer {
        station,
        zweiter: z,
        steifigkeit: k,
    })
}
impl Quer {
    /// Formfunktion und Ableitung nach der normierten Koordinate des Querfelds.
    fn form(&self, j: usize, t: f64) -> (Vec<f64>, Vec<f64>) {
        let n = self.zweiter[0].len();
        let h = (self.station[j + 1] - self.station[j]).powi(2) / 6.;
        let u = 1. - t;
        let mut a = vec![0.; n];
        let mut b = vec![0.; n];
        for i in 0..n {
            let l = self.zweiter[j][i];
            let r = self.zweiter[j + 1][i];
            a[i] = h * ((u.powi(3) - u) * l + (t.powi(3) - t) * r);
            b[i] = h * ((1. - 3. * u * u) * l + (3. * t * t - 1.) * r);
        }
        if j > 0 {
            a[j - 1] += u;
            b[j - 1] -= 1.
        }
        if j < n {
            a[j] += t;
            b[j] += 1.
        }
        (a, b)
    }
}
type Querform = (f64, Vec<f64>, f64);
fn formen(d: Daten, q: &[Querform]) -> R<(Vec<Modus>, Vec<[f64; 3]>, usize, Vec<Punkt>)> {
    let mut liste = Vec::<(f64, usize, usize)>::new();
    let mut p = 1;
    while d.hz(p, 0.) <= 40. + 1e-9 || p == 1 {
        if p > 128 {
            return Err("Mehr als 128 Längsschwingungen bis 40 Hz. Spezielle dynamische Untersuchung erforderlich.".into());
        }
        for (j, (lambda, _, _)) in q.iter().enumerate() {
            let hz = d.hz(p, *lambda);
            if hz <= 40. + 1e-9 || p == 1 {
                liste.push((hz, p, j))
            }
        }
        p += 1;
    }
    liste.sort_by(|a, b| a.0.total_cmp(&b.0));
    let anzahl = liste.iter().filter(|(f, ..)| *f <= 40. + 1e-9).count();
    let mut moden = vec![];
    let mut paare = vec![];
    let faktor = (2. / (d.mu * d.l)).sqrt();
    let mut koordinaten = vec![];
    let teile = 20.max((p - 1) * 4);
    if anzahl.max(1).saturating_mul(teile + 1).saturating_mul(d.n) > 2_000_000 {
        return Err(
            "Die Zahl der Eigenformen bis 40 Hz erfordert eine gesonderte dynamische Untersuchung."
                .into(),
        );
    }
    for i in 0..d.n {
        for x in 0..=teile {
            koordinaten.push(d.ort(d.l * x as f64 / teile as f64, i as f64 * d.s))
        }
    }
    for (hz, p, j) in liste.into_iter().take(anzahl.max(1)) {
        let (lambda, u, r) = &q[j];
        if !gleich(dot(u, u) * faktor * faktor * d.mu * d.l / 2., 1.) {
            return Err(
                "Energie der Eigenform stimmt nicht mit der modalen Einheitsmasse überein.".into(),
            );
        }
        let mut knoten = vec![];
        for a in u {
            for x in 0..=teile {
                knoten.push(faktor * a * (PI * p as f64 * x as f64 / teile as f64).sin())
            }
        }
        let gamma = if p % 2 == 0 {
            0.
        } else {
            faktor * d.mu * u.iter().sum::<f64>() * 2. * d.l / (PI * p as f64)
        };
        let maximal = faktor * u.iter().map(|x| x.abs()).fold(0., f64::max);
        moden.push(Modus {
            hz,
            residuum: *r,
            maximale_ordinate: maximal,
            effektive_masse_kg: gamma * gamma,
            knoten,
        });
        paare.push([p as f64, j as f64 + 1., *lambda]);
    }
    Ok((moden, paare, anzahl, koordinaten))
}
pub(super) fn rechnen(
    v: &Decke,
    beams: &[Balken],
    m: &Netz,
    fem: &Dynamik,
    mass: &system::Massen,
) -> R<Feldmodell> {
    let queranteile_nm = v
        .schichten
        .iter()
        .map(|a| a.wirksam * a.e_quer_mpa * 1e6 * (a.d_mm * 0.001).powi(3) / 12.)
        .collect::<Vec<_>>();
    let dq = queranteile_nm.iter().sum::<f64>();
    let mut d = geometrie(v, beams, m, fem, mass, dq)?;
    let balken_ei_nm2 = d.ei;
    // Gleiche Krümmung mit eigener Neutralachse der Lagen, kein
    // Steiner-Anteil. Die Schubsteifigkeit bleibt beim Balken allein.
    let laengsanteile_nm = v
        .schichten
        .iter()
        .map(|a| a.wirksam * a.e_laengs_mpa.unwrap_or(0.) * 1e6 * (a.d_mm * 0.001).powi(3) / 12.)
        .collect::<Vec<_>>();
    d.ei += d.s * laengsanteile_nm.iter().sum::<f64>();
    if !pos(d.ei) || d.dq >= d.ei / d.s {
        return Err(
            "Die wirksame Querbiegesteifigkeit muss kleiner als die Längsbiegesteifigkeit sein."
                .into(),
        );
    }
    let flaeche = d.mu / d.s;
    let schichten = v.schichten.iter().map(|a| a.masse_kg_m2).sum::<f64>();
    let balken_kg_m2 = beams
        .iter()
        .map(|a| a.eigengewicht_n_m)
        .sum::<Option<f64>>()
        .map(|x| x / (G * d.b));
    if !schichten.is_finite()
        || schichten >= flaeche
        || schichten + balken_kg_m2.unwrap_or(0.) > flaeche + EPS
    {
        return Err(
            "Die Querschichten lassen in der ständigen Last keine Masse für die Balken übrig."
                .into(),
        );
    }
    let quer = quer(d)?;
    let (mut q, rest, orth) = if dq > 0. {
        system::eigenwerte(quer.steifigkeit.clone())?
    } else {
        let basis = (0..d.n)
            .map(|i| {
                let mut u = vec![0.; d.n];
                u[i] = 1.;
                (0., u, 0.)
            })
            .collect::<Vec<_>>();
        (basis, 0., 0.)
    };
    q.sort_by(|a, b| a.0.total_cmp(&b.0));
    if q.len() != d.n {
        return Err("Nicht alle Quermoden konnten ausgewertet werden.".into());
    }
    let (moden, eigenschwingungen, anzahl_bis_40, ortsliste) = formen(d, &q)?;
    let (punktlast_mm_kn, impuls_m_ns2, toleranz_punkt_mm_kn, lokal_max_mm_kn) =
        punkt::suche(v, d, &quer, &q)?;
    let antwort = Dynamik {
        verfahren: if dq > 0. {
            "Balkenfeld mit durchlaufender Querschicht"
        } else {
            "Einfeldbalken ohne Quertragwirkung"
        }
        .into(),
        frequenz_hz: moden[0].hz,
        anzahl_bis_40,
        punktlast_mm_kn,
        impuls_m_ns2,
        moden,
        knoten_ids: Vec::new(),
        nachgiebigkeiten_mm_kn: BTreeMap::new(),
        punkte_je_balken: ortsliste.len() / d.n,
        ortsliste,
        gleichgewicht: rest,
        orthogonalitaet: orth,
    };
    Ok(Feldmodell {
        laenge_m: d.l,
        breite_m: d.b,
        abstand_m: d.s,
        masse_kg_m2: flaeche,
        ei_n_m2: d.ei,
        balken_ei_nm2,
        laengsanteile_nm,
        kga_n: d.ga,
        ei_laengs_nm: d.ei / d.s,
        ei_quer_nm: dq,
        queranteile_nm,
        deckschichten_kg_m2: schichten,
        balken_kg_m2,
        frequenz_ohne_schub_hz: PI / (2. * d.l * d.l) * (d.ei / d.mu).sqrt(),
        toleranz_punkt_mm_kn,
        lokal_max_mm_kn,
        eigenschwingungen,
        antwort,
    })
}
