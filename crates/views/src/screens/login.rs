use crate::chrome::softened;
use crate::shared::device_code::device_code;
use crate::shared::marks::ProviderMark;
use crate::shared::popups::{AccountPicker, CookiePrompt, Credentials, CredentialsPrompt};
use gpui::accesskit::Role;
use gpui::prelude::*;
use gpui::{
    AnyElement, App, ClipboardItem, Context, Div, Entity, FontWeight, IntoElement, Pixels, Render,
    SharedString, Window, div, hsla, img, linear_color_stop, linear_gradient, px, relative, svg,
};
use i18n::t;
use music::{AccountChoices, SignIn, SignInPrompt};

use crate::shared::row_button::RowButton as _;
use crate::shared::sign_in::SignInChoice as _;
use state::{ProviderInfo, Session, SessionState, Sonora, Usage};
use ui::ActiveTheme as _;
use ui::Label;
use ui::{
    Button, Checkbox, Glass as _, Hint, Input, LEADING, Look, Modal, Scrollbar, Scroller, Text,
    Theme, ThemeKind, ThemeOverrides, Themed,
};

/// How wide the sign-in card stands, how round it is and the room inside it.
const CARD: Pixels = px(440.);
const CARD_RADIUS: Pixels = px(48.);
const CARD_PAD: Pixels = px(32.);
/// How much of the card is white, over whatever colours lie behind it, and how hard it blurs
/// them.
const CARD_FILL: f32 = 0.82;
const FROST: Pixels = px(40.);
/// The app icon over the headline.
const ICON: Pixels = px(92.);
/// The app icon as this platform shows it, registered by the binary's asset source.
const APP_ICON: &str = "brand/sonora.svg";
/// The headline's size as a share of the display size, its line height and how tight its letters
/// stand.
const HEADLINE: f32 = 1.2;
const HEADLINE_LEADING: f32 = 1.1;
const TIGHT: f32 = -0.035;
/// The provider the card offers first, with a button of its own.
const LEAD: ProviderMark = ProviderMark::Spotify;
/// A provider's mark in its row.
const MARK: Pixels = px(22.);
/// The space between two provider rows.
const ROW_GAP: Pixels = px(4.);
/// How tall the bands are where the provider list fades out at its ends when the window is
/// too short to show it whole.
const FADE: Pixels = px(16.);
/// How tall everything around the open provider list stands, in list rows, which grow with the
/// text the way it does. Each notice the card also shows takes one more. The list gets the rest
/// of the window, and never less than `LIST_LEAST` rows of it.
const AROUND: f32 = 8.5;
const LIST_LEAST: f32 = 2.;
/// How wide a sign-in choice or code dialog stands, as on the settings page.
const DIALOG: Pixels = px(420.);
/// How many buttons tall the sign-in choice stands, however few it lists.
const CHOICES: f32 = 3.;
/// The soft colours behind the card where no ambient field lies there: the ground from corner to
/// corner, then a wash from either side. Each is a hue, a saturation and an opacity, drawn at the
/// lightness `GROUND_LIGHT` or `GROUND_DARK` to suit the theme.
const GROUND: [(f32, f32, f32); 2] = [(0.72, 0.62, 1.), (0.06, 0.7, 1.)];
const WASHES: [(f32, (f32, f32, f32)); 2] = [(60., (0.49, 0.5, 0.75)), (245., (0.61, 0.75, 0.8))];
const GROUND_ANGLE: f32 = 160.;
const GROUND_LIGHT: f32 = 0.8;
const GROUND_DARK: f32 = 0.24;
/// Where along its way a wash has faded out.
const WASH_END: f32 = 0.65;

pub struct LoginView {
    session: Entity<Session>,
    usage: Entity<Usage>,
    secret: Entity<Input>,
    credentials: Credentials,
    credentials_for: Option<&'static str>,
    manual_secret: Option<(&'static str, &'static str)>,
    /// The provider whose sign-in methods are up in a dialog, with its name.
    choosing: Option<(&'static str, &'static str)>,
    /// Whether a method picked in that dialog is running, so the dialog closes once it settles.
    choice_running: bool,
    /// Whether the listener opened the other ways in under the first provider's button.
    others: bool,
    scrollbar: Entity<Scrollbar>,
}

/// The sign-in card, built only as it is laid out, so everything in it reads the light theme it
/// wears rather than the window's.
#[derive(IntoElement)]
struct LoginCard(Entity<LoginView>);

impl RenderOnce for LoginCard {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        self.0.update(cx, |view, cx| view.card(window, cx))
    }
}

impl LoginView {
    pub fn new(session: Entity<Session>, cx: &mut Context<Self>) -> Self {
        cx.observe(&session, |_, _, cx| cx.notify()).detach();
        let usage = Sonora::global(cx).usage.clone();
        cx.observe(&usage, |_, _, cx| cx.notify()).detach();
        Self {
            session,
            usage,
            secret: cx.new(|cx| Input::new("login-cookie-hint", cx)),
            credentials: Credentials::new(cx),
            credentials_for: None,
            manual_secret: None,
            choosing: None,
            choice_running: false,
            others: false,
            scrollbar: cx.new(|_| Scrollbar::inset()),
        }
    }

    fn acted(&self, cx: &mut Context<Self>) {
        self.usage.update(cx, |usage, cx| usage.report(cx));
    }

    fn consent(&self, cx: &mut Context<Self>) -> impl IntoElement {
        let checked = self.usage.read(cx).consented();
        Checkbox::new("usage-consent", checked)
            .label(t!("login-usage-consent"))
            .text_color(cx.theme().muted_foreground)
            .on_click(cx.listener(move |this, _, _, cx| {
                this.usage
                    .update(cx, |usage, cx| usage.consent(!checked, cx));
            }))
    }

    fn abandon(&mut self, cx: &mut Context<Self>) {
        self.acted(cx);
        self.clear_secret(cx);
        self.clear_credentials(cx);
        self.session
            .update(cx, |session, cx| session.cancel_sign_in(cx));
    }

    fn open_credentials(&mut self, slug: &'static str, cx: &mut Context<Self>) {
        self.acted(cx);
        self.credentials_for = Some(slug);
        cx.notify();
    }

    fn clear_credentials(&mut self, cx: &mut Context<Self>) {
        self.credentials_for = None;
        self.credentials.clear(cx);
    }

    fn clear_secret(&mut self, cx: &mut Context<Self>) {
        self.manual_secret = None;
        self.secret.update(cx, |input, cx| input.set_text("", cx));
    }

    fn abandon_credentials(&mut self, cx: &mut Context<Self>) {
        self.acted(cx);
        self.clear_credentials(cx);
        cx.notify();
    }

    fn submit_credentials(&mut self, cx: &mut Context<Self>) {
        let Some(slug) = self.credentials_for else {
            return;
        };
        let Some(method) = self.credentials.filled(slug, false, cx) else {
            return;
        };
        self.clear_credentials(cx);
        self.start(slug, method, cx);
    }

    fn start(&mut self, slug: &'static str, method: SignIn, cx: &mut Context<Self>) {
        self.acted(cx);
        self.manual_secret = None;
        self.session
            .update(cx, |session, cx| session.sign_in(slug, method, cx));
    }

    fn start_manual(&mut self, slug: &'static str, provider: &'static str, cx: &mut Context<Self>) {
        self.acted(cx);
        self.manual_secret = Some((slug, provider));
        let hint = CookiePrompt::hint(slug);
        self.secret.update(cx, |input, cx| input.set_hint(hint, cx));
        self.session
            .update(cx, |session, cx| session.sign_in_with_cookies(slug, cx));
    }

    fn submit_secret(&mut self, cx: &mut Context<Self>) {
        let text = self.secret.read(cx).text().to_string();
        if text.trim().is_empty() {
            return;
        }
        self.acted(cx);
        self.clear_secret(cx);
        self.session
            .update(cx, |session, cx| session.submit_input(text, cx));
    }

    /// Starts a sign-in the way the provider asks for it, as the settings page does. One method
    /// goes straight through, a server asks for its address and credentials, and anything with
    /// a choice to make puts the choice up in a dialog.
    fn pick(&mut self, slug: &'static str, cx: &mut Context<Self>) {
        let Some(info) = self
            .session
            .read(cx)
            .providers()
            .find(|info| info.slug == slug)
        else {
            return;
        };
        let methods = SignIn::offered(&info.options, false);
        let buttons: usize = methods
            .iter()
            .map(|method| method.buttons(info.web_sign_in))
            .sum();
        match methods.as_slice() {
            [SignIn::Credentials { .. }] => self.open_credentials(slug, cx),
            [SignIn::Secret] if buttons == 1 => self.start_manual(slug, info.name, cx),
            [method] if buttons == 1 => self.start(slug, method.clone(), cx),
            [] => {}
            _ => {
                self.acted(cx);
                self.choosing = Some((slug, info.name));
                cx.notify();
            }
        }
    }

    fn close_choice(&mut self, cx: &mut Context<Self>) {
        self.choosing = None;
        self.choice_running = false;
        cx.notify();
    }

    /// The Sonora icon, the headline and the line under it saying how signing in goes or what the
    /// screen is waiting on. The open provider list takes the icon's room.
    fn welcome(&self, status: SharedString, icon: bool, cx: &App) -> impl IntoElement {
        let theme = cx.theme();
        div()
            .flex()
            .flex_col()
            .items_center()
            .gap_4()
            .when(icon, |this| this.child(img(APP_ICON).size(ICON)))
            .child(
                Label::new(t!("login-headline"))
                    .title()
                    .heading("login-title", 1)
                    .w_full()
                    .text_center()
                    .text_size(theme.text(Text::Display) * HEADLINE)
                    .line_height(relative(HEADLINE_LEADING))
                    .letter_spacing(TIGHT)
                    .font_weight(FontWeight::EXTRA_BOLD),
            )
            .child(
                div()
                    .id("login-status")
                    .role(Role::Status)
                    .aria_label(status.clone())
                    .w_full()
                    .text_center()
                    .line_height(relative(LEADING))
                    .text_size(theme.text(Text::Heading))
                    .text_color(theme.muted_foreground)
                    .child(status),
            )
    }

    /// Starts signing in to a provider, or calls off the sign-in it is `busy` with.
    fn press(&mut self, slug: &'static str, busy: bool, cx: &mut Context<Self>) {
        match busy {
            true => self.abandon(cx),
            false => self.pick(slug, cx),
        }
    }

    /// The button of the provider the card offers first, the width of the card.
    fn lead(
        &self,
        info: &ProviderInfo,
        pending: bool,
        waiting: bool,
        cx: &mut Context<Self>,
    ) -> Button {
        let slug = info.slug;
        let busy = waiting && info.pending;
        let theme = *cx.theme();
        Button::new(SharedString::from(format!("login-{slug}")))
            .label(match busy {
                true => t!("common-cancel"),
                false => t!("login-connect-spotify"),
            })
            .primary()
            .large()
            .w_full()
            .h(theme.metrics.list_row)
            .rounded_full()
            .text_size(theme.text(Text::Heading))
            .disabled(pending && !busy)
            .on_click(cx.listener(move |this, _, _, cx| this.press(slug, busy, cx)))
    }

    /// The quiet button that shows and hides the other ways in.
    fn toggle(&self, open: bool, cx: &mut Context<Self>) -> Button {
        Button::new("login-others")
            .ghost()
            .label(t!("login-other-services"))
            .trailing(match open {
                true => "icons/chevron-up.svg",
                false => "icons/chevron-down.svg",
            })
            .expanded(open)
            .on_click(cx.listener(move |this, _, _, cx| {
                this.others = !open;
                cx.notify();
            }))
    }

    /// The providers as plain ghost buttons the width of the card: the mark, muted until the
    /// pointer brings out its brand, the name with a hint when it says little alone, and what a
    /// click does. The list stands no taller than `room`, and past that it scrolls and fades at
    /// whichever end has more.
    fn rows(
        &self,
        providers: &[ProviderInfo],
        pending: bool,
        waiting: bool,
        room: Pixels,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let theme = *cx.theme();
        let count = providers.len();
        let rows = providers.iter().enumerate().map(|(index, info)| {
            let slug = info.slug;
            let busy = waiting && info.pending;
            let group = SharedString::from(format!("login-row-{slug}"));
            let brand = ProviderMark::of(slug).brand(cx);
            let mark = svg()
                .path(icons::path(ProviderMark::of(slug).logo()))
                .size(MARK)
                .flex_none()
                .text_color(theme.muted_foreground)
                .group_hover(group.clone(), move |style| style.text_color(brand));
            let detail = match busy {
                true => t!("common-cancel"),
                false => SignIn::offer(&info.options),
            };
            let hint = ProviderMark::of(slug)
                .hint()
                .map(|words| Hint::new(SharedString::from(format!("login-hint-{slug}")), words));
            Button::new(SharedString::from(format!("login-{slug}")))
                .group(group)
                .leading(mark)
                .label(info.name)
                .when_some(hint, |this, hint| this.beside(hint))
                .detail(detail)
                .drill(cx)
                .disabled(pending && !busy)
                .aria_position_in_set(index + 1)
                .aria_size_of_set(count)
                .on_click(cx.listener(move |this, _, _, cx| this.press(slug, busy, cx)))
                .into_any_element()
        });
        // The list stands as tall as its rows, a definite height the scroller can fill.
        let tall = theme.metrics.list_row * count as f32 + ROW_GAP * count.saturating_sub(1) as f32;
        div()
            .id("login-providers")
            .role(Role::List)
            .aria_label(t!("login-providers"))
            .flex()
            .flex_col()
            .flex_none()
            .w_full()
            .h(tall.min(room))
            .child(
                Scroller::new("login-providers-scroll", &self.scrollbar)
                    .fade_ends(FADE)
                    .flex()
                    .flex_col()
                    .gap(ROW_GAP)
                    .px_3()
                    .children(rows),
            )
            .into_any_element()
    }

    /// Plays only the music folders, without any streaming account. With no folder chosen yet
    /// it asks for one first, and a cancelled picker leaves the screen as it was.
    fn offline(&self, pending: bool, cx: &mut Context<Self>) -> Button {
        Button::new("login-offline")
            .label(t!("login-offline-use"))
            .icon(crate::shared::blend::LOCAL_MARK)
            .outline()
            .w_full()
            .rounded_full()
            .disabled(pending)
            .on_click(cx.listener(|this, _, _, cx| {
                this.acted(cx);
                match this.session.read(cx).local_paths().is_empty() {
                    true => crate::shared::local::choose_offline_folder(|_| {}, cx),
                    false => this.session.update(cx, |session, cx| session.use_local(cx)),
                }
            }))
    }

    fn url_prompt(&self, url: String) -> impl IntoElement {
        Button::new("copy-login-url")
            .icon("icons/copy.svg")
            .label(t!("menu-copy-link"))
            .outline()
            .small()
            .on_click(move |_, _, cx| {
                cx.write_to_clipboard(ClipboardItem::new_string(url.clone()));
            })
    }

    /// The choice of sign-in methods, for a provider that has more than one, the same dialog
    /// the settings page puts up.
    fn choice_prompt(
        &self,
        slug: &'static str,
        provider: &'static str,
        cx: &mut Context<Self>,
    ) -> impl IntoElement {
        let theme = *cx.theme();
        let pending = self.session.read(cx).is_pending();
        let info = self
            .session
            .read(cx)
            .providers()
            .find(|info| info.slug == slug);
        let web_sign_in = info.as_ref().is_some_and(|info| info.web_sign_in);
        let buttons = SignIn::offered(&info.map(|info| info.options).unwrap_or_default(), false)
            .into_iter()
            .flat_map(|method| {
                self.method_buttons(slug, provider, method, web_sign_in, pending, cx)
            })
            .collect::<Vec<_>>();

        Modal::new(
            "login-sign-in-prompt",
            t!("login-choose-title", provider = provider),
        )
        .w(DIALOG)
        .close_button()
        .detail(t!("login-choose-detail", provider = provider))
        .child(
            div()
                .flex()
                .flex_col()
                .justify_center()
                .gap_3()
                .w_full()
                .min_h(theme.metrics.control * CHOICES)
                .children(
                    buttons
                        .into_iter()
                        .map(|button| div().w_full().child(button)),
                ),
        )
        .on_dismiss(cx.listener(|this, _, _, cx| {
            if this.choice_running {
                this.abandon(cx);
            }
            this.close_choice(cx);
        }))
    }

    /// The buttons that start one sign-in method. A cookie sign-in yields the browser window
    /// only where a backend can draw one, and always the manual paste beside it.
    fn method_buttons(
        &self,
        slug: &'static str,
        provider: &'static str,
        method: SignIn,
        web_sign_in: bool,
        pending: bool,
        cx: &mut Context<Self>,
    ) -> Vec<AnyElement> {
        let mut buttons = Vec::new();
        if matches!(method, SignIn::Anonymous) {
            buttons.push(
                Button::new(SharedString::from(format!("sign-in-{slug}-guest")))
                    .label(t!("login-guest-use"))
                    .icon("icons/hat-glasses.svg")
                    .outline()
                    .disabled(pending)
                    .on_click(cx.listener(move |this, _, _, cx| {
                        this.choice_running = true;
                        this.start(slug, SignIn::Anonymous, cx);
                    }))
                    .into_any_element(),
            );
            return buttons;
        }
        let manual = matches!(method, SignIn::Secret);
        if !manual || web_sign_in {
            let id = match &method {
                SignIn::Secret => format!("sign-in-{slug}-cookies"),
                SignIn::Credentials { .. } => format!("sign-in-{slug}-server"),
                _ => format!("sign-in-{slug}"),
            };
            buttons.push(
                Button::new(SharedString::from(id))
                    .label(t!("login-sign-in", provider = provider))
                    .primary()
                    .disabled(pending)
                    .on_click(cx.listener(move |this, _, _, cx| {
                        this.choice_running = true;
                        match &method {
                            SignIn::Credentials { .. } => this.open_credentials(slug, cx),
                            method => this.start(slug, method.clone(), cx),
                        }
                    }))
                    .into_any_element(),
            );
        }
        if manual {
            buttons.push(
                Button::new(SharedString::from(format!("sign-in-{slug}-cookies-manual")))
                    .label(t!("login-connect-cookies"))
                    .secondary()
                    .disabled(pending)
                    .on_click(cx.listener(move |this, _, _, cx| {
                        this.choice_running = true;
                        this.start_manual(slug, provider, cx);
                    }))
                    .into_any_element(),
            );
        }
        buttons
    }

    /// The code a device sign-in is waiting on. Closing the dialog cancels the sign-in.
    fn code_prompt(&self, code: String, url: String, cx: &mut Context<Self>) -> impl IntoElement {
        Modal::new("login-code-prompt", t!("login-device-code", url = &url))
            .w(DIALOG)
            .close_button()
            .detail(t!("login-authorizing"))
            .child(device_code(code, cx))
            .action(
                Button::new("login-cancel-code")
                    .ghost()
                    .label(t!("common-cancel"))
                    .on_click(cx.listener(|this, _, _, cx| this.abandon(cx))),
            )
            .on_dismiss(cx.listener(|this, _, _, cx| this.abandon(cx)))
    }

    fn account_modal(&self, accounts: AccountChoices, cx: &mut Context<Self>) -> impl IntoElement {
        AccountPicker::new(accounts)
            .on_pick(cx.listener(|this, id: &SharedString, _, cx| {
                this.acted(cx);
                let id = id.to_string();
                this.session
                    .update(cx, |session, cx| session.submit_input(id, cx));
            }))
            .on_cancel(cx.listener(|this, _, _, cx| this.abandon(cx)))
    }

    fn credentials_prompt(&self, cx: &mut Context<Self>) -> impl IntoElement {
        CredentialsPrompt::new(&self.credentials)
            .provider(self.credentials_for.unwrap_or("subsonic"))
            .on_submit(cx.listener(|this, _, _, cx| this.submit_credentials(cx)))
            .on_cancel(cx.listener(|this, _, _, cx| this.abandon_credentials(cx)))
    }

    fn secret_prompt(
        &self,
        slug: &'static str,
        provider: &'static str,
        cx: &mut Context<Self>,
    ) -> impl IntoElement {
        CookiePrompt::new(slug, provider, self.secret.clone())
            .on_submit(cx.listener(|this, _, _, cx| this.submit_secret(cx)))
            .on_cancel(cx.listener(|this, _, _, cx| this.abandon(cx)))
    }

    /// The providers the screen offers, each once: through the account that is signing in or
    /// failed to, else the first one listed.
    fn offered(&self, cx: &App) -> Vec<ProviderInfo> {
        let mut providers: Vec<ProviderInfo> = Vec::new();
        for info in self.session.read(cx).providers() {
            match providers.iter().position(|shown| shown.kind == info.kind) {
                Some(at) if info.pending || info.error.is_some() => providers[at] = info,
                Some(_) => {}
                None => providers.push(info),
            }
        }
        providers
    }

    /// The provider and name of the cookie paste that is up, while the sign-in asks for one.
    fn pasting(&self, state: &SessionState) -> Option<(&'static str, &'static str)> {
        self.manual_secret
            .filter(|_| matches!(state, SessionState::Authorizing(Some(SignInPrompt::Secret))))
    }

    /// The card: the first provider's button, and under it the other providers and the offline
    /// way in, folded away until they are asked for. They stand open where the first provider is
    /// not on offer, and while one of them is signing in.
    fn card(&mut self, window: &mut Window, cx: &mut Context<Self>) -> AnyElement {
        let theme = *cx.theme();
        let state = self.session.read(cx).state().clone();
        let pending = self.session.read(cx).is_pending();
        let asking = self.usage.read(cx).asking();
        let mut providers = self.offered(cx);
        let failure = providers.iter().find_map(|info| info.error.clone());
        let lead = providers
            .iter()
            .position(|info| ProviderMark::of(info.slug) == LEAD)
            .map(|at| providers.remove(at));
        let waiting = match &state {
            SessionState::Authorizing(prompt) => {
                self.pasting(&state).is_none()
                    && !matches!(prompt, Some(SignInPrompt::Accounts(..)))
            }
            _ => false,
        };
        let forced = lead.is_none() || (waiting && providers.iter().any(|info| info.pending));
        let open = self.others || forced;

        let status = match &state {
            SessionState::SignedOut
            | SessionState::Offline(_)
            | SessionState::Failed(_)
            | SessionState::Authorizing(Some(SignInPrompt::Accounts(_))) => match lead {
                Some(_) => t!("login-spotify-detail"),
                None => t!("login-welcome-detail"),
            },
            SessionState::Restoring => t!("login-restoring"),
            SessionState::Authorizing(_) => t!("login-authorizing"),
            SessionState::SignedIn(profile) => t!("login-signed-in", name = &profile.display_name),
        };
        let url = match state {
            SessionState::Authorizing(Some(SignInPrompt::Url(url))) => Some(url),
            _ => None,
        };

        let row = theme.metrics.list_row;
        let notices = [failure.is_some(), url.is_some(), asking]
            .into_iter()
            .filter(|shown| *shown)
            .count();
        let room =
            (window.viewport_size().height - row * (AROUND + notices as f32)).max(row * LIST_LEAST);

        div()
            .flex()
            .flex_col()
            .flex_none()
            .items_center()
            .gap_4()
            .w(CARD)
            .max_w_full()
            .p(CARD_PAD)
            .rounded(softened(CARD_RADIUS, cx))
            .panel_surface(cx)
            .bg(theme.panel_fill().alpha(CARD_FILL))
            .backdrop_blur(FROST)
            .shadow_lg()
            .text_color(theme.foreground)
            .child(self.welcome(status, !open, cx))
            .when_some(failure, |this, failure| {
                this.child(crate::shared::trouble::trouble(failure, true, cx))
            })
            .when_some(url, |this, url| this.child(self.url_prompt(url)))
            .when_some(lead, |this, info| {
                this.child(self.lead(&info, pending, waiting, cx))
                    // nothing to fold away while the list has to stay open
                    .when(!forced, |this| this.child(self.toggle(open, cx)))
            })
            .when(open, |this| {
                this.child(self.rows(&providers, pending, waiting, room, cx))
                    .child(self.offline(pending, cx))
            })
            .when(asking, |this| this.child(self.consent(cx)))
            .into_any_element()
    }
}

impl Render for LoginView {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let state = self.session.read(cx).state().clone();
        if self.choice_running && !self.session.read(cx).is_pending() {
            self.choosing = None;
            self.choice_running = false;
        }
        let manual_secret = self.pasting(&state);
        let prompt = match state {
            SessionState::Authorizing(prompt) => prompt,
            _ => None,
        };
        let (accounts, code) = match prompt {
            Some(SignInPrompt::Accounts(accounts)) => (Some(accounts), None),
            Some(SignInPrompt::Code { code, url }) => (None, Some((code, url))),
            _ => (None, None),
        };

        // only one dialog is ever up: a prompt the sign-in raised hides the choice behind it
        let taken = accounts.is_some()
            || code.is_some()
            || manual_secret.is_some()
            || self.credentials_for.is_some();
        let choosing = self.choosing.filter(|_| !taken);
        let theme = *cx.theme();

        #[cfg(any(target_os = "linux", target_os = "freebsd"))]
        let radius = crate::chrome::window_radius(Sonora::global(cx).settings.read(cx), cx, window);
        #[cfg(not(any(target_os = "linux", target_os = "freebsd")))]
        let radius: Option<Pixels> = None;
        let _ = window;

        div()
            .id("login")
            .relative()
            .size_full()
            .overflow_hidden()
            .when_some(radius, |this, radius| this.rounded(radius))
            // the ambient field stays off this screen, so the backdrop is always its own
            .map(|this| {
                this.children(backdrop(theme.is_dark(), radius))
            })
            // A window too short for the card scrolls it.
            .child(
                div()
                    .id("login-page")
                    .absolute()
                    .inset_0()
                    .overflow_y_scroll()
                    .child(
                        div()
                            .flex()
                            .flex_col()
                            .items_center()
                            .justify_center()
                            .w_full()
                            .min_h_full()
                            .p(theme.metrics.pad)
                            .pt(theme.metrics.title_bar)
                            .child(Themed::new(paper(cx), LoginCard(cx.entity()))),
                    ),
            )
            .when_some(manual_secret, |this, (slug, provider)| {
                this.child(self.secret_prompt(slug, provider, cx).into_any_element())
            })
            .when(self.credentials_for.is_some(), |this| {
                this.child(self.credentials_prompt(cx).into_any_element())
            })
            .when_some(accounts, |this, accounts| {
                this.child(self.account_modal(accounts, cx).into_any_element())
            })
            .when_some(code, |this, (code, url)| {
                this.child(self.code_prompt(code, url, cx).into_any_element())
            })
            .when_some(choosing, |this, (slug, provider)| {
                this.child(self.choice_prompt(slug, provider, cx).into_any_element())
            })
    }
}

/// The light theme the card wears whatever the window does, with the listener's own radius and
/// text size.
fn paper(cx: &App) -> Theme {
    let settings = Sonora::global(cx).settings.read(cx);
    let overrides = settings.theme_overrides();
    let look = Look {
        kind: ThemeKind::Light,
        ..settings.look()
    };
    Theme::for_look(
        look,
        &ThemeOverrides {
            radius: overrides.radius,
            font_size: overrides.font_size,
            ..ThemeOverrides::default()
        },
    )
}

/// The layers of soft colour behind the card, deep under a dark theme and pale under a light one,
/// so the window controls over them read either way.
fn backdrop(dark: bool, radius: Option<Pixels>) -> Vec<Div> {
    let light = match dark {
        true => GROUND_DARK,
        false => GROUND_LIGHT,
    };
    let color = |(hue, saturation, opacity): (f32, f32, f32)| hsla(hue, saturation, light, opacity);
    let [from, to] = GROUND.map(color);
    let ground = linear_gradient(
        GROUND_ANGLE,
        linear_color_stop(from, 0.),
        linear_color_stop(to, 1.),
    );
    let washes = WASHES.map(|(angle, wash)| {
        let wash = color(wash);
        linear_gradient(
            angle,
            linear_color_stop(wash, 0.),
            linear_color_stop(wash.opacity(0.), WASH_END),
        )
    });

    std::iter::once(ground)
        .chain(washes)
        .map(|layer| {
            div()
                .absolute()
                .inset_0()
                .when_some(radius, |this, radius| this.rounded(radius))
                .bg(layer)
        })
        .collect()
}
