use std::fmt::Write as _;
use std::hint::black_box;
use std::path::PathBuf;

use anyhow::{Context as _, Result, anyhow};
use base64::Engine as _;
use base64::engine::general_purpose::URL_SAFE_NO_PAD;
use music::credentials;
use sha2::{Digest as _, Sha256};

const BYTES: usize = 32;
const FOLDER: &str = "phone-remote";

#[derive(Clone)]
pub(super) struct Token(String);

impl Token {
    pub(super) fn fresh() -> Result<Self> {
        Ok(Self(URL_SAFE_NO_PAD.encode(random::<BYTES>()?)))
    }

    fn read(text: &str) -> Option<Self> {
        let bytes = URL_SAFE_NO_PAD.decode(text).ok()?;
        (bytes.len() == BYTES).then(|| Self(text.to_owned()))
    }

    pub(super) fn text(&self) -> &str {
        &self.0
    }

    pub(super) fn matches(&self, offered: &str) -> bool {
        let ours = Sha256::digest(self.0.as_bytes());
        let theirs = Sha256::digest(offered.as_bytes());
        let apart = ours
            .iter()
            .zip(theirs.iter())
            .fold(0, |apart, (a, b)| black_box(apart | (a ^ b)));
        apart == 0
    }
}

#[derive(Clone)]
pub(super) struct TokenFile(Option<PathBuf>);

impl TokenFile {
    pub(super) fn standard() -> Self {
        Self(Some(credentials::dir(FOLDER).join(credentials::FILE)))
    }

    #[cfg(test)]
    pub(super) fn none() -> Self {
        Self(None)
    }

    #[cfg(test)]
    pub(super) fn at(path: PathBuf) -> Self {
        Self(Some(path))
    }

    pub(super) fn load(&self) -> Result<Token> {
        let kept = self
            .0
            .as_ref()
            .and_then(|path| std::fs::read_to_string(path).ok())
            .and_then(|text| Token::read(text.trim()));
        if let Some(token) = kept {
            return Ok(token);
        }
        let token = Token::fresh()?;
        self.save(&token);
        Ok(token)
    }

    pub(super) fn save(&self, token: &Token) -> bool {
        let Some(path) = &self.0 else {
            return true;
        };
        let kept = credentials::write(path, token.text().as_bytes());
        if let Err(error) = &kept {
            let cause = error.root_cause().downcast_ref::<std::io::Error>();
            log::warn!(
                "phone: cannot keep the pairing past this run: {:?}",
                cause.map(std::io::Error::kind)
            );
            credentials::remove(path);
        }
        kept.is_ok()
    }
}

pub(super) fn random<const N: usize>() -> Result<[u8; N]> {
    let mut bytes = [0; N];
    getrandom::fill(&mut bytes)
        .map_err(|error| anyhow!("{error}"))
        .context("cannot draw random bytes")?;
    Ok(bytes)
}

pub(super) fn hex(bytes: &[u8]) -> String {
    bytes.iter().fold(String::new(), |mut text, byte| {
        write!(text, "{byte:02x}").ok();
        text
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_the_whole_token_matches() {
        let token = Token::fresh().unwrap();
        let text = token.text().to_owned();

        assert!(token.matches(&text));
        assert!(!token.matches(""));
        assert!(!token.matches(&text[1..]));
        assert!(!token.matches(&format!("{text}=")));
        assert!(!token.matches(Token::fresh().unwrap().text()));
    }

    #[test]
    fn a_kept_token_reads_back_and_a_damaged_one_does_not() {
        let token = Token::fresh().unwrap();
        assert_eq!(Token::read(token.text()).unwrap().text(), token.text());
        assert!(Token::read("").is_none());
        assert!(Token::read("c2hvcnQ").is_none());
        assert!(Token::read(&"*".repeat(43)).is_none());
    }
}
