use std::f64::consts::{PI, TAU};

#[derive(Clone, Copy, Default)]
pub(crate) struct Ear {
    shelf: Section,
    floor: Section,
}

#[derive(Clone, Copy, Default)]
struct Section {
    b: [f64; 3],
    a: [f64; 2],
    held: [f64; 2],
}

impl Ear {
    pub(crate) fn at(rate: f64) -> Self {
        let k = (PI * 1_681.974_450_955_533 / rate).tan();
        let q = 0.707_175_236_955_419_6;
        let high = 10f64.powf(3.999_843_853_973_347 / 20.);
        let band = high.powf(0.499_666_774_154_541_6);
        let over = 1. + k / q + k * k;
        let shelf = Section {
            b: [
                (high + band * k / q + k * k) / over,
                2. * (k * k - high) / over,
                (high - band * k / q + k * k) / over,
            ],
            a: [2. * (k * k - 1.) / over, (1. - k / q + k * k) / over],
            held: [0.; 2],
        };
        let k = (PI * 38.135_470_876_024_44 / rate).tan();
        let q = 0.500_327_037_323_877_3;
        let over = 1. + k / q + k * k;
        let floor = Section {
            b: [1., -2., 1.],
            a: [2. * (k * k - 1.) / over, (1. - k / q + k * k) / over],
            held: [0.; 2],
        };
        Self { shelf, floor }
    }

    #[inline]
    pub(crate) fn hear(&mut self, sample: f64) -> f64 {
        let shelved = self.shelf.run(sample);
        self.floor.run(shelved)
    }

    pub(crate) fn power(&self, turn: f64) -> f64 {
        self.shelf.power(turn) * self.floor.power(turn)
    }

    pub(crate) fn rest(&mut self) {
        self.shelf.held = [0.; 2];
        self.floor.held = [0.; 2];
    }
}

impl Section {
    fn power(&self, turn: f64) -> f64 {
        let size = |[zero, one, two]: [f64; 3]| {
            let (sin, cos) = (TAU * turn).sin_cos();
            let (sin_twice, cos_twice) = (2. * TAU * turn).sin_cos();
            (zero + one * cos + two * cos_twice).powi(2) + (one * sin + two * sin_twice).powi(2)
        };
        size(self.b) / size([1., self.a[0], self.a[1]])
    }

    #[inline]
    fn run(&mut self, x: f64) -> f64 {
        let y = self.b[0] * x + self.held[0];
        self.held[0] = quiet(self.b[1] * x - self.a[0] * y + self.held[1]);
        self.held[1] = quiet(self.b[2] * x - self.a[1] * y);
        y
    }
}

#[inline]
fn quiet(x: f64) -> f64 {
    match x.abs() > 1e-25 {
        true => x,
        false => 0.,
    }
}
