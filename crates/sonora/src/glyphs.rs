use futures::StreamExt as _;
use futures::channel::mpsc;
use gpui::App;
#[cfg(target_os = "macos")]
use gpui_platform_apple as renderer;
#[cfg(windows)]
use gpui_renderer_d3d11 as renderer;
#[cfg(target_os = "linux")]
use gpui_renderer_wgpu as renderer;

pub fn watch(cx: &mut App) {
    let (crowded, mut heard) = mpsc::unbounded();
    renderer::on_crowded_glyphs(move || {
        crowded.unbounded_send(()).ok();
    });
    cx.spawn(async move |cx| {
        while heard.next().await.is_some() {
            cx.update(|cx| {
                cx.refresh_windows();
                renderer::renew_glyphs();
            });
        }
    })
    .detach();
}
