//! Aligned square windows for known-seed scouts.

use rayon::prelude::*;
use std::cmp::Reverse;

#[cfg(test)]
mod tests;

/// The CLI validates the world coordinates, radius, size and result limit.
pub struct Windows {
    pub center: [i32; 2],
    pub radius: i32,
    pub size: i32,
    pub top: usize,
}

impl Windows {
    fn origins(&self, center: i32) -> impl Iterator<Item = i32> {
        let w = self.size;
        let first = (center - self.radius - w / 2).div_euclid(w);
        let last = (center + self.radius - w / 2).div_euclid(w);
        (first..=last)
            .map(move |i| i * w)
            .filter(move |&min| min >= -30_000_000 && min + w - 1 <= 30_000_000)
    }

    fn distance_squared(&self, x: i32, z: i32) -> i32 {
        let half = self.size / 2;
        (x + half - self.center[0]).pow(2) + (z + half - self.center[1]).pow(2)
    }

    /// Measure the best 3N coarse hits in parallel. Each worker initializes
    /// its own scratch state. The exact callback returns (score, result).
    pub(super) fn scan<State, Hit: Send>(
        &self,
        coarse: impl Fn(i32, i32) -> u32 + Sync,
        init: impl Fn() -> State + Send + Sync,
        exact: impl Fn(&mut State, i32, i32, u32) -> (u32, Hit) + Send + Sync,
    ) -> Vec<Hit> {
        let rank = |x, z, score| (Reverse(score), self.distance_squared(x, z), x, z);
        let mut candidates = Vec::new();
        for x in self.origins(self.center[0]) {
            for z in self.origins(self.center[1]) {
                if self.distance_squared(x, z) <= self.radius.pow(2) {
                    candidates.push((x, z, 0));
                }
            }
        }
        candidates.par_iter_mut().for_each(|(x, z, score)| {
            *score = coarse(*x, *z);
        });
        let keep = 3 * self.top;
        if candidates.len() > keep {
            candidates.select_nth_unstable_by_key(keep, |&(x, z, score)| rank(x, z, score));
            candidates.truncate(keep);
        }
        let mut hits: Vec<_> = candidates
            .into_par_iter()
            .map_init(init, |state, (x, z, coarse)| {
                let (score, hit) = exact(state, x, z, coarse);
                (rank(x, z, score), hit)
            })
            .collect();
        hits.sort_unstable_by_key(|&(key, _)| key);
        hits.into_iter()
            .take(self.top)
            .map(|(_, hit)| hit)
            .collect()
    }
}
