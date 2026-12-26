use gpui::{Context, EventEmitter};

use crate::Destination;

pub enum NavigationEvent {
    Moved(Destination),
}

pub struct Navigation {
    trail: Vec<Destination>,
    at: usize,
    /// The settings destination last on show, which opening settings again returns to.
    last_settings: Option<Destination>,
    returned: bool,
}

impl EventEmitter<NavigationEvent> for Navigation {}

impl Navigation {
    pub fn new(start: Destination) -> Self {
        Self {
            trail: vec![start],
            at: 0,
            last_settings: None,
            returned: false,
        }
    }

    pub fn current(&self) -> Destination {
        self.trail[self.at].clone()
    }

    fn beneath(&self) -> Option<usize> {
        self.trail[..self.at]
            .iter()
            .rposition(|entry| !entry.in_settings() && *entry != Destination::Fullscreen)
    }

    pub fn page(&self) -> Destination {
        let current = self.current();
        match current.in_settings() {
            true => self
                .beneath()
                .map_or(Destination::Home, |at| self.trail[at].clone()),
            false => current,
        }
    }

    pub fn close_settings(&mut self, cx: &mut Context<Self>) {
        if !self.current().in_settings() {
            return;
        }
        self.at = match self.beneath() {
            Some(at) => at,
            None => {
                self.trail.insert(0, Destination::Home);
                0
            }
        };
        self.arrive(cx);
    }

    pub fn returned(&self) -> bool {
        self.returned
    }

    pub fn can_go_back(&self) -> bool {
        self.at > 0
    }

    pub fn can_go_forward(&self) -> bool {
        self.at + 1 < self.trail.len()
    }

    pub fn go(&mut self, destination: Destination, cx: &mut Context<Self>) {
        if self.current() == destination {
            return;
        }

        let replacing = self.current() == Destination::Fullscreen;
        self.trail.truncate(self.at + 1);
        match replacing {
            true => self.trail[self.at] = destination,
            false => {
                self.trail.push(destination);
                self.at = self.trail.len() - 1;
            }
        }
        self.returned = false;
        self.arrive(cx);
    }

    pub fn back(&mut self, cx: &mut Context<Self>) {
        if !self.can_go_back() {
            return;
        }
        self.at -= 1;
        self.returned = true;
        self.arrive(cx);
    }

    /// Replaces the current page without leaving its stale destination in navigation history.
    pub fn replace(&mut self, destination: Destination, cx: &mut Context<Self>) {
        if self.current() == destination {
            return;
        }
        self.trail[self.at] = destination;
        self.returned = false;
        self.arrive(cx);
    }

    pub fn replace_page(&mut self, destination: Destination, cx: &mut Context<Self>) {
        if !self.current().in_settings() {
            return self.replace(destination, cx);
        }
        let Some(at) = self.beneath() else {
            return;
        };
        if self.trail[at] == destination {
            return;
        }
        self.trail[at] = destination;
        self.arrive(cx);
    }

    /// Returns from a drill-in to `parent`. Stepping back keeps the trail free of a parent,
    /// drill-in, parent loop when the page before shows the parent's settings tab, which also
    /// puts that tab back where it was scrolled to. Anywhere else the drill-in is replaced so Back
    /// does not reopen it.
    pub fn up(&mut self, parent: Destination, cx: &mut Context<Self>) {
        let tab = Destination::settings_tab;
        let before = self.at.checked_sub(1).map(|at| &self.trail[at]);
        match before.is_some_and(|before| {
            *before == parent || (tab(before).is_some() && tab(before) == tab(&parent))
        }) {
            true => self.back(cx),
            false => self.replace(parent, cx),
        }
    }

    /// Opens settings on the destination last shown there, or on General the first time.
    pub fn open_settings(&mut self, cx: &mut Context<Self>) {
        let destination = self
            .last_settings
            .clone()
            .unwrap_or_else(|| crate::SettingsTab::General.destination());
        self.go(destination, cx);
    }

    pub fn forward(&mut self, cx: &mut Context<Self>) {
        if !self.can_go_forward() {
            return;
        }
        self.at += 1;
        self.returned = true;
        self.arrive(cx);
    }

    fn arrive(&mut self, cx: &mut Context<Self>) {
        if self.current().in_settings() {
            self.last_settings = Some(self.current());
        }
        cx.emit(NavigationEvent::Moved(self.current()));
        cx.notify();
    }
}

#[cfg(test)]
mod tests {
    use gpui::{AppContext as _, TestAppContext};

    use super::Navigation;
    use crate::{Destination, EqualizerPage, SettingsPage};

    const GENERAL: Destination = Destination::Settings(SettingsPage::General);
    const LYRICS: Destination = Destination::Settings(SettingsPage::Lyrics);
    const EQUALIZER: Destination = Destination::Equalizer(EqualizerPage::Sound);

    #[gpui::test]
    fn closing_settings_returns_to_the_page_they_opened_from(cx: &mut TestAppContext) {
        let navigation = cx.new(|_| Navigation::new(Destination::Home));
        navigation.update(cx, |navigation, cx| {
            navigation.go(Destination::Radio, cx);
            navigation.go(GENERAL, cx);
            navigation.go(LYRICS, cx);
            navigation.go(EQUALIZER, cx);
            assert_eq!(navigation.page(), Destination::Radio);
            navigation.close_settings(cx);
            assert_eq!(navigation.current(), Destination::Radio);
            navigation.forward(cx);
            assert_eq!(navigation.current(), GENERAL);
            assert_eq!(navigation.page(), Destination::Radio);
        });
    }

    #[gpui::test]
    fn a_page_that_is_gone_is_replaced_beneath_open_settings(cx: &mut TestAppContext) {
        let navigation = cx.new(|_| Navigation::new(Destination::Home));
        navigation.update(cx, |navigation, cx| {
            navigation.go(Destination::Album("gone".into()), cx);
            navigation.go(GENERAL, cx);
            navigation.replace_page(Destination::Radio, cx);
            assert_eq!(navigation.current(), GENERAL);
            assert_eq!(navigation.page(), Destination::Radio);
            navigation.close_settings(cx);
            assert_eq!(navigation.current(), Destination::Radio);
            navigation.replace_page(Destination::History, cx);
            assert_eq!(navigation.current(), Destination::History);
            navigation.back(cx);
            assert_eq!(navigation.current(), Destination::Home);
        });
    }

    #[gpui::test]
    fn settings_the_app_started_on_stand_over_home(cx: &mut TestAppContext) {
        let navigation = cx.new(|_| Navigation::new(GENERAL));
        navigation.update(cx, |navigation, cx| {
            navigation.go(LYRICS, cx);
            assert_eq!(navigation.page(), Destination::Home);
            navigation.close_settings(cx);
            assert_eq!(navigation.current(), Destination::Home);
            assert!(!navigation.can_go_back());
            assert!(navigation.can_go_forward());
        });
    }

    #[gpui::test]
    fn settings_opened_from_fullscreen_stand_over_the_page_before_it(cx: &mut TestAppContext) {
        let navigation = cx.new(|_| Navigation::new(Destination::Radio));
        navigation.update(cx, |navigation, cx| {
            navigation.go(Destination::Fullscreen, cx);
            navigation.go(GENERAL, cx);
            assert_eq!(navigation.page(), Destination::Radio);
            navigation.close_settings(cx);
            assert_eq!(navigation.current(), Destination::Radio);
        });
    }

    #[gpui::test]
    fn a_page_come_back_to_is_told_from_one_opened_anew(cx: &mut TestAppContext) {
        let navigation = cx.new(|_| Navigation::new(Destination::Home));
        navigation.update(cx, |navigation, cx| {
            navigation.go(Destination::Radio, cx);
            assert!(!navigation.returned());
            navigation.back(cx);
            assert!(navigation.returned());
            navigation.forward(cx);
            assert!(navigation.returned());
            navigation.go(Destination::History, cx);
            assert!(!navigation.returned());
        });
    }
}
