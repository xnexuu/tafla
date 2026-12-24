mod chrome;
mod mini_player;
mod root;
mod screens;
mod shared;
mod shells;
#[cfg(windows)]
mod tray_menu;

pub use chrome::ToastStack;
#[cfg(target_os = "macos")]
pub use chrome::{traffic_lights, traffic_lights_bar};
pub use mini_player::MiniPlayer;
pub use root::Root;
use screens::artist::ArtistView;
use screens::detail::DetailView;
use screens::folder::FolderView;
use screens::genre::GenreView;
use screens::history::HistoryView;
use screens::home::HomeView;
pub use screens::library::LibraryView;
pub use screens::login::LoginView;
use screens::releases::ReleasesView;
pub use screens::settings::SettingsView;
use screens::song::SongView;
use screens::user::UserView;
use shared::adaptive::Adaptive;
pub use shared::animation::install_covered_check;
use shells::fullscreen::FullscreenView;
#[cfg(windows)]
pub use tray_menu::{TrayChoice, TrayMenu};
