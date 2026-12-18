// Ported from cubiomes c46948910d biomenoise.c, biomes.h and util.c, MIT, Copyright (c) 2020 Cubitect.

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Tree {
    B20,
    B21wd,
    B215,
    B262,
    B263,
    B264,
}

#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Debug)]
pub struct Biome(pub u8);

impl Tree {
    /// Selects a tree for an exact supported version string.
    pub fn for_version(version: &str) -> Option<Self> {
        match version {
            "1.20" | "1.20.1" | "1.20.2" | "1.20.3" | "1.20.4" | "1.20.5" | "1.20.6" | "1.21"
            | "1.21.1" | "1.21.2" | "1.21.3" => Some(Self::B20),
            "1.21.4" => Some(Self::B21wd),
            "1.21.5" | "1.21.6" | "1.21.7" | "1.21.8" | "1.21.9" | "1.21.10" | "1.21.11"
            | "26.1" => Some(Self::B215),
            "26.2" => Some(Self::B262),
            "26.3" => Some(Self::B263),
            "26.4" => Some(Self::B264),
            _ => None,
        }
    }

    /// No previous result is cached, matching cubiomes' single-point lookup.
    pub fn biome(&self, np: &[i64; 6]) -> Biome {
        let table = self.table();
        let leaf = table.search(&np.map(|v| v as u64), 0, 0, u64::MAX, 0);
        Biome((table.nodes[leaf] >> 48) as u8)
    }

    /// Every biome id the tree can return, sorted and without repeats.
    pub fn leaves(&self) -> Vec<Biome> {
        let mut out = Vec::new();
        self.table().leaves(0, 0, &mut out);
        out.sort();
        out.dedup();
        out
    }

    fn table(&self) -> Table {
        macro_rules! table {
            ($name:ident) => {{
                use crate::tables::$name as data;
                Table {
                    steps: &data::STEPS,
                    param: &data::PARAM,
                    nodes: &data::NODES,
                    order: data::ORDER,
                    exclusive_max: *self == Self::B264,
                }
            }};
        }
        match self {
            Self::B20 => table!(btree20),
            Self::B21wd => table!(btree21wd),
            Self::B215 => table!(btree215),
            Self::B262 => table!(btree262),
            Self::B263 => table!(btree263),
            Self::B264 => table!(btree264),
        }
    }
}

struct Table {
    steps: &'static [u32],
    param: &'static [[i32; 2]],
    nodes: &'static [u64],
    order: u32,
    exclusive_max: bool,
}

impl Table {
    fn distance(&self, np: &[u64; 6], index: usize) -> u64 {
        // Each low byte selects the interval for one of the six climate axes.
        let mut node = self.nodes[index];
        let mut sum = 0u64;
        for &value in np {
            let [min, max] = self.param[node as u8 as usize];
            node >>= 8;
            // MC-262252: 26.4 adds one to the upper-bound difference.
            let above = value
                .wrapping_sub(max as u64)
                .wrapping_add(self.exclusive_max as u64);
            let below = (min as u64).wrapping_sub(value);
            let d = if above as i64 > 0 {
                above
            } else if below as i64 > 0 {
                below
            } else {
                0
            };
            sum = sum.wrapping_add(d.wrapping_mul(d));
        }
        sum
    }

    fn search(
        &self,
        np: &[u64; 6],
        index: usize,
        mut best: usize,
        mut distance: u64,
        mut depth: usize,
    ) -> usize {
        if self.steps[depth] == 0 {
            return index;
        }
        // The last subtree can have fewer levels than its siblings.
        while index + self.steps[depth] as usize >= self.nodes.len() {
            depth += 1;
        }
        let step = self.steps[depth] as usize;
        let mut child = (self.nodes[index] >> 48) as usize;
        for _ in 0..self.order {
            let bound = self.distance(np, child);
            if bound < distance {
                let leaf = self.search(np, child, best, distance, depth + 1);
                let candidate = if child == leaf {
                    bound
                } else {
                    self.distance(np, leaf)
                };
                // Strict comparison retains the first leaf at a tied distance.
                if candidate < distance {
                    distance = candidate;
                    best = leaf;
                }
            }
            child += step;
            if child >= self.nodes.len() {
                break;
            }
        }
        best
    }

    /// Walks the same nodes as `search` (without pruning) and collects each leaf's biome id.
    fn leaves(&self, index: usize, mut depth: usize, out: &mut Vec<Biome>) {
        if self.steps[depth] == 0 {
            out.push(Biome((self.nodes[index] >> 48) as u8));
            return;
        }
        while index + self.steps[depth] as usize >= self.nodes.len() {
            depth += 1;
        }
        let step = self.steps[depth] as usize;
        let mut child = (self.nodes[index] >> 48) as usize;
        for _ in 0..self.order {
            self.leaves(child, depth + 1, out);
            child += step;
            if child >= self.nodes.len() {
                break;
            }
        }
    }
}

impl Biome {
    pub const SWAMP: Biome = Biome(6);

    /// Id for an overworld name from `name()`, or None when no overworld id has that name.
    pub fn from_name(name: &str) -> Option<Self> {
        (0..=u8::MAX)
            .map(Self)
            .find(|biome| biome.name() != "unknown" && biome.name() == name)
    }

    /// Overworld name for a cubiomes id, or "unknown" outside these trees.
    pub fn name(self) -> &'static str {
        match self.0 {
            0 => "ocean",
            1 => "plains",
            2 => "desert",
            3 => "windswept_hills",
            4 => "forest",
            5 => "taiga",
            6 => "swamp",
            7 => "river",
            10 => "frozen_ocean",
            11 => "frozen_river",
            12 => "snowy_plains",
            14 => "mushroom_fields",
            16 => "beach",
            21 => "jungle",
            23 => "sparse_jungle",
            24 => "deep_ocean",
            25 => "stony_shore",
            26 => "snowy_beach",
            27 => "birch_forest",
            29 => "dark_forest",
            30 => "snowy_taiga",
            32 => "old_growth_pine_taiga",
            34 => "windswept_forest",
            35 => "savanna",
            36 => "savanna_plateau",
            37 => "badlands",
            38 => "wooded_badlands",
            44 => "warm_ocean",
            45 => "lukewarm_ocean",
            46 => "cold_ocean",
            48 => "deep_lukewarm_ocean",
            49 => "deep_cold_ocean",
            50 => "deep_frozen_ocean",
            129 => "sunflower_plains",
            131 => "windswept_gravelly_hills",
            132 => "flower_forest",
            140 => "ice_spikes",
            155 => "old_growth_birch_forest",
            160 => "old_growth_spruce_taiga",
            163 => "windswept_savanna",
            165 => "eroded_badlands",
            168 => "bamboo_jungle",
            174 => "dripstone_caves",
            175 => "lush_caves",
            177 => "meadow",
            178 => "grove",
            179 => "snowy_slopes",
            180 => "jagged_peaks",
            181 => "frozen_peaks",
            182 => "stony_peaks",
            183 => "deep_dark",
            184 => "mangrove_swamp",
            185 => "cherry_grove",
            186 => "pale_garden",
            187 => "sulfur_caves",
            188 => "dappled_forest",
            189 => "ice_caves",
            _ => "unknown",
        }
    }
}

#[cfg(test)]
mod tests {
    use super::Tree;

    #[test]
    fn version_map() {
        use Tree::*;
        let cases = [
            ("1.20", B20),
            ("1.20.1", B20),
            ("1.20.2", B20),
            ("1.20.3", B20),
            ("1.20.4", B20),
            ("1.20.5", B20),
            ("1.20.6", B20),
            ("1.21", B20),
            ("1.21.1", B20),
            ("1.21.2", B20),
            ("1.21.3", B20),
            ("1.21.4", B21wd),
            ("1.21.5", B215),
            ("1.21.6", B215),
            ("1.21.7", B215),
            ("1.21.8", B215),
            ("1.21.9", B215),
            ("1.21.10", B215),
            ("1.21.11", B215),
            ("26.1", B215),
            ("26.2", B262),
            ("26.3", B263),
            ("26.4", B264),
        ];
        for (version, expected) in cases {
            assert_eq!(Tree::for_version(version), Some(expected), "{version}");
        }
        assert_eq!(Tree::for_version("1.19.2"), None);
        assert_eq!(Tree::for_version("26.5"), None);
    }

    #[test]
    fn leaves_match_the_oracle_biome_lists() {
        let rows = include_str!("../../../tests/fixtures/biomes-present/all.tsv");
        for (version, count) in [("1.21.4", 54), ("26.4", 57)] {
            let mut want: Vec<&str> = rows
                .lines()
                .skip(1)
                .filter_map(|line| line.split_once('\t'))
                .filter(|(v, _)| *v == version)
                .map(|(_, id)| id)
                .collect();
            want.sort();
            assert_eq!(want.len(), count, "{version}");
            let tree = Tree::for_version(version).unwrap();
            let mut got: Vec<&str> = tree.leaves().into_iter().map(|b| b.name()).collect();
            got.sort();
            assert_eq!(got, want, "{version}");
        }
    }
}
