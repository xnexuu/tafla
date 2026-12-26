use std::{
    borrow::Cow,
    time::{Duration, Instant},
};

use anyhow::{Context as _, Result, ensure};
use gpui::{
    AtlasKey, AtlasTile, Bounds, ContentMask, DevicePixels, FontId, GlyphId, Hsla, ImageId,
    MonochromeSprite, PlatformAtlas, PlatformHeadlessRenderer as _, RenderGlyphParams,
    RenderImageParams, RenderSvgParams, ScaledPixels, Scene, Size, SpriteAnimationId,
    SubpixelSprite, TransformationMatrix, point, px, size,
};

use crate::{
    WgpuAtlas, WgpuContext, WgpuHeadlessRenderer,
    glyphs::{RETIRED_FOR, renew_glyphs},
};

const WINDOW: Size<DevicePixels> = Size {
    width: DevicePixels(480),
    height: DevicePixels(360),
};
const GLYPH: Size<DevicePixels> = Size {
    width: DevicePixels(100),
    height: DevicePixels(90),
};

fn atlas() -> Result<WgpuAtlas> {
    Ok(WgpuAtlas::from_context(&WgpuContext::new_headless()?.0))
}

fn glyph(atlas: &dyn PlatformAtlas, id: usize, subpixel: bool) -> Result<(AtlasTile, bool)> {
    let mut built = false;
    let key = AtlasKey::Glyph(RenderGlyphParams {
        font_id: FontId(0),
        glyph_id: GlyphId(id as u32),
        font_size: px(90.),
        subpixel_variant: point(0, 0),
        scale_factor: 1.,
        is_emoji: false,
        subpixel_rendering: subpixel,
        dilation: 0,
        hinted: true,
    });
    let channels = match subpixel {
        true => 4,
        false => 1,
    };
    let tile = atlas
        .get_or_insert_with(key, &mut || {
            built = true;
            let texels = GLYPH.width.0 as usize * GLYPH.height.0 as usize * channels;
            let bytes = (0..texels).map(|at| ((at / channels * (id + 3) + id * 37) % 251) as u8);
            Ok(Some((GLYPH, Cow::Owned(bytes.collect()))))
        })?
        .context("the glyph gets a tile")?;
    Ok((tile, built))
}

fn text(atlas: &dyn PlatformAtlas, ids: &[usize], subpixel: bool) -> Result<Scene> {
    let mut scene = Scene::default();
    let window = Bounds::new(
        point(ScaledPixels(0.), ScaledPixels(0.)),
        WINDOW.map(|side| ScaledPixels(side.0 as f32)),
    );
    for (place, id) in ids.iter().enumerate() {
        let at = point(
            ScaledPixels((place % 4) as f32 * 110. + 5.),
            ScaledPixels((place / 4) as f32 * 100. + 5.),
        );
        let bounds = Bounds::new(at, GLYPH.map(|side| ScaledPixels(side.0 as f32)));
        let content_mask = ContentMask { bounds: window };
        let color = Hsla {
            h: 0.,
            s: 0.,
            l: 1.,
            a: 1.,
        };
        let (tile, _) = glyph(atlas, *id, subpixel)?;
        match subpixel {
            true => scene.insert_primitive(SubpixelSprite {
                order: 0,
                pad: 0,
                bounds,
                content_mask,
                color,
                tile,
                transformation: TransformationMatrix::unit(),
            }),
            false => scene.insert_primitive(MonochromeSprite {
                order: 0,
                animation: SpriteAnimationId::NONE,
                bounds,
                content_mask,
                color,
                tile,
                transformation: TransformationMatrix::unit(),
            }),
        }
    }
    scene.finish();
    Ok(scene)
}

fn text_looks_the_same_while_glyphs_are_dropped(subpixel: bool) -> Result<()> {
    let page = match subpixel {
        true => 4 << 20,
        false => 1 << 20,
    };
    let mut dropping = WgpuHeadlessRenderer::new()?;
    let mut keeping = WgpuHeadlessRenderer::new()?;
    let dropped = dropping.atlas();
    let kept = keeping.atlas();
    let mut frame = 0;
    let mut check = |ids: &[usize]| -> Result<()> {
        frame += 1;
        let drawn = dropping.render_scene_to_image(&text(&*dropped, ids, subpixel)?, WINDOW)?;
        let expected = keeping.render_scene_to_image(&text(&*kept, ids, subpixel)?, WINDOW)?;
        ensure!(
            drawn.pixels().any(|pixel| pixel.0[0] > 200),
            "frame {frame} is empty"
        );
        ensure!(drawn == expected, "frame {frame} differs");
        Ok(())
    };

    let shown_on_every_page = [3, 140, 290, 460, 599];
    for id in 0..600 {
        glyph(&*dropped, id, subpixel)?;
    }
    check(&shown_on_every_page)?;
    let before = dropped.glyph_bytes();
    assert!(before > page * 4);

    let now = Instant::now();
    renew_glyphs();
    assert!(dropped.take_glyphs_invalidated());
    assert!(glyph(&*dropped, shown_on_every_page[0], subpixel)?.1);
    for id in 600..700 {
        glyph(&*dropped, id, subpixel)?;
    }
    check(&shown_on_every_page)?;
    dropped.drop_retired_glyphs(now + RETIRED_FOR / 2);
    assert!(dropped.glyph_bytes() > before);
    check(&shown_on_every_page)?;

    dropped.drop_retired_glyphs(now + RETIRED_FOR * 2);
    assert!(dropped.glyph_bytes() <= page * 2);
    assert!(!glyph(&*dropped, shown_on_every_page[0], subpixel)?.1);
    for from in (0..900).step_by(35) {
        let mut ids = shown_on_every_page.to_vec();
        ids.extend(from..from + 5);
        check(&ids)?;
        if from % 105 == 0 {
            let now = Instant::now();
            renew_glyphs();
            dropped.take_glyphs_invalidated();
            check(&ids)?;
            dropped.drop_retired_glyphs(now + RETIRED_FOR * 2);
            check(&ids)?;
        }
    }
    Ok(())
}

#[test]
fn grayscale_text_looks_the_same_while_glyphs_are_dropped() -> Result<()> {
    text_looks_the_same_while_glyphs_are_dropped(false)
}

#[test]
fn subpixel_text_looks_the_same_while_glyphs_are_dropped() -> Result<()> {
    if !WgpuContext::new_headless()?
        .0
        .supports_dual_source_blending()
    {
        return Ok(());
    }
    text_looks_the_same_while_glyphs_are_dropped(true)
}

#[test]
fn a_frame_from_before_a_renewal_still_looks_right_until_the_drop() -> Result<()> {
    let mut renderer = WgpuHeadlessRenderer::new()?;
    let atlas = renderer.atlas();
    let earlier = text(&*atlas, &[1, 2, 3], false)?;
    let expected = renderer.render_scene_to_image(&earlier, WINDOW)?;

    let now = Instant::now();
    renew_glyphs();
    atlas.take_glyphs_invalidated();
    for id in 100..200 {
        glyph(&*atlas, id, false)?;
    }
    atlas.drop_retired_glyphs(now + RETIRED_FOR / 2);
    assert!(renderer.render_scene_to_image(&earlier, WINDOW)? == expected);

    atlas.drop_retired_glyphs(now + RETIRED_FOR * 2);
    renderer.render_scene_to_image(&earlier, WINDOW)?;
    Ok(())
}

#[test]
fn icons_and_images_outlive_the_glyphs_dropped_beside_them() -> Result<()> {
    let atlas = atlas()?;
    let keys = [
        AtlasKey::Svg(RenderSvgParams {
            path: "icon".into(),
            size: size(DevicePixels(20), DevicePixels(20)),
        }),
        AtlasKey::Image(RenderImageParams {
            image_id: ImageId(1),
            frame_index: 0,
        }),
    ];
    let keep = |key: &AtlasKey| -> Result<(AtlasTile, bool)> {
        let mut built = false;
        let tile = atlas
            .get_or_insert_with(key.clone(), &mut || {
                built = true;
                let side = size(DevicePixels(20), DevicePixels(20));
                let channels = match key {
                    AtlasKey::Image(_) => 4,
                    _ => 1,
                };
                Ok(Some((side, Cow::Owned(vec![255; 20 * 20 * channels]))))
            })?
            .context("the picture gets a tile")?;
        Ok((tile, built))
    };
    let first = [keep(&keys[0])?.0, keep(&keys[1])?.0];
    let bytes = atlas.glyph_bytes();
    for round in 0..3 {
        for id in 0..300 {
            glyph(&atlas, id + round * 300, false)?;
        }
        assert!(atlas.glyph_bytes() > bytes);
        let now = Instant::now();
        renew_glyphs();
        atlas.take_glyphs_invalidated();
        atlas.drop_retired_glyphs(now + RETIRED_FOR * 2);
        for (key, tile) in keys.iter().zip(first) {
            assert_eq!(keep(key)?, (tile, false));
        }
        assert_eq!(atlas.glyph_bytes(), bytes);
    }
    Ok(())
}

#[test]
fn a_cleared_atlas_forgets_what_it_retired() -> Result<()> {
    let atlas = atlas()?;
    glyph(&atlas, 1, false)?;
    let now = Instant::now();
    renew_glyphs();
    assert!(atlas.take_glyphs_invalidated());
    glyph(&atlas, 2, false)?;
    atlas.clear();
    let (tile, _) = glyph(&atlas, 3, false)?;
    atlas.drop_retired_glyphs(now + RETIRED_FOR + Duration::from_secs(1));
    assert_eq!(glyph(&atlas, 3, false)?, (tile, false));
    assert!(atlas.get_texture_info(tile.texture_id).is_some());
    Ok(())
}
