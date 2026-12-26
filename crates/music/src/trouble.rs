/// The fragments a failure carries when the host was never reached. They come from the
/// transports the providers actually use: reqwest and hyper build the first few, the resolver
/// and libc the middle ones, and the providers' own messages the last.
const LOST: &[&str] = &[
    "error sending request",
    "error trying to connect",
    "connection refused",
    "connection reset",
    "connection closed",
    "connection aborted",
    "connection timed out",
    "connect timeout",
    "network is unreachable",
    "network is down",
    "host is unreachable",
    "no route to host",
    "dns error",
    "failed to lookup address",
    "name resolution",
    "nodename nor servname",
    "no such host",
    "operation timed out",
    "request timed out",
    "timed out",
    "os error 101",
    "os error 110",
    "os error 113",
    "could not be reached",
    "could not reach",
    "unreachable",
    "offline",
];

const UNSENT: &str = "error sending request";

/// The fragments a failure carries when the host never answered in time. Windows says neither
/// "timed out" nor its code in words, so its own phrasing and error number are here too.
const SLOW: &[&str] = &[
    "timed out",
    "timeout",
    "deadline has elapsed",
    "did not properly respond",
    "os error 10060",
];

/// The fragments a failure carries when the provider is shedding load or rate limiting the
/// account. Apple's own wrapper says its gateway is busy, and the HTTP stacks spell 429 and 503
/// out by their reason phrases.
const BUSY: &[&str] = &[
    "gateway is busy",
    "too many requests",
    "rate limit",
    "rate-limit",
    "ratelimit",
    "service unavailable",
];

const DOWN: &[&str] = &[
    "http status server error",
    "internal server error",
    "bad gateway",
    "gateway timeout",
    "request timeout",
    "unknown status code",
    "with no json",
];

/// The fragment a failure carries when the provider refuses the network itself. Both
/// `ytmusic::NetworkBlocked` and `SignInProblem::Blocked` say it.
const BLOCKED: &str = "refuses requests from this network";

const CHALLENGED: &str = "anti-bot check wants";

const TURNED_AWAY: &str = "anti-bot check refused";

/// Whether a failure reads as a lost connection rather than something the provider refused.
/// Every provider flattens its errors into one line before a screen sees them, so this matches
/// the reason's text and never inspects the error chain.
pub fn offline(reason: &str) -> bool {
    let reason = reason.to_lowercase();
    LOST.iter().any(|fragment| reason.contains(fragment))
}

/// Whether a failure reads as a host that never answered in time, which is the one kind of lost
/// connection a listener can do something about by checking their network or DNS. Like
/// `offline`, it matches the flattened reason's text.
pub fn timed_out(reason: &str) -> bool {
    let reason = reason.to_lowercase();
    SLOW.iter().any(|fragment| reason.contains(fragment))
}

pub fn unreached(reason: &str) -> bool {
    reason.to_lowercase().contains(UNSENT) || offline(reason) && !timed_out(reason)
}

/// Whether a failure reads as the provider asking the app to slow down, which a retry after a
/// short wait usually clears. Like `offline`, it matches the flattened reason's text.
pub fn busy(reason: &str) -> bool {
    let reason = reason.to_lowercase();
    BUSY.iter().any(|fragment| reason.contains(fragment))
}

pub fn passing(reason: &str) -> bool {
    let reason = reason.to_lowercase();
    offline(&reason) || busy(&reason) || DOWN.iter().any(|fragment| reason.contains(fragment))
}

/// Whether a failure reads as the provider refusing the network the app connects from, as
/// Google does for some VPN servers. Like `offline`, it matches the flattened reason's text.
pub fn blocked(reason: &str) -> bool {
    reason.to_lowercase().contains(BLOCKED)
}

pub fn challenged(reason: &str) -> bool {
    reason.to_lowercase().contains(CHALLENGED)
}

pub fn turned_away(reason: &str) -> bool {
    reason.to_lowercase().contains(TURNED_AWAY)
}

#[cfg(test)]
mod tests {
    use reqwest::StatusCode;

    use super::*;

    #[test]
    fn a_service_that_is_down_or_busy_is_told_from_one_that_refuses() {
        for status in [408, 429, 500, 502, 503, 504, 522] {
            let status = StatusCode::from_u16(status).unwrap();
            assert!(passing(&format!("the server answered {status}")));
        }
        for status in [400, 401, 403, 404] {
            let status = StatusCode::from_u16(status).unwrap();
            assert!(!passing(&format!("the server answered {status}")));
        }
        assert!(passing("cannot reach the server: connection refused"));
        assert!(!passing("the arl was refused; sign in to deezer.com again"));
    }

    #[test]
    fn a_request_that_never_left_is_told_from_a_slow_answer() {
        for lost in [
            "cannot stream the track: error sending request for url (https://a/): dns error",
            "error sending request for url (https://a/): operation timed out",
            "Connection refused (os error 10061)",
        ] {
            assert!(unreached(lost), "{lost}");
        }
        for other in [
            "Spotify audio-key request timed out",
            "the media server answered 403 Forbidden",
        ] {
            assert!(!unreached(other), "{other}");
        }
    }
}
