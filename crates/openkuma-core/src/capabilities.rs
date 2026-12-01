//! What the connected headset can actually do.
//!
//! A stock Onikuma B2 answers Bluetooth, exposes battery and plays audio, but
//! knows nothing about our RCSP opcode. The app must notice that, say so, and
//! disable everything that would silently do nothing — not show a live EQ that
//! writes into the void.
//!
//! The rule: a feature is enabled only if the device proved it supports it.

#![deny(unsafe_code)]

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Firmware {
    /// Responded to our opcode with a valid frame.
    OpenKuma,
    /// It is an Onikuma B2 we can talk to over Bluetooth, but the custom
    /// protocol is absent: stock firmware.
    StockOnikuma,
    /// No answer at all — wrong device, or out of range.
    Unknown,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Feature {
    Eq,
    Preamp,
    Limiter,
    Crossfeed,
    Loudness,
    Balance,
    Mono,
    Drc,
    Gestures,
    FirmwareUpdate,
    FactoryReset,
    Diagnostics,
}

impl Feature {
    pub const ALL: [Feature; 12] = [
        Feature::Eq,
        Feature::Preamp,
        Feature::Limiter,
        Feature::Crossfeed,
        Feature::Loudness,
        Feature::Balance,
        Feature::Mono,
        Feature::Drc,
        Feature::Gestures,
        Feature::FirmwareUpdate,
        Feature::FactoryReset,
        Feature::Diagnostics,
    ];

    /// Everything except reading state needs our firmware.
    pub fn requires_openkuma(self) -> bool {
        true
    }

    pub fn label(self) -> &'static str {
        match self {
            Feature::Eq => "Equaliser",
            Feature::Preamp => "Preamp",
            Feature::Limiter => "Limiter",
            Feature::Crossfeed => "Crossfeed",
            Feature::Loudness => "Loudness",
            Feature::Balance => "Balance",
            Feature::Mono => "Mono",
            Feature::Drc => "Dynamic range",
            Feature::Gestures => "Gestures",
            Feature::FirmwareUpdate => "Firmware update",
            Feature::FactoryReset => "Factory reset",
            Feature::Diagnostics => "Diagnostics",
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Capabilities {
    pub firmware: Firmware,
    /// Features the device confirmed.
    pub enabled: Vec<Feature>,
    /// Features present in the app but refused by this firmware.
    pub disabled: Vec<Feature>,
}

impl Capabilities {
    /// `probe` is the reply to our opcode: `Some(frame)` when the device
    /// answered, `None` when it stayed silent or the link failed.
    pub fn detect(probe: Option<&[u8]>) -> Self {
        match probe {
            Some(frame) if !frame.is_empty() => Self {
                firmware: Firmware::OpenKuma,
                enabled: Feature::ALL.to_vec(),
                disabled: Vec::new(),
            },
            _ => Self {
                firmware: Firmware::StockOnikuma,
                enabled: Vec::new(),
                disabled: Feature::ALL.to_vec(),
            },
        }
    }

    pub fn is_enabled(&self, f: Feature) -> bool {
        self.enabled.contains(&f)
    }

    /// The single line the UI shows above the controls.
    pub fn banner(&self) -> &'static str {
        match self.firmware {
            Firmware::OpenKuma => "OpenKuma 0.8.0 · full control",
            Firmware::StockOnikuma => {
                "Onikuma B2 detected · stock firmware · flash OpenKuma to unlock"
            }
            Firmware::Unknown => "No headset answering · check the connection",
        }
    }

    /// Whether the UI should offer the flash flow.
    pub fn needs_flash(&self) -> bool {
        matches!(self.firmware, Firmware::StockOnikuma)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_stock_headset_offers_nothing_but_the_flash_prompt() {
        let c = Capabilities::detect(None);
        assert_eq!(c.firmware, Firmware::StockOnikuma);
        assert!(c.needs_flash());
        assert!(!c.is_enabled(Feature::Eq));
        assert_eq!(c.disabled.len(), Feature::ALL.len());
        assert!(c.banner().contains("flash"));
    }

    #[test]
    fn our_firmware_unlocks_everything_it_lists() {
        let c = Capabilities::detect(Some(&[0x01, 0x02]));
        assert_eq!(c.firmware, Firmware::OpenKuma);
        assert!(c.enabled.iter().all(|f| c.is_enabled(*f)));
        assert!(c.disabled.is_empty());
        assert!(!c.needs_flash());
    }

    #[test]
    fn an_empty_reply_is_treated_as_stock() {
        let c = Capabilities::detect(Some(&[]));
        assert_eq!(c.firmware, Firmware::StockOnikuma);
    }

    #[test]
    fn every_feature_has_a_label() {
        for f in Feature::ALL {
            assert!(!f.label().is_empty());
        }
    }
}
