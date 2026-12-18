// Port of cubiomes c46948910d features/fortress.c, MIT, Copyright (c) 2020 Cubitect.
// See lib.rs for the full license.

use super::chunk_random;
use Kind::*;
use mcrng::JavaRandom;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[repr(u8)]
pub enum Kind {
    Start,
    Bridge,
    Crossing,
    Room,
    Stairs,
    Throne,
    Entrance,
    Corridor,
    CorridorCrossing,
    RightTurn,
    LeftTurn,
    CorridorStairs,
    Balcony,
    WartRoom,
    End,
}

// Selection order, weight, cap (zero means unlimited), may repeat immediately.
const BRIDGES: &[(Kind, i32, u8, bool)] = &[
    (Bridge, 30, 0, true),
    (Crossing, 10, 4, false),
    (Room, 10, 4, false),
    (Stairs, 10, 3, false),
    (Throne, 5, 2, false),
    (Entrance, 5, 1, false),
];
const CASTLE: &[(Kind, i32, u8, bool)] = &[
    (Corridor, 25, 0, true),
    (CorridorCrossing, 15, 5, false),
    (RightTurn, 5, 10, false),
    (LeftTurn, 5, 10, false),
    (CorridorStairs, 10, 3, true),
    (Balcony, 7, 2, false),
    (WartRoom, 5, 2, false),
];

#[derive(Clone, Copy, Debug)]
pub struct Piece {
    pub kind: Kind,
    /// North, east, south, west in that order.
    pub rot: u8,
    pub min: [i64; 3],
    pub max: [i64; 3],
}

impl Piece {
    pub fn crossroads(&self) -> bool {
        matches!(self.kind, Start | Crossing)
    }

    // The attachment point is the middle of the doorway on the incoming face.
    fn new(kind: Kind, rot: u8, [x, y, z]: [i64; 3]) -> Self {
        let (width, height, length, drop) = match kind {
            Start | Crossing => (19, 10, 19, 3),
            Bridge => (5, 10, 19, 3),
            Room => (7, 9, 7, 0),
            Stairs => (7, 11, 7, 0),
            Throne => (7, 8, 9, 0),
            Entrance | WartRoom => (13, 14, 13, 3),
            Corridor | CorridorCrossing | RightTurn | LeftTurn => (5, 7, 5, 0),
            CorridorStairs => (5, 14, 10, 7),
            Balcony => (9, 7, 9, 0),
            End => (5, 10, 8, 3),
        };
        let half = width / 2;
        let (x, z, dx, dz) = match rot {
            0 => (x - half, z - length + 1, width, length),
            1 => (x, z - half, length, width),
            2 => (x - half, z, width, length),
            _ => (x - length + 1, z - half, length, width),
        };
        Self {
            kind,
            rot,
            min: [x, y - drop, z],
            max: [x + dx - 1, y - drop + height - 1, z + dz - 1],
        }
    }

    fn exit(&self, rot: u8, offset: i64, rise: i64) -> [i64; 3] {
        let [x, y, z] = self.min;
        let (x, z) = match rot {
            0 => (x + offset, z - 1),
            1 => (self.max[0] + 1, z + offset),
            2 => (x + offset, self.max[2] + 1),
            _ => (x - 1, z + offset),
        };
        [x, y + rise, z]
    }
}

struct Builder {
    rng: JavaRandom,
    pieces: Vec<Piece>,
    pending: Vec<(usize, u8)>,
    counts: [u8; 15],
    last: Kind,
}

impl Builder {
    fn fits(&self, p: Piece) -> bool {
        p.min[1] > 10
            && !self
                .pieces
                .iter()
                .any(|other| (0..3).all(|i| p.min[i] <= other.max[i] && other.min[i] <= p.max[i]))
    }

    fn choose(&mut self, pos: [i64; 3], rot: u8, depth: u8, castle: bool) -> Option<Piece> {
        let pool = if castle { CASTLE } else { BRIDGES };
        let mut total = 0;
        for &(kind, weight, cap, _) in pool {
            if cap == 0 || self.counts[kind as usize] < cap {
                total += weight;
            }
        }
        // Stop when only the unlimited straight piece remains.
        if total > pool[0].1 && depth <= 30 {
            for _ in 0..5 {
                let mut roll = self.rng.next_int_bound(total);
                for &(kind, weight, cap, repeat) in pool {
                    if cap != 0 && self.counts[kind as usize] >= cap {
                        continue;
                    }
                    roll -= weight;
                    if roll >= 0 {
                        continue;
                    }
                    if !repeat && kind == self.last {
                        break;
                    }
                    let piece = Piece::new(kind, rot, pos);
                    // On collision try the following entry with the same roll.
                    if self.fits(piece) {
                        if matches!(kind, LeftTurn | RightTurn) {
                            self.rng.next_int_bound(3); // chest
                        }
                        if cap != 0 {
                            self.counts[kind as usize] += 1;
                        }
                        self.last = kind;
                        return Some(piece);
                    }
                }
            }
        }
        let end = Piece::new(End, rot, pos);
        if self.fits(end) {
            self.rng.next_int(); // end rubble seed
            Some(end)
        } else {
            None
        }
    }

    fn expand(&mut self, index: usize, depth: u8) {
        let p = self.pieces[index];
        let front = p.rot;
        let (left, right) = if front.is_multiple_of(2) {
            (3, 1)
        } else {
            (0, 2)
        };
        let mut attach = |rot: u8, offset, rise, castle| {
            let pos = p.exit(rot, offset, rise);
            let start = self.pieces[0].min;
            let castle = if p.kind == Balcony {
                self.rng.next_int_bound(8) > 0
            } else {
                castle
            };
            // The distance check uses the first block of the three-wide door.
            let x = pos[0] - i64::from(rot.is_multiple_of(2));
            let z = pos[2] - i64::from(!rot.is_multiple_of(2));
            if (x - start[0]).abs() > 112 || (z - start[2]).abs() > 112 {
                // The out-of-range end consumes a seed but is never added to the list.
                if self.fits(Piece::new(End, rot, pos)) {
                    self.rng.next_int();
                }
                return;
            }
            if let Some(piece) = self.choose(pos, rot, depth + 1, castle) {
                self.pending.push((self.pieces.len(), depth + 1));
                self.pieces.push(piece);
            }
        };
        match p.kind {
            Start | Crossing | Room | CorridorCrossing => {
                let (offset, rise) = match p.kind {
                    Room => (3, 0),
                    CorridorCrossing => (2, 0),
                    _ => (9, 3),
                };
                for rot in [front, left, right] {
                    attach(rot, offset, rise, p.kind == CorridorCrossing);
                }
            }
            Bridge => attach(front, 2, 3, false),
            Stairs => attach(right, 3, 6, false),
            Entrance => attach(front, 6, 3, true),
            Corridor | CorridorStairs => attach(front, 2, 0, true),
            RightTurn => attach(right, 2, 0, true),
            LeftTurn => attach(left, 2, 0, true),
            Balcony => {
                let offset = if matches!(front, 0 | 3) { 6 } else { 2 };
                attach(left, offset, 0, true);
                attach(right, offset, 0, true);
            }
            WartRoom => {
                attach(front, 6, 3, true);
                attach(front, 6, 11, true);
            }
            Throne | End => {}
        }
    }
}

/// Generate inclusive piece boxes in insertion order, before vertical relocation.
pub fn pieces(seed: i64, cx: i32, cz: i32) -> Vec<Piece> {
    generate(seed, cx, cz).pieces
}

/// Vanilla moves the entire structure after draining the pending list.
/// cubiomes returns before this step, so report height as unverified.
pub fn placed_pieces(seed: i64, cx: i32, cz: i32) -> Vec<Piece> {
    let Builder {
        mut pieces,
        mut rng,
        ..
    } = generate(seed, cx, cz);
    let min_y = pieces.iter().map(|p| p.min[1]).min().unwrap();
    let max_y = pieces.iter().map(|p| p.max[1]).max().unwrap();
    let span = 70 - 48 + 1 - (max_y - min_y + 1);
    let target = 48
        + if span > 1 {
            i64::from(rng.next_int_bound(span as i32))
        } else {
            0
        };
    for piece in &mut pieces {
        piece.min[1] += target - min_y;
        piece.max[1] += target - min_y;
    }
    pieces
}

fn generate(seed: i64, cx: i32, cz: i32) -> Builder {
    let mut rng = chunk_random(seed, cx, cz);
    let x = i64::from(cx) * 16 + 2;
    let z = i64::from(cz) * 16 + 2;
    let start = Piece {
        kind: Start,
        rot: rng.next_int_bound(4) as u8,
        min: [x, 64, z],
        max: [x + 18, 73, z + 18],
    };
    let mut builder = Builder {
        rng,
        pieces: vec![start],
        pending: Vec::new(),
        counts: [0; 15],
        last: Start,
    };
    builder.expand(0, 0);
    while !builder.pending.is_empty() {
        let i = builder.rng.next_int_bound(builder.pending.len() as i32);
        let (index, depth) = builder.pending.remove(i as usize);
        builder.expand(index, depth);
    }
    builder
}
