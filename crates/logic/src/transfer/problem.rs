use std::fmt;

use anyhow::Error;
use music::{SignInFailure, SignInProblem, Throttled, trouble};

const SLOW_DOWN: &[&str] = &["stayed busy", "slowing down", "slow down", "quota"];

const BUSY_CODES: &[&str] = &["429", "503"];

const SIGNED_OUT: &[&str] = &["(401 unauthorized)", "answered 401", "status 401"];

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Problem {
    Busy,
    Offline,
    SignedOut,
    Refused,
}

impl Problem {
    pub fn of(error: &Error) -> Self {
        if error.is::<Throttled>() || error.chain().any(|cause| cause.is::<Throttled>()) {
            return Self::Busy;
        }
        let sign_in = error.downcast_ref::<SignInFailure>().or_else(|| {
            error
                .chain()
                .find_map(|cause| cause.downcast_ref::<SignInFailure>())
        });
        if let Some(SignInFailure(problem)) = sign_in {
            return match problem {
                SignInProblem::Network => Self::Offline,
                _ => Self::SignedOut,
            };
        }
        let reason = format!("{error:#}").to_lowercase();
        if trouble::offline(&reason) || trouble::timed_out(&reason) {
            return Self::Offline;
        }
        if SIGNED_OUT.iter().any(|sign| reason.contains(sign)) {
            return Self::SignedOut;
        }
        let coded = reason
            .split(|letter: char| !letter.is_ascii_alphanumeric())
            .any(|word| BUSY_CODES.contains(&word));
        let told = SLOW_DOWN.iter().any(|sign| reason.contains(sign));
        match trouble::busy(&reason) || coded || told {
            true => Self::Busy,
            false => Self::Refused,
        }
    }

    pub fn passes(self) -> bool {
        matches!(self, Self::Busy | Self::Offline)
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Halt {
    pub problem: Problem,
    pub detail: String,
}

impl Halt {
    pub fn of(error: &Error) -> Self {
        Self {
            problem: Problem::of(error),
            detail: format!("{error:#}"),
        }
    }

    pub(super) fn late() -> Self {
        Self {
            problem: Problem::Offline,
            detail: "the service did not answer in time".to_owned(),
        }
    }
}

impl fmt::Display for Halt {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{:?}: {}", self.problem, self.detail)
    }
}

impl std::error::Error for Halt {}
