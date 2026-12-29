use serde_json::Value;

const LONGEST_EVENT: usize = 1024 * 1024;
const DATA: &[u8] = b"data:";
const DONE: &[u8] = b"[DONE]";
const STOPPING: [&str; 29] = [
    "openai",
    "azure",
    "anthropic",
    "fireworks",
    "mancer",
    "mancer2",
    "recursal",
    "anyscale",
    "lepton",
    "octoai",
    "novita",
    "deepinfra",
    "together",
    "cohere",
    "hyperbolic",
    "infermatic",
    "avian",
    "xai",
    "cloudflare",
    "sfcompute",
    "nineteen",
    "liquid",
    "friendli",
    "chutes",
    "deepseek",
    "modal",
    "featherless",
    "aionlabs",
    "inferencenet",
];

#[derive(Debug, PartialEq)]
pub(super) enum Event {
    Told(Value),
    Done,
    Torn,
}

#[derive(Debug, Default)]
pub(super) struct Events {
    line: Vec<u8>,
    data: Vec<u8>,
}

impl Events {
    pub(super) fn push(&mut self, bytes: &[u8]) -> Vec<Event> {
        let mut events = Vec::new();
        for part in bytes.split_inclusive(|one| *one == b'\n') {
            self.line.extend_from_slice(part);
            if self.line.len() + self.data.len() > LONGEST_EVENT {
                events.push(Event::Torn);
                return events;
            }
            if part.ends_with(b"\n") {
                events.extend(self.turn());
            }
        }
        events
    }

    pub(super) fn end(&mut self) -> Option<Event> {
        self.turn().or_else(|| self.turn())
    }

    fn turn(&mut self) -> Option<Event> {
        let line = std::mem::take(&mut self.line);
        let line = line.trim_ascii_end();
        if line.is_empty() {
            let data = std::mem::take(&mut self.data);
            return match data.trim_ascii() {
                [] => None,
                DONE => Some(Event::Done),
                data => Some(serde_json::from_slice(data).map_or(Event::Torn, Event::Told)),
            };
        }
        if let Some(data) = line.strip_prefix(DATA) {
            self.data.extend_from_slice(data);
            self.data.push(b'\n');
        }
        None
    }
}

pub(super) fn stops_when_left(provider: &str) -> bool {
    let plain = provider
        .chars()
        .filter(|letter| letter.is_ascii_alphanumeric())
        .map(|letter| letter.to_ascii_lowercase())
        .collect::<String>();
    STOPPING.contains(&plain.as_str())
}

#[cfg(test)]
mod tests {
    use serde_json::json;

    use super::*;

    #[test]
    fn events_are_read_wherever_they_are_cut() {
        let stream = ": OPENROUTER PROCESSING\r\n\r\nevent: x\ndata: {\"a\":\"żółw\"}\n\n\
                      : again\ndata: {\"b\":\ndata: 2}\n\ndata: {\"c\n\ndata: [DONE]\n\n";
        let told = [
            Event::Told(json!({ "a": "żółw" })),
            Event::Told(json!({ "b": 2 })),
            Event::Torn,
            Event::Done,
        ];
        for size in 1..stream.len() {
            let mut events = Events::default();
            let pieces = stream.as_bytes().chunks(size);
            let heard = pieces.flat_map(|piece| events.push(piece));
            assert_eq!(heard.collect::<Vec<_>>(), told, "{size}");
        }
    }

    #[test]
    fn the_last_event_needs_no_empty_line() {
        let mut events = Events::default();
        assert!(events.push(b"data: [DONE]").is_empty());
        assert_eq!(events.end(), Some(Event::Done));
        assert_eq!(events.end(), None);
        assert!(events.push(b": waiting").is_empty());
        assert_eq!(events.end(), None);
    }

    #[test]
    fn an_event_without_an_end_is_given_up() {
        let mut events = Events::default();
        assert_eq!(events.push(&vec![b'x'; LONGEST_EVENT + 1]), [Event::Torn]);
    }

    #[test]
    fn only_some_providers_stop_when_they_are_left() {
        for stops in ["OpenAI", "openai", "Azure", "Anthropic", "DeepInfra", "xAI"] {
            assert!(stops_when_left(stops), "{stops}");
        }
        for goes_on in [
            "Google",
            "Amazon Bedrock",
            "Claude Platform on AWS",
            "Z.AI",
            "",
        ] {
            assert!(!stops_when_left(goes_on), "{goes_on}");
        }
    }
}
