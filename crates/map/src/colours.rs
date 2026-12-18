// Ported from cubiomes c46948910d util.c (initBiomeColors), MIT, Copyright (c) 2020 Cubitect.
//
// MIT License
//
// Copyright (c) 2020 Cubitect
//
// Permission is hereby granted, free of charge, to any person obtaining a copy
// of this software and associated documentation files (the "Software"), to deal
// in the Software without restriction, including without limitation the rights
// to use, copy, modify, merge, publish, distribute, sublicense, and/or sell
// copies of the Software, and to permit persons to whom the Software is
// furnished to do so, subject to the following conditions:
//
// The above copyright notice and this permission notice shall be included in all
// copies or substantial portions of the Software.
//
// THE SOFTWARE IS PROVIDED "AS IS", WITHOUT WARRANTY OF ANY KIND, EXPRESS OR
// IMPLIED, INCLUDING BUT NOT LIMITED TO THE WARRANTIES OF MERCHANTABILITY,
// FITNESS FOR A PARTICULAR PURPOSE AND NONINFRINGEMENT. IN NO EVENT SHALL THE
// AUTHORS OR COPYRIGHT HOLDERS BE LIABLE FOR ANY CLAIM, DAMAGES OR OTHER
// LIABILITY, WHETHER IN AN ACTION OF CONTRACT, TORT OR OTHERWISE, ARISING FROM,
// OUT OF OR IN CONNECTION WITH THE SOFTWARE OR THE USE OR OTHER DEALINGS IN THE
// SOFTWARE.

/// RGB colour per biome id; ids cubiomes does not colour stay black.
pub const COLOURS: [[u8; 3]; 256] = [
    [0x00, 0x00, 0x70], // 0 ocean
    [0x8d, 0xb3, 0x60], // 1 plains
    [0xfa, 0x94, 0x18], // 2 desert
    [0x60, 0x60, 0x60], // 3 windswept_hills
    [0x05, 0x66, 0x21], // 4 forest
    [0x0b, 0x6a, 0x5f], // 5 taiga
    [0x07, 0xf9, 0xb2], // 6 swamp
    [0x00, 0x00, 0xff], // 7 river
    [0x57, 0x25, 0x26], // 8 nether_wastes
    [0x80, 0x80, 0xff], // 9 the_end
    [0x70, 0x70, 0xd6], // 10 frozen_ocean
    [0xa0, 0xa0, 0xff], // 11 frozen_river
    [0xff, 0xff, 0xff], // 12 snowy_plains
    [0xa0, 0xa0, 0xa0], // 13 snowy_mountains
    [0xff, 0x00, 0xff], // 14 mushroom_fields
    [0xa0, 0x00, 0xff], // 15 mushroom_field_shore
    [0xfa, 0xde, 0x55], // 16 beach
    [0xd2, 0x5f, 0x12], // 17 desert_hills
    [0x22, 0x55, 0x1c], // 18 wooded_hills
    [0x16, 0x39, 0x33], // 19 taiga_hills
    [0x72, 0x78, 0x9a], // 20 mountain_edge
    [0x50, 0x7b, 0x0a], // 21 jungle
    [0x2c, 0x42, 0x05], // 22 jungle_hills
    [0x60, 0x93, 0x0f], // 23 sparse_jungle
    [0x00, 0x00, 0x30], // 24 deep_ocean
    [0xa2, 0xa2, 0x84], // 25 stony_shore
    [0xfa, 0xf0, 0xc0], // 26 snowy_beach
    [0x30, 0x74, 0x44], // 27 birch_forest
    [0x1f, 0x5f, 0x32], // 28 birch_forest_hills
    [0x40, 0x51, 0x1a], // 29 dark_forest
    [0x31, 0x55, 0x4a], // 30 snowy_taiga
    [0x24, 0x3f, 0x36], // 31 snowy_taiga_hills
    [0x59, 0x66, 0x51], // 32 old_growth_pine_taiga
    [0x45, 0x4f, 0x3e], // 33 giant_tree_taiga_hills
    [0x5b, 0x73, 0x52], // 34 windswept_forest
    [0xbd, 0xb2, 0x5f], // 35 savanna
    [0xa7, 0x9d, 0x64], // 36 savanna_plateau
    [0xd9, 0x45, 0x15], // 37 badlands
    [0xb0, 0x97, 0x65], // 38 wooded_badlands
    [0xca, 0x8c, 0x65], // 39 badlands_plateau
    [0x4b, 0x4b, 0xab], // 40 small_end_islands
    [0xc9, 0xc9, 0x59], // 41 end_midlands
    [0xb5, 0xb5, 0x36], // 42 end_highlands
    [0x70, 0x70, 0xcc], // 43 end_barrens
    [0x00, 0x00, 0xac], // 44 warm_ocean
    [0x00, 0x00, 0x90], // 45 lukewarm_ocean
    [0x20, 0x20, 0x70], // 46 cold_ocean
    [0x00, 0x00, 0x50], // 47 deep_warm_ocean
    [0x00, 0x00, 0x40], // 48 deep_lukewarm_ocean
    [0x20, 0x20, 0x38], // 49 deep_cold_ocean
    [0x40, 0x40, 0x90], // 50 deep_frozen_ocean
    [0x2f, 0x56, 0x0f], // 51 seasonal_forest
    [0x47, 0x84, 0x0e], // 52 rainforest
    [0x78, 0x9e, 0x31], // 53 shrubland
    [0, 0, 0],          // 54
    [0, 0, 0],          // 55
    [0, 0, 0],          // 56
    [0, 0, 0],          // 57
    [0, 0, 0],          // 58
    [0, 0, 0],          // 59
    [0, 0, 0],          // 60
    [0, 0, 0],          // 61
    [0, 0, 0],          // 62
    [0, 0, 0],          // 63
    [0, 0, 0],          // 64
    [0, 0, 0],          // 65
    [0, 0, 0],          // 66
    [0, 0, 0],          // 67
    [0, 0, 0],          // 68
    [0, 0, 0],          // 69
    [0, 0, 0],          // 70
    [0, 0, 0],          // 71
    [0, 0, 0],          // 72
    [0, 0, 0],          // 73
    [0, 0, 0],          // 74
    [0, 0, 0],          // 75
    [0, 0, 0],          // 76
    [0, 0, 0],          // 77
    [0, 0, 0],          // 78
    [0, 0, 0],          // 79
    [0, 0, 0],          // 80
    [0, 0, 0],          // 81
    [0, 0, 0],          // 82
    [0, 0, 0],          // 83
    [0, 0, 0],          // 84
    [0, 0, 0],          // 85
    [0, 0, 0],          // 86
    [0, 0, 0],          // 87
    [0, 0, 0],          // 88
    [0, 0, 0],          // 89
    [0, 0, 0],          // 90
    [0, 0, 0],          // 91
    [0, 0, 0],          // 92
    [0, 0, 0],          // 93
    [0, 0, 0],          // 94
    [0, 0, 0],          // 95
    [0, 0, 0],          // 96
    [0, 0, 0],          // 97
    [0, 0, 0],          // 98
    [0, 0, 0],          // 99
    [0, 0, 0],          // 100
    [0, 0, 0],          // 101
    [0, 0, 0],          // 102
    [0, 0, 0],          // 103
    [0, 0, 0],          // 104
    [0, 0, 0],          // 105
    [0, 0, 0],          // 106
    [0, 0, 0],          // 107
    [0, 0, 0],          // 108
    [0, 0, 0],          // 109
    [0, 0, 0],          // 110
    [0, 0, 0],          // 111
    [0, 0, 0],          // 112
    [0, 0, 0],          // 113
    [0, 0, 0],          // 114
    [0, 0, 0],          // 115
    [0, 0, 0],          // 116
    [0, 0, 0],          // 117
    [0, 0, 0],          // 118
    [0, 0, 0],          // 119
    [0, 0, 0],          // 120
    [0, 0, 0],          // 121
    [0, 0, 0],          // 122
    [0, 0, 0],          // 123
    [0, 0, 0],          // 124
    [0, 0, 0],          // 125
    [0, 0, 0],          // 126
    [0x00, 0x00, 0x00], // 127 the_void
    [0, 0, 0],          // 128
    [0xb5, 0xdb, 0x88], // 129 sunflower_plains
    [0xff, 0xbc, 0x40], // 130 desert_lakes
    [0x88, 0x88, 0x88], // 131 windswept_gravelly_hills
    [0x2d, 0x8e, 0x49], // 132 flower_forest
    [0x33, 0x92, 0x87], // 133 taiga_mountains
    [0x2f, 0xff, 0xda], // 134 swamp_hills
    [0, 0, 0],          // 135
    [0, 0, 0],          // 136
    [0, 0, 0],          // 137
    [0, 0, 0],          // 138
    [0, 0, 0],          // 139
    [0xb4, 0xdc, 0xdc], // 140 ice_spikes
    [0, 0, 0],          // 141
    [0, 0, 0],          // 142
    [0, 0, 0],          // 143
    [0, 0, 0],          // 144
    [0, 0, 0],          // 145
    [0, 0, 0],          // 146
    [0, 0, 0],          // 147
    [0, 0, 0],          // 148
    [0x78, 0xa3, 0x32], // 149 modified_jungle
    [0, 0, 0],          // 150
    [0x88, 0xbb, 0x37], // 151 modified_jungle_edge
    [0, 0, 0],          // 152
    [0, 0, 0],          // 153
    [0, 0, 0],          // 154
    [0x58, 0x9c, 0x6c], // 155 old_growth_birch_forest
    [0x47, 0x87, 0x5a], // 156 tall_birch_hills
    [0x68, 0x79, 0x42], // 157 dark_forest_hills
    [0x59, 0x7d, 0x72], // 158 snowy_taiga_mountains
    [0, 0, 0],          // 159
    [0x81, 0x8e, 0x79], // 160 old_growth_spruce_taiga
    [0x6d, 0x77, 0x66], // 161 giant_spruce_taiga_hills
    [0x83, 0x9b, 0x7a], // 162 modified_gravelly_mountains
    [0xe5, 0xda, 0x87], // 163 windswept_savanna
    [0xcf, 0xc5, 0x8c], // 164 shattered_savanna_plateau
    [0xff, 0x6d, 0x3d], // 165 eroded_badlands
    [0xd8, 0xbf, 0x8d], // 166 modified_wooded_badlands_plateau
    [0xf2, 0xb4, 0x8d], // 167 modified_badlands_plateau
    [0x84, 0x95, 0x00], // 168 bamboo_jungle
    [0x5c, 0x6c, 0x04], // 169 bamboo_jungle_hills
    [0x4d, 0x3a, 0x2e], // 170 soul_sand_valley
    [0x98, 0x1a, 0x11], // 171 crimson_forest
    [0x49, 0x90, 0x7b], // 172 warped_forest
    [0x64, 0x5f, 0x63], // 173 basalt_deltas
    [0x4e, 0x30, 0x12], // 174 dripstone_caves
    [0x28, 0x3c, 0x00], // 175 lush_caves
    [0, 0, 0],          // 176
    [0x60, 0xa4, 0x45], // 177 meadow
    [0x47, 0x72, 0x6c], // 178 grove
    [0xc4, 0xc4, 0xc4], // 179 snowy_slopes
    [0xdc, 0xdc, 0xc8], // 180 jagged_peaks
    [0xb0, 0xb3, 0xce], // 181 frozen_peaks
    [0x7b, 0x8f, 0x74], // 182 stony_peaks
    [0x03, 0x1f, 0x29], // 183 deep_dark
    [0x2c, 0xcc, 0x8e], // 184 mangrove_swamp
    [0xff, 0x91, 0xc8], // 185 cherry_grove
    [0x69, 0x6d, 0x95], // 186 pale_garden
    [0xc8, 0xd2, 0x32], // 187 sulfur_caves
    [0xeb, 0x92, 0x34], // 188 dappled_forest
    [0x37, 0xc5, 0xc8], // 189 ice_caves
    [0, 0, 0],          // 190
    [0, 0, 0],          // 191
    [0, 0, 0],          // 192
    [0, 0, 0],          // 193
    [0, 0, 0],          // 194
    [0, 0, 0],          // 195
    [0, 0, 0],          // 196
    [0, 0, 0],          // 197
    [0, 0, 0],          // 198
    [0, 0, 0],          // 199
    [0, 0, 0],          // 200
    [0, 0, 0],          // 201
    [0, 0, 0],          // 202
    [0, 0, 0],          // 203
    [0, 0, 0],          // 204
    [0, 0, 0],          // 205
    [0, 0, 0],          // 206
    [0, 0, 0],          // 207
    [0, 0, 0],          // 208
    [0, 0, 0],          // 209
    [0, 0, 0],          // 210
    [0, 0, 0],          // 211
    [0, 0, 0],          // 212
    [0, 0, 0],          // 213
    [0, 0, 0],          // 214
    [0, 0, 0],          // 215
    [0, 0, 0],          // 216
    [0, 0, 0],          // 217
    [0, 0, 0],          // 218
    [0, 0, 0],          // 219
    [0, 0, 0],          // 220
    [0, 0, 0],          // 221
    [0, 0, 0],          // 222
    [0, 0, 0],          // 223
    [0, 0, 0],          // 224
    [0, 0, 0],          // 225
    [0, 0, 0],          // 226
    [0, 0, 0],          // 227
    [0, 0, 0],          // 228
    [0, 0, 0],          // 229
    [0, 0, 0],          // 230
    [0, 0, 0],          // 231
    [0, 0, 0],          // 232
    [0, 0, 0],          // 233
    [0, 0, 0],          // 234
    [0, 0, 0],          // 235
    [0, 0, 0],          // 236
    [0, 0, 0],          // 237
    [0, 0, 0],          // 238
    [0, 0, 0],          // 239
    [0, 0, 0],          // 240
    [0, 0, 0],          // 241
    [0, 0, 0],          // 242
    [0, 0, 0],          // 243
    [0, 0, 0],          // 244
    [0, 0, 0],          // 245
    [0, 0, 0],          // 246
    [0, 0, 0],          // 247
    [0, 0, 0],          // 248
    [0, 0, 0],          // 249
    [0, 0, 0],          // 250
    [0, 0, 0],          // 251
    [0, 0, 0],          // 252
    [0, 0, 0],          // 253
    [0, 0, 0],          // 254
    [0, 0, 0],          // 255
];

#[cfg(test)]
mod tests {
    use super::COLOURS;

    #[test]
    fn rows_match_fixture() {
        let path = concat!(
            env!("CARGO_MANIFEST_DIR"),
            "/../../tests/fixtures/map/colours.tsv"
        );
        let data = std::fs::read_to_string(path).unwrap();
        let mut count = 0;
        for line in data.lines().skip(1) {
            let f = line.split('\t').collect::<Vec<_>>();
            let id: usize = f[0].parse().unwrap();
            let rgb = [f[2], f[3], f[4]].map(|v| v.parse::<u8>().unwrap());
            assert_eq!(COLOURS[id], rgb, "biome {id} {}", f[1]);
            count += 1;
        }
        assert_eq!(count, 97);
    }
}
