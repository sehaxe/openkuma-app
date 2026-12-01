//! Device settings: the blob the headset stores in flash and the app edits.
//!
//! The whole point of this module is that the settings live in the headset, not
//! in the app. So the blob is small, self-describing and safe to parse from
//! arbitrary flash bytes: magic, version, length and a CRC16 cover it, and any
//! mismatch yields `None` instead of a half-applied configuration.
//!
//! Wire layout (little endian):
//!
//! ```text
//! 0  magic    u32  'OKCF'
//! 4  version  u16  schema version
//! 6  len      u16  payload length
//! 8  payload  ...  see Settings
//! n  crc16    u16  over everything before it
//! ```

#![deny(unsafe_code)]

pub const MAGIC: u32 = 0x4643_4b4f; // "OKCF"
pub const VERSION: u16 = 1;
pub const BANDS: usize = 10;
pub const GESTURES: usize = 8;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[repr(u8)]
pub enum FilterKind {
    Peak = 0,
    LowShelf = 1,
    HighShelf = 2,
    HighPass = 3,
    LowPass = 4,
}

impl FilterKind {
    fn from_u8(v: u8) -> Option<Self> {
        Some(match v {
            0 => Self::Peak,
            1 => Self::LowShelf,
            2 => Self::HighShelf,
            3 => Self::HighPass,
            4 => Self::LowPass,
            _ => return None,
        })
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Band {
    pub kind: FilterKind,
    /// Hz, 20..=20000
    pub freq: u16,
    /// Q × 10, 1..=200  (0.1 ..= 20.0)
    pub q_x10: u8,
    /// dB × 10, -240..=240
    pub gain_x10: i16,
}

impl Band {
    pub const FLAT: Band = Band {
        kind: FilterKind::Peak,
        freq: 1000,
        q_x10: 7,
        gain_x10: 0,
    };

    pub fn q(&self) -> f32 {
        self.q_x10 as f32 / 10.0
    }

    pub fn gain_db(&self) -> f32 {
        self.gain_x10 as f32 / 10.0
    }

    /// Clamp to the ranges the firmware accepts. Applied on the way in, so a
    /// hostile or buggy client cannot store something the DSP cannot run.
    pub fn sanitized(mut self) -> Self {
        self.freq = self.freq.clamp(20, 20000);
        self.q_x10 = self.q_x10.clamp(1, 200);
        self.gain_x10 = self.gain_x10.clamp(-240, 240);
        self
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct Settings {
    pub bands: [Band; BANDS],
    pub preamp_db_x10: i16,
    pub limiter_on: bool,
    pub ceiling_db_x10: i16,
    pub attack_ms: u8,
    pub release_ms: u16,
    pub crossfeed_mix: u8,
    pub crossfeed_cutoff_hz: u16,
    pub crossfeed_delay_us: u16,
    pub loudness_bass_db: u8,
    pub loudness_treble_db: u8,
    pub balance_db: i8,
    pub mono: bool,
    pub drc_on: bool,
    pub drc_preset: u8,
    pub gestures: [u8; GESTURES],
}

/// 10 bands x 6 bytes, then the scalar tail, then the gesture map.
pub const PAYLOAD_LEN: usize =
    BANDS * 6 + 2 + 1 + 2 + 1 + 2 + 1 + 2 + 2 + 1 + 1 + 1 + 1 + 1 + 1 + GESTURES;

impl Default for Settings {
    fn default() -> Self {
        // The factory ten-band curve is flat here: the real stock curve is a
        // measurement, it belongs in a preset, not in the defaults.
        Self {
            bands: [Band::FLAT; BANDS],
            preamp_db_x10: 0,
            limiter_on: true,
            ceiling_db_x10: -1,
            attack_ms: 5,
            release_ms: 120,
            crossfeed_mix: 0,
            crossfeed_cutoff_hz: 700,
            crossfeed_delay_us: 300,
            loudness_bass_db: 0,
            loudness_treble_db: 0,
            balance_db: 0,
            mono: false,
            drc_on: false,
            drc_preset: 0,
            gestures: [0; GESTURES],
        }
    }
}

impl Settings {
    pub fn sanitized(mut self) -> Self {
        for b in self.bands.iter_mut() {
            *b = b.sanitized();
        }
        self.preamp_db_x10 = self.preamp_db_x10.clamp(-600, 0);
        self.ceiling_db_x10 = self.ceiling_db_x10.clamp(-600, 0);
        self.attack_ms = self.attack_ms.clamp(1, 50);
        self.release_ms = self.release_ms.clamp(5, 1000);
        self.crossfeed_cutoff_hz = self.crossfeed_cutoff_hz.clamp(400, 2000);
        self.crossfeed_delay_us = self.crossfeed_delay_us.clamp(0, 1000);
        self.loudness_bass_db = self.loudness_bass_db.min(12);
        self.loudness_treble_db = self.loudness_treble_db.min(6);
        self.balance_db = self.balance_db.clamp(-12, 12);
        self
    }

    pub fn encode(&self) -> Vec<u8> {
        let mut out = Vec::with_capacity(8 + PAYLOAD_LEN + 2);
        out.extend_from_slice(&MAGIC.to_le_bytes());
        out.extend_from_slice(&VERSION.to_le_bytes());
        out.extend_from_slice(&(PAYLOAD_LEN as u16).to_le_bytes());

        for b in self.bands.iter() {
            out.push(b.kind as u8);
            out.extend_from_slice(&b.freq.to_le_bytes());
            out.push(b.q_x10);
            out.extend_from_slice(&b.gain_x10.to_le_bytes());
        }
        out.extend_from_slice(&self.preamp_db_x10.to_le_bytes());
        out.push(self.limiter_on as u8);
        out.extend_from_slice(&self.ceiling_db_x10.to_le_bytes());
        out.push(self.attack_ms);
        out.extend_from_slice(&self.release_ms.to_le_bytes());
        out.push(self.crossfeed_mix);
        out.extend_from_slice(&self.crossfeed_cutoff_hz.to_le_bytes());
        out.extend_from_slice(&self.crossfeed_delay_us.to_le_bytes());
        out.push(self.loudness_bass_db);
        out.push(self.loudness_treble_db);
        out.push(self.balance_db as u8);
        out.push(self.mono as u8);
        out.push(self.drc_on as u8);
        out.push(self.drc_preset);
        out.extend_from_slice(&self.gestures);

        let crc = crc16(&out);
        out.extend_from_slice(&crc.to_le_bytes());
        out
    }

    /// Parse a blob read from flash. Anything that does not match exactly —
    /// magic, version, length, CRC, enum values — returns `None`, and the
    /// caller falls back to `Settings::default()`.
    pub fn decode(bytes: &[u8]) -> Option<Self> {
        let total = 8 + PAYLOAD_LEN + 2;
        if bytes.len() != total {
            return None;
        }
        if u32::from_le_bytes(bytes[0..4].try_into().ok()?) != MAGIC {
            return None;
        }
        if u16::from_le_bytes(bytes[4..6].try_into().ok()?) != VERSION {
            return None;
        }
        if u16::from_le_bytes(bytes[6..8].try_into().ok()?) as usize != PAYLOAD_LEN {
            return None;
        }
        let crc_stored = u16::from_le_bytes(bytes[total - 2..].try_into().ok()?);
        if crc16(&bytes[..total - 2]) != crc_stored {
            return None;
        }

        let mut p = &bytes[8..8 + PAYLOAD_LEN];
        let mut take = |n: usize| -> Option<&[u8]> {
            if p.len() < n {
                return None;
            }
            let (head, tail) = p.split_at(n);
            p = tail;
            Some(head)
        };

        let mut bands = [Band::FLAT; BANDS];
        for band in bands.iter_mut() {
            let kind = FilterKind::from_u8(take(1)?[0])?;
            let freq = u16::from_le_bytes(take(2)?.try_into().ok()?);
            let q_x10 = take(1)?[0];
            let gain_x10 = i16::from_le_bytes(take(2)?.try_into().ok()?);
            *band = Band { kind, freq, q_x10, gain_x10 };
        }
        let preamp_db_x10 = i16::from_le_bytes(take(2)?.try_into().ok()?);
        let limiter_on = take(1)?[0] != 0;
        let ceiling_db_x10 = i16::from_le_bytes(take(2)?.try_into().ok()?);
        let attack_ms = take(1)?[0];
        let release_ms = u16::from_le_bytes(take(2)?.try_into().ok()?);
        let crossfeed_mix = take(1)?[0];
        let crossfeed_cutoff_hz = u16::from_le_bytes(take(2)?.try_into().ok()?);
        let crossfeed_delay_us = u16::from_le_bytes(take(2)?.try_into().ok()?);
        let loudness_bass_db = take(1)?[0];
        let loudness_treble_db = take(1)?[0];
        let balance_db = take(1)?[0] as i8;
        let mono = take(1)?[0] != 0;
        let drc_on = take(1)?[0] != 0;
        let drc_preset = take(1)?[0];
        let mut gestures = [0u8; GESTURES];
        gestures.copy_from_slice(take(GESTURES)?);

        Some(
            Settings {
                bands,
                preamp_db_x10,
                limiter_on,
                ceiling_db_x10,
                attack_ms,
                release_ms,
                crossfeed_mix,
                crossfeed_cutoff_hz,
                crossfeed_delay_us,
                loudness_bass_db,
                loudness_treble_db,
                balance_db,
                mono,
                drc_on,
                drc_preset,
                gestures,
            }
            .sanitized(),
        )
    }
}

/// CRC-16/CCITT-FALSE, the same polynomial the image format uses.
pub fn crc16(bytes: &[u8]) -> u16 {
    let mut crc: u16 = 0xFFFF;
    for &b in bytes {
        crc ^= (b as u16) << 8;
        for _ in 0..8 {
            crc = if crc & 0x8000 != 0 {
                (crc << 1) ^ 0x1021
            } else {
                crc << 1
            };
        }
    }
    crc
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn round_trip_preserves_every_field() {
        let mut s = Settings::default();
        s.bands[0] = Band { kind: FilterKind::LowShelf, freq: 60, q_x10: 7, gain_x10: 45 };
        s.bands[9] = Band { kind: FilterKind::HighShelf, freq: 14000, q_x10: 7, gain_x10: -30 };
        s.preamp_db_x10 = -55;
        s.crossfeed_mix = 28;
        s.mono = true;
        s.gestures[3] = 7;

        let decoded = Settings::decode(&s.encode()).expect("valid blob");
        assert_eq!(decoded, s);
    }

    #[test]
    fn corrupted_crc_is_rejected() {
        let mut bytes = Settings::default().encode();
        let n = bytes.len();
        bytes[n - 1] ^= 0xFF;
        assert!(Settings::decode(&bytes).is_none());
    }

    #[test]
    fn foreign_magic_or_version_is_rejected() {
        let good = Settings::default().encode();

        let mut bad_magic = good.clone();
        bad_magic[0] ^= 0xFF;
        assert!(Settings::decode(&bad_magic).is_none());

        let mut bad_version = good.clone();
        bad_version[4] = 99;
        // recompute CRC so only the version is wrong
        let n = bad_version.len();
        let crc = crc16(&bad_version[..n - 2]);
        bad_version[n - 2..].copy_from_slice(&crc.to_le_bytes());
        assert!(Settings::decode(&bad_version).is_none());
    }

    #[test]
    fn truncated_or_padded_blob_is_rejected() {
        let good = Settings::default().encode();
        assert!(Settings::decode(&good[..good.len() - 1]).is_none());
        let mut longer = good.clone();
        longer.push(0);
        assert!(Settings::decode(&longer).is_none());
    }

    #[test]
    fn flash_full_of_ones_yields_none() {
        // An erased sector reads as 0xFF; it must never be mistaken for settings.
        assert!(Settings::decode(&[0xFF; 8 + PAYLOAD_LEN + 2]).is_none());
    }

    #[test]
    fn out_of_range_values_are_clamped_on_decode() {
        let mut s = Settings::default();
        s.bands[0] = Band { kind: FilterKind::Peak, freq: 1, q_x10: 0, gain_x10: 3000 };
        // encode without sanitising, simulating a hostile client
        let mut bytes = Vec::new();
        bytes.extend_from_slice(&MAGIC.to_le_bytes());
        bytes.extend_from_slice(&VERSION.to_le_bytes());
        bytes.extend_from_slice(&(PAYLOAD_LEN as u16).to_le_bytes());
        for b in s.bands.iter() {
            bytes.push(b.kind as u8);
            bytes.extend_from_slice(&b.freq.to_le_bytes());
            bytes.push(b.q_x10);
            bytes.extend_from_slice(&b.gain_x10.to_le_bytes());
        }
        bytes.extend_from_slice(&s.preamp_db_x10.to_le_bytes());
        bytes.push(1);
        bytes.extend_from_slice(&s.ceiling_db_x10.to_le_bytes());
        bytes.push(s.attack_ms);
        bytes.extend_from_slice(&s.release_ms.to_le_bytes());
        bytes.push(s.crossfeed_mix);
        bytes.extend_from_slice(&s.crossfeed_cutoff_hz.to_le_bytes());
        bytes.extend_from_slice(&s.crossfeed_delay_us.to_le_bytes());
        bytes.push(s.loudness_bass_db);
        bytes.push(s.loudness_treble_db);
        bytes.push(s.balance_db as u8);
        bytes.push(0);
        bytes.push(0);
        bytes.push(0);
        bytes.extend_from_slice(&s.gestures);
        let crc = crc16(&bytes);
        bytes.extend_from_slice(&crc.to_le_bytes());

        let d = Settings::decode(&bytes).expect("structurally valid");
        assert_eq!(d.bands[0].freq, 20);
        assert_eq!(d.bands[0].q_x10, 1);
        assert_eq!(d.bands[0].gain_x10, 240);
    }

    #[test]
    fn blob_fits_the_vm_reservation() {
        // Flash budget: the settings block must stay tiny next to the 160 KiB VM.
        assert!(Settings::default().encode().len() < 128);
    }
}
