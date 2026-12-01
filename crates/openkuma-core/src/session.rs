//! One connected device, and the rule that governs it: the headset is the
//! source of truth.
//!
//! The app never keeps "its own" settings. On connect it reads the stored block
//! from the device and shows exactly that. Edits live in a draft until they are
//! written back and acknowledged. Switch phones, switch computers — you see the
//! same curve, because it was never stored on the phone.
//!
//! ```text
//! session.connect(blob_from_device);      // device values, not defaults
//! session.edit(|s| s.bands[0].gain_x10 = 45);
//! let frame = session.pending().unwrap(); // what to send
//! session.ack();                          // device now owns it
//! session.reset_to_defaults();            // draft becomes factory state
//! session.discard();                      // forget local edits
//! ```

#![deny(unsafe_code)]

use crate::settings::Settings;

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Origin {
    /// Values read from the device's flash block.
    Device,
    /// The block was missing or invalid, so the device is running factory state.
    DeviceDefaults,
    /// Nothing read yet: the caller has not supplied the device block.
    Unknown,
}

pub struct Session {
    device: Settings,
    draft: Settings,
    origin: Origin,
    dirty: bool,
}

impl Default for Session {
    fn default() -> Self {
        Self::new()
    }
}

impl Session {
    pub fn new() -> Self {
        Self {
            device: Settings::default(),
            draft: Settings::default(),
            origin: Origin::Unknown,
            dirty: false,
        }
    }

    /// Read the headset's block. A valid blob becomes both the device state and
    /// the draft; an invalid one means the headset is running defaults, and the
    /// app shows those defaults rather than inventing anything.
    pub fn connect(&mut self, blob: Option<&[u8]>) {
        match blob.and_then(Settings::decode) {
            Some(s) => {
                self.device = s;
                self.origin = Origin::Device;
            }
            None => {
                self.device = Settings::default();
                self.origin = Origin::DeviceDefaults;
            }
        }
        self.draft = self.device.clone();
        self.dirty = false;
    }

    pub fn origin(&self) -> &Origin {
        &self.origin
    }

    /// What the device currently has stored.
    pub fn device(&self) -> &Settings {
        &self.device
    }

    /// What the UI should draw.
    pub fn view(&self) -> &Settings {
        &self.draft
    }

    pub fn is_dirty(&self) -> bool {
        self.dirty
    }

    /// Apply a local edit. Values are sanitised immediately, so the UI can never
    /// display something the headset would refuse.
    pub fn edit(&mut self, f: impl FnOnce(&mut Settings)) {
        f(&mut self.draft);
        self.draft = self.draft.clone().sanitized();
        self.dirty = self.draft != self.device;
    }

    /// The frame to send, if anything changed.
    pub fn pending(&self) -> Option<Vec<u8>> {
        if self.dirty {
            Some(self.draft.encode())
        } else {
            None
        }
    }

    /// The device confirmed the write: it is now the source of truth.
    pub fn ack(&mut self) {
        self.device = self.draft.clone();
        self.dirty = false;
    }

    /// Throw away local edits and show what the device has.
    pub fn discard(&mut self) {
        self.draft = self.device.clone();
        self.dirty = false;
    }

    /// Reset everything to factory state. This is a local draft until `ack`,
    /// so a failed write leaves the headset untouched.
    pub fn reset_to_defaults(&mut self) {
        self.draft = Settings::default();
        self.dirty = self.draft != self.device;
    }

    /// True when the draft equals factory state — the UI's "reset" affordance.
    pub fn is_factory(&self) -> bool {
        self.draft == Settings::default()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::settings::{Band, FilterKind};

    #[test]
    fn connect_shows_what_the_device_stored_not_defaults() {
        let mut stored = Settings::default();
        stored.bands[2] = Band { kind: FilterKind::Peak, freq: 910, q_x10: 7, gain_x10: 30 };
        stored.crossfeed_mix = 28;
        let blob = stored.encode();

        let mut s = Session::new();
        s.connect(Some(&blob));

        assert_eq!(s.origin(), &Origin::Device);
        assert_eq!(s.view().bands[2].gain_x10, 30);
        assert_eq!(s.view().crossfeed_mix, 28);
        assert!(!s.is_dirty(), "connecting must not mark anything dirty");
    }

    #[test]
    fn second_device_sees_the_same_settings() {
        // Same headset, different phone: the blob is the only channel.
        let mut stored = Settings::default();
        stored.balance_db = -3;
        let blob = stored.encode();

        let mut phone_a = Session::new();
        phone_a.connect(Some(&blob));
        let mut phone_b = Session::new();
        phone_b.connect(Some(&blob));

        assert_eq!(phone_a.view(), phone_b.view());
        assert_eq!(phone_b.view().balance_db, -3);
    }

    #[test]
    fn corrupt_block_means_factory_state() {
        let mut s = Session::new();
        s.connect(Some(&[0xFF; 97]));
        assert_eq!(s.origin(), &Origin::DeviceDefaults);
        assert_eq!(s.view(), &Settings::default());
    }

    #[test]
    fn edit_is_a_draft_until_acknowledged() {
        let mut s = Session::new();
        s.connect(Some(&Settings::default().encode()));

        s.edit(|d| d.bands[0].gain_x10 = 45);
        assert!(s.is_dirty());
        assert_eq!(s.device().bands[0].gain_x10, 0, "device must not change yet");
        let frame = s.pending().expect("a frame to send");
        assert_eq!(Settings::decode(&frame).unwrap().bands[0].gain_x10, 45);

        s.ack();
        assert!(!s.is_dirty());
        assert_eq!(s.device().bands[0].gain_x10, 45);
    }

    #[test]
    fn discard_returns_to_the_device_state() {
        let mut s = Session::new();
        s.connect(Some(&Settings::default().encode()));
        s.edit(|d| d.mono = true);
        s.discard();
        assert!(!s.is_dirty());
        assert!(!s.view().mono);
    }

    #[test]
    fn reset_produces_factory_blob_and_needs_a_write() {
        let mut stored = Settings::default();
        stored.bands[0].gain_x10 = 60;
        let mut s = Session::new();
        s.connect(Some(&stored.encode()));
        assert!(!s.is_dirty());

        s.reset_to_defaults();
        assert!(s.is_dirty(), "a reset must be written to the device");
        let frame = s.pending().unwrap();
        assert_eq!(Settings::decode(&frame).unwrap(), Settings::default());
        s.ack();
        assert!(s.is_factory());
        assert!(!s.is_dirty());
    }

    #[test]
    fn editing_back_to_the_same_value_is_not_dirty() {
        let mut s = Session::new();
        s.connect(Some(&Settings::default().encode()));
        s.edit(|d| d.bands[0].gain_x10 = 20);
        assert!(s.is_dirty());
        s.edit(|d| d.bands[0].gain_x10 = 0);
        assert!(!s.is_dirty(), "no change means nothing to write");
        assert!(s.pending().is_none());
    }
}
