use std::fmt;
use std::sync::Arc;

use anyhow::{Context as _, Result};
use gpui::{App, Task};
use reqwest::header::HeaderValue;

const VAULT_URL: &str = "tafla://openrouter-key";
const VAULT_USER: &str = "openrouter";
const SHORTEST: usize = 16;
const LONGEST: usize = 512;
const TAIL: usize = 4;

#[derive(Clone, PartialEq, Eq)]
pub(super) struct ApiKey(Arc<str>);

impl fmt::Debug for ApiKey {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("ApiKey(hidden)")
    }
}

impl ApiKey {
    pub(super) fn read(text: &str) -> Option<Self> {
        let text = text.trim();
        let whole = (SHORTEST..=LONGEST).contains(&text.len())
            && text.bytes().all(|byte| byte.is_ascii_graphic());
        whole.then(|| Self(text.into()))
    }

    pub(super) fn tail(&self) -> &str {
        &self.0[self.0.len() - TAIL..]
    }

    pub(super) fn header(&self) -> Option<HeaderValue> {
        let mut value = HeaderValue::from_str(&format!("Bearer {}", self.0)).ok()?;
        value.set_sensitive(true);
        Some(value)
    }
}

pub(super) trait Safe {
    fn read(&self, cx: &App) -> Task<Result<Option<ApiKey>>>;
    fn write(&self, key: &ApiKey, cx: &App) -> Task<Result<()>>;
    fn remove(&self, cx: &App) -> Task<Result<()>>;
}

pub(super) struct Vault;

impl Safe for Vault {
    fn read(&self, cx: &App) -> Task<Result<Option<ApiKey>>> {
        let read = cx.read_credentials(VAULT_URL);
        cx.background_executor().spawn(async move {
            let Some((_, kept)) = read.await.context("cannot read the key vault")? else {
                return Ok(None);
            };
            Ok(std::str::from_utf8(&kept).ok().and_then(ApiKey::read))
        })
    }

    fn write(&self, key: &ApiKey, cx: &App) -> Task<Result<()>> {
        cx.write_credentials(VAULT_URL, VAULT_USER, key.0.as_bytes())
    }

    fn remove(&self, cx: &App) -> Task<Result<()>> {
        let deleting = cx.delete_credentials(VAULT_URL);
        cx.spawn(async move |cx| {
            let read = async || cx.update(|cx| cx.read_credentials(VAULT_URL)).await;
            deleted(deleting.await, read).await
        })
    }
}

async fn deleted<T>(told: Result<()>, read: impl AsyncFnOnce() -> Result<Option<T>>) -> Result<()> {
    let Err(error) = told else {
        return Ok(());
    };
    match read().await {
        Ok(None) => Ok(()),
        Ok(Some(_)) | Err(_) => Err(error),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_key_shows_its_last_letters_and_nothing_else() {
        let key = ApiKey::read(" sk-or-v1-0123456789abcdef \n").unwrap();
        assert_eq!(key.tail(), "cdef");
        assert_eq!(format!("{key:?}"), "ApiKey(hidden)");
        let header = key.header().unwrap();
        assert!(!format!("{header:?}").contains("0123"));
        assert_eq!(header.to_str().unwrap(), "Bearer sk-or-v1-0123456789abcdef");
    }

    #[test]
    fn a_failed_deletion_is_a_failure_only_while_the_key_is_there() {
        let told = |told: Result<()>, held: Result<Option<()>>| {
            let done = deleted(told, async || held);
            futures::executor::block_on(done).is_ok()
        };
        let failed = || Err(anyhow::anyhow!("no such item"));
        assert!(told(Ok(()), Err(anyhow::anyhow!("busy"))));
        assert!(told(failed(), Ok(None)));
        assert!(!told(failed(), Ok(Some(()))));
        assert!(!told(failed(), Err(anyhow::anyhow!("busy"))));
    }

    #[test]
    fn what_cannot_be_a_key_is_not_taken_for_one() {
        for text in [
            "",
            "short",
            "sk-or-v1-0123 456789abcdef",
            "sk-or-v1-0123456789ąbcdef",
        ] {
            assert_eq!(ApiKey::read(text), None, "{text}");
        }
        assert_eq!(ApiKey::read(&"a".repeat(LONGEST + 1)), None);
    }
}
