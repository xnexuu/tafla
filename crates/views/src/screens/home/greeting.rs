use gpui::prelude::*;
use gpui::{App, FontWeight, SharedString};
use i18n::t;
use ui::{ActiveTheme as _, Label, Text};

/// How tight the letters of the greeting stand.
const TIGHT: f32 = -0.035;

/// The hours the morning, the afternoon and the evening greeting start at.
const MORNING: i8 = 5;
const AFTERNOON: i8 = 12;
const EVENING: i8 = 18;

/// The part of the day the page greets the listener with. The hours after midnight still count
/// as the evening before.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Greeting {
    Morning,
    Afternoon,
    Evening,
}

impl Greeting {
    /// The greeting for the time on this computer's own clock.
    pub(super) fn now() -> Self {
        let now = jiff::Timestamp::now().to_zoned_datetime(jiff::tz::TimeZone::system());
        Self::at(now.hour())
    }

    fn at(hour: i8) -> Self {
        match hour {
            MORNING..AFTERNOON => Self::Morning,
            AFTERNOON..EVENING => Self::Afternoon,
            _ => Self::Evening,
        }
    }

    pub(super) fn label(self) -> SharedString {
        match self {
            Self::Morning => t!("home-greeting-morning"),
            Self::Afternoon => t!("home-greeting-afternoon"),
            Self::Evening => t!("home-greeting-evening"),
        }
    }
}

/// The greeting for now as the page's heading, `share` times the display size.
pub(super) fn heading(share: f32, cx: &App) -> impl IntoElement {
    Label::new(Greeting::now().label())
        .title()
        .heading("home-greeting", 1)
        .flex_shrink(1.)
        .min_w_0()
        .text_size(cx.theme().text(Text::Display) * share)
        .letter_spacing(TIGHT)
        .font_weight(FontWeight::EXTRA_BOLD)
}

#[cfg(test)]
mod tests {
    use super::Greeting;

    #[test]
    fn the_night_belongs_to_the_evening() {
        assert_eq!(Greeting::at(0), Greeting::Evening);
        assert_eq!(Greeting::at(4), Greeting::Evening);
        assert_eq!(Greeting::at(5), Greeting::Morning);
        assert_eq!(Greeting::at(12), Greeting::Afternoon);
        assert_eq!(Greeting::at(18), Greeting::Evening);
    }
}
