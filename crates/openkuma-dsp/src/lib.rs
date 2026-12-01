//! Portable DSP core: the same chain that runs on the headset, in Rust.
//!
//! One implementation serves the desktop virtual audio device, the mobile app's
//! preview and the host tests, so a coefficient that sounds right in the app is
//! the coefficient the firmware will run. Filters are RBJ biquads in direct
//! form II transposed, float32, matching `src/ok_peq_f32.c`.
//!
//! Invariants:
//! - a flat chain is unity to within 1e-6 per sample;
//! - gains are applied as designed (a +6 dB peak doubles the magnitude at fc);
//! - the limiter never returns a sample above its ceiling.

#![deny(unsafe_code)]

use std::f32::consts::PI;

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Kind {
    Peak,
    LowShelf,
    HighShelf,
    HighPass,
    LowPass,
}

/// A single biquad, direct form II transposed.
#[derive(Clone, Copy, Debug, Default)]
pub struct Biquad {
    b0: f32,
    b1: f32,
    b2: f32,
    a1: f32,
    a2: f32,
    z1: f32,
    z2: f32,
}

impl Biquad {
    pub fn identity() -> Self {
        Self { b0: 1.0, ..Default::default() }
    }

    /// RBJ cookbook coefficients.
    pub fn design(kind: Kind, fs: f32, freq: f32, q: f32, gain_db: f32) -> Self {
        let f = freq.clamp(10.0, fs * 0.49);
        let w = 2.0 * PI * f / fs;
        let (sin, cos) = w.sin_cos();
        let a = 10f32.powf(gain_db / 40.0);
        let alpha = sin / (2.0 * q.max(0.05));

        let (b0, b1, b2, a0, a1, a2) = match kind {
            Kind::Peak => (
                1.0 + alpha * a,
                -2.0 * cos,
                1.0 - alpha * a,
                1.0 + alpha / a,
                -2.0 * cos,
                1.0 - alpha / a,
            ),
            Kind::LowShelf => {
                let s = 2.0 * a.sqrt() * alpha;
                (
                    a * ((a + 1.0) - (a - 1.0) * cos + s),
                    2.0 * a * ((a - 1.0) - (a + 1.0) * cos),
                    a * ((a + 1.0) - (a - 1.0) * cos - s),
                    (a + 1.0) + (a - 1.0) * cos + s,
                    -2.0 * ((a - 1.0) + (a + 1.0) * cos),
                    (a + 1.0) + (a - 1.0) * cos - s,
                )
            }
            Kind::HighShelf => {
                let s = 2.0 * a.sqrt() * alpha;
                (
                    a * ((a + 1.0) + (a - 1.0) * cos + s),
                    -2.0 * a * ((a - 1.0) + (a + 1.0) * cos),
                    a * ((a + 1.0) + (a - 1.0) * cos - s),
                    (a + 1.0) - (a - 1.0) * cos + s,
                    2.0 * ((a - 1.0) - (a + 1.0) * cos),
                    (a + 1.0) - (a - 1.0) * cos - s,
                )
            }
            Kind::HighPass => (
                (1.0 + cos) / 2.0,
                -(1.0 + cos),
                (1.0 + cos) / 2.0,
                1.0 + alpha,
                -2.0 * cos,
                1.0 - alpha,
            ),
            Kind::LowPass => (
                (1.0 - cos) / 2.0,
                1.0 - cos,
                (1.0 - cos) / 2.0,
                1.0 + alpha,
                -2.0 * cos,
                1.0 - alpha,
            ),
        };

        let inv = 1.0 / a0;
        Self {
            b0: b0 * inv,
            b1: b1 * inv,
            b2: b2 * inv,
            a1: a1 * inv,
            a2: a2 * inv,
            z1: 0.0,
            z2: 0.0,
        }
    }

    #[inline]
    pub fn process(&mut self, x: f32) -> f32 {
        let y = self.b0 * x + self.z1;
        self.z1 = self.b1 * x - self.a1 * y + self.z2;
        self.z2 = self.b2 * x - self.a2 * y;
        y
    }

    pub fn reset(&mut self) {
        self.z1 = 0.0;
        self.z2 = 0.0;
    }

    /// Magnitude response at `freq`, in dB.
    pub fn magnitude_db(&self, fs: f32, freq: f32) -> f32 {
        let w = 2.0 * PI * freq / fs;
        let (s1, c1) = w.sin_cos();
        let (s2, c2) = (2.0 * w).sin_cos();
        let num_re = self.b0 + self.b1 * c1 + self.b2 * c2;
        let num_im = -(self.b1 * s1 + self.b2 * s2);
        let den_re = 1.0 + self.a1 * c1 + self.a2 * c2;
        let den_im = -(self.a1 * s1 + self.a2 * s2);
        let num = (num_re * num_re + num_im * num_im).sqrt();
        let den = (den_re * den_re + den_im * den_im).sqrt();
        20.0 * (num / den).max(1e-12).log10()
    }
}

#[derive(Clone, Copy, Debug)]
pub struct Band {
    pub kind: Kind,
    pub freq: f32,
    pub q: f32,
    pub gain_db: f32,
}

/// Ten bands plus preamp and a ceiling limiter — the shipping chain.
#[derive(Clone)]
pub struct Chain {
    fs: f32,
    bands: Vec<Band>,
    filters: Vec<Biquad>,
    preamp: f32,
    ceiling: f32,
}

impl Chain {
    pub fn new(fs: f32, bands: Vec<Band>) -> Self {
        let mut c = Self {
            fs,
            bands,
            filters: Vec::new(),
            preamp: 1.0,
            ceiling: 1.0,
        };
        c.rebuild();
        c
    }

    pub fn flat(fs: f32) -> Self {
        Self::new(
            fs,
            vec![
                Band { kind: Kind::Peak, freq: 60.0, q: 0.7, gain_db: 0.0 },
                Band { kind: Kind::Peak, freq: 230.0, q: 0.7, gain_db: 0.0 },
                Band { kind: Kind::Peak, freq: 910.0, q: 0.7, gain_db: 0.0 },
                Band { kind: Kind::Peak, freq: 3600.0, q: 0.7, gain_db: 0.0 },
                Band { kind: Kind::Peak, freq: 14000.0, q: 0.7, gain_db: 0.0 },
            ],
        )
    }

    pub fn rebuild(&mut self) {
        self.filters = self
            .bands
            .iter()
            .map(|b| Biquad::design(b.kind, self.fs, b.freq, b.q, b.gain_db))
            .collect();
    }

    pub fn set_preamp_db(&mut self, db: f32) {
        self.preamp = 10f32.powf(db.clamp(-60.0, 0.0) / 20.0);
    }

    pub fn set_ceiling_db(&mut self, db: f32) {
        self.ceiling = 10f32.powf(db.clamp(-60.0, 0.0) / 20.0);
    }

    /// Sum of the band responses at `freq`, in dB (preamp excluded).
    pub fn response_db(&self, freq: f32) -> f32 {
        self.bands
            .iter()
            .map(|b| Biquad::design(b.kind, self.fs, b.freq, b.q, b.gain_db).magnitude_db(self.fs, freq))
            .sum()
    }

    /// Highest band gain, used to derive the preamp that keeps headroom.
    pub fn peak_gain_db(&self) -> f32 {
        let mut peak = 0.0f32;
        let mut f = 20.0f32;
        while f < 20000.0 {
            peak = peak.max(self.response_db(f));
            f *= 1.05;
        }
        peak
    }

    #[inline]
    pub fn process(&mut self, x: f32) -> f32 {
        let mut y = x * self.preamp;
        for f in self.filters.iter_mut() {
            y = f.process(y);
        }
        y.clamp(-self.ceiling, self.ceiling)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn rms(xs: &[f32]) -> f32 {
        (xs.iter().map(|x| x * x).sum::<f32>() / xs.len() as f32).sqrt()
    }

    fn tone(fs: f32, freq: f32, n: usize) -> Vec<f32> {
        (0..n).map(|i| (2.0 * PI * freq * i as f32 / fs).sin() * 0.5).collect()
    }

    #[test]
    fn flat_chain_is_unity() {
        let fs = 48000.0;
        let mut c = Chain::flat(fs);
        let input = tone(fs, 1000.0, 4800);
        let out: Vec<f32> = input.iter().map(|&x| c.process(x)).collect();
        // skip the first 1000 samples: filter settling
        let a = rms(&input[1000..]);
        let b = rms(&out[1000..]);
        assert!((a - b).abs() / a < 1e-3, "flat chain changed level: {a} vs {b}");
    }

    #[test]
    fn peak_band_applies_its_gain() {
        let fs = 48000.0;
        let b = Band { kind: Kind::Peak, freq: 1000.0, q: 1.0, gain_db: 6.0 };
        let f = Biquad::design(b.kind, fs, b.freq, b.q, b.gain_db);
        let at_fc = f.magnitude_db(fs, 1000.0);
        assert!((at_fc - 6.0).abs() < 0.05, "expected +6 dB at fc, got {at_fc}");
        let far = f.magnitude_db(fs, 50.0).abs();
        assert!(far < 0.5, "band leaked {far} dB at 50 Hz");
    }

    #[test]
    fn limiter_never_exceeds_ceiling() {
        let fs = 48000.0;
        let mut c = Chain::flat(fs);
        c.set_preamp_db(0.0);
        c.set_ceiling_db(-0.1);
        let ceiling = 10f32.powf(-0.1 / 20.0);
        for i in 0..48000 {
            let x = if i % 2 == 0 { 4.0 } else { -4.0 }; // 4x overload
            let y = c.process(x);
            assert!(y.abs() <= ceiling + 1e-6, "limiter let {y} through at {i}");
        }
    }

    #[test]
    fn preamp_keeps_a_boost_under_full_scale() {
        let fs = 48000.0;
        let mut c = Chain::new(
            fs,
            vec![Band { kind: Kind::Peak, freq: 60.0, q: 1.0, gain_db: 9.0 }],
        );
        let peak = c.peak_gain_db();
        assert!(peak > 8.0 && peak < 10.0, "peak gain wrong: {peak}");
        c.set_preamp_db(-(peak + 0.5));
        c.set_ceiling_db(0.0);
        let mut max = 0.0f32;
        for i in 0..48000 {
            let x = (2.0 * PI * 60.0 * i as f32 / fs).sin();
            max = max.max(c.process(x).abs());
        }
        assert!(max <= 1.0, "clipped: {max}");
    }
}
