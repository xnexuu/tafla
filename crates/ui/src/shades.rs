use gpui::{Hsla, Rgba, SharedString, black, white};
use i18n::t;

use crate::motion::mix;
use crate::theme::{LIFT_STEP, READABLE, Theme, ThemeOverrides, contrast, parse_color};

const LIT_MOST: f32 = 0.22;
const LIT_LEAST: f32 = 0.06;
const LIT_STEP: f32 = 0.02;
const SELECTED: f32 = 0.4;
const HOVER_STEP: f32 = 0.07;
const INK_SATURATION: f32 = 0.25;
const INK_DARK: f32 = 0.08;
const INK_LIGHT: f32 = 0.98;
const MUTED_SHARE: f32 = 0.32;
const EDGE_SHARE: f32 = 0.6;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum CoverStrength {
    Subtle,
    #[default]
    Regular,
    Strong,
}

impl CoverStrength {
    pub const ALL: [Self; 3] = [Self::Subtle, Self::Regular, Self::Strong];

    pub fn id(self) -> &'static str {
        match self {
            Self::Subtle => "subtle",
            Self::Regular => "regular",
            Self::Strong => "strong",
        }
    }

    pub fn from_id(id: &str) -> Self {
        Self::ALL
            .into_iter()
            .find(|strength| strength.id() == id)
            .unwrap_or_default()
    }

    pub fn label(self) -> SharedString {
        match self {
            Self::Subtle => t!("cover-strength-subtle"),
            Self::Regular => t!("cover-strength-regular"),
            Self::Strong => t!("cover-strength-strong"),
        }
    }

    pub fn share(self) -> f32 {
        match self {
            Self::Subtle => 0.45,
            Self::Regular => 1.,
            Self::Strong => 1.5,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Seed {
    Background,
    Panel,
    Text,
    Accent,
    Border,
}

impl Seed {
    pub const ALL: [Self; 5] = [
        Self::Background,
        Self::Panel,
        Self::Text,
        Self::Accent,
        Self::Border,
    ];
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Seeds {
    pub background: Hsla,
    pub panel: Hsla,
    pub text: Hsla,
    pub accent: Hsla,
    pub border: Hsla,
}

impl Seeds {
    pub fn get(&self, seed: Seed) -> Hsla {
        match seed {
            Seed::Background => self.background,
            Seed::Panel => self.panel,
            Seed::Text => self.text,
            Seed::Accent => self.accent,
            Seed::Border => self.border,
        }
    }

    pub fn set(&mut self, seed: Seed, color: Hsla) {
        let color = opaque(color);
        match seed {
            Seed::Background => self.background = color,
            Seed::Panel => self.panel = color,
            Seed::Text => self.text = color,
            Seed::Accent => self.accent = color,
            Seed::Border => self.border = color,
        }
    }

    pub fn reads(&self) -> bool {
        contrast(self.text, self.background) >= READABLE
            && contrast(self.text, self.panel) >= READABLE
    }

    pub fn readable(mut self) -> Self {
        let grounds = [self.background, self.panel];
        let weakest = |text: Hsla| {
            grounds
                .iter()
                .map(|&ground| contrast(text, ground))
                .fold(f32::INFINITY, f32::min)
        };
        let tinted = |l| Hsla {
            s: self.text.s.min(INK_SATURATION),
            l,
            ..self.text
        };
        let candidates = [tinted(INK_LIGHT), tinted(INK_DARK), white(), black()];
        self.text = candidates
            .into_iter()
            .find(|&text| weakest(text) >= READABLE)
            .unwrap_or_else(|| match weakest(white()) >= weakest(black()) {
                true => white(),
                false => black(),
            });
        self
    }
}

impl Theme {
    pub fn seeds(&self) -> Seeds {
        let page = opaque(self.background);
        Seeds {
            background: page,
            panel: opaque(page.blend(self.sidebar)),
            text: opaque(page.blend(self.foreground)),
            accent: opaque(page.blend(self.primary)),
            border: opaque(page.blend(self.border)),
        }
    }

    pub fn reseeded(&self, seeds: Seeds) -> Self {
        let was = self.seeds();
        let moved = |seed: Seed| write_hex(was.get(seed)) != write_hex(seeds.get(seed));
        let surfaces = [Seed::Background, Seed::Panel, Seed::Text]
            .into_iter()
            .any(moved);
        let mut theme = *self;

        if surfaces {
            theme = theme.resurfaced(seeds);
        }
        if moved(Seed::Border) || (surfaces && theme.is_dark() != self.is_dark()) {
            theme.border = seeds.border;
            theme.sidebar_border = seeds.border.opacity(EDGE_SHARE);
            theme.title_bar_border = seeds.border.opacity(EDGE_SHARE);
        }
        if surfaces || moved(Seed::Accent) {
            theme = theme.accented(seeds.accent);
            theme.own_accent = None;
        }
        theme
    }

    fn resurfaced(&self, seeds: Seeds) -> Self {
        let mut theme = *self;
        let text = seeds.text;
        theme.background = seeds.background;
        theme.sidebar = seeds.panel;
        theme.popover = seeds.panel;
        theme.foreground = text;
        theme.popover_foreground = text;
        theme.secondary = text.opacity(0.08);
        theme.secondary_hover = text.opacity(0.12);
        theme.secondary_active = text.opacity(0.18);
        theme.muted = text.opacity(0.22);
        theme.sidebar_accent = text.opacity(0.14);
        theme.table_hover = text.opacity(0.07);
        theme.table_active = text.opacity(0.14);
        theme.table_row_border = text.opacity(0.07);
        theme.table_head = seeds.panel.opacity(0.85);
        theme.muted_foreground = mix(text, seeds.background, MUTED_SHARE);

        let dark = theme.is_dark();
        if dark != self.is_dark() {
            let base = match dark {
                true => Self::dark(),
                false => Self::light(),
            };
            theme.danger = base.danger;
            theme.danger_foreground = base.danger_foreground;
            theme.danger_hover = base.danger_hover;
            theme.status_error = base.status_error;
            theme.status_success = base.status_success;
            theme.status_warning = base.status_warning;
            theme.status_info = base.status_info;
        }
        theme.muted_foreground = theme.readable_muted(dark);
        theme.table_head_foreground = theme.muted_foreground;
        theme
    }

    pub fn accented(mut self, accent: Hsla) -> Self {
        let accent = opaque(accent);
        self.own_accent = Some(accent);
        self.selection = self.selected_by(accent);
        self.table_active = self.lit_by(self.selection);
        self.primary = self.readable_accent(accent);
        self.primary_foreground = ink(self.primary);
        self.primary_hover = lifted(self.primary, self.primary_foreground);
        self.progress_bar = self.primary;
        self.table_active_border = self.primary;
        self
    }

    fn grounds(&self) -> [Hsla; 3] {
        let page = opaque(self.background);
        [
            page,
            opaque(page.blend(self.sidebar)),
            opaque(page.blend(self.popover)),
        ]
    }

    fn selected_by(&self, accent: Hsla) -> Hsla {
        let page = opaque(self.background);
        let mut pool = Hsla {
            l: match self.is_dark() {
                true => 0.44,
                false => 0.5,
            },
            ..accent
        };
        let step = match self.is_dark() {
            true => -LIFT_STEP,
            false => LIFT_STEP,
        };
        while contrast(self.foreground, page.blend(pool.opacity(SELECTED))) < READABLE
            && (0. ..=1.).contains(&(pool.l + step))
        {
            pool.l += step;
        }
        pool
    }

    fn lit_by(&self, pool: Hsla) -> Hsla {
        let mut alpha = LIT_MOST;
        let reads = |alpha: f32| {
            self.grounds().into_iter().all(|ground| {
                let row = ground.blend(pool.opacity(alpha));
                contrast(self.foreground, row) >= READABLE
                    && contrast(self.muted_foreground, row) >= READABLE
            })
        };
        while alpha - LIT_STEP >= LIT_LEAST && !reads(alpha) {
            alpha -= LIT_STEP;
        }
        pool.opacity(alpha)
    }

    pub fn accent_reads(&self) -> bool {
        self.accent_reads_as(self.primary)
    }

    fn accent_reads_as(&self, accent: Hsla) -> bool {
        self.grounds().into_iter().all(|ground| {
            let glass = match self.field {
                true => ground.blend(self.panel_fill()),
                false => ground,
            };
            [
                ground,
                glass,
                ground.blend(self.table_hover),
                ground.blend(self.table_active),
            ]
            .into_iter()
            .all(|fill| contrast(accent, fill) >= READABLE)
        })
    }

    fn readable_accent(&self, accent: Hsla) -> Hsla {
        let step = match self.is_dark() {
            true => LIFT_STEP,
            false => -LIFT_STEP,
        };
        let mut color = accent;
        while !self.accent_reads_as(color) && (0. ..=1.).contains(&(color.l + step)) {
            color.l += step;
        }
        color
    }
}

impl ThemeOverrides {
    pub fn of(theme: &Theme) -> Self {
        macro_rules! written {
            ($($field:ident),+ $(,)?) => {
                Self {
                    $($field: Some(write_hex(theme.$field)),)+
                    radius: None,
                    font_size: None,
                }
            };
        }

        written!(
            background,
            foreground,
            border,
            muted,
            overlay,
            overlay_foreground,
            muted_foreground,
            secondary,
            secondary_hover,
            secondary_active,
            primary,
            primary_foreground,
            primary_hover,
            danger,
            danger_foreground,
            danger_hover,
            popover,
            popover_foreground,
            progress_bar,
            selection,
            sidebar,
            sidebar_accent,
            sidebar_border,
            title_bar_border,
            table_head,
            table_head_foreground,
            table_row_border,
            table_hover,
            table_active,
            table_active_border,
            status_error,
            status_success,
            status_warning,
            status_info,
        )
    }
}

pub fn read_hex(text: &str) -> Option<Hsla> {
    let text = text.trim();
    let digits = text.strip_prefix('#').unwrap_or(text);
    if !digits.bytes().all(|byte| byte.is_ascii_hexdigit()) {
        return None;
    }
    match digits.len() {
        3 => {
            let doubled: String = digits.chars().flat_map(|digit| [digit, digit]).collect();
            parse_color(&doubled)
        }
        6 => parse_color(digits),
        _ => None,
    }
}

pub fn write_hex(color: Hsla) -> String {
    let Rgba { r, g, b, a } = color.to_rgb();
    let byte = |channel: f32| (channel.clamp(0., 1.) * 255.).round() as u8;
    match byte(a) {
        255 => format!("#{:02x}{:02x}{:02x}", byte(r), byte(g), byte(b)),
        alpha => format!("#{:02x}{:02x}{:02x}{alpha:02x}", byte(r), byte(g), byte(b)),
    }
}

fn opaque(color: Hsla) -> Hsla {
    Hsla { a: 1., ..color }
}

fn ink(fill: Hsla) -> Hsla {
    let tinted = |l| Hsla {
        h: fill.h,
        s: fill.s.min(INK_SATURATION),
        l,
        a: 1.,
    };
    let pick = |dark: Hsla, light: Hsla| match contrast(dark, fill) >= contrast(light, fill) {
        true => dark,
        false => light,
    };
    let soft = pick(tinted(INK_DARK), tinted(INK_LIGHT));
    match contrast(soft, fill) >= READABLE {
        true => soft,
        false => pick(black(), white()),
    }
}

fn lifted(fill: Hsla, ink: Hsla) -> Hsla {
    let away = match ink.l < fill.l {
        true => HOVER_STEP,
        false => -HOVER_STEP,
    };
    let moved = fill.l + away;
    let l = match (0. ..=1.).contains(&moved) {
        true => moved,
        false => fill.l - away,
    };
    Hsla { l, ..fill }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::theme::{Look, ThemeKind};
    use crate::{Rounding, RowSize};

    fn look(kind: ThemeKind, accent: Hsla) -> Look {
        Look {
            kind,
            rounding: Rounding::Subtle,
            font: 14.,
            rows: RowSize::default(),
            transparent: false,
            transparency: 0.,
            blur: false,
            blur_window: false,
            field: false,
            plain: false,
            tint: None,
            tint_secondary: None,
            wash: false,
            strength: CoverStrength::Regular,
            accent: Some(accent),
        }
    }

    fn every_accent() -> impl Iterator<Item = Hsla> {
        (0..24).flat_map(|hue| {
            [0., 0.35, 0.7, 1.].into_iter().flat_map(move |s| {
                [0., 0.2, 0.4, 0.5, 0.6, 0.8, 1.]
                    .into_iter()
                    .map(move |l| Hsla {
                        h: hue as f32 / 24.,
                        s,
                        l,
                        a: 1.,
                    })
            })
        })
    }

    #[test]
    fn any_accent_reads_on_every_look_and_carries_readable_text() {
        for accent in every_accent() {
            for kind in [ThemeKind::Dark, ThemeKind::Light] {
                for (field, plain) in [(false, false), (true, false), (false, true)] {
                    let theme = Theme::for_look(
                        Look {
                            field,
                            plain,
                            ..look(kind, accent)
                        },
                        &ThemeOverrides::default(),
                    );
                    let name = format!("{} {kind:?} {field} {plain}", write_hex(accent));
                    let page = opaque(theme.background);
                    assert!(theme.accent_reads(), "{name}: accent");
                    assert!(
                        contrast(theme.primary_foreground, theme.primary) >= READABLE,
                        "{name}: text on the accent"
                    );
                    assert!(
                        contrast(theme.primary_foreground, theme.primary_hover) >= READABLE,
                        "{name}: text on the hovered accent"
                    );
                    assert_ne!(
                        write_hex(theme.primary),
                        write_hex(theme.primary_hover),
                        "{name}: the hover shows"
                    );
                    for fill in [theme.selection.opacity(SELECTED), theme.table_active] {
                        assert!(
                            contrast(theme.foreground, page.blend(fill)) >= READABLE,
                            "{name}: text on a selection"
                        );
                    }
                    assert_eq!(theme.highlight(), theme.primary, "{name}");
                }
            }
        }
    }

    #[test]
    fn a_readable_accent_stays_as_picked() {
        let picked = read_hex("#4fc3a1").unwrap();
        let theme = Theme::for_look(look(ThemeKind::Dark, picked), &ThemeOverrides::default());
        assert_eq!(write_hex(theme.primary), "#4fc3a1");
        assert_eq!(theme.progress_bar, theme.primary);
        assert_eq!(theme.background, Theme::dark().background);
        assert_eq!(theme.foreground, Theme::dark().foreground);
    }

    #[test]
    fn no_accent_leaves_the_theme_as_it_was() {
        let plain = Theme::for_look(
            Look {
                accent: None,
                ..look(ThemeKind::Dark, black())
            },
            &ThemeOverrides::default(),
        );
        assert_eq!(
            ThemeOverrides::of(&plain),
            ThemeOverrides::of(&Theme::dark())
        );
        assert!(plain.own_accent.is_none());
    }

    #[test]
    fn hex_reads_back_as_written_and_refuses_the_rest() {
        for text in [
            "#000000", "#ffffff", "#1d4ed8", "#4fc3a1", "#e84a7f", "#7f7f80",
        ] {
            assert_eq!(write_hex(read_hex(text).unwrap()), text);
        }
        assert_eq!(write_hex(read_hex(" 0AF ").unwrap()), "#00aaff");
        for text in [
            "", "#", "#12", "#12345", "#1234567", "zielony", "#+12345", "ąę",
        ] {
            assert!(read_hex(text).is_none(), "{text}");
        }
    }

    #[test]
    fn untouched_seeds_keep_every_colour() {
        for theme in [Theme::dark(), Theme::light()] {
            let same = theme.reseeded(theme.seeds());
            assert_eq!(ThemeOverrides::of(&same), ThemeOverrides::of(&theme));
        }
    }

    #[test]
    fn a_new_accent_moves_only_what_wears_it() {
        let base = Theme::dark();
        let mut seeds = base.seeds();
        seeds.set(Seed::Accent, read_hex("#f08a24").unwrap());
        let theme = base.reseeded(seeds);
        assert_eq!(write_hex(theme.primary), "#f08a24");
        assert_eq!(theme.background, base.background);
        assert_eq!(theme.muted_foreground, base.muted_foreground);
        assert_eq!(theme.border, base.border);
        assert!(theme.own_accent.is_none());
    }

    #[test]
    fn a_dark_theme_turned_light_reads_throughout() {
        let mut seeds = Theme::dark().seeds();
        for (seed, hex) in [
            (Seed::Background, "#faf4e8"),
            (Seed::Panel, "#efe6d2"),
            (Seed::Accent, "#ffd84d"),
            (Seed::Border, "#c9bda3"),
        ] {
            seeds.set(seed, read_hex(hex).unwrap());
        }
        assert!(!seeds.reads(), "white text is left behind on paper");
        let seeds = seeds.readable();
        assert!(seeds.reads());

        let theme = Theme::dark().reseeded(seeds);
        assert!(!theme.is_dark());
        assert!(theme.accent_reads());
        for ground in theme.grounds() {
            assert!(contrast(theme.foreground, ground) >= READABLE);
            assert!(contrast(theme.muted_foreground, ground) >= READABLE);
        }
        assert_eq!(theme.status_error, Theme::light().status_error);
    }
}
