use crate::history::account_scope;
use crate::{Session, SessionState};

#[derive(Default)]
pub(crate) struct Accounts(Vec<String>);

impl Accounts {
    pub(crate) fn scope(&self, session: &Session) -> Option<String> {
        account_scope(session).or_else(|| match session.state() {
            SessionState::Offline(_) | SessionState::Restoring | SessionState::Authorizing(_) => {
                self.last_of(session.playback_slug()?).cloned()
            }
            _ => None,
        })
    }

    pub(crate) fn follow(&mut self, session: &Session) -> bool {
        let Some(live) = account_scope(session).filter(|live| self.0.first() != Some(live)) else {
            return false;
        };
        self.0.retain(|scope| *scope != live);
        self.0.insert(0, live);
        true
    }

    pub(crate) fn recall(&mut self, found: &[String]) {
        for scope in found {
            if !self.0.contains(scope) {
                self.0.push(scope.clone());
            }
        }
    }

    pub(crate) fn forget(&mut self) {
        self.0.clear();
    }

    pub(super) fn all(&self) -> &[String] {
        &self.0
    }

    fn last_of(&self, provider: &str) -> Option<&String> {
        self.0.iter().find(|scope| {
            scope
                .split_once(':')
                .is_some_and(|(slug, _)| slug == provider)
        })
    }
}

#[cfg(test)]
mod tests {
    use super::Accounts;

    #[test]
    fn an_offline_account_is_the_last_one_of_its_provider() {
        let mut accounts = Accounts::default();
        accounts.recall(&["local:local", "spotify:new"].map(str::to_owned));
        accounts.recall(&["spotify:new", "spotify:old"].map(str::to_owned));
        let last = |provider: &str| accounts.last_of(provider).map(String::as_str);
        assert_eq!(last("spotify"), Some("spotify:new"));
        assert_eq!(last("local"), Some("local:local"));
        assert_eq!(last("spot"), None);
        assert_eq!(accounts.all().len(), 3);
    }
}
