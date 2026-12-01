//! OpenKuma app UI: one view tree shared by desktop and mobile.
//!
//! The visual language is the one proven in the HTML prototype: black canvas,
//! a serif device name, circular controls, a product photo with alpha, a lime
//! pill for the primary action, and a floating bottom nav. Light theme swaps
//! the palette and the product colourway, exactly like the prototype.

use gpui::prelude::*;
use gpui::*;
use openkuma_core::capabilities::Capabilities;
use openkuma_core::capabilities::Firmware;
use openkuma_core::session::Session;
use openkuma_core::settings::Band;
use std::path::Path as FsPath;
use std::time::Duration;
use std::sync::Arc;

pub const ACCENT: u32 = 0xc8ff4d;

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Screen {
    Device,
    Sound,
    Controls,
    Info,
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Theme {
    Dark,
    Light,
}

impl Theme {
    fn bg(self) -> Rgba {
        match self {
            Theme::Dark => rgb(0x000000),
            Theme::Light => rgb(0xf4f3ef),
        }
    }
    fn surface(self) -> Rgba {
        match self {
            Theme::Dark => rgb(0x0b0b0c),
            Theme::Light => rgb(0xffffff),
        }
    }
    fn ink(self) -> Rgba {
        match self {
            Theme::Dark => rgb(0xf4f2ee),
            Theme::Light => rgb(0x101110),
        }
    }
    fn dim(self) -> Rgba {
        match self {
            Theme::Dark => rgb(0x86867f),
            Theme::Light => rgb(0x5f625c),
        }
    }
    fn line(self) -> Rgba {
        match self {
            Theme::Dark => rgba(0xffffff14),
            Theme::Light => rgba(0x00000018),
        }
    }
}

pub struct OpenKumaApp {
    pub screen: Screen,
    pub theme: Theme,
    pub battery: u8,
    pub limiter: bool,
    pub crossfeed: bool,
    /// The headset's own settings: read on connect, edited as a draft.
    pub session: Session,
    /// Scroll position of the main screen.
    pub scroll: ScrollHandle,
    /// Decoded product photo, built once at startup.
    pub hero: Arc<Image>,
    /// What the headset told us it can do. Nothing, until it answers.
    pub caps: Capabilities,
}

impl OpenKumaApp {
    pub fn new(cx: &mut Context<Self>) -> Self {
        // Register once per process; a second call would duplicate faces.
        if !REGISTERED.with(|r| r.replace(true)) {
            let fonts = FONTS
                .iter()
                .map(|bytes| std::borrow::Cow::Borrowed(*bytes))
                .collect::<Vec<_>>();
            let _ = cx.text_system().add_fonts(fonts);
        }
        Self {
            screen: Screen::Device,
            theme: Theme::Dark,
            battery: 84,
            limiter: true,
            crossfeed: false,
            session: {
                let mut s = Session::new();
                s.connect(None); // no device yet: show what the headset would run
                s
            },
            scroll: ScrollHandle::new(),
            hero: Arc::new(Image::from_bytes(ImageFormat::Png, HERO.to_vec())),
            caps: Capabilities::disconnected(),
        }
    }

    fn set_screen(&mut self, s: Screen, cx: &mut Context<Self>) {
        self.screen = s;
        cx.notify();
    }

    fn toggle_theme(&mut self, cx: &mut Context<Self>) {
        self.theme = match self.theme {
            Theme::Dark => Theme::Light,
            Theme::Light => Theme::Dark,
        };
        cx.notify();
    }
}

/// The three faces the design uses, embedded so the app looks the same on a
/// phone with none of them installed.
thread_local! {
    static REGISTERED: std::cell::Cell<bool> = const { std::cell::Cell::new(false) };
}

/// The product photo travels in the binary: an APK has no working directory,
/// so a file path is always empty on the phone.
pub const HERO: &[u8] = include_bytes!("../b2-black.png");

pub const FONTS: [&[u8]; 3] = [
    include_bytes!("../InstrumentSerif-Regular.ttf"),
    include_bytes!("../SpaceGrotesk.ttf"),
    include_bytes!("../JetBrainsMono.ttf"),
];

pub fn root(cx: &mut App) -> Entity<OpenKumaApp> {
    cx.new(|cx| OpenKumaApp::new(cx))
}

fn circle_button(theme: Theme, path: &'static str) -> impl IntoElement {
    div()
        .size(px(52.))
        .rounded_full()
        .bg(theme.surface())
        .border_1()
        .border_color(theme.line())
        .flex()
        .items_center()
        .justify_center()
        .child(div().text_color(theme.ink()).child(path))
}

impl Render for OpenKumaApp {
    fn render(&mut self, _window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let theme = self.theme;
        let bg = theme.bg();
        let ink = theme.ink();
        let dim = theme.dim();

        let header = div()
            .flex()
            .items_center()
            .justify_between()
            .px(px(24.))
            .pt(px(48.))
            .child(
                div()
                    .flex()
                    .items_baseline()
                    .gap(px(6.))
                    .text_size(px(34.))
                    .font_family("Instrument Serif")
                    .text_color(ink)
                    .child("My")
                    .child(div().text_color(dim).child("devices")),
            )
            .child(
                div()
                    .flex()
                    .gap(px(10.))
                    .child(
                        div()
                            .id(ElementId::Name("theme".into()))
                            .child(circle_button(theme, "◐"))
                            .on_click(cx.listener(|this, _, _, cx| this.toggle_theme(cx))),
                    )
                    .child(circle_button(theme, "○"))
                    .child(circle_button(theme, "+")),
            );

        let hero_img: &'static str = match theme {
            Theme::Dark => "assets/b2-black.png",
            Theme::Light => "assets/b2-white.png",
        };

        let v = self.session.view();
        // Everything scrolls together: the settings must not push the bar off
        // the bottom of a phone screen.
        let device_screen = div()
            .id(ElementId::Name("main-scroll".into()))
            .flex()
            .flex_col()
            .flex_1()
            .min_h(px(0.))
            .overflow_y_scroll()
            .track_scroll(&self.scroll)
            .child(
                div()
                    .flex()
                    .flex_col()
                    .items_center()
                    .pt(px(4.))
                    .child(
                        div()
                            .size(px(230.))
                            .flex()
                            .items_center()
                            .justify_center()
                            .child(
                                img(if FsPath::new(hero_img).exists() {
                                    ImageSource::Resource(Resource::Path(Arc::from(FsPath::new(
                                        hero_img,
                                    ))))
                                } else {
                                    ImageSource::Image(self.hero.clone())
                                })
                                .object_fit(ObjectFit::Contain)
                                .w_full()
                                .h_full(),
                            ),
                    )
                    .child(
                        div()
                            .mt(px(8.))
                            .text_size(px(27.))
                            .font_family("Instrument Serif")
                            .text_color(ink)
                            .child("Onikuma B2"),
                    )
                    .child(
                        div()
                            .flex()
                            .items_center()
                            .gap(px(8.))
                            .child(div().size(px(6.)).rounded_full().bg(rgb(ACCENT)))
                            .child(
                                div()
                                    .text_size(px(11.))
                                    .font_family("JetBrains Mono")
                                    .text_color(match self.caps.firmware {
                                        Firmware::OpenKuma(_) => rgb(ACCENT),
                                        _ => dim,
                                    })
                                    .child(self.caps.banner()),
                            ),
                    )
                    .child(
                        div()
                            .w_full()
                            .px(px(24.))
                            .mt(px(16.))
                            .flex()
                            .flex_col()
                            .gap(px(8.))
                            .child(setting_row(
                                theme,
                                "Battery",
                                if matches!(self.caps.firmware, Firmware::Unknown) {
                                    "—".to_string()
                                } else {
                                    format!("{}% · ~21 h", self.battery)
                                },
                            ))
                            .child(setting_row(
                                theme,
                                "Firmware",
                                match self.caps.version() {
                                    Some(v) => format!("OpenKuma {}", v),
                                    None => "not answering".to_string(),
                                },
                            ))
                            .child(setting_row(
                                theme,
                                "EQ",
                                format!(
                                    "{} bands · {}",
                                    v.bands.len(),
                                    if self.session.is_factory() { "factory" } else { "custom" }
                                ),
                            ))
                            .child(setting_row(
                                theme,
                                "Limiter",
                                if v.limiter_on { "on · −0.1 dBFS".to_string() } else { "off".to_string() },
                            ))
                            .child(setting_row(
                                theme,
                                "Crossfeed",
                                if v.crossfeed_mix == 0 {
                                    "off".to_string()
                                } else {
                                    format!("{}% · {} Hz", v.crossfeed_mix, v.crossfeed_cutoff_hz)
                                },
                            ))
                            .child(setting_row(
                                theme,
                                "Loudness",
                                format!("bass +{} dB · treble +{} dB", v.loudness_bass_db, v.loudness_treble_db),
                            ))
                            .child(setting_row(
                                theme,
                                "Balance / Mono",
                                format!("{} dB · mono {}", v.balance_db, if v.mono { "on" } else { "off" }),
                            ))
                            .child(setting_row(
                                theme,
                                "Gestures",
                                format!("{} bound", v.gestures.iter().filter(|g| **g != 0).count()),
                            ))
                            .child(setting_row(theme, "DRC", if v.drc_on { "on".to_string() } else { "off".to_string() }))
                            .child(
                                div()
                                    .id(ElementId::Name("reset-all".into()))
                                    .mt(px(4.))
                                    .py(px(12.))
                                    .rounded(px(12.))
                                    .border_1()
                                    .border_color(theme.line())
                                    .flex()
                                    .items_center()
                                    .justify_center()
                                    .text_size(px(13.))
                                    .text_color(ink)
                                    .child("Reset to factory")
                                    .on_click(cx.listener(|this, _, _, cx| {
                                        this.session.reset_to_defaults();
                                        cx.notify();
                                    })),
                            )
                            .child(div().h(px(190.)))
                            .opacity(if self.caps.is_enabled(openkuma_core::capabilities::Feature::Eq) { 1.0 } else { 0.45 }),
                    ),
            );

        let bands = self.session.view().bands;
        let sound_screen = div()
            .flex()
            .flex_col()
            .gap(px(8.))
            .px(px(24.))
            .pt(px(24.))
            .flex_1()
            .child(div().text_size(px(34.)).font_family("Instrument Serif").text_color(ink).child("Sound"))
            .child(
                div()
                    .mt(px(6.))
                    .flex()
                    .items_center()
                    .justify_between()
                    .child(
                        div()
                            .text_size(px(11.))
                            .font_family("JetBrains Mono")
                            .text_color(dim)
                            .child(format!(
                                "{} · {}",
                                if self.session.is_dirty() { "EDITED" } else { "ON DEVICE" },
                                if self.session.is_factory() { "FACTORY" } else { "CUSTOM" }
                            )),
                    )
                    .child(
                        div()
                            .id(ElementId::Name("reset".into()))
                            .px(px(12.))
                            .py(px(7.))
                            .rounded_full()
                            .border_1()
                            .border_color(theme.line())
                            .text_size(px(11.))
                            .text_color(ink)
                            .child("Reset")
                            .on_click(cx.listener(|this, _, _, cx| {
                                this.session.reset_to_defaults();
                                cx.notify();
                            })),
                    ),
            )
            .children(bands.iter().enumerate().map(|(i, b)| {
                let gain = b.gain_db();
                div()
                    .flex()
                    .items_center()
                    .justify_between()
                    .px(px(12.))
                    .py(px(9.))
                    .rounded(px(12.))
                    .bg(theme.surface())
                    .border_1()
                    .border_color(theme.line())
                    .child(
                        div()
                            .flex()
                            .items_center()
                            .gap(px(10.))
                            .child(
                                div()
                                    .w(px(46.))
                                    .text_size(px(11.))
                                    .font_family("JetBrains Mono")
                                    .text_color(dim)
                                    .child(format!("{} Hz", b.freq)),
                            )
                            .child(
                                div()
                                    .text_size(px(14.))
                                    .font_family("JetBrains Mono")
                                    .text_color(if gain.abs() > 0.05 { rgb(ACCENT) } else { dim })
                                    .child(format!("{:+.1} dB", gain)),
                            ),
                    )
                    .child(
                        div()
                            .flex()
                            .gap(px(6.))
                            .child(
                                div()
                                    .id(ElementId::Name(format!("minus-{i}").into()))
                                    .size(px(44.))
                                    .rounded_full()
                                    .border_1()
                                    .border_color(theme.line())
                                    .flex()
                                    .items_center()
                                    .justify_center()
                                    .text_color(ink)
                                    .child("−")
                                    .on_click(cx.listener(move |this, _, _, cx| {
                                        this.session.edit(|st| {
                                            let g = st.bands[i].gain_x10 - 5;
                                            st.bands[i].gain_x10 = g;
                                        });
                                        cx.notify();
                                    })),
                            )
                            .child(
                                div()
                                    .id(ElementId::Name(format!("plus-{i}").into()))
                                    .size(px(44.))
                                    .rounded_full()
                                    .border_1()
                                    .border_color(theme.line())
                                    .flex()
                                    .items_center()
                                    .justify_center()
                                    .text_color(ink)
                                    .child("+")
                                    .on_click(cx.listener(move |this, _, _, cx| {
                                        this.session.edit(|st| {
                                            let g = st.bands[i].gain_x10 + 5;
                                            st.bands[i].gain_x10 = g;
                                        });
                                        cx.notify();
                                    })),
                            ),
                    )
            }));

        // Each screen gets its own animation id, so switching restarts the fade
        // and slide instead of silently reusing a finished timeline.
        let screen_id = match self.screen {
            Screen::Device => "screen-device",
            Screen::Sound => "screen-sound",
            Screen::Controls => "screen-controls",
            Screen::Info => "screen-info",
        };
        let body = match self.screen {
            Screen::Device => device_screen.into_any_element(),
            Screen::Sound => sound_screen.into_any_element(),
            Screen::Controls => div()
                .p(px(24.))
                .text_color(dim)
                .child("Gesture mapping")
                .into_any_element(),
            Screen::Info => div()
                .p(px(24.))
                .text_color(dim)
                .child("Firmware 0.8.0 · verified, not yet booted")
                .into_any_element(),
        };

        let pill = div()
            .flex()
            .items_center()
            .gap(px(14.))
            .px(px(24.))
            .pb(px(14.))
            .child(circle_button(theme, "≡"))
            .child(
                div()
                    .flex_1()
                    .h(px(62.))
                    .rounded_full()
                    .bg(rgb(ACCENT))
                    .flex()
                    .items_center()
                    .justify_center()
                    .text_size(px(17.))
                    .text_color(rgb(0x0a0b06))
                    .child("Reconnect"),
            )
            .child(circle_button(theme, "i"));

        let nav = div()
            .mx(px(24.))
            .mb(px(20.))
            .h(px(58.))
            .flex_shrink_0()
            .rounded_full()
            // gpui 0.3.12 has no backdrop blur and no custom shaders, so the glass
            // is built the way native apps fake it: a translucent fill, a hairline
            // of light on the top edge, and a soft drop shadow underneath.
            .shadow(vec![
                BoxShadow::new(px(0.), px(1.), rgba(0xffffff2e).into()).blur_radius(px(0.5)).inset(),
                BoxShadow::new(px(0.), px(-18.), rgba(0x00000066).into()).blur_radius(px(40.)),
            ])
            .bg(match theme {
                Theme::Dark => rgb(0x16161a),
                Theme::Light => rgb(0xf7f6f2),
            })
            .border_1()
            .border_color(match theme {
                Theme::Dark => rgba(0xffffff26),
                Theme::Light => rgba(0x00000014),
            })
            .flex()
            .items_center()
            .justify_around()
            .children([(Screen::Device, "◉"), (Screen::Sound, "≡"), (Screen::Controls, "◈"), (Screen::Info, "⚙")].map(
                |(s, icon)| {
                    let active = self.screen == s;
                    div()
                        .size(px(46.))
                        .rounded_full()
                        .flex()
                        .items_center()
                        .justify_center()
                        .text_size(px(16.))
                        .when(active, |d| d.bg(rgb(ACCENT)).text_color(rgb(0x0a0b06)))
                        .when(!active, |d| d.text_color(dim))
                        .child(icon)
                        .id(ElementId::Name(format!("nav-{icon}").into()))
                        .on_click(cx.listener(move |this, _, _, cx| this.set_screen(s, cx)))
                },
            ));

        let body = body.with_animation(
            ElementId::Name(screen_id.into()),
            Animation::new(Duration::from_millis(240)),
            |el, t| {
                div()
                    .size_full()
                    .opacity(t)
                    .mt(px((1.0 - t) * 8.0))
                    .child(el)
                    .into_any_element()
            },
        );

        div()
            .size_full()
            .overflow_hidden()
            .font_family("Space Grotesk")
            .bg(bg)
            .flex()
            .flex_col()
            .child(header)
            .child(body)
            // Pinned to the window: the bar must never be pushed off by content.
            .child(
                div()
                    .absolute()
                    .left_0()
                    .right_0()
                    .bottom(px(86.))
                    .child(pill),
            )
            .child(
                div()
                    .absolute()
                    .left(px(24.))
                    .right(px(24.))
                    .bottom(px(18.))
                    .child(nav),
            )
    }
}

fn toggle_row(theme: Theme, title: &'static str, sub: &'static str, on: bool) -> impl IntoElement {
    div()
        .flex()
        .items_center()
        .justify_between()
        .px(px(24.))
        .child(
            div()
                .flex()
                .flex_col()
                .child(div().text_size(px(14.)).text_color(theme.ink()).child(title))
                .child(div().text_size(px(11.)).text_color(theme.dim()).child(sub)),
        )
        .child(
            div()
                .w(px(42.))
                .h(px(25.))
                .rounded_full()
                .bg(if on { rgba(0xc8ff4d29) } else { theme.surface() })
                .border_1()
                .border_color(if on { rgba(0xc8ff4d66) } else { theme.line() }),
        )
}

fn tile(theme: Theme, label: &'static str, value: &'static str) -> impl IntoElement {
    div()
        .flex_1()
        .py(px(11.))
        .px(px(12.))
        .rounded(px(14.))
        .bg(theme.surface())
        .border_1()
        .border_color(theme.line())
        .flex()
        .flex_col()
        .gap(px(6.))
        .child(
            div()
                .text_size(px(9.))
                .text_color(theme.dim())
                .child(label),
        )
        .child(div().text_size(px(12.)).text_color(theme.ink()).child(value))
}

fn setting_row(theme: Theme, label: &'static str, value: String) -> impl IntoElement {
    div()
        .flex()
        .items_center()
        .justify_between()
        .px(px(14.))
        .py(px(12.))
        .rounded(px(12.))
        .bg(theme.surface())
        .border_1()
        .border_color(theme.line())
        .child(
            div()
                .text_size(px(12.))
                .font_family("JetBrains Mono")
                .text_color(theme.dim())
                .child(label),
        )
        .child(
            div()
                .text_size(px(13.))
                .text_color(theme.ink())
                .child(value),
        )
}
