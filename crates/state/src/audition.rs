use gpui::Context;
use music::audition::{AuditionWriter, Pick};

#[derive(Default)]
pub struct Audition {
    writer: AuditionWriter,
}

impl Audition {
    pub(crate) fn reader(&self) -> music::Audition {
        self.writer.reader()
    }

    pub fn listen(&mut self, on: bool, cx: &mut Context<Self>) {
        self.writer.set_armed(on);
        if !on {
            self.compare(false, cx);
        }
    }

    pub fn comparing(&self) -> bool {
        self.writer.pick() == Pick::Dry
    }

    pub fn compare(&mut self, on: bool, cx: &mut Context<Self>) {
        if on != self.comparing() && !self.writer.trying() {
            self.writer.choose(match on {
                true => Pick::Dry,
                false => Pick::Usual,
            });
            cx.notify();
        }
    }
}
