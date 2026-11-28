// KasKold — Air-gapped offline signing device for Kaspa
// Copyright (C) 2025-2026 KasSigner Project (kassigner@proton.me)
//
// This program is free software: you can redistribute it and/or modify
// it under the terms of the GNU General Public License as published by
// the Free Software Foundation, either version 3 of the License, or
// (at your option) any later version.
//
// This program is distributed in the hope that it will be useful,
// but WITHOUT ANY WARRANTY; without even the implied warranty of
// MERCHANTABILITY or FITNESS FOR A PARTICULAR PURPOSE. See the
// GNU General Public License for more details.
//
// You should have received a copy of the GNU General Public License
// along with this program. If not, see <https://www.gnu.org/licenses/>.

// Optional additive dice entropy.

use shared_signer::creation_flow::{valid_dice_target, DICE_ROLL_TARGETS};

/// Rolls the largest offered target needs.
const CAPACITY: usize = largest(&DICE_ROLL_TARGETS);

const fn largest(targets: &[usize]) -> usize {
    let mut index = 0;
    let mut most = 0;
    while index < targets.len() {
        if targets[index] > most {
            most = targets[index];
        }
        index += 1;
    }
    most
}

/// Dice roll entropy collector.
///
/// Each dice roll (1-6) contributes log2(6) ≈ 2.585 bits of entropy. Dice is
/// never a seed's only source: the rolls are hashed with SHA-256 and mixed into
/// the mandatory camera and WDEV entropy. The user picks one of
/// [`DICE_ROLL_TARGETS`] before rolling.
pub struct DiceCollector {
    /// Raw dice values (1-6)
    pub rolls: [u8; CAPACITY],
    /// Number of rolls collected
    pub count: usize,
    /// Target number of rolls
    pub target: usize,
}

impl Default for DiceCollector {
    /// An empty collector at the smallest offered target.
    fn default() -> Self {
        Self { rolls: [0; CAPACITY], count: 0, target: DICE_ROLL_TARGETS[0] }
    }
}

impl DiceCollector {
    /// Reconfigure this collector for one of [`DICE_ROLL_TARGETS`].
    /// Returns false rather than silently clamping an invalid target.
    pub fn configure_target(&mut self, target: usize) -> bool {
        if !valid_dice_target(target) {
            return false;
        }
        self.zeroize();
        self.target = target;
        true
    }

    /// Add a dice roll (value 1-6)
    pub fn add_roll(&mut self, value: u8) -> bool {
        if !(1..=6).contains(&value) || self.count >= self.target {
            return false;
        }
        self.rolls[self.count] = value;
        self.count += 1;
        true
    }

    /// Remove last roll
    pub fn undo(&mut self) {
        if self.count > 0 {
            self.count -= 1;
            self.rolls[self.count] = 0;
        }
    }

    /// Check if we have enough rolls
    pub fn is_complete(&self) -> bool {
        self.count >= self.target
    }

    /// Zeroize every collected roll and reset the collector.
    pub fn zeroize(&mut self) {
        shared_signer::bytes::zeroize_bytes(&mut self.rolls);
        shared_signer::bytes::volatile_clear(core::slice::from_mut(&mut self.count), 0usize);
    }
}

impl Drop for DiceCollector {
    fn drop(&mut self) {
        self.zeroize();
    }
}
