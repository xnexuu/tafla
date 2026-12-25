//! Draws the same scenes with a renderer that redraws only what changed and with one that draws
//! every frame whole, and holds their frames against each other byte for byte.

use super::*;
use gpui::{
    AtlasKey, AtlasTile, ImageId, RenderImageParams, RenderSvgParams, Shader, ShaderSource,
    TransformationMatrix,
};
use std::borrow::Cow;

use crate::glyphs::{RETIRED_FOR, renew_glyphs};

type Area = Bounds<ScaledPixels>;

const WIDTH: f32 = 480.;
const HEIGHT: f32 = 360.;

fn rect(x: f32, y: f32, width: f32, height: f32) -> Area {
    Bounds::new(
        point(ScaledPixels(x), ScaledPixels(y)),
        size(ScaledPixels(width), ScaledPixels(height)),
    )
}

fn window() -> Area {
    rect(0., 0., WIDTH, HEIGHT)
}

fn device(width: f32, height: f32) -> Size<DevicePixels> {
    size(DevicePixels(width as i32), DevicePixels(height as i32))
}

fn quad(bounds: Area, color: Hsla) -> Quad {
    Quad {
        bounds,
        content_mask: ContentMask { bounds: window() },
        background: color.into(),
        ..Quad::default()
    }
}

fn backdrop(bounds: Area, blur: f32) -> Backdrop {
    Backdrop {
        blur,
        opacity: 1.,
        bounds,
        content_mask: ContentMask { bounds: window() },
        ..Backdrop::default()
    }
}

fn blurred(blur: f32) -> Filter {
    Filter {
        blur,
        ..Filter::default()
    }
}

fn layer(scene: &mut Scene, bounds: Area, filter: Filter, paint: impl FnOnce(&mut Scene)) {
    scene.push_filter(bounds, bounds.center(), window(), filter);
    paint(scene);
    scene.pop_filter();
}

fn finished(paint: impl FnOnce(&mut Scene)) -> Scene {
    let mut scene = Scene::default();
    scene.insert_primitive(quad(window(), rgb(0x203040).into()));
    paint(&mut scene);
    scene.finish();
    scene
}

/// The renderer under test and the one it is held against.
struct Pair<'a> {
    partial: &'a mut D3D11Renderer,
    whole: &'a mut D3D11Renderer,
    parts: usize,
}

impl Pair<'_> {
    fn run(f: impl FnOnce(&mut Pair) -> Result<()>) -> Result<()> {
        with_test_renderer(|partial| {
            with_test_renderer(|whole| {
                partial.refresh_after = Duration::MAX;
                whole.partial_redraw = false;
                let mut pair = Pair {
                    partial,
                    whole,
                    parts: 0,
                };
                pair.resize(device(WIDTH, HEIGHT));
                f(&mut pair)
            })
        })
    }

    fn resize(&mut self, size: Size<DevicePixels>) {
        self.partial.resize(size);
        self.whole.resize(size);
    }

    /// Draws `scene` with both and compares the frames, `present`ing each first if asked.
    fn check(&mut self, scene: &Scene, present: bool) -> Result<()> {
        self.check_on(scene, present, WindowBackgroundAppearance::Opaque)
    }

    fn check_on(
        &mut self,
        scene: &Scene,
        present: bool,
        appearance: WindowBackgroundAppearance,
    ) -> Result<()> {
        let refreshed = self.partial.refreshed;
        if present {
            self.partial.draw(scene, appearance)?;
            self.parts += usize::from(self.partial.refreshed == refreshed);
        }
        let drawn = self.partial.render_to_image(scene, appearance)?;
        if !present {
            self.parts += usize::from(self.partial.refreshed == refreshed);
        }
        let expected = self.whole.render_to_image(scene, appearance)?;
        if drawn.as_raw() == expected.as_raw() {
            return Ok(());
        }
        let mut wrong: Option<[u32; 4]> = None;
        let mut count = 0;
        for (x, y, pixel) in drawn.enumerate_pixels() {
            if pixel != expected.get_pixel(x, y) {
                count += 1;
                let [left, top, right, bottom] = wrong.unwrap_or([x, y, x, y]);
                wrong = Some([left.min(x), top.min(y), right.max(x), bottom.max(y)]);
            }
        }
        anyhow::ensure!(
            wrong.is_none(),
            "{count} pixels differ from a whole redraw, within {wrong:?}"
        );
        Ok(())
    }

    fn insert(
        &self,
        key: AtlasKey,
        size: Size<DevicePixels>,
        fill: impl Fn(usize) -> u8,
    ) -> AtlasTile {
        let bytes_per_pixel = match key.texture_kind() {
            AtlasTextureKind::Monochrome => 1,
            _ => 4,
        };
        let count = (size.width.0 * size.height.0) as usize * bytes_per_pixel;
        let bytes: Vec<u8> = (0..count).map(fill).collect();
        let [tile, twin] = [&self.partial, &self.whole].map(|renderer| {
            renderer
                .sprite_atlas()
                .get_or_insert_with(key.clone(), &mut || {
                    Ok(Some((size, Cow::Borrowed(bytes.as_slice()))))
                })
                .expect("the tile fits")
                .expect("the tile is built")
        });
        assert_eq!(tile, twin);
        tile
    }

    fn remove(&self, key: &AtlasKey) {
        self.partial.sprite_atlas().remove(key);
        self.whole.sprite_atlas().remove(key);
    }
}

fn image_key(id: usize) -> AtlasKey {
    AtlasKey::Image(RenderImageParams {
        image_id: ImageId(id),
        frame_index: 0,
    })
}

fn glyph_key(id: usize) -> AtlasKey {
    AtlasKey::Glyph(gpui::RenderGlyphParams {
        font_id: gpui::FontId(id),
        glyph_id: gpui::GlyphId(id as u32),
        font_size: px(12.),
        subpixel_variant: Point::default(),
        scale_factor: 1.,
        is_emoji: false,
        subpixel_rendering: true,
        dilation: 0,
        hinted: false,
    })
}

fn icon_key(id: usize) -> AtlasKey {
    AtlasKey::Svg(RenderSvgParams {
        path: format!("icon {id}").into(),
        size: device(24., 24.),
    })
}

fn image(bounds: Area, tile: AtlasTile) -> PolychromeSprite {
    PolychromeSprite {
        order: 0,
        pad: 0,
        tile,
        grayscale: false.into(),
        opacity: 1.,
        bounds,
        content_mask: ContentMask { bounds: window() },
        corner_radii: Corners::default(),
    }
}

#[::core::prelude::v1::test]
fn a_change_draws_only_a_part() -> Result<()> {
    Pair::run(|pair| {
        for step in 0..8 {
            let scene = finished(|scene| {
                let at = rect(20. + step as f32, 20., 12., 12.);
                scene.insert_primitive(quad(at, red()));
            });
            pair.check(&scene, false)?;
        }
        // The first frame has nothing before it and the second has no whole frame to go into.
        assert_eq!(pair.parts, 6);
        Ok(())
    })
}

#[::core::prelude::v1::test]
fn a_frame_that_was_not_presented_leaves_no_buffer_behind() -> Result<()> {
    Pair::run(|pair| {
        for step in 0..24 {
            let scene = finished(|scene| {
                let at = rect(step as f32 * 12., step as f32 * 9., 10., 10.);
                scene.insert_primitive(quad(at, red()));
            });
            if step % 3 != 0 {
                pair.partial
                    .draw(&scene, WindowBackgroundAppearance::Opaque)?;
            }
            pair.check(&scene, false)?;
        }
        Ok(())
    })
}

#[::core::prelude::v1::test]
fn a_frame_given_up_on_is_drawn_whole_next() -> Result<()> {
    Pair::run(|pair| {
        let scene =
            |x: f32| finished(|scene| scene.insert_primitive(quad(rect(x, 20., 12., 12.), red())));
        for _ in 0..3 {
            pair.check(&scene(20.), false)?;
        }
        let view = pair
            .partial
            .resources
            .as_mut()
            .unwrap()
            .render_target_view
            .take();
        assert!(
            pair.partial
                .render_to_image(&scene(200.), WindowBackgroundAppearance::Opaque)
                .is_err()
        );
        pair.partial.resources.as_mut().unwrap().render_target_view = view;
        pair.check(&scene(200.), false)
    })
}

#[::core::prelude::v1::test]
fn a_primitive_that_moves_into_a_moved_layer_shows_where_the_layer_lands() -> Result<()> {
    Pair::run(|pair| {
        let moved = Filter {
            translate: point(ScaledPixels(150.), ScaledPixels(120.)),
            ..Filter::default()
        };
        for step in 0..6 {
            let inside = step % 2 == 1;
            let scene = finished(|scene| {
                if !inside {
                    scene.insert_primitive(quad(rect(10., 10., 20., 20.), red()));
                }
                layer(scene, rect(0., 0., 100., 80.), moved, |scene| {
                    scene.insert_primitive(quad(rect(40., 40., 8., 8.), blue()));
                    if inside {
                        scene.insert_primitive(quad(rect(10., 10., 20., 20.), red()));
                    }
                });
            });
            pair.check(&scene, false)?;
        }
        Ok(())
    })
}

/// Sampling a scaled layer blends in the texels around the part that shows, so those have to be
/// drawn as well when only a part of the layer is.
#[::core::prelude::v1::test]
fn a_change_over_a_scaled_layer_leaves_the_layer_under_it_as_it_was() -> Result<()> {
    Pair::run(|pair| {
        for scale in [4., 1.7, 0.6] {
            pair.parts = 0;
            for step in 0..12 {
                let scene = finished(|scene| {
                    let filter = Filter {
                        scale,
                        ..Filter::default()
                    };
                    scene.push_filter(window(), Point::default(), window(), filter);
                    for at in 0..60 {
                        let color = if at % 2 == 0 { red() } else { white() };
                        let at = at as f32 * 3.;
                        scene.insert_primitive(quad(rect(at, at, 3., 3.), color));
                        scene.insert_primitive(quad(rect(at + 3., at, 90., 2.), color));
                    }
                    scene.pop_filter();
                    let at = rect(60. + step as f32, 61. + step as f32 * 2., 9., 7.);
                    scene.insert_primitive(quad(at, blue()));
                });
                pair.check(&scene, false)?;
            }
            assert!(pair.parts >= 10);
        }
        Ok(())
    })
}

#[::core::prelude::v1::test]
fn a_change_between_two_blurred_neighbours_parts_them() -> Result<()> {
    Pair::run(|pair| {
        for step in 0..8 {
            let scene = finished(|scene| {
                layer(scene, rect(20., 20., 60., 60.), blurred(3.), |scene| {
                    scene.insert_primitive(quad(rect(40., 30., 40., 40.), red()));
                });
                if step % 2 == 1 {
                    scene.insert_primitive(quad(rect(78., 20., 3., 3.), green()));
                }
                layer(scene, rect(80., 20., 60., 60.), blurred(3.), |scene| {
                    scene.insert_primitive(quad(rect(80., 30., 40., 40.), blue()));
                });
            });
            pair.check(&scene, false)?;
        }
        Ok(())
    })
}

/// Two layers that share a blur cover everything between them, corners neither of them lies in
/// included, so what one of them spreads shows there.
#[::core::prelude::v1::test]
fn a_change_in_a_blurred_layer_shows_beside_it_when_it_shares_the_blur() -> Result<()> {
    Pair::run(|pair| {
        for step in 0..8 {
            let scene = finished(|scene| {
                layer(scene, rect(20., 20., 60., 60.), blurred(6.), |scene| {
                    let color = if step % 2 == 0 { red() } else { white() };
                    scene.insert_primitive(quad(rect(60., 20., 20., 20.), color));
                });
                layer(scene, rect(200., 200., 60., 60.), blurred(6.), |scene| {
                    scene.insert_primitive(quad(rect(210., 210., 30., 40.), blue()));
                });
            });
            pair.check(&scene, false)?;
        }
        assert_eq!(pair.parts, 6);
        Ok(())
    })
}

#[::core::prelude::v1::test]
fn a_shadow_in_the_paint_layer_of_a_backdrop_is_blurred_by_it() -> Result<()> {
    Pair::run(|pair| {
        for step in 0..8 {
            let scene = finished(|scene| {
                scene.push_layer();
                let element = rect(40., 40., 20., 20.);
                scene.insert_primitive(Shadow {
                    order: 0,
                    blur_radius: ScaledPixels(1.),
                    bounds: element.dilate(ScaledPixels(3.)),
                    corner_radii: Corners::default(),
                    content_mask: ContentMask { bounds: window() },
                    color: if step % 2 == 0 { red() } else { white() },
                    shape_bounds: element,
                    shape_corner_radii: Corners::default(),
                    inset: false.into(),
                    element_corner_smoothing: 0.,
                    element_bounds: rect(0., 0., 1., 1.),
                    element_corner_radii: Corners::default(),
                });
                scene.insert_primitive(backdrop(rect(66., 30., 60., 60.), 8.));
                scene.pop_layer();
            });
            pair.check(&scene, false)?;
        }
        assert_eq!(pair.parts, 6);
        Ok(())
    })
}

/// A glyph has no border of its own in the atlas, so one drawn off the pixel grid blends in the
/// texels of the glyph next to it.
#[::core::prelude::v1::test]
fn a_glyph_off_the_pixel_grid_shows_what_is_uploaded_beside_it() -> Result<()> {
    Pair::run(|pair| {
        let side = device(64., 64.);
        let drawn = pair.insert(glyph_key(0), side, |_| 200);
        let scene = finished(|scene| {
            scene.insert_primitive(SubpixelSprite {
                order: 0,
                pad: 0,
                tile: drawn,
                bounds: rect(30.6, 30.6, 64., 64.),
                content_mask: ContentMask { bounds: window() },
                color: white(),
                transformation: TransformationMatrix::unit(),
            });
        });
        for round in 0..6 {
            let key = glyph_key(1 + round);
            let beside = pair.insert(key.clone(), side, |_| (round * 50) as u8);
            assert_eq!(beside.bounds.left(), drawn.bounds.right());
            pair.check(&scene, false)?;
            pair.remove(&key);
        }
        assert_eq!(pair.parts, 4);
        Ok(())
    })
}

#[::core::prelude::v1::test]
fn an_image_that_takes_the_place_of_another_is_drawn() -> Result<()> {
    Pair::run(|pair| {
        let side = device(64., 64.);
        pair.insert(image_key(1000), side, |_| 90);
        let kept = pair.insert(image_key(0), side, |_| 255);
        let scene = finished(|scene| {
            scene.insert_primitive(image(rect(30., 30., 64., 64.), kept));
        });
        for _ in 0..3 {
            pair.check(&scene, false)?;
        }
        for round in 0..6 {
            pair.remove(&image_key(round));
            pair.check(&scene, false)?;
            pair.insert(image_key(round + 1), side, |at| (at * (round + 3)) as u8);
            pair.check(&scene, false)?;
        }
        Ok(())
    })
}

#[::core::prelude::v1::test]
fn a_large_image_that_takes_the_id_of_another_is_drawn() -> Result<()> {
    Pair::run(|pair| {
        let side = device(600., 40.);
        for round in 0..8 {
            let tile = pair.insert(image_key(round), side, |at| (at / 40 * (round + 1)) as u8);
            let scene = finished(|scene| {
                scene.insert_primitive(image(rect(10., 10., 150., 10.), tile));
            });
            pair.check(&scene, false)?;
            pair.remove(&image_key(round));
        }
        // The first draws nothing before it, the second has no whole frame to go into.
        assert_eq!(pair.parts, 6);
        Ok(())
    })
}

/// A turning label uploads its next pose each frame and drops the last one, which should cost
/// the label and not the window.
#[::core::prelude::v1::test]
fn an_image_uploaded_anew_each_frame_draws_only_a_part() -> Result<()> {
    Pair::run(|pair| {
        let still = pair.insert(image_key(1000), device(64., 64.), |at| at as u8);
        for round in 0..10 {
            let side = device(80., 80.);
            let tile = pair.insert(image_key(round), side, |at| (at * (round + 2)) as u8);
            if round > 0 {
                pair.remove(&image_key(round - 1));
            }
            let scene = finished(|scene| {
                scene.insert_primitive(image(rect(10., 10., 80., 80.), tile));
                scene.insert_primitive(image(rect(200., 150., 64., 64.), still));
            });
            pair.check(&scene, false)?;
        }
        assert_eq!(pair.parts, 8);
        Ok(())
    })
}

#[::core::prelude::v1::test]
fn a_window_not_painted_to_its_edges_looks_the_same_in_part_and_whole() -> Result<()> {
    Pair::run(|pair| {
        for appearance in [
            WindowBackgroundAppearance::Opaque,
            WindowBackgroundAppearance::Transparent,
            WindowBackgroundAppearance::Blurred,
        ] {
            for step in 0..6 {
                let mut scene = Scene::default();
                let at = rect(20. + step as f32, 20., 12., 12.);
                scene.insert_primitive(quad(at, red().opacity(0.5)));
                scene.finish();
                pair.check_on(&scene, step % 2 == 0, appearance)?;
            }
        }
        Ok(())
    })
}

#[::core::prelude::v1::test]
fn frames_there_is_no_memory_to_keep_are_drawn_whole() -> Result<()> {
    for blurs in [false, true] {
        Pair::run(|pair| {
            let scene = |x: usize| {
                finished(|scene| {
                    scene.insert_primitive(quad(rect(x as f32, 20., 12., 12.), red()));
                    if blurs {
                        scene.insert_primitive(backdrop(rect(0., 0., 80., 60.), 8.));
                    }
                })
            };
            for step in 0..4 {
                pair.check(&scene(step), step % 2 == 0)?;
            }
            assert!(pair.parts > 0);
            let rested = Instant::now() + IDLE_RELEASE * 2;
            pair.partial.release_targets_idle_at(rested);
            let resources = pair.partial.resources.as_mut().unwrap();
            resources.filters.room = usize::from(blurs);
            pair.parts = 0;
            for step in 0..90 {
                pair.check(&scene(step), step % 2 == 0)?;
            }
            assert_eq!(pair.parts, 0);

            let resources = pair.partial.resources.as_mut().unwrap();
            resources.filters.room = 2;
            pair.partial.keep_after = Instant::now();
            for step in 0..6 {
                pair.check(&scene(step), step % 2 == 0)?;
            }
            assert!(pair.parts > 0);
            Ok(())
        })?;
    }
    Ok(())
}

#[::core::prelude::v1::test]
fn a_frame_after_a_lost_device_is_drawn_whole() -> Result<()> {
    Pair::run(|pair| {
        let scene = |x: f32| {
            finished(|scene| {
                scene.insert_primitive(quad(rect(x, 20., 12., 12.), red()));
                scene.insert_primitive(backdrop(rect(0., 0., 80., 60.), 8.));
            })
        };
        for step in 0..12 {
            if step % 4 == 3 {
                pair.partial.handle_device_lost(&DirectXDevices::new()?)?;
                assert!(pair.partial.skip_draws);
                pair.partial
                    .draw(&scene(150.), WindowBackgroundAppearance::Opaque)?;
                pair.partial.mark_drawable();
            }
            pair.check(&scene(step as f32 * 3.), step % 2 == 0)?;
        }
        Ok(())
    })
}

#[::core::prelude::v1::test]
fn a_window_stays_see_through_when_recovery_needs_a_second_try() -> Result<()> {
    with_composed_test_renderer(false, |renderer| {
        let devices = DirectXDevices::new()?;
        let width = std::mem::replace(&mut renderer.width, 0);
        assert!(renderer.handle_device_lost_impl(&devices).is_err());
        assert!(renderer.direct_composition.is_none());
        renderer.width = width;
        renderer.handle_device_lost_impl(&devices)?;
        assert!(renderer.direct_composition.is_some());
        Ok(())
    })
}

#[::core::prelude::v1::test]
fn frames_after_a_window_resizes_or_rests_are_right() -> Result<()> {
    Pair::run(|pair| {
        let scene = |x: f32| {
            finished(|scene| {
                scene.insert_primitive(quad(rect(x, 20., 12., 12.), red()));
                scene.insert_primitive(backdrop(rect(0., 0., 80., 60.), 8.));
            })
        };
        for step in 0..24 {
            match step % 6 {
                2 => pair.resize(device(WIDTH + step as f32 * 7., HEIGHT - step as f32 * 3.)),
                3 => pair.resize(device(1., 1.)),
                4 => pair.resize(device(WIDTH, HEIGHT)),
                5 => {
                    let rested = Instant::now() + IDLE_RELEASE * 2;
                    pair.partial.release_targets_idle_at(rested);
                }
                _ => {}
            }
            pair.check(&scene(step as f32 * 3.), step % 2 == 0)?;
        }
        Ok(())
    })
}

fn presents(renderer: &D3D11Renderer) -> Result<u32> {
    let resources = renderer.resources.as_ref().context("resources missing")?;
    Ok(unsafe { resources.swap_chain.GetLastPresentCount() }?)
}

#[::core::prelude::v1::test]
fn a_frame_already_on_the_screen_is_not_presented_again() -> Result<()> {
    with_composed_test_renderer(false, |renderer| {
        renderer.refresh_after = Duration::MAX;
        renderer.resize(device(WIDTH, HEIGHT));
        let scene =
            |x: f32| finished(|scene| scene.insert_primitive(quad(rect(x, 20., 12., 12.), red())));
        let draw = |renderer: &mut D3D11Renderer, x: f32, appearance| -> Result<u32> {
            let before = presents(renderer)?;
            renderer.draw(&scene(x), appearance)?;
            Ok(presents(renderer)? - before)
        };
        let opaque = WindowBackgroundAppearance::Opaque;
        for x in [20., 21., 22.] {
            assert_eq!(draw(renderer, x, opaque)?, 1);
        }
        for _ in 0..20 {
            assert_eq!(draw(renderer, 22., opaque)?, 0);
        }
        assert_eq!(draw(renderer, 23., opaque)?, 1);
        assert_eq!(draw(renderer, 23., opaque)?, 0);

        renderer.render_to_image(&scene(23.), opaque)?;
        assert_eq!(draw(renderer, 23., opaque)?, 1);
        assert_eq!(draw(renderer, 23., opaque)?, 0);

        let clear = WindowBackgroundAppearance::Transparent;
        assert_eq!(draw(renderer, 23., clear)?, 1);

        renderer.resize(device(WIDTH + 8., HEIGHT));
        let before = presents(renderer)?;
        renderer.draw(&scene(23.), clear)?;
        assert_eq!(presents(renderer)? - before, 1);
        Ok(())
    })
}

#[::core::prelude::v1::test]
fn a_frame_after_ones_that_were_not_presented_is_right() -> Result<()> {
    Pair::run(|pair| {
        for step in 0..40 {
            let scene = finished(|scene| {
                let at = rect((step / 4) as f32 * 12., 20., 10., 10.);
                scene.insert_primitive(quad(at, red()));
            });
            for _ in 0..3 {
                pair.partial
                    .draw(&scene, WindowBackgroundAppearance::Opaque)?;
            }
            pair.check(&scene, step % 2 == 0)?;
        }
        Ok(())
    })
}

#[::core::prelude::v1::test]
fn many_overlapping_blurs_do_not_take_forever() -> Result<()> {
    Pair::run(|pair| {
        for step in 0..4 {
            let scene = finished(|scene| {
                for at in 0..100 {
                    let bounds = rect(at as f32 * 3., 10. + step as f32, 2., 2.);
                    scene.insert_primitive(quad(bounds, red()));
                }
                for at in 0..24 {
                    let bounds = rect(at as f32 * 2., at as f32, 60., 40.);
                    scene.insert_primitive(backdrop(bounds, 2.));
                }
            });
            let started = Instant::now();
            pair.partial
                .render(&scene, WindowBackgroundAppearance::Opaque)?;
            assert!(started.elapsed() < Duration::from_secs(2));
        }
        Ok(())
    })
}

/// A small generator, so a failure names a seed that repeats it.
struct Dice(u64);

impl Dice {
    fn roll(&mut self) -> u64 {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 7;
        self.0 ^= self.0 << 17;
        self.0
    }

    fn below(&mut self, limit: usize) -> usize {
        (self.roll() >> 16) as usize % limit
    }

    fn chance(&mut self, percent: usize) -> bool {
        self.below(100) < percent
    }

    /// Between two numbers, on a whole pixel three times in four.
    fn between(&mut self, low: f32, high: f32) -> f32 {
        let at = low + (high - low) * (self.below(10_000) as f32 / 10_000.);
        match self.chance(75) {
            true => at.round(),
            false => at,
        }
    }

    fn area(&mut self, most: f32) -> Area {
        rect(
            self.between(-10., WIDTH),
            self.between(-10., HEIGHT),
            self.between(1., most),
            self.between(1., most),
        )
    }

    fn color(&mut self) -> Hsla {
        hsla(
            self.between(0., 100.) / 100.,
            0.8,
            self.between(10., 90.) / 100.,
            if self.chance(50) { 1. } else { 0.5 },
        )
    }
}

#[derive(Clone)]
enum Item {
    Quad(Quad),
    Shadow(Shadow),
    Backdrop(Backdrop),
    Underline(Underline),
    Shader(ShaderQuad),
    Path(Vec<(f32, f32)>, Hsla),
    Icon(MonochromeSprite),
    Glyph(SubpixelSprite),
    Image(PolychromeSprite),
    Line(Vec<Item>),
    Layer(Area, Area, Filter, Vec<Item>),
}

struct World {
    dice: Dice,
    shader: ShaderId,
    icons: Vec<AtlasTile>,
    glyphs: Vec<AtlasTile>,
    images: Vec<(usize, AtlasTile)>,
    next_image: usize,
    items: Vec<Item>,
}

impl World {
    fn mask(&mut self) -> ContentMask<ScaledPixels> {
        let bounds = match self.dice.chance(80) {
            true => window(),
            false => self.dice.area(200.),
        };
        ContentMask { bounds }
    }

    fn turn(&mut self, bounds: Area) -> TransformationMatrix {
        if self.dice.chance(50) {
            return TransformationMatrix::unit();
        }
        let center = bounds.center();
        TransformationMatrix::unit()
            .translate(center)
            .rotate(gpui::radians(self.dice.between(0., 628.) / 100.))
            .translate(point(ScaledPixels(-center.x.0), ScaledPixels(-center.y.0)))
    }

    fn filter(&mut self) -> Filter {
        let mut filter = Filter::default();
        match self.dice.below(7) {
            0 | 1 => filter.blur = [2., 3., 9., 20.][self.dice.below(4)],
            2 => filter.scale = [0.5, 0.96, 1.5, 4.][self.dice.below(4)],
            3 => {
                filter.translate = point(
                    ScaledPixels(self.dice.between(-60., 60.)),
                    ScaledPixels(self.dice.between(-60., 60.)),
                )
            }
            4 => filter.opacity = 0.5,
            5 => {
                filter.fade_top = 12.;
                filter.fade_right = 9.;
            }
            _ => {
                filter.blur = 5.;
                filter.opacity = 0.7;
            }
        }
        filter
    }

    fn item(&mut self, depth: usize) -> Item {
        let bounds = self.dice.area(70.);
        let color = self.dice.color();
        let content_mask = self.mask();
        match self.dice.below(if depth < 3 { 13 } else { 11 }) {
            0..=2 => Item::Quad(Quad {
                content_mask,
                border_color: self.dice.color(),
                border_widths: Edges::all(ScaledPixels(self.dice.below(3) as f32)),
                corner_radii: Corners::all(ScaledPixels(self.dice.below(12) as f32)),
                ..quad(bounds, color)
            }),
            3 => {
                let blur = self.dice.between(1., 10.);
                Item::Shadow(Shadow {
                    order: 0,
                    blur_radius: ScaledPixels(blur),
                    bounds: bounds.dilate(ScaledPixels(blur * 3.)),
                    corner_radii: Corners::default(),
                    content_mask,
                    color,
                    shape_bounds: bounds,
                    shape_corner_radii: Corners::default(),
                    inset: false.into(),
                    element_corner_smoothing: 0.,
                    element_bounds: bounds,
                    element_corner_radii: Corners::default(),
                })
            }
            4 => Item::Backdrop(Backdrop {
                content_mask,
                opacity: if self.dice.chance(70) { 1. } else { 0.6 },
                tint: color,
                tint_amount: 0.3,
                saturation: 1.4,
                ..backdrop(bounds, [1., 2., 3., 5., 8., 14., 28.][self.dice.below(7)])
            }),
            5 => Item::Underline(Underline {
                order: 0,
                pad: 0,
                bounds: Bounds::new(bounds.origin, size(bounds.size.width, ScaledPixels(8.))),
                content_mask,
                color,
                thickness: ScaledPixels(2.),
                wavy: self.dice.chance(50).into(),
            }),
            6 => Item::Shader(ShaderQuad {
                order: 0,
                shader: self.shader,
                opacity: 1.,
                time: self.dice.between(0., 9.),
                bounds,
                content_mask,
                corner_radii: Corners::all(ScaledPixels(self.dice.below(12) as f32)),
                scale_factor: 1.,
                pad: [0; 3],
                params: [0.; gpui::SHADER_PARAM_COUNT],
                colors: [[0.2, 0.6, 0.9, 0.8]; gpui::SHADER_COLOR_COUNT],
            }),
            7 if self.dice.chance(30) => {
                let corners = (0..3).map(|_| {
                    let at = self.dice.area(1.).origin;
                    (at.x.0, at.y.0)
                });
                Item::Path(corners.collect(), color)
            }
            7 | 8 => Item::Icon(MonochromeSprite {
                order: 0,
                animation: Default::default(),
                tile: self.icons[self.dice.below(self.icons.len())],
                bounds,
                content_mask,
                color,
                transformation: self.turn(bounds),
            }),
            9 => Item::Glyph(SubpixelSprite {
                order: 0,
                pad: 0,
                tile: self.glyphs[self.dice.below(self.glyphs.len())],
                bounds: Bounds::new(bounds.origin, size(ScaledPixels(24.), ScaledPixels(24.))),
                content_mask,
                color,
                transformation: TransformationMatrix::unit(),
            }),
            10 => Item::Image(PolychromeSprite {
                content_mask,
                ..image(bounds, self.images[self.dice.below(self.images.len())].1)
            }),
            11 => Item::Line(
                (0..3)
                    .map(|_| self.item(3))
                    .filter(|it| !matches!(it, Item::Line(_) | Item::Layer(..)))
                    .collect(),
            ),
            _ => {
                let count = 1 + self.dice.below(4);
                Item::Layer(
                    self.dice.area(140.),
                    self.mask().bounds,
                    self.filter(),
                    (0..count).map(|_| self.item(depth + 1)).collect(),
                )
            }
        }
    }

    /// A list of items somewhere in the scene, at any depth.
    fn list(&mut self) -> &mut Vec<Item> {
        let mut list = &mut self.items;
        while !list.is_empty() && self.dice.chance(60) {
            let at = self.dice.below(list.len());
            if !matches!(list[at], Item::Layer(..)) {
                break;
            }
            let Item::Layer(_, _, _, inner) = &mut list[at] else {
                unreachable!()
            };
            list = inner;
        }
        list
    }

    fn change(&mut self, pair: &Pair) {
        let fresh = self.item(1);
        let color = self.dice.color();
        let nudge = point(
            ScaledPixels(self.dice.between(-6., 6.)),
            ScaledPixels(self.dice.between(-6., 6.)),
        );
        let (what, at) = (self.dice.below(100), self.dice.roll() as usize);
        match what {
            0..=34 => {
                let list = self.list();
                if let Some(count) = std::num::NonZeroUsize::new(list.len()) {
                    match &mut list[at % count] {
                        Item::Quad(it) => it.bounds.origin += nudge,
                        Item::Shadow(it) => it.bounds.origin += nudge,
                        Item::Underline(it) => it.bounds.origin += nudge,
                        Item::Shader(it) => it.time += 0.1,
                        Item::Icon(it) => it.bounds.origin += nudge,
                        Item::Glyph(it) => it.bounds.origin += nudge,
                        Item::Image(it) => it.bounds.origin += nudge,
                        Item::Path(corners, _) => corners[0].0 += nudge.x.0,
                        Item::Backdrop(_) | Item::Line(_) | Item::Layer(..) => {}
                    }
                }
            }
            35..=54 => {
                let list = self.list();
                if let Some(count) = std::num::NonZeroUsize::new(list.len()) {
                    match &mut list[at % count] {
                        Item::Quad(it) => it.background = color.into(),
                        Item::Shadow(it) => it.color = color,
                        Item::Underline(it) => it.color = color,
                        Item::Icon(it) => it.color = color,
                        Item::Glyph(it) => it.color = color,
                        Item::Image(it) => it.opacity = 0.4,
                        Item::Path(_, it) => *it = color,
                        Item::Backdrop(it) if at % 5 == 0 => it.tint = color,
                        _ => {}
                    }
                }
            }
            55..=69 => {
                let list = self.list();
                let place = at % (list.len() + 1);
                if list.len() < 14 {
                    list.insert(place, fresh);
                }
            }
            70..=84 => {
                let list = self.list();
                if let Some(count) = std::num::NonZeroUsize::new(list.len()) {
                    list.remove(at % count);
                }
            }
            85..=89 => {
                let list = self.list();
                if list.len() > 1 {
                    let count = list.len();
                    list.swap(at % count, (at / count) % count);
                }
            }
            90..=93 => {
                let index = self.dice.below(self.images.len());
                let (id, _) = self.images[index];
                pair.remove(&image_key(id));
                self.next_image += 1;
                let id = self.next_image;
                let tile = pair.insert(image_key(id), device(64., 64.), |at| (at * id) as u8);
                self.images[index] = (id, tile);
            }
            94 => {
                if let Some(taken) = (!self.items.is_empty()).then(|| self.items.remove(0)) {
                    let list = self.list();
                    let place = at % (list.len() + 1);
                    list.insert(place, taken);
                }
            }
            _ => {}
        }
    }

    fn paint(items: &[Item], scene: &mut Scene) {
        for item in items {
            match item {
                Item::Quad(it) => scene.insert_primitive(*it),
                Item::Shadow(it) => scene.insert_primitive(*it),
                Item::Backdrop(it) => scene.insert_primitive(*it),
                Item::Underline(it) => scene.insert_primitive(*it),
                Item::Shader(it) => scene.insert_primitive(*it),
                Item::Icon(it) => scene.insert_primitive(*it),
                Item::Glyph(it) => scene.insert_primitive(*it),
                Item::Image(it) => scene.insert_primitive(*it),
                Item::Path(corners, color) => {
                    let mut path = PathBuilder::fill();
                    path.move_to(point(px(corners[0].0), px(corners[0].1)));
                    for corner in &corners[1..] {
                        path.line_to(point(px(corner.0), px(corner.1)));
                    }
                    path.close();
                    if let Ok(path) = path.build() {
                        let bounds = Bounds::new(Point::default(), size(px(WIDTH), px(HEIGHT)));
                        let mask = ContentMask { bounds };
                        scene.insert_primitive(PaintedPath::new(path, 1., mask, (*color).into()));
                    }
                }
                Item::Line(items) => {
                    scene.push_layer();
                    Self::paint(items, scene);
                    scene.pop_layer();
                }
                Item::Layer(bounds, mask, filter, items) => {
                    scene.push_filter(*bounds, bounds.center(), *mask, *filter);
                    Self::paint(items, scene);
                    scene.pop_filter();
                }
            }
        }
    }
}

/// Runs `GPUI_PARTIAL_REDRAW_SEEDS` seeds of random changes, 12 without it.
#[::core::prelude::v1::test]
fn random_changes_look_as_if_drawn_whole() -> Result<()> {
    let seeds = std::env::var("GPUI_PARTIAL_REDRAW_SEEDS")
        .ok()
        .and_then(|seeds| seeds.parse().ok())
        .unwrap_or(12u64);
    let shader = Shader::new(ShaderSource::new(
        "partial_redraw_waves",
        "fn shade(input: ShaderInput) -> vec4<f32> {
            return input.colors[0] * (0.5 + 0.5 * sin(input.position.x * 0.2 + input.time));
        }",
    ))?
    .id();
    let (mut checked, mut parts) = (0, 0);
    let mut failures = Vec::new();
    for seed in 1..=seeds {
        Pair::run(|pair| {
            let mut dice = Dice(seed.wrapping_mul(0x9e37_79b9_7f4a_7c15));
            let icons = (0..4)
                .map(|id| pair.insert(icon_key(id), device(24., 24.), |at| (at * (id + 7)) as u8))
                .collect();
            let glyphs = (0..4)
                .map(|id| {
                    let key = glyph_key(id);
                    pair.insert(key, device(24., 24.), |at| (at * (id + 5)) as u8)
                })
                .collect();
            let images = (0..5)
                .map(|id| {
                    let key = image_key(id);
                    (
                        id,
                        pair.insert(key, device(64., 64.), |at| (at * (id + 3)) as u8),
                    )
                })
                .collect();
            dice.roll();
            let mut world = World {
                dice,
                shader,
                icons,
                glyphs,
                images,
                next_image: 100,
                items: Vec::new(),
            };
            world.items = (0..8).map(|_| world.item(0)).collect();
            for step in 0..120 {
                for _ in 0..world.dice.below(3) {
                    world.change(pair);
                }
                if world.dice.chance(2) {
                    let wide = WIDTH + world.dice.below(9) as f32 * 8.;
                    pair.resize(device(wide, HEIGHT));
                }
                let clear = world.dice.chance(4);
                let mut scene = Scene::default();
                if !clear {
                    let page = rect(0., 0., WIDTH + 80., HEIGHT);
                    scene.insert_primitive(Quad {
                        content_mask: ContentMask { bounds: page },
                        ..quad(page, rgb(0x203040).into())
                    });
                }
                World::paint(&world.items, &mut scene);
                scene.finish();
                checked += 1;
                let present = world.dice.chance(50);
                if let Err(error) = pair.check(&scene, present) {
                    failures.push(format!("seed {seed}, step {step}: {error:#}"));
                    break;
                }
            }
            parts += pair.parts;
            Ok(())
        })?;
    }
    eprintln!("{checked} frames compared, {parts} of them drawn in part");
    anyhow::ensure!(failures.is_empty(), "{}", failures.join("\n"));
    anyhow::ensure!(parts * 5 > checked, "too few frames were drawn in part");
    Ok(())
}

fn glyph(renderer: &D3D11Renderer, id: usize) -> (AtlasTile, bool) {
    let mut built = false;
    let size = device(100., 90.);
    let tile = renderer
        .sprite_atlas()
        .get_or_insert_with(glyph_key(id), &mut || {
            built = true;
            let bytes = (0..100 * 90 * 4).map(|at| ((at / 4 * (id + 3) + id * 37) % 251) as u8);
            Ok(Some((size, Cow::Owned(bytes.collect()))))
        })
        .expect("the tile fits")
        .expect("the tile is built");
    (tile, built)
}

fn text(renderer: &D3D11Renderer, ids: &[usize], step: usize) -> Scene {
    finished(|scene| {
        for (place, id) in ids.iter().enumerate() {
            let at = point(
                ScaledPixels((place % 4) as f32 * 110. + 5.),
                ScaledPixels((place / 4) as f32 * 100. + 5.),
            );
            scene.insert_primitive(SubpixelSprite {
                order: 0,
                pad: 0,
                bounds: Bounds::new(at, size(ScaledPixels(100.), ScaledPixels(90.))),
                content_mask: ContentMask { bounds: window() },
                color: white(),
                tile: glyph(renderer, *id).0,
                transformation: TransformationMatrix::unit(),
            });
        }
        let at = rect(step as f32 * 3., 330., 12., 12.);
        scene.insert_primitive(quad(at, red()));
    })
}

#[::core::prelude::v1::test]
fn frames_look_as_if_drawn_whole_while_glyphs_are_dropped() -> Result<()> {
    Pair::run(|pair| {
        const PAGE: usize = 1024 * 1024 * 4;
        let appearance = WindowBackgroundAppearance::Opaque;
        let mut step = 0;
        let mut check = |pair: &mut Pair, ids: &[usize]| -> Result<()> {
            step += 1;
            let refreshed = pair.partial.refreshed;
            let scene = text(pair.partial, ids, step);
            let drawn = pair.partial.render_to_image(&scene, appearance)?;
            pair.parts += usize::from(pair.partial.refreshed == refreshed);
            let scene = text(pair.whole, ids, step);
            let expected = pair.whole.render_to_image(&scene, appearance)?;
            anyhow::ensure!(drawn.as_raw() == expected.as_raw(), "frame {step} differs");
            Ok(())
        };

        let shown_on_every_page = [3, 140, 290, 460, 599];
        for id in 0..600 {
            glyph(pair.partial, id);
        }
        for _ in 0..4 {
            check(pair, &shown_on_every_page)?;
        }
        let before = pair.partial.atlas.glyph_bytes();
        assert!(before > PAGE * 4);

        let left = text(pair.partial, &shown_on_every_page, 90);
        let left_whole = text(pair.whole, &shown_on_every_page, 90);
        let leaving = |pair: &mut Pair| -> Result<()> {
            let drawn = pair.partial.render_to_image(&left, appearance)?;
            let expected = pair.whole.render_to_image(&left_whole, appearance)?;
            anyhow::ensure!(
                drawn.as_raw() == expected.as_raw(),
                "a frame from before differs"
            );
            Ok(())
        };

        let now = Instant::now();
        renew_glyphs();
        assert!(pair.partial.sprite_atlas().take_glyphs_invalidated());
        assert!(glyph(pair.partial, shown_on_every_page[0]).1);
        for id in 600..700 {
            glyph(pair.partial, id);
        }
        check(pair, &shown_on_every_page)?;
        leaving(pair)?;
        check(pair, &shown_on_every_page)?;
        pair.partial.atlas.drop_retired_glyphs(now);
        assert!(pair.partial.atlas.glyph_bytes() > before);
        leaving(pair)?;
        check(pair, &shown_on_every_page)?;

        pair.partial
            .atlas
            .drop_retired_glyphs(now + RETIRED_FOR * 2);
        assert!(pair.partial.atlas.glyph_bytes() <= PAGE * 2);
        assert!(!glyph(pair.partial, shown_on_every_page[0]).1);
        pair.parts = 0;
        for _ in 0..3 {
            check(pair, &shown_on_every_page)?;
        }
        assert_eq!(pair.parts, 3);

        for from in (0..900).step_by(5) {
            let mut ids = shown_on_every_page.to_vec();
            ids.extend(from..from + 5);
            check(pair, &ids)?;
        }
        Ok(())
    })
}

#[::core::prelude::v1::test]
fn an_icon_outlives_the_glyphs_dropped_beside_it() -> Result<()> {
    Pair::run(|pair| {
        let icon = |renderer: &D3D11Renderer| {
            let mut built = false;
            let tile = renderer
                .sprite_atlas()
                .get_or_insert_with(
                    AtlasKey::Svg(RenderSvgParams {
                        path: "icon".into(),
                        size: device(20., 20.),
                    }),
                    &mut || {
                        built = true;
                        Ok(Some((device(20., 20.), Cow::Owned(vec![255; 400]))))
                    },
                )
                .expect("the tile fits")
                .expect("the tile is built");
            (tile, built)
        };
        let (tile, _) = icon(pair.partial);
        let bytes = pair.partial.atlas.glyph_bytes();
        for _ in 0..3 {
            let now = Instant::now();
            renew_glyphs();
            pair.partial.sprite_atlas().take_glyphs_invalidated();
            pair.partial
                .atlas
                .drop_retired_glyphs(now + RETIRED_FOR * 2);
            assert_eq!(icon(pair.partial), (tile, false));
            assert_eq!(pair.partial.atlas.glyph_bytes(), bytes);
        }
        Ok(())
    })
}

#[::core::prelude::v1::test]
fn glyphs_are_dropped_while_the_window_rests() -> Result<()> {
    with_composed_test_renderer(false, |renderer| {
        renderer.refresh_after = Duration::MAX;
        renderer.resize(device(WIDTH, HEIGHT));
        let opaque = WindowBackgroundAppearance::Opaque;
        for id in 0..600 {
            glyph(renderer, id);
        }
        let before = renderer.atlas.glyph_bytes();
        renew_glyphs();
        assert!(renderer.sprite_atlas().take_glyphs_invalidated());
        let scene = text(renderer, &[3, 140, 290], 0);
        for _ in 0..4 {
            renderer.draw(&scene, opaque)?;
        }
        assert!(renderer.atlas.glyph_bytes() > before);

        std::thread::sleep(RETIRED_FOR);
        let shown = presents(renderer)?;
        renderer.draw(&scene, opaque)?;
        assert_eq!(presents(renderer)?, shown);
        assert!(renderer.atlas.glyph_bytes() < before / 2);

        renew_glyphs();
        assert!(renderer.sprite_atlas().take_glyphs_invalidated());
        text(renderer, &[3, 140, 290], 0);
        let both = renderer.atlas.glyph_bytes();
        renderer.release_idle_targets();
        assert_eq!(renderer.atlas.glyph_bytes(), both);
        std::thread::sleep(RETIRED_FOR);
        renderer.release_idle_targets();
        assert!(renderer.atlas.glyph_bytes() < both);
        Ok(())
    })
}
