const ADMITTED: [&str; 1] = ["soundcloud"];

pub(super) fn admitted(kind: &str) -> bool {
    ADMITTED.contains(&kind)
}
