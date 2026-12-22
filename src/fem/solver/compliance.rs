//! Einmal zerlegte Steifigkeit für wiederholte dynamische Lastvektoren.
//! Die Transformation Tᵀ f bzw. T u bleibt identisch zur statischen Rechnung.
use super::*;

pub(crate) struct Nachgiebigkeit<'a> {
    m: &'a Netz,
    ids: Vec<usize>,
    left: Vec<usize>,
    rows: Matrix,
    bindung: super::super::arm::Bindung,
    duenn: Option<duenn::Faktor>,
}
impl<'a> Nachgiebigkeit<'a> {
    pub(crate) fn neu(m: &'a Netz, stop: &AtomicBool) -> Ergebnis<Self> {
        m.pruefen()?;
        if m.iteration.is_some()
            || !m.kontakt.is_empty()
            || !m.verhalten.is_empty()
            || m.faelle.is_empty()
        {
            return Err(
                "Für die Eigenformen ist ein klassifiziertes lineares Netz erforderlich.".into(),
            );
        }
        let mut k = m.clone();
        k.faelle = vec!["Eigen".into()];
        k.linien.clear();
        k.segmentlast.clear();
        k.lasten.clear();
        let Aufbau {
            ids,
            left,
            mut rows,
            bindung,
            mut duenn,
            ..
        } = assemblieren(&k, false, stop, &Zustand::default(), false)?;
        if let Some(matrix) = &mut duenn {
            matrix.zerlegen(stop)?
        } else {
            profilfaktor(&mut rows, &left, stop)?;
        }
        Ok(Self {
            m,
            ids,
            left,
            rows,
            bindung,
            duenn,
        })
    }
    pub(crate) fn verschieben(&self, rhs: &[Vec<f64>], stop: &AtomicBool) -> Ergebnis<Matrix> {
        let n = self.m.punkte.len();
        let mut v = vec![0.; 6 * n];
        let mut f: Matrix = Vec::with_capacity(rhs.len());
        for r in rhs {
            if r.len() != 3 * n || r.iter().any(|a| !a.is_finite()) {
                return Err("Ungültige Erregerkräfte.".into());
            }
            v.fill(0.);
            for (p, w) in v.chunks_exact_mut(6).zip(r.chunks_exact(3)) {
                p[..3].copy_from_slice(w)
            }
            self.bindung.kraefte(self.m, &mut v);
            f.push(self.ids.iter().map(|&i| v[i]).collect());
        }
        if let Some(matrix) = &self.duenn {
            matrix.einsetzen(&mut f, stop)?
        } else {
            einsetzen(&self.rows, &self.left, &mut f, stop)?
        }
        for r in &mut f {
            v.fill(0.);
            for (&i, &a) in self.ids.iter().zip(r.iter()) {
                v[i] = a
            }
            self.bindung.ausdehnen(self.m, &mut v);
            r.clear();
            for p in v.chunks_exact(6) {
                r.extend_from_slice(&p[..3])
            }
            if r.iter().any(|a| !a.is_finite()) {
                return Err("Ungültige Verschiebung der Eigenform.".into());
            }
        }
        Ok(f)
    }
}
