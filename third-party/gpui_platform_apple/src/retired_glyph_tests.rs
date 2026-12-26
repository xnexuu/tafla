use std::{borrow::Cow, thread, time::Instant};

use anyhow::Result;
use gpui::{
    AtlasKey, AtlasTile, Bounds, ContentMask, DevicePixels, FontId, GlyphId, MonochromeSprite,
    PlatformAtlas as _, Point, RenderGlyphParams, RenderSvgParams, ScaledPixels, Scene, Size,
    SpriteAnimationId, TransformationMatrix, point, px, size, white,
};
use objc2_metal::MTLCreateSystemDefaultDevice;

use crate::{
    glyphs::{RETIRED_FOR, renew_glyphs},
    metal_renderer::MetalRenderer,
};

const PAGE: usize = 1024 * 1024;
const WIDTH: i32 = 480;
const HEIGHT: i32 = 360;

fn device(width: i32, height: i32) -> Size<DevicePixels> {
    size(DevicePixels(width), DevicePixels(height))
}

fn renderer() -> Result<Option<MetalRenderer>> {
    if MTLCreateSystemDefaultDevice().is_none() {
        eprintln!("skipped: this machine has no Metal device");
        return Ok(None);
    }
    MetalRenderer::new_headless(Default::default()).map(Some)
}

fn glyph(renderer: &MetalRenderer, id: usize) -> (AtlasTile, bool) {
    let mut built = false;
    let key = AtlasKey::Glyph(RenderGlyphParams {
        font_id: FontId(id),
        glyph_id: GlyphId(id as u32),
        font_size: px(12.),
        subpixel_variant: Point::default(),
        scale_factor: 1.,
        is_emoji: false,
        subpixel_rendering: false,
        dilation: 0,
        hinted: false,
    });
    let tile = renderer
        .sprite_atlas()
        .get_or_insert_with(key, &mut || {
            built = true;
            let bytes = (0..100 * 90).map(|at| ((at * (id + 3) + id * 37) % 251) as u8);
            Ok(Some((device(100, 90), Cow::Owned(bytes.collect()))))
        })
        .expect("the tile fits")
        .expect("the tile is built");
    (tile, built)
}

fn text(renderer: &MetalRenderer, ids: &[usize], step: usize) -> Scene {
    let mut scene = Scene::default();
    let window = Bounds::new(
        Point::default(),
        size(ScaledPixels(WIDTH as f32), ScaledPixels(HEIGHT as f32)),
    );
    for (place, id) in ids.iter().enumerate() {
        let at = point(
            ScaledPixels((place % 4) as f32 * 110. + (step % 20) as f32),
            ScaledPixels((place / 4) as f32 * 100. + 5.),
        );
        scene.insert_primitive(MonochromeSprite {
            order: 0,
            animation: SpriteAnimationId::NONE,
            tile: glyph(renderer, *id).0,
            bounds: Bounds::new(at, size(ScaledPixels(100.), ScaledPixels(90.))),
            content_mask: ContentMask { bounds: window },
            color: white(),
            transformation: TransformationMatrix::unit(),
        });
    }
    scene.finish();
    scene
}

struct Pair {
    dropping: MetalRenderer,
    keeping: MetalRenderer,
    step: usize,
}

impl Pair {
    fn new() -> Result<Option<Self>> {
        let (Some(dropping), Some(keeping)) = (renderer()?, renderer()?) else {
            return Ok(None);
        };
        Ok(Some(Self {
            dropping,
            keeping,
            step: 0,
        }))
    }

    fn scenes(&mut self, ids: &[usize]) -> (Scene, Scene) {
        self.step += 1;
        (
            text(&self.dropping, ids, self.step),
            text(&self.keeping, ids, self.step),
        )
    }

    fn compare(&mut self, (drawn, expected): &(Scene, Scene)) -> Result<()> {
        let window = device(WIDTH, HEIGHT);
        let drawn = self.dropping.render_scene_to_image(drawn, window)?;
        let expected = self.keeping.render_scene_to_image(expected, window)?;
        anyhow::ensure!(
            expected.pixels().any(|pixel| pixel.0[0] > 200),
            "nothing was drawn"
        );
        anyhow::ensure!(
            drawn.as_raw() == expected.as_raw(),
            "frame {} differs",
            self.step
        );
        Ok(())
    }

    fn check(&mut self, ids: &[usize]) -> Result<()> {
        let scenes = self.scenes(ids);
        self.compare(&scenes)
    }
}

#[test]
fn frames_look_the_same_while_glyphs_are_dropped() -> Result<()> {
    let Some(mut pair) = Pair::new()? else {
        return Ok(());
    };
    let shown_on_every_page = [3, 140, 290, 460, 599];
    for id in 0..600 {
        glyph(&pair.dropping, id);
    }
    let atlas = pair.dropping.sprite_atlas().clone();
    let before = atlas.glyph_bytes();
    assert!(before > PAGE * 4);
    for _ in 0..4 {
        pair.check(&shown_on_every_page)?;
    }
    let left = pair.scenes(&shown_on_every_page);

    let now = Instant::now();
    renew_glyphs();
    assert!(atlas.take_glyphs_invalidated());
    assert!(glyph(&pair.dropping, shown_on_every_page[0]).1);
    for id in 600..700 {
        glyph(&pair.dropping, id);
    }
    pair.check(&shown_on_every_page)?;
    pair.compare(&left)?;
    pair.check(&shown_on_every_page)?;
    atlas.drop_retired_glyphs(now);
    assert!(atlas.glyph_bytes() > before);
    pair.compare(&left)?;
    pair.check(&shown_on_every_page)?;

    atlas.drop_retired_glyphs(now + RETIRED_FOR * 2);
    assert!(atlas.glyph_bytes() <= before / 2);
    assert!(!glyph(&pair.dropping, shown_on_every_page[0]).1);
    for from in (0..900).step_by(5) {
        let mut ids = shown_on_every_page.to_vec();
        ids.extend(from..from + 5);
        pair.check(&ids)?;
    }
    Ok(())
}

#[test]
fn glyphs_retired_under_a_frame_on_the_gpu_do_not_change_it() -> Result<()> {
    let Some(mut pair) = Pair::new()? else {
        return Ok(());
    };
    let window = device(WIDTH, HEIGHT);
    let atlas = pair.dropping.sprite_atlas().clone();
    for round in 0..40 {
        let ids: Vec<_> = (round * 12..round * 12 + 12).collect();
        let scenes = pair.scenes(&ids);
        let running = pair.dropping.render_scene(&scenes.0, window)?;
        renew_glyphs();
        atlas.take_glyphs_invalidated();
        atlas.drop_retired_glyphs(Instant::now() + RETIRED_FOR * 2);
        pair.check(&ids)?;
        drop(running);
    }
    assert!(atlas.glyph_bytes() <= PAGE * 4);
    Ok(())
}

#[test]
fn an_icon_outlives_the_glyphs_dropped_beside_it() -> Result<()> {
    let Some(renderer) = renderer()? else {
        return Ok(());
    };
    let atlas = renderer.sprite_atlas();
    let icon = || {
        let mut built = false;
        let key = AtlasKey::Svg(RenderSvgParams {
            path: "icon".into(),
            size: device(20, 20),
        });
        let tile = atlas
            .get_or_insert_with(key, &mut || {
                built = true;
                Ok(Some((device(20, 20), Cow::Owned(vec![255; 400]))))
            })
            .expect("the tile fits")
            .expect("the tile is built");
        (tile, built)
    };
    let (tile, _) = icon();
    let bytes = atlas.glyph_bytes();
    for id in 0..3 {
        glyph(&renderer, id);
        renew_glyphs();
        atlas.take_glyphs_invalidated();
        atlas.drop_retired_glyphs(Instant::now() + RETIRED_FOR * 2);
        assert_eq!(icon(), (tile, false));
        assert_eq!(atlas.glyph_bytes(), bytes);
    }
    Ok(())
}

#[test]
fn a_window_that_stopped_drawing_gives_glyphs_back() -> Result<()> {
    let Some(mut renderer) = renderer()? else {
        return Ok(());
    };
    let atlas = renderer.sprite_atlas().clone();
    for id in 0..300 {
        glyph(&renderer, id);
    }
    renew_glyphs();
    atlas.take_glyphs_invalidated();
    renderer.release_idle_targets();
    assert!(atlas.glyph_bytes() > 0);
    thread::sleep(RETIRED_FOR);
    renderer.release_idle_targets();
    assert_eq!(atlas.glyph_bytes(), 0);
    Ok(())
}
