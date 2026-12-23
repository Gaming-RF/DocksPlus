//! Liveness geometry: least-squares affine and homography fits of one landmark set onto another (no linear-algebra crate).

pub(crate) fn dist(a: (f64, f64), b: (f64, f64)) -> f64 {
    ((a.0 - b.0).powi(2) + (a.1 - b.1).powi(2)).sqrt()
}

/// Solves A x = b (n x n, partial pivoting). None when singular.
#[allow(clippy::needless_range_loop)] // row and column indices read like the maths
fn solve(mut a: Vec<Vec<f64>>, mut b: Vec<f64>) -> Option<Vec<f64>> {
    let n = b.len();
    for c in 0..n {
        let p = (c..n).max_by(|&i, &j| a[i][c].abs().total_cmp(&a[j][c].abs()))?;
        if a[p][c].abs() < 1e-12 {
            return None;
        }
        a.swap(c, p);
        b.swap(c, p);
        for r in c + 1..n {
            let f = a[r][c] / a[c][c];
            for k in c..n {
                a[r][k] -= f * a[c][k];
            }
            b[r] -= f * b[c];
        }
    }
    let mut x = vec![0.0; n];
    for r in (0..n).rev() {
        let s: f64 = (r + 1..n).map(|k| a[r][k] * x[k]).sum();
        x[r] = (b[r] - s) / a[r][r];
    }
    Some(x)
}

/// Least-squares fit of `to ≈ M(from)` with `unknowns` parameters; `rows(x, y, u, v)` gives two
/// equations [coeffs..., rhs]. Returns the RMS misfit, mapped by `apply`.
fn fit_rms(
    from: &[(f64, f64)],
    to: &[(f64, f64)],
    unknowns: usize,
    rows: impl Fn(f64, f64, f64, f64) -> [Vec<f64>; 2],
    apply: impl Fn(&[f64], f64, f64) -> (f64, f64),
) -> Option<f64> {
    let mut ata = vec![vec![0.0; unknowns]; unknowns];
    let mut atb = vec![0.0; unknowns];
    for (&(x, y), &(u, v)) in from.iter().zip(to) {
        for row in rows(x, y, u, v) {
            for i in 0..unknowns {
                atb[i] += row[i] * row[unknowns];
                for j in 0..unknowns {
                    ata[i][j] += row[i] * row[j];
                }
            }
        }
    }
    let m = solve(ata, atb)?;
    let sq: f64 = from
        .iter()
        .zip(to)
        .map(|(&(x, y), &q)| dist(apply(&m, x, y), q).powi(2))
        .sum();
    Some((sq / from.len() as f64).sqrt())
}

/// Centres and scales points (mean 0, mean distance √2) for a well-conditioned fit; returns the scale too.
fn normalise(p: &[(f64, f64)]) -> (Vec<(f64, f64)>, f64) {
    let n = p.len() as f64;
    let c = (
        p.iter().map(|q| q.0).sum::<f64>() / n,
        p.iter().map(|q| q.1).sum::<f64>() / n,
    );
    let d = p.iter().map(|&q| dist(q, c)).sum::<f64>() / n;
    let s = if d > 0.0 {
        std::f64::consts::SQRT_2 / d
    } else {
        1.0
    };
    (
        p.iter()
            .map(|q| ((q.0 - c.0) * s, (q.1 - c.1) * s))
            .collect(),
        s,
    )
}

/// (affine misfit, homography misfit) of `b` against `a`, in pixels of `b`.
pub fn misfits(a: &[(f64, f64)], b: &[(f64, f64)]) -> Option<(f64, f64)> {
    let (na, _) = normalise(a);
    let (nb, sb) = normalise(b);
    let affine = fit_rms(
        &na,
        &nb,
        6,
        |x, y, u, v| {
            [
                vec![x, y, 1.0, 0.0, 0.0, 0.0, u],
                vec![0.0, 0.0, 0.0, x, y, 1.0, v],
            ]
        },
        |m, x, y| (m[0] * x + m[1] * y + m[2], m[3] * x + m[4] * y + m[5]),
    )?;
    let homography = fit_rms(
        &na,
        &nb,
        8,
        |x, y, u, v| {
            [
                vec![x, y, 1.0, 0.0, 0.0, 0.0, -u * x, -u * y, u],
                vec![0.0, 0.0, 0.0, x, y, 1.0, -v * x, -v * y, v],
            ]
        },
        |m, x, y| {
            let w = m[6] * x + m[7] * y + 1.0;
            (
                (m[0] * x + m[1] * y + m[2]) / w,
                (m[3] * x + m[4] * y + m[5]) / w,
            )
        },
    )?;
    Some((affine / sb, homography / sb))
}
