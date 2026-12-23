use super::parts::{Filter, Frame, Glide, blend, calm, eased, settling, swept};

const MUFFLED: (f32, f32) = (18_000., 160.);
const THIN: (f32, f32) = (25., 5_500.);
const FIRST_Q: f32 = 0.541;
const SECOND_Q: (f32, f32) = (1.307, 2.8);
const ENTERING: f32 = 0.05;
const SMOOTHING: f32 = 0.01;
const RETURNING: f32 = 0.18;
const ARRIVED: f32 = 1e-4;

pub(super) struct Knob {
    rate: f32,
    path: Glide,
    softened: f32,
    place: f32,
    pull: f32,
    returning: u32,
    filters: [Filter; 2],
    share: f32,
    used: bool,
}

impl Knob {
    pub(super) fn new() -> Self {
        Self {
            rate: 48_000.,
            path: Glide::at(0.),
            softened: 0.,
            place: 0.,
            pull: 1.,
            returning: 1,
            filters: Default::default(),
            share: 0.,
            used: false,
        }
    }

    pub(super) fn settle(&mut self, rate: f32, place: f32) {
        self.forget();
        self.rate = rate;
        self.pull = settling(SMOOTHING, rate);
        self.returning = (RETURNING * rate).round().max(1.) as u32;
        self.path = Glide::at(place);
        self.softened = place;
        self.place = place;
        self.tune();
    }

    pub(super) fn aim(&mut self, place: f32, returning: bool) {
        let steps = match returning {
            true => self.returning,
            false => 1,
        };
        self.path.aim(place, steps);
    }

    pub(super) fn turned(&self) -> bool {
        self.place != 0. || !self.path.rests_at(0.)
    }

    pub(super) fn advance(&mut self) -> bool {
        self.path.advance();
        let goal = self.path.value();
        if self.place == goal && self.softened == goal {
            return self.turned();
        }
        let was = self.place;
        self.softened += (goal - self.softened) * self.pull;
        self.place += (self.softened - self.place) * self.pull;
        let near = |place: f32| (place - goal).abs() < ARRIVED;
        if self.path.rests_at(goal) && near(self.softened) && near(self.place) {
            self.softened = goal;
            self.place = goal;
        }
        if self.place == 0. || was * self.place < 0. {
            self.forget();
        }
        self.tune();
        self.turned()
    }

    fn tune(&mut self) {
        let far = self.place.abs();
        self.share = eased(far / ENTERING);
        let cutoff = match self.place < 0. {
            true => swept(MUFFLED.0, MUFFLED.1, far),
            false => swept(THIN.0, THIN.1, far),
        };
        self.filters[0].tune(cutoff, FIRST_Q, self.rate);
        self.filters[1].tune(cutoff, blend(SECOND_Q.0, SECOND_Q.1, far), self.rate);
    }

    #[inline]
    pub(super) fn run(&mut self, frame: Frame) -> Frame {
        if self.place == 0. {
            return frame;
        }
        self.used = true;
        let muffles = self.place < 0.;
        let mut turned = frame.map(calm);
        for filter in &mut self.filters {
            let split = filter.split(turned);
            turned = match muffles {
                true => split.low,
                false => split.high,
            };
        }
        [
            blend(frame[0], turned[0], self.share),
            blend(frame[1], turned[1], self.share),
        ]
    }

    pub(super) fn forget(&mut self) {
        if self.used {
            self.used = false;
            for filter in &mut self.filters {
                filter.reset();
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::super::tests::{RATES, channel, noise, sine, tone};
    use super::super::{EffectsStage, EffectsWriter, SILENT, render_turned};

    #[test]
    fn each_end_cuts_its_own_side() {
        for rate in RATES {
            let kept = |hz: f32, place: f32| {
                let mut wet = sine(rate, hz, 0.25, 1.);
                render_turned(&mut wet, rate, 2, SILENT, place);
                let half = rate as usize / 2;
                20. * (tone(&channel(&wet, 0)[half..], rate, hz) / 0.25).log10()
            };
            assert!(kept(2_000., -1.) < -40. && kept(60., -1.) > -3.);
            assert!(kept(100., 1.) < -40. && kept(12_000., 1.) > -3.);
            for place in [-1f32, -0.7, -0.4, 0.4, 0.7, 1.] {
                for hz in [60., 160., 400., 1_000., 2_500., 5_500., 9_000.] {
                    assert!(kept(hz, place) < 6., "{rate} Hz, {hz} at {place}");
                }
            }
        }
    }

    #[test]
    fn a_wild_hand_never_clicks_and_letting_go_ends_in_the_music_itself() {
        for rate in RATES {
            let second = rate as usize;
            let dry = sine(rate, 110., 0.5, 1.);
            let mut writer = EffectsWriter::new(SILENT);
            let mut stage = EffectsStage::new(writer.reader());
            stage.set_format(rate, 2);
            let steepest = 0.5 * std::f32::consts::TAU * 110. / rate as f32;
            let mut last = 0.;
            let places = [-1., 0.6, -0.3, 1., 0., -0.8];
            for (at, frame) in dry.as_chunks::<2>().0.iter().enumerate() {
                if at < second / 2 && at % (second / 60) == 0 {
                    writer.turn_knob(places[at / (second / 60) % places.len()]);
                }
                if at == second / 2 {
                    writer.turn_knob(-1.);
                }
                if at == second * 6 / 10 {
                    writer.return_knob();
                }
                stage.begin();
                let left = stage.process(0, frame[0]);
                let right = stage.process(1, frame[1]);
                assert_eq!(left, right);
                assert!((left - last).abs() < steepest * 4., "{rate} Hz at {at}");
                last = left;
                if at == second * 7 / 10 {
                    assert!(stage.active(), "it came back at once");
                }
                if at > second * 9 / 10 {
                    assert!(!stage.active());
                    assert_eq!(left.to_bits(), frame[0].to_bits());
                }
            }
        }
    }

    #[test]
    fn a_centred_knob_leaves_the_other_effects_as_they_are() {
        let mut doses = SILENT;
        doses[0] = super::super::Dose::new(true, 1.);
        let mut plain = noise(9_600, 4);
        let mut wet = plain.clone();
        super::super::render(&mut plain, 48_000, 2, doses);
        render_turned(&mut wet, 48_000, 2, doses, 0.);
        assert_eq!(wet, plain);
    }
}
