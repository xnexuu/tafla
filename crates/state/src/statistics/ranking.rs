use std::cmp::Reverse;
use std::sync::Arc;
use std::time::Duration;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum Order {
    #[default]
    Plays,
    Time,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Ranked<T> {
    pub item: T,
    pub plays: usize,
    pub listened: Duration,
}

#[derive(Clone, Debug)]
pub struct Ranking<T> {
    ranked: Vec<Ranked<Arc<T>>>,
    by_time: Vec<u32>,
}

impl<T> Default for Ranking<T> {
    fn default() -> Self {
        Self {
            ranked: Vec::new(),
            by_time: Vec::new(),
        }
    }
}

impl<T> Ranking<T> {
    pub fn len(&self) -> usize {
        self.ranked.len()
    }

    pub fn is_empty(&self) -> bool {
        self.ranked.is_empty()
    }

    pub fn get(&self, order: Order, place: usize) -> Option<&Ranked<Arc<T>>> {
        let place = match order {
            Order::Plays => place,
            Order::Time => *self.by_time.get(place)? as usize,
        };
        self.ranked.get(place)
    }

    pub fn iter(&self, order: Order) -> impl Iterator<Item = &Ranked<Arc<T>>> {
        (0..self.len()).filter_map(move |place| self.get(order, place))
    }
}

pub(super) struct Tally {
    counted: Vec<(u32, Duration)>,
    touched: Vec<u32>,
}

impl Tally {
    pub(super) fn new(size: usize) -> Self {
        Self {
            counted: vec![(0, Duration::ZERO); size],
            touched: Vec::new(),
        }
    }

    pub(super) fn add(&mut self, item: u32, heard: Duration, played: bool) {
        if heard.is_zero() {
            return;
        }
        let counted = &mut self.counted[item as usize];
        if counted.1.is_zero() {
            self.touched.push(item);
        }
        counted.0 += u32::from(played);
        counted.1 += heard;
    }

    pub(super) fn plays(&self, item: u32) -> u32 {
        self.counted[item as usize].0
    }

    pub(super) fn played(&self) -> usize {
        self.touched
            .iter()
            .filter(|&&item| self.plays(item) > 0)
            .count()
    }

    pub(super) fn rank<T>(&self, item: impl Fn(u32) -> Arc<T>) -> Ranking<T> {
        let mut places: Vec<u32> = self
            .touched
            .iter()
            .copied()
            .filter(|&item| self.plays(item) > 0)
            .collect();
        places.sort_by_key(|&item| Reverse(self.counted[item as usize]));
        let mut by_time: Vec<u32> = (0..places.len() as u32).collect();
        by_time.sort_by_key(|&place| {
            let (plays, heard) = self.counted[places[place as usize] as usize];
            Reverse((heard, plays))
        });
        let ranked = places
            .into_iter()
            .map(|place| {
                let (plays, listened) = self.counted[place as usize];
                Ranked {
                    item: item(place),
                    plays: plays as usize,
                    listened,
                }
            })
            .collect();
        Ranking { ranked, by_time }
    }
}
