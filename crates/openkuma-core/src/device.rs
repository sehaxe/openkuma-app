use crate::eq::PeqBand;
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum Link {
    Bluetooth,
    Wireless24,
    Usb,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum AncMode {
    Off,
    Anc,
    Transparency,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum Codec {
    Sbc,
    Aac,
    Lhdc,
    Ldac,
    Opus,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Battery {
    pub percent: u8,
    pub charging: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Device {
    pub name: String,
    pub serial: String,
    pub firmware: String,
    pub link: Link,
    pub anc: AncMode,
    pub codec: Codec,
    pub battery: Battery,
    pub latency_ms: u16,
    pub peq: Vec<PeqBand>,
    pub gestures: Vec<Gesture>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum GestureAction {
    PlayPause,
    Next,
    Prev,
    VolumeUp,
    VolumeDown,
    AncCycle,
    Transparency,
    GameMode,
    Voice,
    Assistant,
    Pair,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Gesture {
    pub input: String,
    pub action: GestureAction,
}

impl Device {
    pub fn mock() -> Self {
        Self {
            name: "Onikuma B2".into(),
            serial: "1120050204010519".into(),
            firmware: "OpenKuma 0.1.0".into(),
            link: Link::Usb,
            anc: AncMode::Off,
            codec: Codec::Sbc,
            battery: Battery { percent: 78, charging: false },
            latency_ms: 18,
            peq: PeqBand::ten_band_flat(),
            gestures: vec![
                Gesture { input: "single".into(), action: GestureAction::PlayPause },
                Gesture { input: "double".into(), action: GestureAction::Next },
                Gesture { input: "triple".into(), action: GestureAction::Prev },
                Gesture { input: "hold".into(), action: GestureAction::AncCycle },
            ],
        }
    }
}

impl Link {
    pub fn label(&self) -> &'static str {
        match self {
            Link::Bluetooth => "Bluetooth",
            Link::Wireless24 => "2.4 GHz",
            Link::Usb => "USB-C",
        }
    }
}

impl AncMode {
    pub fn label(&self) -> &'static str {
        match self {
            AncMode::Off => "Off",
            AncMode::Anc => "ANC",
            AncMode::Transparency => "Transparency",
        }
    }
}

impl Codec {
    pub fn label(&self) -> &'static str {
        match self {
            Codec::Sbc => "SBC",
            Codec::Aac => "AAC",
            Codec::Lhdc => "LHDC",
            Codec::Ldac => "LDAC",
            Codec::Opus => "Opus",
        }
    }
}
