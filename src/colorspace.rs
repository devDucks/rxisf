//! CIE L*a*b* <=> sRGB colour-space conversions.
//!
//! Pipeline:
//!   sRGB (non-linear) → linear RGB → CIE XYZ D65 → CIE L*a*b*
//!
//! The IEC 61966-2-1 sRGB primary matrix and D65 reference white are used
//! throughout.  The reverse path applies the same steps in reverse order.

// ---------------------------------------------------------------------------
// sRGB gamma
// ---------------------------------------------------------------------------

/// Remove sRGB gamma: non-linear sRGB (0..1) → linear light (0..1).
pub fn srgb_to_linear(c: f64) -> f64 {
    if c <= 0.04045 {
        c / 12.92
    } else {
        ((c + 0.055) / 1.055).powf(2.4)
    }
}

/// Apply sRGB gamma: linear light (0..1) → non-linear sRGB (0..1).
pub fn linear_to_srgb(c: f64) -> f64 {
    if c <= 0.0031308 {
        12.92 * c
    } else {
        1.055 * c.powf(1.0 / 2.4) - 0.055
    }
}

// ---------------------------------------------------------------------------
// sRGB <-> XYZ D65
// ---------------------------------------------------------------------------

/// sRGB (non-linear, 0..1) to CIE XYZ D65.
pub fn srgb_to_xyz(r: f64, g: f64, b: f64) -> (f64, f64, f64) {
    let r = srgb_to_linear(r);
    let g = srgb_to_linear(g);
    let b = srgb_to_linear(b);
    let x = 0.4124564 * r + 0.3575761 * g + 0.1804375 * b;
    let y = 0.2126729 * r + 0.7151522 * g + 0.0721750 * b;
    let z = 0.0193339 * r + 0.1191920 * g + 0.9503041 * b;
    (x, y, z)
}

/// CIE XYZ D65 to sRGB (non-linear, 0..1), clamped to [0, 1].
pub fn xyz_to_srgb(x: f64, y: f64, z: f64) -> (f64, f64, f64) {
    let r = 3.2404542 * x - 1.5371385 * y - 0.4985314 * z;
    let g = -0.9692660 * x + 1.8760108 * y + 0.0415560 * z;
    let b = 0.0556434 * x - 0.2040259 * y + 1.0572252 * z;
    (
        linear_to_srgb(r.clamp(0.0, 1.0)),
        linear_to_srgb(g.clamp(0.0, 1.0)),
        linear_to_srgb(b.clamp(0.0, 1.0)),
    )
}

// ---------------------------------------------------------------------------
// XYZ <-> L*a*b*
// ---------------------------------------------------------------------------

// CIE D65 reference white (2° observer)
const XN: f64 = 0.95047;
const YN: f64 = 1.00000;
const ZN: f64 = 1.08883;

fn f_lab(t: f64) -> f64 {
    const DELTA: f64 = 6.0 / 29.0;
    if t > DELTA * DELTA * DELTA {
        t.cbrt()
    } else {
        t / (3.0 * DELTA * DELTA) + 4.0 / 29.0
    }
}

fn f_lab_inv(t: f64) -> f64 {
    const DELTA: f64 = 6.0 / 29.0;
    if t > DELTA {
        t * t * t
    } else {
        3.0 * DELTA * DELTA * (t - 4.0 / 29.0)
    }
}

/// CIE XYZ D65 to CIE L*a*b*  (L: 0..100, a/b: approx ±128).
pub fn xyz_to_lab(x: f64, y: f64, z: f64) -> (f64, f64, f64) {
    let fx = f_lab(x / XN);
    let fy = f_lab(y / YN);
    let fz = f_lab(z / ZN);
    let l = 116.0 * fy - 16.0;
    let a = 500.0 * (fx - fy);
    let b = 200.0 * (fy - fz);
    (l, a, b)
}

/// CIE L*a*b* to CIE XYZ D65.
pub fn lab_to_xyz(l: f64, a: f64, b: f64) -> (f64, f64, f64) {
    let fy = (l + 16.0) / 116.0;
    let fx = a / 500.0 + fy;
    let fz = fy - b / 200.0;
    (XN * f_lab_inv(fx), YN * f_lab_inv(fy), ZN * f_lab_inv(fz))
}

// ---------------------------------------------------------------------------
// Combined sRGB <-> L*a*b*
// ---------------------------------------------------------------------------

/// sRGB (0..1 each) to CIE L*a*b* (L: 0..100, a/b: approx ±128).
pub fn rgb_to_lab(r: f64, g: f64, b: f64) -> (f64, f64, f64) {
    let (x, y, z) = srgb_to_xyz(r, g, b);
    xyz_to_lab(x, y, z)
}

/// CIE L*a*b* to sRGB (0..1 each, clamped).
pub fn lab_to_rgb(l: f64, a: f64, b: f64) -> (f64, f64, f64) {
    let (x, y, z) = lab_to_xyz(l, a, b);
    xyz_to_srgb(x, y, z)
}

// ---------------------------------------------------------------------------
// Tests
// ---------------------------------------------------------------------------

#[cfg(test)]
mod tests {
    use super::*;

    fn approx(a: f64, b: f64, eps: f64) -> bool {
        (a - b).abs() < eps
    }

    #[test]
    fn srgb_linear_round_trip() {
        // The IEC 61966-2-1 sRGB spec uses 0.04045 in the forward threshold and
        // 0.0031308 in the inverse — they are intentionally slightly mismatched
        // to ensure a smooth curve, so the exact boundary does not round-trip
        // to machine precision.  We test well-interior values tightly and the
        // boundary with a looser tolerance.
        for &(v, eps) in &[
            (0.0_f64, 1e-12),
            (0.1, 1e-12),
            (0.5, 1e-12),
            (0.9, 1e-12),
            (1.0, 1e-12),
            (0.04045, 1e-4), // boundary: loose tolerance due to spec mismatch
        ] {
            let lin = srgb_to_linear(v);
            let back = linear_to_srgb(lin);
            assert!(approx(back, v, eps), "{v} → {lin} → {back}");
        }
    }

    #[test]
    fn black_is_lab_origin() {
        let (l, a, b) = rgb_to_lab(0.0, 0.0, 0.0);
        assert!(approx(l, 0.0, 1e-6));
        assert!(approx(a, 0.0, 1e-6));
        assert!(approx(b, 0.0, 1e-6));
    }

    #[test]
    fn white_is_l100() {
        let (l, a, b) = rgb_to_lab(1.0, 1.0, 1.0);
        assert!(approx(l, 100.0, 1e-3));
        assert!(approx(a, 0.0, 1e-3));
        assert!(approx(b, 0.0, 1e-3));
    }

    #[test]
    fn red_known_value() {
        // sRGB red (1, 0, 0) ≈ L=53.23, a=80.11, b=67.22
        let (l, a, b) = rgb_to_lab(1.0, 0.0, 0.0);
        assert!(approx(l, 53.23, 0.5), "L={l}");
        assert!(approx(a, 80.11, 0.5), "a={a}");
        assert!(approx(b, 67.22, 0.5), "b={b}");
    }

    #[test]
    fn lab_round_trip() {
        let cases = [
            (1.0, 0.0, 0.0),
            (0.0, 1.0, 0.0),
            (0.0, 0.0, 1.0),
            (0.5, 0.5, 0.5),
            (0.2, 0.8, 0.4),
        ];
        for (r, g, b) in cases {
            let (l, a, lab_b) = rgb_to_lab(r, g, b);
            let (r2, g2, b2) = lab_to_rgb(l, a, lab_b);
            assert!(approx(r2, r, 1e-5), "R: {r} → {r2}");
            assert!(approx(g2, g, 1e-5), "G: {g} → {g2}");
            assert!(approx(b2, b, 1e-5), "B: {b} → {b2}");
        }
    }

    #[test]
    fn xyz_to_lab_and_back() {
        let (x, y, z) = (0.2034, 0.2140, 0.2330);
        let (l, a, b) = xyz_to_lab(x, y, z);
        let (x2, y2, z2) = lab_to_xyz(l, a, b);
        assert!(approx(x2, x, 1e-10));
        assert!(approx(y2, y, 1e-10));
        assert!(approx(z2, z, 1e-10));
    }
}
