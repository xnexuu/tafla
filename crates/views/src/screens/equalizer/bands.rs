use std::ops::RangeInclusive;

use music::equalizer::{Curve, Filter, Preamp, TONE_RANGE};

const STEP: f64 = 0.5;
const REST: f64 = 0.75;
const PLACE_SLACK: f64 = 0.01;
const WIDTH_SLACK: f64 = 0.005;
const ROUNDS: usize = 24;
const HALVINGS: usize = 40;
const LEAST_RATE: u32 = 44_100;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Region {
    Bass,
    Mids,
    Treble,
}

impl Region {
    pub(super) const ALL: [Self; 3] = [Self::Bass, Self::Mids, Self::Treble];

    fn covers(self, frequency: f64) -> bool {
        match self {
            Self::Bass => frequency < 200.,
            Self::Mids => (200. ..3_000.).contains(&frequency),
            Self::Treble => frequency >= 3_000.,
        }
    }
}

#[derive(Clone, Debug, PartialEq)]
pub(super) struct Bands(Vec<f64>);

fn grid() -> Vec<Filter> {
    Curve::bands(&[]).filters().to_vec()
}

pub(super) fn frequencies() -> Vec<f64> {
    grid().iter().map(Filter::frequency).collect()
}

impl Bands {
    pub(super) fn of(curve: &Curve) -> Option<Self> {
        let grid = grid();
        let mut gains = vec![None; grid.len()];
        for filter in curve.filters() {
            let at = grid.iter().position(|band| spells(filter, band))?;
            if gains[at].replace(filter.gain()).is_some() {
                return None;
            }
        }
        Some(Self(
            gains.into_iter().map(Option::unwrap_or_default).collect(),
        ))
    }

    pub(super) fn fitting(curve: &Curve, rate: u32) -> Self {
        let rate = rate.max(LEAST_RATE);
        let frequencies = frequencies();
        let response = curve.response(rate);
        let wanted: Vec<f64> = frequencies
            .iter()
            .map(|frequency| reach(0.).clamp(response.db(*frequency)))
            .collect();
        let mut gains = wanted.clone();
        for _ in 0..ROUNDS {
            let heard = Curve::bands(&gains).response(rate);
            for ((gain, wanted), frequency) in gains.iter_mut().zip(&wanted).zip(&frequencies) {
                *gain = reach(0.).clamp(*gain + wanted - heard.db(*frequency));
            }
        }
        Self(gains)
    }

    pub(super) fn curve(&self, preamp: Preamp) -> Option<Curve> {
        Curve::new(preamp, Curve::bands(&self.0).filters().to_vec()).ok()
    }

    pub(super) fn gains(&self) -> &[f64] {
        &self.0
    }

    pub(super) fn is_flat(&self) -> bool {
        self.0.iter().all(|gain| *gain == 0.)
    }

    pub(super) fn is_even(&self) -> bool {
        Region::ALL.into_iter().all(|region| {
            let level = self.level(region);
            self.within(region).all(|gain| (gain - level).abs() < 0.05)
        })
    }

    pub(super) fn with(&self, index: usize, gain: f64) -> Self {
        let mut bands = self.clone();
        if let Some(band) = bands.0.get_mut(index) {
            *band = gain;
        }
        bands
    }

    pub(super) fn level(&self, region: Region) -> f64 {
        let gains: Vec<f64> = self.within(region).collect();
        gains.iter().sum::<f64>() / gains.len().max(1) as f64
    }

    pub(super) fn tilted(&self, region: Region, level: f64) -> Self {
        let shifted = |shift: f64| {
            let mut bands = self.clone();
            for (gain, frequency) in bands.0.iter_mut().zip(frequencies()) {
                if region.covers(frequency) {
                    *gain = reach(*gain).clamp(*gain + shift);
                }
            }
            bands
        };
        let straight = shifted(level - self.level(region));
        if (straight.level(region) - level).abs() < 1e-9 {
            return straight;
        }
        let span = TONE_RANGE.end() - TONE_RANGE.start();
        let (mut low, mut high) = (-2. * span, 2. * span);
        for _ in 0..HALVINGS {
            let middle = (low + high) / 2.;
            match shifted(middle).level(region) < level {
                true => low = middle,
                false => high = middle,
            }
        }
        shifted((low + high) / 2.)
    }

    fn within(&self, region: Region) -> impl Iterator<Item = f64> + '_ {
        self.0
            .iter()
            .zip(frequencies())
            .filter(move |(_, frequency)| region.covers(*frequency))
            .map(|(gain, _)| *gain)
    }
}

struct Reach(f64, f64);

fn reach(gain: f64) -> Reach {
    Reach(TONE_RANGE.start().min(gain), TONE_RANGE.end().max(gain))
}

impl Reach {
    fn clamp(&self, gain: f64) -> f64 {
        gain.clamp(self.0, self.1)
    }
}

fn spells(filter: &Filter, band: &Filter) -> bool {
    let near = |value: f64, of: f64, slack: f64| (value - of).abs() <= of * slack;
    filter.enabled()
        && filter.kind() == band.kind()
        && near(filter.frequency(), band.frequency(), PLACE_SLACK)
        && std::mem::discriminant(&filter.width()) == std::mem::discriminant(&band.width())
        && near(filter.width().value(), band.width().value(), WIDTH_SLACK)
}

pub(super) fn detented(fraction: f32, range: &RangeInclusive<f64>) -> f64 {
    let (low, high) = (*range.start(), *range.end());
    let level = low + f64::from(fraction) * (high - low);
    match level.abs() < REST {
        true => 0.,
        false => (level / STEP).round() * STEP,
    }
}

pub(super) fn fraction(db: f64, range: &RangeInclusive<f64>) -> f32 {
    let (low, high) = (*range.start(), *range.end());
    ((db - low) / (high - low)).clamp(0., 1.) as f32
}

#[cfg(test)]
mod tests {
    use music::equalizer::{Curve, Filter, Kind, Preamp, Preset, TONE_RANGE, Width};

    use super::{Bands, Region, detented, fraction};

    const RATE: u32 = 48_000;

    #[test]
    fn every_preset_reads_as_bands_and_back() {
        for preset in Preset::ALL {
            let curve = preset.curve();
            let bands = Bands::of(&curve).expect("a preset is ten bands");
            assert_eq!(bands.curve(curve.preamp()), Some(curve));
        }
    }

    #[test]
    fn a_curve_with_a_filter_off_the_grid_is_not_bands() {
        let mut filters = Preset::Rock.curve().filters().to_vec();
        filters[3] = Filter::new(Kind::Peak, 300., 2., Width::Q(1.), true).unwrap();
        assert!(Bands::of(&Curve::new(Preamp::Auto, filters).unwrap()).is_none());
    }

    #[test]
    fn ten_bands_written_in_whole_hertz_are_bands() {
        let written = |low: f64, second: f64, q: f64| {
            let filters = [
                low, second, 125., 250., 500., 1_000., 2_000., 4_000., 8_000., 16_000.,
            ]
            .map(|hz| Filter::new(Kind::Peak, hz, 2., Width::Q(q), true).unwrap())
            .to_vec();
            Bands::of(&Curve::new(Preamp::Manual(-3.), filters).unwrap())
        };
        let bands = written(31., 62., 1.41).expect("AutoEq writes ten bands this way");
        assert_eq!(bands.gains(), [2.; 10]);
        assert!(written(30., 62., 1.41).is_none());
        assert!(written(31., 62., 1.4).is_none());
    }

    #[test]
    fn a_muted_or_doubled_band_is_not_bands() {
        let filters = Preset::Rock.curve().filters().to_vec();
        let mut muted = filters.clone();
        muted[0] = muted[0].with_enabled(false);
        assert!(Bands::of(&Curve::new(Preamp::Auto, muted).unwrap()).is_none());
        let doubled = [filters.clone(), vec![filters[0]]].concat();
        assert!(Bands::of(&Curve::new(Preamp::Auto, doubled).unwrap()).is_none());
    }

    #[test]
    fn a_missing_band_is_flat() {
        let filters = Preset::BassBoost.curve().filters()[..2].to_vec();
        let bands = Bands::of(&Curve::new(Preamp::Auto, filters).unwrap()).unwrap();
        assert_eq!(bands.gains()[..3], [6., 5., 0.]);
        assert_eq!(bands.gains().len(), 10);
    }

    #[test]
    fn a_region_moves_its_bands_together_and_no_other() {
        let bands = Bands::of(&Preset::Rock.curve()).unwrap();
        let moved = bands.tilted(Region::Bass, 1.);
        assert!((moved.level(Region::Bass) - 1.).abs() < 1e-9);
        assert_eq!(moved.gains()[0] - moved.gains()[2], 2.);
        assert_eq!(moved.gains()[3..], bands.gains()[3..]);
    }

    #[test]
    fn a_region_arrives_where_it_is_dragged_past_a_band_that_stops() {
        let bands = Bands::of(&Preset::Rock.curve()).unwrap();
        for level in [-12., 10.5, 11.5, 12.] {
            let moved = bands.tilted(Region::Bass, level);
            assert!((moved.level(Region::Bass) - level).abs() < 1e-6);
            assert!(moved.gains().iter().all(|gain| TONE_RANGE.contains(gain)));
        }
    }

    #[test]
    fn a_converted_shelf_is_as_loud_at_every_band() {
        let shelf = Filter::new(Kind::LowShelf, 100., 6., Width::Q(0.7), true).unwrap();
        let curve = Curve::new(Preamp::Auto, vec![shelf]).unwrap();
        let wanted = curve.response(RATE);
        let heard = Bands::fitting(&curve, RATE)
            .curve(Preamp::Auto)
            .unwrap()
            .response(RATE);
        for frequency in super::frequencies() {
            let off = (wanted.db(frequency) - heard.db(frequency)).abs();
            assert!(off < 0.1, "{frequency} Hz is off by {off} dB");
        }
    }

    #[test]
    fn a_conversion_during_a_call_leaves_the_treble_alone() {
        let shelf = Filter::new(Kind::LowShelf, 100., 6., Width::Q(0.7), true).unwrap();
        let curve = Curve::new(Preamp::Auto, vec![shelf]).unwrap();
        for rate in [8_000, 16_000] {
            let bands = Bands::fitting(&curve, rate);
            assert!(bands.gains()[5..].iter().all(|gain| gain.abs() < 0.5));
        }
    }

    #[test]
    fn a_slider_rests_at_zero_and_moves_in_steps() {
        assert_eq!(detented(0.52, &TONE_RANGE), 0.);
        assert_eq!(detented(0.6, &TONE_RANGE), 2.5);
        assert_eq!(detented(fraction(-7.5, &TONE_RANGE), &TONE_RANGE), -7.5);
    }
}
