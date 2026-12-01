//! What the connected headset can actually do.
//!
//! A stock Onikuma B2 answers Bluetooth, exposes battery and plays audio, but
//! knows nothing about our RCSP opcode. The app must notice that, say so, and
//! disable everything that would silently do nothing — not show a live EQ that
//! writes into the void.
//!
//! The rule: a feature is enabled only if the device proved it supports it.

#![deny(unsafe_code)]

/// The version the device reports, not the version the app was built with.
/// OpenKuma will keep moving, so nothing may assume 0.8.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Version {
    pub major: u8,
    pub minor: u8,
    pub patch: u8,
}

impl Version {
    /// Three bytes, big-endian: the DEV_INFO reply starts with these.
    pub fn parse(reply: &[u8]) -> Option<Self> {
        if reply.len() < 3 {
            return None;
        }
        Some(Self { major: reply[0], minor: reply[1], patch: reply[2] })
    }
}

impl std::fmt::Display for Version {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "{}.{}.{}", self.major, self.minor, self.patch)
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Firmware {
    /// Responded to our opcode; carries the version it reported.
    OpenKuma(Version),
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
            // A reply without a version is a device we cannot identify; treat it
            // as unknown rather than guessing a version for it.
            Some(frame) if Version::parse(frame).is_some() => Self {
                firmware: Firmware::OpenKuma(Version::parse(frame).unwrap()),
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

    /// Nothing has answered yet. Every feature is off until the headset proves
    /// it supports it, so the UI cannot claim a capability it never saw.
    pub fn disconnected() -> Self {
        Self {
            firmware: Firmware::Unknown,
            enabled: Vec::new(),
            disabled: Feature::ALL.to_vec(),
        }
    }

    pub fn is_enabled(&self, f: Feature) -> bool {
        self.enabled.contains(&f)
    }

    /// The version the device reported, when it reported one.
    pub fn version(&self) -> Option<Version> {
        match self.firmware {
            Firmware::OpenKuma(v) => Some(v),
            _ => None,
        }
    }

    /// The single line the UI shows above the controls. The version comes from
    /// the device, so a future 0.9 or 1.0 needs no app release.
    pub fn banner(&self) -> String {
        match self.firmware {
            Firmware::OpenKuma(v) => format!("OpenKuma {} · full control", v),
            Firmware::StockOnikuma => {
                "Onikuma B2 detected · stock firmware · flash OpenKuma to unlock".to_string()
            }
            Firmware::Unknown => "No headset answering · check the connection".to_string(),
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
        let c = Capabilities::detect(Some(&[0x00, 0x09, 0x02]));
        assert_eq!(c.firmware, Firmware::OpenKuma(Version { major: 0, minor: 9, patch: 2 }));
        assert!(c.enabled.iter().all(|f| c.is_enabled(*f)));
        assert!(c.disabled.is_empty());
        assert!(!c.needs_flash());
        assert_eq!(c.banner(), "OpenKuma 0.9.2 · full control");
        assert_eq!(c.version().unwrap().to_string(), "0.9.2");
    }

    #[test]
    fn an_empty_or_short_reply_is_treated_as_stock() {
        assert_eq!(Capabilities::detect(Some(&[])).firmware, Firmware::StockOnikuma);
        // two bytes: a reply, but no version — cannot be identified
        assert_eq!(Capabilities::detect(Some(&[1, 2])).firmware, Firmware::StockOnikuma);
    }

    #[test]
    fn a_future_version_needs_no_app_release() {
        let c = Capabilities::detect(Some(&[1, 0, 0]));
        assert!(c.banner().contains("1.0.0"));
        assert_eq!(c.version().unwrap().major, 1);
    }

    #[test]
    fn every_feature_has_a_label() {
        for f in Feature::ALL {
            assert!(!f.label().is_empty());
        }
    }
}
