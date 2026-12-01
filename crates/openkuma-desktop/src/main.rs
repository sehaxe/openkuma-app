use gpui::*;
use openkuma_ui::OpenKumaApp;

fn main() {
    Application::new().run(|cx: &mut App| {
        let bounds = Bounds::new(point(px(80.), px(80.)), size(px(430.), px(900.)));
        cx.open_window(
            WindowOptions {
                window_bounds: Some(WindowBounds::Windowed(bounds)),
                titlebar: Some(TitlebarOptions { title: Some("OpenKuma".into()), ..Default::default() }),
                ..Default::default()
            },
            |_, cx| cx.new(|cx| OpenKumaApp::new(cx)),
        )
        .expect("window");
        cx.activate(true);
    });
}
