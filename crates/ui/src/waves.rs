use gpui::prelude::*;
use gpui::{App, Bounds, Global, Hsla, Pixels, Rgba, ShaderInstance, Window, canvas, px};

use crate::glass::{PANEL_SATURATION, blurring};
use crate::shader::Effect;
use crate::theme::ActiveTheme as _;

/// How much of its colour a pool lays over what is under it at its core.
const PEAK: f32 = 0.72;
/// How many units of the field fit in the geometric mean of the surface's sides, close enough that
/// the waves read as one woven sheet. The field takes the window's shape instead of being cropped.
const DENSITY: f32 = 3.0;
/// How wide the edge of a pool runs against the shader's own, a light blur over the transitions.
const SOFTNESS: f32 = 2.2;
/// How much darker the corners are than the middle, a light vignette that frames the field.
const VIGNETTE: f32 = 0.6;
/// The sRGB luma above which the field is pressed back, so text over a vivid cover stays readable.
const CEILING: f32 = 0.18;

static WAVES: Effect = Effect::new("sonora-waves", include_str!("../shaders/waves.wgsl"));

/// Five soft pools of colour morphing over a stage, with no shape that holds and nothing sharper
/// than a heavy blur, for a field that fills a whole surface. Each pool is laid over the ones
/// before it, so the last colour reads on top. It fills its positioned parent, is opaque, and
/// dithers itself so the dark gradients do not band.
#[derive(Clone, IntoElement)]
pub struct Waves {
    colors: [Hsla; 5],
    stage: Hsla,
    time: f32,
    radius: Pixels,
    pale: bool,
}

impl Waves {
    pub fn new(colors: [Hsla; 5]) -> Self {
        Self {
            colors,
            stage: Hsla::black(),
            time: 0.,
            radius: Pixels::ZERO,
            pale: false,
        }
    }

    pub fn pale(mut self, pale: bool) -> Self {
        self.pale = pale;
        self
    }

    /// The colour the pools lie on, black unless set.
    pub fn stage(mut self, stage: Hsla) -> Self {
        self.stage = stage;
        self
    }

    /// How many seconds the field has drifted. A fixed time paints a still frame, so an
    /// animated owner advances it and requests the next frame itself.
    pub fn time(mut self, time: f32) -> Self {
        self.time = time;
        self
    }

    pub fn corner_radius(mut self, radius: Pixels) -> Self {
        self.radius = radius;
        self
    }

    pub fn panes(self, shrink: f32) -> impl IntoElement {
        canvas(
            |_, _, _| {},
            move |whole, _, window, cx| {
                for pane in Panes::shown(cx) {
                    let offset = pane.bounds.origin.map(|along| along / shrink);
                    let bounds = Bounds {
                        origin: whole.origin + offset,
                        size: pane.bounds.size.map(|side| side / shrink),
                    };
                    let place = [offset.x, offset.y, whole.size.width, whole.size.height]
                        .map(|side| side / px(1.));
                    WAVES.paint_rounded(
                        bounds,
                        pane.radius / shrink,
                        self.instance(place, PANEL_SATURATION),
                        window,
                    );
                }
            },
        )
        .absolute()
        .inset_0()
    }

    fn instance(&self, place: [f32; 4], vivid: f32) -> ShaderInstance {
        let [first, second, third, fourth, fifth] = self.colors;
        let channels = |color: Hsla, last: f32| {
            let Rgba { r, g, b, .. } = color.into();
            [r, g, b, last]
        };
        let (vignette, ceiling) = match self.pale {
            true => (0., 0.),
            false => (VIGNETTE, CEILING),
        };
        ShaderInstance::at(self.time)
            .params(0, &place)
            .params(4, &channels(fifth, PEAK))
            .params(8, &channels(self.stage, vivid))
            .params(12, &[DENSITY, SOFTNESS, vignette, ceiling])
            .color(0, first)
            .color(1, second)
            .color(2, third)
            .color(3, fourth)
    }
}

impl RenderOnce for Waves {
    fn render(self, _: &mut Window, _: &mut App) -> impl IntoElement {
        WAVES.fill(self.instance([0.; 4], 1.), self.radius)
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
struct Pane {
    bounds: Bounds<Pixels>,
    radius: Pixels,
}

#[derive(Default)]
pub struct Panes(Vec<Pane>);

impl Global for Panes {}

impl Panes {
    pub fn clear(cx: &mut App) {
        if cx
            .try_global::<Self>()
            .is_some_and(|panes| !panes.0.is_empty())
        {
            cx.global_mut::<Self>().0.clear();
        }
    }

    pub fn track(radius: Pixels) -> impl IntoElement {
        canvas(
            move |bounds, _, cx| {
                if cx.theme().field && blurring(cx) {
                    cx.default_global::<Self>().0.push(Pane { bounds, radius });
                }
            },
            |_, _, _, _| {},
        )
        .absolute()
        .inset_0()
    }

    fn shown(cx: &App) -> Vec<Pane> {
        cx.try_global::<Self>()
            .map(|panes| panes.0.clone())
            .unwrap_or_default()
    }
}

#[cfg(test)]
mod tests {
    use gpui::{Context, Entity, TestAppContext, div};

    use super::*;
    use crate::Theme;

    struct Shell {
        side: Pixels,
    }

    impl Render for Shell {
        fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
            Panes::clear(cx);
            div().relative().size(self.side).child(Panes::track(px(8.)))
        }
    }

    fn sides(field: bool, blur: bool, cx: &mut TestAppContext) -> (Vec<Pixels>, Vec<Pixels>) {
        cx.update(|cx| {
            let mut theme = Theme::dark();
            theme.field = field;
            theme.blur = blur;
            cx.set_global(theme);
        });
        let (shell, cx): (Entity<Shell>, _) = cx.add_window_view(|_, _| Shell { side: px(40.) });
        let shown = |cx: &App| -> Vec<Pixels> {
            Panes::shown(cx)
                .iter()
                .map(|pane| pane.bounds.size.width)
                .collect()
        };
        cx.run_until_parked();
        let first = cx.update(|_, cx| shown(cx));
        shell.update(cx, |shell, cx| {
            shell.side = px(60.);
            cx.notify();
        });
        cx.run_until_parked();
        (first, cx.update(|_, cx| shown(cx)))
    }

    #[gpui::test]
    fn a_pane_is_followed_where_it_moved_and_only_over_a_frosted_field(cx: &mut TestAppContext) {
        assert_eq!(sides(true, true, cx), (vec![px(40.)], vec![px(60.)]));
        assert_eq!(sides(true, false, cx), (vec![], vec![]));
        assert_eq!(sides(false, true, cx), (vec![], vec![]));
    }
}
