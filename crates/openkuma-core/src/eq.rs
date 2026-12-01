use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub enum FilterKind {
    Peaking,
    LowShelf,
    HighShelf,
}

#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct PeqBand {
    pub kind: FilterKind,
    pub freq_hz: f32,
    pub q: f32,
    pub gain_db: f32,
}

impl PeqBand {
    pub fn ten_band_flat() -> Vec<Self> {
        const F: [f32; 10] = [31.0, 62.0, 125.0, 250.0, 500.0, 1000.0, 2000.0, 4000.0, 8000.0, 16000.0];
        F.iter()
            .map(|&f| Self { kind: FilterKind::Peaking, freq_hz: f, q: 1.41, gain_db: 0.0 })
            .collect()
    }

    pub fn game() -> Vec<Self> {
        let mut b = Self::ten_band_flat();
        b[6].gain_db = 3.0;  // 2 kHz: footsteps
        b[7].gain_db = 2.5;  // 4 kHz: detail
        b[1].gain_db = 1.5;  // 62 Hz: body
        b[9].gain_db = -1.0; // 16 kHz: tame hiss
        b
    }

    pub fn audio() -> Vec<Self> {
        let mut b = Self::ten_band_flat();
        b[0].gain_db = 2.0;  // 31 Hz
        b[1].gain_db = 1.5;  // 62 Hz
        b[6].gain_db = -1.5; // 2 kHz: less shout
        b[7].gain_db = -1.0; // 4 kHz
        b
    }

    /// RBJ cookbook biquad coefficients (normalized).
    pub fn coeffs(&self, fs: f32) -> [f32; 5] {
        let a = 10f32.powf(self.gain_db / 40.0);
        let w0 = 2.0 * std::f32::consts::PI * self.freq_hz / fs;
        let cos = w0.cos();
        let sin = w0.sin();
        let alpha = sin / (2.0 * self.q.max(0.05));
        let (b0, b1, b2, a0, a1, a2) = match self.kind {
            FilterKind::Peaking => (
                1.0 + alpha * a,
                -2.0 * cos,
                1.0 - alpha * a,
                1.0 + alpha / a,
                -2.0 * cos,
                1.0 - alpha / a,
            ),
            FilterKind::LowShelf => {
                let sqrt = 2.0 * a.sqrt() * alpha;
                (
                    a * ((a + 1.0) - (a - 1.0) * cos + sqrt),
                    2.0 * a * ((a - 1.0) - (a + 1.0) * cos),
                    a * ((a + 1.0) - (a - 1.0) * cos - sqrt),
                    (a + 1.0) + (a - 1.0) * cos + sqrt,
                    -2.0 * ((a - 1.0) + (a + 1.0) * cos),
                    (a + 1.0) + (a - 1.0) * cos - sqrt,
                )
            }
            FilterKind::HighShelf => {
                let sqrt = 2.0 * a.sqrt() * alpha;
                (
                    a * ((a + 1.0) + (a - 1.0) * cos + sqrt),
                    -2.0 * a * ((a - 1.0) + (a + 1.0) * cos),
                    a * ((a + 1.0) + (a - 1.0) * cos - sqrt),
                    (a + 1.0) - (a - 1.0) * cos + sqrt,
                    2.0 * ((a - 1.0) - (a + 1.0) * cos),
                    (a + 1.0) - (a - 1.0) * cos - sqrt,
                )
            }
        };
        [b0 / a0, b1 / a0, b2 / a0, a1 / a0, a2 / a0]
    }

    /// Magnitude response in dB at a frequency.
    pub fn response_db(&self, f: f32, fs: f32) -> f32 {
        let [b0, b1, b2, a1, a2] = self.coeffs(fs);
        let w = 2.0 * std::f32::consts::PI * f / fs;
        let (cw, sw) = (w.cos(), w.sin());
        let (cw2, sw2) = ((2.0 * w).cos(), (2.0 * w).sin());
        let num_re = b0 + b1 * cw + b2 * cw2;
        let num_im = -(b1 * sw + b2 * sw2);
        let den_re = 1.0 + a1 * cw + a2 * cw2;
        let den_im = -(a1 * sw + a2 * sw2);
        let num = (num_re * num_re + num_im * num_im).sqrt();
        let den = (den_re * den_re + den_im * den_im).sqrt();
        20.0 * (num / den.max(1e-12)).log10()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn flat_is_flat() {
        let b = PeqBand::ten_band_flat();
        for band in b {
            for f in [20.0, 100.0, 1000.0, 10000.0] {
                assert!(band.response_db(f, 48000.0).abs() < 0.01);
            }
        }
    }

    #[test]
    fn boost_is_positive_at_center() {
        let mut b = PeqBand::ten_band_flat();
        b[5].gain_db = 6.0;
        assert!(b[5].response_db(1000.0, 48000.0) > 5.5);
    }
}
