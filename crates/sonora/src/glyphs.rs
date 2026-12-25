use futures::StreamExt as _;
use futures::channel::mpsc;
use gpui::App;

pub fn watch(cx: &mut App) {
    let (crowded, mut heard) = mpsc::unbounded();
    gpui_renderer_d3d11::on_crowded_glyphs(move || {
        crowded.unbounded_send(()).ok();
    });
    cx.spawn(async move |cx| {
        while heard.next().await.is_some() {
            cx.update(|cx| {
                cx.refresh_windows();
                gpui_renderer_d3d11::renew_glyphs();
            });
        }
    })
    .detach();
}
