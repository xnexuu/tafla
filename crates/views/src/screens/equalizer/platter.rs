use std::f64::consts::TAU;

pub(super) const TURN: f64 = 1.8;
const START: f64 = 0.28;
const STOP: f64 = 0.7;
const FASTEST: f64 = 8.;
const SWING: f64 = 0.03;
const SETTLING: f64 = 0.05;
const LONGEST_FRAME: f64 = 0.1;
const NUDGE_SPEED: f64 = 1.;
const NUDGES: f64 = 2.;
const NUDGE: f64 = 0.0625;
const TREMOR: f64 = 0.004;

#[derive(Default)]
pub(super) struct Platter {
    turns: f64,
    hand: f64,
    speed: f64,
    from: f64,
    goal: f64,
    eased: f64,
    held: bool,
    swing: f64,
    nudge: f64,
    play: f64,
}

impl Platter {
    pub(super) fn turns(&self) -> f64 {
        self.turns
    }

    pub(super) fn held(&self) -> bool {
        self.held
    }

    pub(super) fn seconds(&self) -> f32 {
        (self.hand * TURN) as f32
    }

    pub(super) fn drive(&mut self, on: bool) {
        let goal = f64::from(u8::from(on));
        if goal != self.goal {
            self.goal = goal;
            self.from = self.speed;
            self.eased = 0.;
        }
    }

    pub(super) fn grab(&mut self) {
        self.held = true;
        self.hand = 0.;
        self.speed = 0.;
        self.swing = 0.;
        self.nudge = 0.;
        self.play = 0.;
    }

    pub(super) fn drag(&mut self, by: f64, seconds: f64) {
        let reached = self.play + by;
        self.play = reached.clamp(-TREMOR, TREMOR);
        self.turn_by(reached - self.play, seconds);
    }

    fn turn_by(&mut self, by: f64, seconds: f64) {
        if !self.held {
            return;
        }
        self.turns = (self.turns + by).rem_euclid(1.);
        self.hand += by;
        let seconds = seconds.max(1e-3);
        let share = 1. - (-seconds / SWING).exp();
        self.swing += (by * TURN / seconds - self.swing) * share;
    }

    pub(super) fn nudge(&mut self, steps: f64) {
        let most = NUDGE * NUDGES;
        self.nudge = (self.nudge + steps * NUDGE).clamp(-most, most);
    }

    pub(super) fn nudging(&self) -> bool {
        self.nudge != 0.
    }

    pub(super) fn let_go(&mut self, rested: f64) {
        if std::mem::take(&mut self.held) {
            let swing = self.swing * (-rested / SETTLING).exp();
            self.speed = swing.clamp(-FASTEST, FASTEST);
            self.from = self.speed;
            self.eased = 0.;
            self.nudge = 0.;
        }
    }

    pub(super) fn rest(&mut self) {
        self.speed = self.goal;
        self.from = self.goal;
        self.eased = 1.;
    }

    pub(super) fn moving(&self) -> bool {
        match self.held {
            true => self.nudging(),
            false => self.speed != 0. || self.goal != 0.,
        }
    }

    pub(super) fn advance(&mut self, seconds: f64) {
        let seconds = seconds.clamp(0., LONGEST_FRAME);
        if self.held {
            if self.nudging() {
                let most = NUDGE_SPEED * seconds / TURN;
                let by = self.nudge.clamp(-most, most);
                self.nudge -= by;
                self.turn_by(by, seconds);
            }
            return;
        }
        if self.eased < 1. {
            let span = match self.goal > 0. {
                true => START,
                false => STOP,
            };
            self.eased = (self.eased + seconds / span).min(1.);
            let share = self.eased * self.eased * (3. - 2. * self.eased);
            self.speed = self.from + (self.goal - self.from) * share;
        }
        self.turns = (self.turns + self.speed * seconds / TURN).rem_euclid(1.);
    }
}

pub(super) fn swept(from: (f32, f32), to: (f32, f32), least: f32) -> f64 {
    let [from_x, from_y, to_x, to_y] = [from.0, from.1, to.0, to.1].map(f64::from);
    let cross = from_x * to_y - from_y * to_x;
    let along = from_x * to_x + from_y * to_y;
    let turned = cross.atan2(along);
    let slid = cross / f64::from(least * least);
    let angle = match turned.abs() < slid.abs() {
        true => turned,
        false => slid,
    };
    angle / TAU
}

#[cfg(test)]
mod tests {
    use super::*;

    const RADIUS: f32 = 100.;
    const LEAST: f32 = 18.;

    fn around(turns: f64, radius: f32) -> (f32, f32) {
        let (sin, cos) = (turns * TAU).sin_cos();
        (cos as f32 * radius, sin as f32 * radius)
    }

    fn followed(path: impl Iterator<Item = (f32, f32)>) -> f64 {
        let points: Vec<_> = path.collect();
        points
            .windows(2)
            .map(|pair| swept(pair[0], pair[1], LEAST))
            .sum()
    }

    #[test]
    fn a_trembling_hand_leaves_the_record_still_and_a_slow_drag_moves_it() {
        let mut platter = Platter::default();
        platter.grab();
        for at in 0..500 {
            let shake = [0.002, -0.003, -0.002, 0.003][at % 4];
            platter.drag(shake, 0.008);
        }
        assert_eq!(platter.seconds(), 0.);
        for _ in 0..50 {
            platter.drag(0.002, 0.016);
        }
        assert!((f64::from(platter.seconds()) / TURN - 0.1).abs() < 0.008);
    }

    #[test]
    fn a_hand_going_round_counts_whole_turns_either_way() {
        for radius in [LEAST, 40., RADIUS] {
            for turns in [2.75, -3.4] {
                let path = (0..=400).map(|at| around(0.45 + turns * f64::from(at) / 400., radius));
                let counted = followed(path);
                assert!((counted - turns).abs() < 3e-3, "{counted} for {turns}");
            }
        }
    }

    #[test]
    fn the_seam_and_a_quick_flick_do_not_jump() {
        let over = swept(around(0.49, RADIUS), around(0.51, RADIUS), LEAST);
        assert!((over - 0.02).abs() < 1e-5);
        let back = swept(around(0.01, RADIUS), around(0.97, RADIUS), LEAST);
        assert!((back + 0.04).abs() < 1e-5);
        let flick = swept(around(0.1, RADIUS), around(0.5, RADIUS), LEAST);
        assert!((flick - 0.4).abs() < 1e-5);
    }

    #[test]
    fn a_grab_near_the_middle_barely_moves_the_record() {
        let shaky = [(0.5, 0.2), (-0.6, 0.4), (0.1, -0.7), (0.9, 0.3), (0., 0.)];
        let mut total = 0f64;
        for pair in shaky.windows(2) {
            total += swept(pair[0], pair[1], LEAST).abs();
        }
        assert!(total < 0.002, "{total}");
        let through = followed((-50..=50).map(|at| (at as f32, 0.3)));
        assert!(through.abs() < 0.03, "{through}");
        assert_eq!(swept((0., 0.), (0., 0.), LEAST), 0.);
    }

    #[test]
    fn the_record_turns_once_in_a_second_and_four_fifths() {
        let mut platter = Platter::default();
        platter.advance(1.);
        assert!(!platter.moving() && platter.turns() == 0.);
        platter.drive(true);
        for _ in 0..60 {
            platter.advance(1. / 60.);
        }
        let before = platter.turns();
        for _ in 0..108 {
            platter.advance(1. / 60.);
        }
        let off = (platter.turns() - before).rem_euclid(1.);
        assert!(off < 1e-9 || off > 1. - 1e-9, "{off}");
        platter.drive(false);
        assert!(platter.moving());
        for _ in 0..60 {
            platter.advance(1. / 60.);
        }
        assert!(!platter.moving());
        let rested = platter.turns();
        platter.advance(0.05);
        assert_eq!(platter.turns(), rested);
    }

    #[test]
    fn a_held_record_goes_only_where_the_hand_goes() {
        let mut platter = Platter::default();
        platter.drive(true);
        for _ in 0..60 {
            platter.advance(1. / 60.);
        }
        platter.grab();
        let from = platter.turns();
        platter.advance(1.);
        assert!(platter.turns() == from && !platter.moving());
        platter.drag(-1.25, 0.5);
        assert!((platter.seconds() + 2.25).abs() < 0.01);
        assert!(((platter.turns() - from + 1.25).rem_euclid(1.)).min(1.) < 0.005);
        platter.let_go(0.);
        assert!(platter.moving());
        platter.advance(0.01);
        assert!(platter.speed < -1., "a thrown record runs on");
        for _ in 0..30 {
            platter.advance(0.01);
        }
        assert_eq!(platter.speed, 1.);
        platter.drag(0.5, 0.1);
        platter.grab();
        assert_eq!(platter.seconds(), 0.);
        platter.drag(-0.5, 0.1);
        platter.let_go(1.);
        assert!(platter.speed.abs() < 1e-6, "a rested hand throws nothing");
    }

    #[test]
    fn a_hand_as_fast_as_the_record_moves_the_song_as_fast_as_it_plays() {
        let mut playing = Platter::default();
        playing.drive(true);
        playing.rest();
        let mut dragged = Platter::default();
        dragged.grab();
        for _ in 0..50 {
            playing.advance(0.01);
            dragged.drag(0.01 / TURN, 0.01);
        }
        assert!((playing.turns() - dragged.turns()).abs() < TREMOR * 1.01);
        let passed = f64::from(dragged.seconds());
        assert!((passed - 0.5).abs() < TREMOR * TURN * 1.01, "{passed}");
    }

    #[test]
    fn a_nudge_glides_and_does_not_pile_up() {
        let mut platter = Platter::default();
        platter.grab();
        platter.nudge(-1.);
        assert!(platter.moving() && platter.seconds() == 0.);
        platter.advance(0.016);
        let first = f64::from(platter.seconds());
        assert!(first < 0. && first > -0.03);
        for _ in 0..20 {
            platter.advance(0.016);
        }
        assert!(!platter.nudging());
        assert!((f64::from(platter.seconds()) + NUDGE * TURN).abs() < 1e-6);
        for _ in 0..50 {
            platter.nudge(1.);
        }
        for _ in 0..40 {
            platter.advance(0.016);
        }
        assert!((f64::from(platter.seconds()) - NUDGE * TURN).abs() < 1e-6);
    }
}
