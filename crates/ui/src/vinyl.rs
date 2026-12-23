use std::f32::consts::{PI, TAU};
use std::sync::Arc;

use gpui::prelude::*;
use gpui::{
    AnyElement, App, Bounds, Div, Hsla, ImageId, PathBuilder, Pixels, Point, RenderImage, Rgba,
    Window, canvas, div, fill, img, point, px, relative, size,
};
use image::{Frame, RgbaImage};

use crate::metrics::snapped;
use crate::theme::ActiveTheme as _;

pub const VINYL_WIDTH: f32 = 1.2;
const LABEL: f32 = 0.4;
const SPINDLE: f32 = 0.035;
const LARGEST: u32 = 1024;
const FINENESS: f32 = 0.35;
const BLANK: u32 = 128;
const GROOVE: f32 = 3.4;
const GAPS: [f32; 3] = [0.56, 0.71, 0.84];
const RUNOUT: f32 = 0.45;
const RIM: f32 = 0.965;
const LIGHT: f32 = -0.7;
const PIVOT: (f32, f32) = (1.09, 0.13);
const PIVOT_SIZE: f32 = 0.055;
const ARM: f32 = 0.67;
const ARM_PLAYING: f32 = 2.055;
const ARM_RESTING: f32 = 1.55;
const COUNTERWEIGHT: f32 = 0.09;
const HEAD: f32 = 0.09;

pub struct Spun {
    pub size: Pixels,
    pub turns: f64,
    pub cover: Option<Arc<RenderImage>>,
    pub arm: f32,
    pub lit: bool,
}

#[derive(Default)]
pub struct Vinyl {
    disc: Option<Pressed>,
    label: Option<Stuck>,
    blank: Option<Blank>,
}

struct Pressed {
    side: u32,
    tint: Hsla,
    image: Arc<RenderImage>,
}

struct Blank {
    paper: Hsla,
    ink: Hsla,
    image: Arc<RenderImage>,
}

#[derive(PartialEq)]
struct Pose {
    cover: ImageId,
    side: u32,
    step: u32,
}

struct Stuck {
    pose: Pose,
    image: Arc<RenderImage>,
}

impl Vinyl {
    pub fn show(&mut self, spun: Spun, window: &mut Window, cx: &mut App) -> Div {
        let theme = *cx.theme();
        let Spun {
            size: across,
            turns,
            cover,
            arm,
            lit,
        } = spun;
        let across = snapped(across, window);
        let label = snapped(across * LABEL, window);
        let spindle = snapped(across * SPINDLE, window);
        let disc = self.pressed(across, theme.primary, window, cx);
        let cover = cover.unwrap_or_else(|| self.blank(theme.primary, theme.primary_foreground));
        let sticker = self.stuck(&cover, label, turns, window, cx);
        let middle = |inner: Pixels| (across - inner) / 2.;

        div()
            .relative()
            .flex_none()
            .w(across * VINYL_WIDTH)
            .h(across)
            .child(
                div()
                    .absolute()
                    .top_0()
                    .left_0()
                    .size(across)
                    .rounded_full()
                    .child(img(disc).size(across).rounded(across / 2.)),
            )
            .child(
                div()
                    .absolute()
                    .top(middle(label))
                    .left(middle(label))
                    .size(label)
                    .child(img(sticker).size(label).rounded(label / 2.)),
            )
            .child(
                div()
                    .absolute()
                    .top(middle(spindle))
                    .left(middle(spindle))
                    .size(spindle)
                    .rounded_full()
                    .bg(theme.background.opacity(1.))
                    .border_1()
                    .border_color(theme.foreground.opacity(0.5)),
            )
            .child(
                div()
                    .absolute()
                    .top_0()
                    .left_0()
                    .size(across)
                    .rounded_full()
                    .border_1()
                    .border_color(match lit {
                        true => theme.primary,
                        false => theme.foreground.opacity(0.16),
                    }),
            )
            .child(tonearm(
                arm,
                theme.muted_foreground.blend(theme.foreground.opacity(0.35)),
                theme.border,
            ))
    }

    pub fn release(&mut self, cx: &mut App) {
        let disc = self.disc.take().map(|disc| disc.image);
        let label = self.label.take().map(|label| label.image);
        for image in disc.into_iter().chain(label) {
            cx.drop_image(image, None);
        }
    }

    fn pressed(
        &mut self,
        across: Pixels,
        tint: Hsla,
        window: &mut Window,
        cx: &mut App,
    ) -> Arc<RenderImage> {
        let side = physical(across, window);
        if let Some(disc) = &self.disc
            && disc.side == side
            && disc.tint == tint
        {
            return disc.image.clone();
        }
        let image = framed(side, press(side, tint));
        let old = self.disc.replace(Pressed {
            side,
            tint,
            image: image.clone(),
        });
        if let Some(old) = old {
            cx.drop_image(old.image, Some(window));
        }
        image
    }

    fn blank(&mut self, paper: Hsla, ink: Hsla) -> Arc<RenderImage> {
        if let Some(blank) = &self.blank
            && blank.paper == paper
            && blank.ink == ink
        {
            return blank.image.clone();
        }
        let image = framed(BLANK, plain(paper, ink));
        self.blank = Some(Blank {
            paper,
            ink,
            image: image.clone(),
        });
        image
    }

    fn stuck(
        &mut self,
        cover: &Arc<RenderImage>,
        across: Pixels,
        turns: f64,
        window: &mut Window,
        cx: &mut App,
    ) -> Arc<RenderImage> {
        let side = physical(across, window);
        let steps = (side as f32 * PI / FINENESS).ceil() as u32;
        let step = (turns.rem_euclid(1.) * f64::from(steps)).round() as u32 % steps;
        let pose = Pose {
            cover: cover.id,
            side,
            step,
        };
        if let Some(label) = &self.label
            && label.pose == pose
        {
            return label.image.clone();
        }
        let angle = step as f32 / steps as f32 * TAU;
        let image = framed(side, turned(cover, side, angle));
        let old = self.label.replace(Stuck {
            pose,
            image: image.clone(),
        });
        if let Some(old) = old {
            cx.drop_image(old.image, Some(window));
        }
        image
    }
}

fn physical(length: Pixels, window: &Window) -> u32 {
    ((length / px(1.)) * window.scale_factor())
        .round()
        .clamp(1., LARGEST as f32) as u32
}

fn framed(side: u32, pixels: Vec<u8>) -> Arc<RenderImage> {
    let buffer = RgbaImage::from_raw(side, side, pixels).unwrap_or_else(|| RgbaImage::new(1, 1));
    Arc::new(RenderImage::new(vec![Frame::new(buffer)]))
}

fn press(side: u32, tint: Hsla) -> Vec<u8> {
    let tint = Rgba::from(tint);
    let half = side as f32 / 2.;
    let mut pixels = vec![0; side as usize * side as usize * 4];
    for (at, pixel) in pixels.as_chunks_mut::<4>().0.iter_mut().enumerate() {
        let x = (at as u32 % side) as f32 + 0.5 - half;
        let y = (at as u32 / side) as f32 + 0.5 - half;
        let reach = x.hypot(y);
        if reach > half + 1.5 {
            continue;
        }
        let far = reach / half;
        let grooved = far > RUNOUT && far < RIM;
        let gap = GAPS
            .iter()
            .map(|gap| (1. - (far - gap).abs() * half / 1.6).max(0.))
            .fold(0., f32::max);
        let groove = match grooved {
            true => (reach / GROOVE * TAU).sin() * (1. - gap),
            false => 0.,
        };
        let turn = y.atan2(x) - LIGHT;
        let beam = turn.cos().abs().powi(18) + (turn - 1.1).cos().abs().powi(60) * 0.35;
        let edge = (1. - ((far - 0.985) / 0.012).abs()).max(0.);
        let light = beam * (0.17 + 0.035 * groove) * (0.55 + 0.45 * far)
            + groove * 0.012
            + gap * 0.03
            + edge * 0.1;
        let shade = |tint: f32| {
            let ground = 0.045 + tint * 0.03;
            ((ground + (1. - ground) * light).clamp(0., 1.) * 255.).round() as u8
        };
        *pixel = [shade(tint.b), shade(tint.g), shade(tint.r), 255];
    }
    pixels
}

fn plain(paper: Hsla, ink: Hsla) -> Vec<u8> {
    let (paper, ink) = (Rgba::from(paper), Rgba::from(ink));
    let half = BLANK as f32 / 2.;
    let mut pixels = vec![0; BLANK as usize * BLANK as usize * 4];
    for (at, pixel) in pixels.as_chunks_mut::<4>().0.iter_mut().enumerate() {
        let x = ((at as u32 % BLANK) as f32 + 0.5 - half) / half;
        let y = ((at as u32 / BLANK) as f32 + 0.5 - half) / half;
        let ring = (1. - (x.hypot(y) - 0.86).abs() * half / 1.6).max(0.);
        let title = (y + 0.5).abs() < 0.05 && x.abs() < 0.42;
        let name = (y + 0.33).abs() < 0.03 && x.abs() < 0.26;
        let side = (y - 0.48).abs() < 0.03 && x.abs() < 0.16;
        let share = match (title, name || side) {
            (true, _) => 0.75,
            (_, true) => 0.45,
            _ => ring * 0.45,
        };
        let shade = |paper: f32, ink: f32| ((paper + (ink - paper) * share) * 255.).round() as u8;
        *pixel = [
            shade(paper.b, ink.b),
            shade(paper.g, ink.g),
            shade(paper.r, ink.r),
            255,
        ];
    }
    pixels
}

fn turned(cover: &RenderImage, side: u32, angle: f32) -> Vec<u8> {
    let mut pixels = vec![0; side as usize * side as usize * 4];
    let across = cover.size(0);
    let (wide, tall) = (
        across.width.0.max(0) as usize,
        across.height.0.max(0) as usize,
    );
    let Some(source) = cover
        .as_bytes(0)
        .map(|bytes| bytes.as_chunks::<4>().0)
        .filter(|source| wide > 0 && tall > 0 && source.len() >= wide * tall)
    else {
        return pixels;
    };
    let half = side as f32 / 2.;
    let scale = wide.min(tall) as f32 / side as f32;
    let (sin, cos) = angle.sin_cos();
    let (sin, cos) = (sin * scale, cos * scale);
    let (middle_x, middle_y) = (wide as f32 / 2. - 0.5, tall as f32 / 2. - 0.5);
    let (last_x, last_y) = (wide - 1, tall - 1);
    let furthest = (half + 1.5) * (half + 1.5);
    for (row, line) in pixels.chunks_exact_mut(side as usize * 4).enumerate() {
        let y = row as f32 + 0.5 - half;
        for (column, pixel) in line.as_chunks_mut::<4>().0.iter_mut().enumerate() {
            let x = column as f32 + 0.5 - half;
            if x * x + y * y > furthest {
                continue;
            }
            let from_x = (middle_x + x * cos + y * sin).clamp(0., last_x as f32);
            let from_y = (middle_y + y * cos - x * sin).clamp(0., last_y as f32);
            let (left, top) = (from_x as usize, from_y as usize);
            let (right, below) = ((left + 1).min(last_x), (top + 1).min(last_y));
            let across = ((from_x - left as f32) * 256.) as u32;
            let down = ((from_y - top as f32) * 256.) as u32;
            let shared = (across * down) >> 8;
            let corners = [
                (source[top * wide + left], 256 + shared - across - down),
                (source[top * wide + right], across - shared),
                (source[below * wide + left], down - shared),
                (source[below * wide + right], shared),
            ];
            let (mut outer, mut inner) = (0, 0);
            for (corner, share) in corners {
                let corner = u32::from_le_bytes(corner);
                outer += (corner & 0x00ff_00ff) * share;
                inner += (corner >> 8 & 0xff) * share;
            }
            let mixed = ((outer >> 8) & 0x00ff_00ff) | (inner & 0xff00);
            *pixel = mixed.to_le_bytes();
            pixel[3] = 255;
        }
    }
    pixels
}

fn tonearm(arm: f32, metal: Hsla, base: Hsla) -> AnyElement {
    let lean = ARM_RESTING + (ARM_PLAYING - ARM_RESTING) * arm.clamp(0., 1.);
    canvas(
        |_, _, _| {},
        move |bounds, _, window, _| {
            let side = bounds.size.height;
            let pivot = bounds.origin + point(side * PIVOT.0, side * PIVOT.1);
            let along = |far: f32, lean: f32| -> Point<Pixels> {
                pivot + point(side * (far * lean.cos()), side * (far * lean.sin()))
            };
            let line = |from: Point<Pixels>, to: Point<Pixels>, width: f32, ink: Hsla| {
                let mut path = PathBuilder::stroke(side * width);
                path.move_to(from);
                path.line_to(to);
                path.build().ok().map(|path| (path, ink))
            };
            let round = |window: &mut Window, radius: f32, ink: Hsla| {
                let radius = side * radius;
                let corner = pivot - point(radius, radius);
                let bounds = Bounds::new(corner, size(radius * 2., radius * 2.));
                window.paint_quad(fill(bounds, ink).corner_radii(radius));
            };
            round(window, PIVOT_SIZE, base);
            let bend = lean + 0.32;
            let elbow = along(ARM - HEAD, lean);
            let tip = elbow + point(side * (HEAD * bend.cos()), side * (HEAD * bend.sin()));
            let parts = [
                line(along(-COUNTERWEIGHT, lean), along(-0.03, lean), 0.04, metal),
                line(pivot, elbow, 0.014, metal),
                line(elbow, tip, 0.034, metal),
            ];
            for (path, ink) in parts.into_iter().flatten() {
                window.paint_path(path, ink);
            }
            round(window, PIVOT_SIZE * 0.5, metal);
        },
    )
    .absolute()
    .top_0()
    .left_0()
    .w(relative(1.))
    .h(relative(1.))
    .into_any_element()
}

#[cfg(test)]
mod tests {
    use std::cell::RefCell;
    use std::f32::consts::FRAC_PI_2;
    use std::rc::Rc;

    use gpui::{Context, Render, TestAppContext};

    use super::*;

    fn quarters() -> RenderImage {
        let pixels = (0..64u32 * 64)
            .flat_map(|at| match (at % 64 < 32, at / 64 < 32) {
                (true, true) => [255, 0, 0, 255],
                (false, true) => [0, 255, 0, 255],
                (false, false) => [0, 0, 255, 255],
                (true, false) => [90, 90, 90, 255],
            })
            .collect();
        RenderImage::new(vec![Frame::new(
            RgbaImage::from_raw(64, 64, pixels).unwrap(),
        )])
    }

    fn at(pixels: &[u8], side: u32, x: f32, y: f32) -> [u8; 4] {
        let (x, y) = ((x * side as f32) as usize, (y * side as f32) as usize);
        pixels.as_chunks::<4>().0[y * side as usize + x]
    }

    #[test]
    fn a_label_turns_clockwise_about_its_middle() {
        let cover = quarters();
        for side in [48, 80, 200] {
            let still = turned(&cover, side, 0.);
            assert_eq!(at(&still, side, 0.3, 0.3), [255, 0, 0, 255]);
            assert_eq!(at(&still, side, 0.7, 0.3), [0, 255, 0, 255]);
            assert_eq!(at(&still, side, 0.01, 0.01), [0; 4]);
            let quarter = turned(&cover, side, FRAC_PI_2);
            assert_eq!(at(&quarter, side, 0.7, 0.3), [255, 0, 0, 255]);
            assert_eq!(at(&quarter, side, 0.7, 0.7), [0, 255, 0, 255]);
            assert_eq!(at(&quarter, side, 0.3, 0.7), [0, 0, 255, 255]);
        }
    }

    struct Page {
        vinyl: Vinyl,
        turns: f64,
        shown: Rc<RefCell<Vec<Arc<RenderImage>>>>,
    }

    impl Render for Page {
        fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
            let spun = Spun {
                size: px(200.),
                turns: self.turns,
                cover: None,
                arm: 1.,
                lit: false,
            };
            let shown = self.vinyl.show(spun, window, cx);
            let label = self.vinyl.label.as_ref().unwrap().image.clone();
            self.shown.borrow_mut().push(label);
            shown
        }
    }

    #[gpui::test]
    fn a_turning_label_keeps_one_texture(cx: &mut TestAppContext) {
        cx.update(|cx| cx.set_global(crate::Theme::dark()));
        let shown = Rc::new(RefCell::new(Vec::new()));
        let seen = shown.clone();
        let (page, cx) = cx.add_window_view(move |_, _| Page {
            vinyl: Vinyl::default(),
            turns: 0.,
            shown: seen,
        });
        for step in 0..60 {
            page.update(cx, |page, cx| {
                page.turns = f64::from(step) * 0.0093;
                cx.notify();
            });
            cx.run_until_parked();
        }
        let labels = shown.borrow().clone();
        assert!(labels.len() >= 60);
        let last = labels.last().unwrap().clone();
        let kept = cx.update(|window, _| {
            assert!(window.has_image_atlas_entry(&last));
            labels
                .iter()
                .filter(|label| label.id != last.id && window.has_image_atlas_entry(label))
                .count()
        });
        assert!(kept <= 1, "{kept} old labels stay in the atlas");

        page.update(cx, |_, cx| cx.notify());
        cx.run_until_parked();
        let again = shown.borrow().last().unwrap().id;
        assert!(again == last.id, "a still label was drawn again");

        page.update(cx, |page, cx| page.vinyl.release(cx));
        assert!(page.read_with(cx, |page, _| page.vinyl.label.is_none()));
    }
}
