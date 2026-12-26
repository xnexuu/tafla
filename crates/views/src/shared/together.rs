use gpui::SharedString;
use i18n::t;
use state::Together;

pub(crate) fn blocked(together: Together, on: bool, names: &str) -> Option<SharedString> {
    match together {
        Together::Ready => None,
        Together::SignIn if on => Some(t!("all-services-sign-in", names = names)),
        Together::SignIn => Some(t!("all-services-sign-in-first", names = names)),
        Together::SwitchFirst => Some(t!("all-services-switch", names = names)),
        Together::Alone => Some(t!("all-services-alone")),
    }
}
