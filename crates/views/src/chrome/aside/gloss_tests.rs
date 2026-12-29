use gpui::{Context, Entity, Render, ScrollHandle, TestAppContext, VisualTestContext, size};
use ui::{ActiveTheme as _, Scrollbar, Scroller, Theme};

use super::*;

const SUNG: usize = 6;
const VERSE: Pixels = px(20.);

struct Sheet {
    bar: Entity<Scrollbar>,
    open: f32,
    told: bool,
    plain: bool,
    reflows: bool,
}

impl Sheet {
    fn gloss(&self, line: usize) -> Option<Div> {
        let rows = vec![SharedString::from("translated"); line % 3];
        let size = GlossSize::new(VERSE, px(14.));
        let look = GlossLook {
            take: 1,
            size,
            tint: gpui::white(),
            open: self.open,
            shown: 1.,
        };
        let gap = match self.plain {
            true => px(0.),
            false => px(4.),
        };
        self.told
            .then(|| gloss_lane(&rows, size.own, look, Lean::Start, gap))
            .flatten()
    }
}

impl Render for Sheet {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let sheet = Scroller::new("lyrics", &self.bar)
            .hold_while(true)
            .reflowed(self.reflows)
            .w(px(300.))
            .h(px(200.));
        if !self.plain {
            let rows = (0..20).map(|line| {
                div()
                    .flex()
                    .flex_col()
                    .gap_1()
                    .flex_none()
                    .debug_selector(move || format!("line-{line}"))
                    .child(div().h(px(30.)))
                    .children(self.gloss(line))
            });
            return sheet
                .keep(Some(SUNG))
                .keys((0..20).collect())
                .children(rows)
                .into_any_element();
        }
        let sung = Sung {
            karaoke: false,
            lane: px(14.),
            scripts: None,
            theme: *cx.theme(),
            karaoke_tint: gpui::white(),
            rise: px(0.),
            rise_steps: 1.,
            swell: false,
            off_grid: false,
            glow: false,
            pace: 1.,
            fit: 1.,
            size: VERSE,
            verse: VERSE,
            mirrored: false,
            centred: false,
        };
        let mark = |line: usize| {
            let told = self.gloss(line);
            let mark = div().debug_selector(move || format!("line-{line}"));
            Some(mark.children(told).into_any_element())
        };
        let text = ["sung"; 20].join("\n");
        let lyrics = plain_lyrics(&text, None, Some(&mark), px(300.), &sung, window);
        sheet.child(lyrics).into_any_element()
    }
}

fn shown(
    plain: bool,
    cx: &mut TestAppContext,
) -> (Entity<Sheet>, ScrollHandle, &mut VisualTestContext) {
    cx.update(|cx| cx.set_global(Theme::dark()));
    let scroll = ScrollHandle::new();
    let handle = scroll.clone();
    let (sheet, cx) = cx.add_window_view(|_, cx| Sheet {
        bar: cx.new(|_| Scrollbar::new(handle)),
        open: 1.,
        told: false,
        plain,
        reflows: false,
    });
    cx.simulate_resize(size(px(300.), px(200.)));
    cx.run_until_parked();
    (sheet, scroll, cx)
}

fn top(line: usize, cx: &mut VisualTestContext) -> Pixels {
    let name: &'static str = format!("line-{line}").leak();
    cx.debug_bounds(name).unwrap().top()
}

fn turn(sheet: &Entity<Sheet>, told: bool, open: f32, cx: &mut VisualTestContext) {
    sheet.update(cx, |sheet, cx| {
        sheet.reflows = (sheet.told, sheet.open) != (told, open);
        (sheet.told, sheet.open) = (told, open);
        cx.notify();
    });
    cx.run_until_parked();
}

#[gpui::test]
fn the_line_being_sung_stays_as_translations_come_and_go(cx: &mut TestAppContext) {
    let (sheet, scroll, cx) = shown(false, cx);
    scroll.set_offset(point(px(0.), px(-150.)));
    turn(&sheet, false, 1., cx);
    let (stands, first) = (top(SUNG, cx), top(0, cx));
    let mut last = first;
    for open in [0., 0.2, 0.5, 0.9, 1.] {
        turn(&sheet, true, open, cx);
        assert!((top(SUNG, cx) - stands).abs() < px(0.6), "at {open}");
        assert!(top(0, cx) <= last + px(0.6), "at {open}");
        last = top(0, cx);
    }
    assert!(first - last > px(80.), "{first:?} {last:?}");
    turn(&sheet, false, 1., cx);
    assert!((top(SUNG, cx) - stands).abs() < px(0.6));
    assert!((top(0, cx) - first).abs() < px(0.6));
}

#[gpui::test]
fn plain_lyrics_keep_the_line_at_the_top(cx: &mut TestAppContext) {
    let (sheet, scroll, cx) = shown(true, cx);
    scroll.set_offset(point(px(0.), px(-100.)));
    turn(&sheet, false, 1., cx);
    let upper = (0..20).find(|line| top(*line, cx) > px(0.)).unwrap();
    let stands = top(upper, cx);
    let before = scroll.offset().y;
    for open in [0., 0.4, 1.] {
        turn(&sheet, true, open, cx);
        let moved = (top(upper, cx) - stands).abs();
        assert!(moved < px(12.), "{moved:?} at {open}");
    }
    let after = scroll.offset().y;
    assert!(before - after > px(20.), "{before:?} {after:?}");
}

#[gpui::test]
fn translations_in_any_script_wrap_without_losing_a_word(cx: &mut TestAppContext) {
    let (_, _, cx) = shown(false, cx);
    let size = GlossSize::new(VERSE, px(14.));
    for text in [
        "Wciąż trzymam twoje listy w szufladzie przy łóżku",
        "هنوز نامه‌هایت را در کشوی کنار تخت نگه می‌دارم و گریه می‌کنم",
        "我依然把你的信放在床边的抽屉里我听见你从未说完的每一个字",
        "나는 아직도 침대 옆 서랍에 너의 편지를 간직하고 있어",
    ] {
        let text = SharedString::from(text);
        let lanes = [Some(&text), None];
        let gloss = cx
            .update(|window, _| Gloss::new(Some(&text), lanes.into_iter(), size, px(150.), window));
        assert!(gloss.own.len() > 1, "{text}");
        let letters = |rows: &[SharedString]| rows.concat().replace(' ', "");
        assert_eq!(letters(&gloss.own), text.replace(' ', ""));
        assert_eq!(letters(&gloss.lanes[0]), text.replace(' ', ""));
        assert!(gloss.own.iter().all(|row| row.trim() == row.as_ref()));
        assert!(gloss.lanes[1].is_empty());
        let rows = gloss.own.len() as f32;
        assert_eq!(gloss.room(size.own), size.own * ui::LEADING * rows);
    }
}

#[test]
fn a_translation_gets_its_room_before_it_is_seen() {
    assert_eq!(GlossLook::opening(0.), (0., 0.));
    assert_eq!(GlossLook::opening(GLOSS_ROOM), (1., 0.));
    assert_eq!(GlossLook::opening(1.), (1., 1.));
    let (open, shown) = GlossLook::opening(0.8);
    assert!(open == 1. && shown > 0. && shown < 1.);
}

#[test]
fn a_translation_is_smaller_than_what_it_stands_under() {
    for (verse, lane) in [(18., 14.), (27., 15.), (54., 30.), (12., 14.)] {
        let size = GlossSize::new(px(verse), px(lane));
        assert!(size.own <= px(verse) && size.lane < px(lane));
    }
}
