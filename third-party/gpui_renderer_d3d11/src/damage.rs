//! Finds the part of a frame that differs from the frame drawn before it, so the renderer can
//! draw that part alone and keep the rest. Whatever it cannot tell for sure counts as changed.

use std::slice;

use gpui::{
    AtlasTile, Backdrop, BlurPasses, Bounds, DevicePixels, DrawOrder, LayerEffect,
    MonochromeSprite, PaintedPath, Point, PolychromeSprite, PrimitiveBatch, Quad, ScaledPixels,
    Scene, ShaderQuad, Shadow, SubpixelSprite, TransformationMatrix, Underline,
};

use crate::directx_atlas::{MOST_REFILLED, Refilled};
use crate::directx_renderer::LAYER_DEPTH;

/// A frame that changes more places than this is drawn whole, since they rarely lie together.
const MOST_CHANGES: usize = 256;
/// The share of the window above which drawing a part saves too little over drawing it whole.
const MOST_AREA: f32 = 0.6;

type Area = Bounds<ScaledPixels>;

/// What a frame has to draw when it differs from the last one only in part. Both areas lie on
/// whole pixels, and both are empty when nothing changed.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct Damage {
    /// The pixels that can differ.
    pub(crate) changed: Area,
    /// What has to be drawn for those pixels to come out right, which adds what blurs read.
    pub(crate) drawn: Area,
}

/// The frame drawn last, kept to compare the next one with.
#[derive(Default)]
pub(crate) struct LastScene {
    /// Whether the renderer finished drawing the frame. One it gave up on half way is on no
    /// target, so nothing can be told from it.
    held: bool,
    shadows: Vec<Shadow>,
    backdrops: Vec<Backdrop>,
    effects: Vec<LayerEffect>,
    quads: Vec<Quad>,
    shaders: Vec<ShaderQuad>,
    paths: Vec<(DrawOrder, Area)>,
    underlines: Vec<Underline>,
    monochrome_sprites: Vec<MonochromeSprite>,
    subpixel_sprites: Vec<SubpixelSprite>,
    polychrome_sprites: Vec<PolychromeSprite>,
    /// `None` when the frame holds something that cannot be compared.
    layout: Option<Layout>,
}

impl LastScene {
    /// Has the next frame drawn whole.
    pub(crate) fn forget(&mut self) {
        self.held = false;
    }

    /// Marks the frame given to [`Self::advance`] last as drawn.
    pub(crate) fn hold(&mut self) {
        self.held = true;
    }

    /// Compares `scene` with the last one and takes its place, though the next frame is
    /// compared with it only once [`Self::hold`] tells it was drawn. `refilled` is what changed
    /// in the atlas since the last call. Returns `None` when the whole window has to be drawn.
    pub(crate) fn advance(
        &mut self,
        scene: &Scene,
        window: Area,
        refilled: &[Refilled],
    ) -> Option<Damage> {
        let layout = Layout::new(scene);
        let damage = match (self.held, &layout) {
            (true, Some(layout)) => self.damage(scene, layout, refilled, window),
            _ => None,
        };
        self.keep(scene);
        self.layout = layout;
        damage
    }

    fn keep(&mut self, scene: &Scene) {
        fn copy<T: Copy>(kept: &mut Vec<T>, now: &[T]) {
            kept.clear();
            kept.extend_from_slice(now);
        }
        self.held = false;
        copy(&mut self.shadows, &scene.shadows);
        copy(&mut self.backdrops, &scene.backdrops);
        copy(&mut self.effects, &scene.effects);
        copy(&mut self.quads, &scene.quads);
        copy(&mut self.shaders, &scene.shaders);
        copy(&mut self.underlines, &scene.underlines);
        copy(&mut self.monochrome_sprites, &scene.monochrome_sprites);
        copy(&mut self.subpixel_sprites, &scene.subpixel_sprites);
        copy(&mut self.polychrome_sprites, &scene.polychrome_sprites);
        self.paths.clear();
        self.paths.extend(scene.paths.iter().map(placed));
    }

    fn damage(
        &self,
        scene: &Scene,
        layout: &Layout,
        refilled: &[Refilled],
        window: Area,
    ) -> Option<Damage> {
        if refilled.len() > MOST_REFILLED
            || self.effects != scene.effects
            || !same(&self.backdrops, &scene.backdrops)
            || self.layout.as_ref() != Some(layout)
        {
            return None;
        }

        let mut changes = Changes {
            scene,
            layout,
            areas: Vec::new(),
            count: 0,
        };
        changes.compare(&self.shadows, &scene.shadows, |it| {
            (it.order, it.bounds.intersect(&it.content_mask.bounds))
        });
        changes.compare(&self.quads, &scene.quads, |it| {
            (it.order, it.bounds.intersect(&it.content_mask.bounds))
        });
        changes.compare(&self.shaders, &scene.shaders, |it| {
            (it.order, it.bounds.intersect(&it.content_mask.bounds))
        });
        changes.compare(&self.underlines, &scene.underlines, |it| {
            (it.order, it.bounds.intersect(&it.content_mask.bounds))
        });
        changes.compare(&self.monochrome_sprites, &scene.monochrome_sprites, |it| {
            let bounds = transformed(it.bounds, &it.transformation);
            (it.order, bounds.intersect(&it.content_mask.bounds))
        });
        changes.compare(&self.subpixel_sprites, &scene.subpixel_sprites, |it| {
            let bounds = transformed(it.bounds, &it.transformation);
            (it.order, bounds.intersect(&it.content_mask.bounds))
        });
        changes.compare(&self.polychrome_sprites, &scene.polychrome_sprites, |it| {
            (it.order, it.bounds.intersect(&it.content_mask.bounds))
        });
        if !refilled.is_empty() {
            changes.note_refilled(refilled);
        }
        // A path cannot tell whether its shape changed, so every path counts as changed.
        for (order, bounds) in self
            .paths
            .iter()
            .copied()
            .chain(scene.paths.iter().map(placed))
        {
            changes.note(order, bounds);
        }
        if changes.count > MOST_CHANGES {
            return None;
        }

        // Runs are in the order they are drawn, so each one hands what it spread to the next.
        let mut areas = changes.areas;
        for run in &layout.runs {
            let spread = areas
                .iter()
                .filter(|(order, _)| *order <= run.order)
                .map(|(_, area)| area.dilate(run.margin).intersect(&run.clip))
                .filter(|area| !area.is_empty())
                .reduce(|all, area| all.union(&area));
            if let Some(spread) = spread {
                areas.push((run.order, spread));
            }
        }
        let changed = areas
            .iter()
            .map(|(_, area)| *area)
            .reduce(|all, area| all.union(&area))
            .unwrap_or_default()
            .covered_pixels()
            .intersect(&window);
        if changed.is_empty() {
            return Some(Damage {
                changed: Area::default(),
                drawn: Area::default(),
            });
        }

        let mut drawn = changed;
        for run in layout.runs.iter().rev() {
            let read = drawn.intersect(&run.clip);
            if !read.is_empty() {
                drawn = drawn.union(&read.dilate(run.margin));
            }
        }
        let drawn = drawn.covered_pixels().intersect(&window);
        let share = |area: Area| area.size.width.0 * area.size.height.0;
        (share(drawn) <= share(window) * MOST_AREA).then_some(Damage { changed, drawn })
    }
}

/// How the frame's layers and blurs are put together, which has to stay as it was for a part of
/// the frame to be drawn alone.
#[derive(Debug, PartialEq)]
struct Layout {
    /// For each layer, the first one it shares a composite with and what that composite covers.
    composites: Vec<(usize, Area)>,
    /// The blurs of the frame in the order they are drawn.
    runs: Vec<Run>,
}

/// One step of the frame that reads what lies around the pixels it draws: a batch of backdrops
/// or a layer that blurs.
#[derive(Debug, PartialEq)]
struct Run {
    /// Everything the step reads was painted at this order or below.
    order: DrawOrder,
    clip: Area,
    margin: ScaledPixels,
}

impl Layout {
    /// Returns `None` for a scene whose changes cannot be followed: one with a surface or a
    /// native view, with a blur in a layer that is moved or scaled, or with layers nested deeper
    /// than the renderer filters them.
    fn new(scene: &Scene) -> Option<Self> {
        if !scene.surfaces.is_empty() || !scene.native_views.is_empty() {
            return None;
        }
        let mut depths: Vec<usize> = Vec::with_capacity(scene.effects.len());
        for layer in &scene.effects {
            let depth = layer.parent.map_or(0, |parent| depths[parent] + 1);
            if depth >= LAYER_DEPTH {
                return None;
            }
            depths.push(depth);
        }

        let composites = composites(scene, &depths);
        let mut runs = Vec::new();
        // A layer opens after the one around it, so of two that close together the inner one
        // comes first here, as it does when they are drawn.
        for (index, layer) in scene.effects.iter().enumerate().rev() {
            if layer.filter.blurs() {
                if moved(scene, Some(index)) {
                    return None;
                }
                runs.push(Run {
                    order: layer.end,
                    clip: composites[index].1,
                    margin: margin(layer.filter.blur),
                });
            }
        }
        if !scene.backdrops.is_empty() {
            for batch in scene.batches() {
                let PrimitiveBatch::Backdrops(range) = batch else {
                    continue;
                };
                let batch = &scene.backdrops[range];
                if moved(scene, scene.filtered(batch[0].order)) {
                    return None;
                }
                let sigma = batch.iter().fold(0f32, |widest, it| widest.max(it.blur));
                let clip = batch
                    .iter()
                    .map(|it| it.bounds.intersect(&it.content_mask.bounds))
                    .reduce(|all, clip| all.union(&clip))?;
                runs.push(Run {
                    order: batch[0].order,
                    clip,
                    margin: margin(sigma),
                });
            }
        }
        // The sort is stable, so a layer stays ahead of a backdrop drawn right after it closes.
        runs.sort_by_key(|run| run.order);
        Some(Self { composites, runs })
    }
}

/// Follows the renderer in letting neighbouring layers with one blur share a target. Whether two
/// of them do depends on what is painted between them, so a change there can change both.
fn composites(scene: &Scene, depths: &[usize]) -> Vec<(usize, Area)> {
    let clips = scene.effects.iter().map(LayerEffect::destination_clip);
    let mut composites: Vec<(usize, Area)> = clips.enumerate().collect();
    let merges = scene.effects.iter().enumerate().any(|(index, layer)| {
        scene.effects[index + 1..]
            .iter()
            .any(|next| layer.can_merge_with(next))
    });
    if !merges {
        return composites;
    }

    let mut firsts: Vec<usize> = (0..scene.effects.len()).collect();
    let mut open: Option<usize> = None;
    for batch in scene.batches() {
        let wanted = scene.filtered(scene.batch_order(&batch));
        if let (Some(mut was), Some(now)) = (open, wanted)
            && was != now
        {
            while depths[was] > depths[now]
                && let Some(parent) = scene.effects[was].parent
            {
                was = parent;
            }
            if was != now && scene.effects[was].can_merge_with(&scene.effects[now]) {
                firsts[now] = firsts[was];
            }
        }
        open = wanted;
    }
    for (index, first) in firsts.iter().copied().enumerate() {
        if first != index {
            let clip = composites[index].1;
            composites[first].1 = composites[first].1.union(&clip);
        }
    }
    for (index, first) in firsts.into_iter().enumerate() {
        composites[index] = (first, composites[first].1);
    }
    composites
}

/// How far around the pixels it draws a blur reads, with a texel of its deepest level to spare
/// for the levels rounding out to whole texels.
fn margin(sigma: f32) -> ScaledPixels {
    let passes = BlurPasses::for_sigma(sigma);
    let texel = match passes {
        BlurPasses::Gaussian(_) => 1,
        BlurPasses::Pyramid(pyramid) => 1 << pyramid.levels,
    };
    passes.source_margin() + ScaledPixels(texel as f32)
}

/// Whether `layer` or one around it is moved or scaled as it is drawn.
fn moved(scene: &Scene, mut layer: Option<usize>) -> bool {
    while let Some(index) = layer {
        if scene.effects[index].filter.transforms() {
            return true;
        }
        layer = scene.effects[index].parent;
    }
    false
}

struct Changes<'a> {
    scene: &'a Scene,
    layout: &'a Layout,
    areas: Vec<(DrawOrder, Area)>,
    count: usize,
}

impl Changes<'_> {
    /// Notes where `was` and `now` differ, by `place`, which tells where a primitive is painted.
    fn compare<T: Copy>(&mut self, was: &[T], now: &[T], place: impl Fn(&T) -> (DrawOrder, Area)) {
        if self.count > MOST_CHANGES || same(was, now) {
            return;
        }
        let alike = |(was, now): &(&T, &T)| same(slice::from_ref(*was), slice::from_ref(*now));
        if was.len() == now.len() {
            for pair in was.iter().zip(now).filter(|pair| !alike(pair)) {
                for (order, area) in [place(pair.0), place(pair.1)] {
                    self.note(order, area);
                }
            }
            return;
        }
        let start = was.iter().zip(now).take_while(alike).count();
        let (was, now) = (&was[start..], &now[start..]);
        let end = (was.iter().rev())
            .zip(now.iter().rev())
            .take_while(alike)
            .count();
        for it in was[..was.len() - end].iter().chain(&now[..now.len() - end]) {
            let (order, area) = place(it);
            self.note(order, area);
        }
    }

    /// Notes the sprites that sample one of the `refilled` regions, which can look different
    /// while nothing about them changed.
    fn note_refilled(&mut self, refilled: &[Refilled]) {
        let scene = self.scene;
        for it in &scene.monochrome_sprites {
            if shows(refilled, &it.tile, it.bounds, &it.transformation) {
                let bounds = transformed(it.bounds, &it.transformation);
                self.note(it.order, bounds.intersect(&it.content_mask.bounds));
            }
        }
        for it in &scene.subpixel_sprites {
            if shows(refilled, &it.tile, it.bounds, &it.transformation) {
                let bounds = transformed(it.bounds, &it.transformation);
                self.note(it.order, bounds.intersect(&it.content_mask.bounds));
            }
        }
        for it in &scene.polychrome_sprites {
            if shows(refilled, &it.tile, it.bounds, &TransformationMatrix::unit()) {
                self.note(it.order, it.bounds.intersect(&it.content_mask.bounds));
            }
        }
    }

    /// Adds an area painted at `order`, carried out through the layers it was painted in. The
    /// layers are the same in both frames, so an order names the same one in either.
    fn note(&mut self, order: DrawOrder, area: Area) {
        if area.is_empty() {
            return;
        }
        self.count += 1;
        if self.count > MOST_CHANGES {
            return;
        }
        // Each layer on the way out adds what it makes of the area, and what it was given stays
        // too, since a backdrop in the layer reads that before the layer is clipped.
        let mut area = area.dilate(ScaledPixels(1.));
        self.areas.push((order, area));
        let mut layer = self.scene.filtered(order);
        while let Some(index) = layer {
            let effect = &self.scene.effects[index];
            let (_, shown) = self.layout.composites[index];
            area = match (effect.filter.transforms(), effect.filter.blurs()) {
                (true, _) => effect.destination_scissor_bounds(shown),
                (false, true) => area
                    .dilate(margin(effect.filter.blur))
                    .intersect(&shown.covered_pixels()),
                (false, false) => area.intersect(&shown.covered_pixels()),
            };
            if area.is_empty() {
                return;
            }
            self.areas.push((order, area));
            layer = effect.parent;
        }
    }
}

fn placed(path: &PaintedPath) -> (DrawOrder, Area) {
    (path.order(), path.bounds())
}

/// The smallest bounds that hold `bounds` once `matrix` moved them.
fn transformed(bounds: Area, matrix: &TransformationMatrix) -> Area {
    if *matrix == TransformationMatrix::unit() {
        return bounds;
    }
    let [[xx, xy], [yx, yy]] = matrix.rotation_scale;
    let [x, y] = matrix.translation;
    let corners = [
        bounds.origin,
        bounds.top_right(),
        bounds.bottom_left(),
        bounds.bottom_right(),
    ]
    .map(|corner| {
        Point::new(
            ScaledPixels(xx * corner.x.0 + xy * corner.y.0 + x),
            ScaledPixels(yx * corner.x.0 + yy * corner.y.0 + y),
        )
    });
    let low = corners
        .iter()
        .fold(corners[0], |low, corner| low.min(corner));
    let high = corners
        .iter()
        .fold(corners[0], |high, corner| high.max(corner));
    Bounds::from_corners(low, high)
}

/// Whether one of the `refilled` regions shows in a sprite that draws `tile` to `bounds`. On the
/// pixel grid at its own size it samples the tile alone, and otherwise a texel around it too,
/// which for a glyph can be the one next to it.
fn shows(
    refilled: &[Refilled],
    tile: &AtlasTile,
    bounds: Area,
    matrix: &TransformationMatrix,
) -> bool {
    let exact = bounds.size.width.0 == tile.bounds.size.width.0 as f32
        && bounds.size.height.0 == tile.bounds.size.height.0 as f32
        && bounds.origin.x.0.fract() == 0.
        && bounds.origin.y.0.fract() == 0.
        && *matrix == TransformationMatrix::unit();
    let sampled = match exact {
        true => tile.bounds,
        false => tile.bounds.dilate(DevicePixels(1)),
    };
    refilled
        .iter()
        .any(|(id, region)| *id == tile.texture_id && region.intersects(&sampled))
}

fn same<T: Copy>(was: &[T], now: &[T]) -> bool {
    // SAFETY: the scene's primitives are `repr(C)` plain data without padding, which the
    // renderer already uploads byte for byte.
    let bytes = |list: &[T]| unsafe {
        slice::from_raw_parts(list.as_ptr().cast::<u8>(), size_of_val(list))
    };
    was.len() == now.len() && bytes(was) == bytes(now)
}
