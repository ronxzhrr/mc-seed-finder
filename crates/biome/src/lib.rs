// Ported from cubiomes c46948910d biomenoise.h, MIT, Copyright (c) 2020 Cubitect.
//! Overworld climate sampling and version-specific biome lookup at quart resolution.

mod climate;
mod noise;
mod spline;
mod tables;
mod tree;

pub use climate::Noise;
pub use noise::Perlin;
pub use tree::{Biome, Tree};
