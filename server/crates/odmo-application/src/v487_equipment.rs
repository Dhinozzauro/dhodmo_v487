//! Effects of the Tamer's equipment and costumes on the v487 bench.
//!
//! An equipped item names a skill whose applies are `[A, kind, B]`:
//! `A` is the client's `nTable_Parameter` (4 max DS, 9 move speed, 15 EXP...),
//! `kind` 101 adds `B`, 102 adds `B` percent of the base, 105 is a percent
//! bonus (EXP). The client adds the status ones to what it shows
//! (`FMTamer::_CalEquip`), scaled by the item's skill rate and only while the
//! item has not expired. The server uses the same numbers for what only it
//! decides: kill EXP and the HP/DS ceiling.
//!
//! `LDMO/tools/extract_v487_equipment_skills.py` writes the table.

use std::collections::HashMap;
use std::sync::OnceLock;

pub const APPLY_MAXHP: i32 = 3;
pub const APPLY_MAXDS: i32 = 4;
pub const APPLY_AP: i32 = 5;
pub const APPLY_DP: i32 = 7;
pub const APPLY_MOVE_SPEED: i32 = 9;
pub const APPLY_EXP: i32 = 15;

const RECORD_LEN: usize = 69;
const ACCESSORY_SLOTS: [usize; 4] = [7, 8, 9, 12];
const FLAT: i32 = 101;
const PERCENT: i32 = 102;
const BONUS_PERCENT: i32 = 105;

fn table() -> &'static HashMap<u32, Vec<[i32; 3]>> {
    static TABLE: OnceLock<HashMap<u32, Vec<[i32; 3]>>> = OnceLock::new();
    TABLE.get_or_init(|| {
        serde_json::from_str::<HashMap<String, Vec<[i32; 3]>>>(include_str!("v487_equipment_skills.json"))
            .unwrap_or_default()
            .into_iter()
            .filter_map(|(id, applies)| id.parse().ok().map(|id| (id, applies)))
            .collect()
    })
}

/// Applies of every equipped, unexpired item, each with the item's skill rate.
fn active(equipment: &[u8], now: u32) -> Vec<([i32; 3], i32)> {
    let mut out = Vec::new();
    for (slot, record) in equipment.chunks_exact(RECORD_LEN).enumerate() {
        if ACCESSORY_SLOTS.contains(&slot) {
            continue;
        }
        let item = u32::from_le_bytes([record[0], record[1], record[2], record[3]]);
        let rate = i32::from(record[6]);
        let end = u32::from_le_bytes([record[65], record[66], record[67], record[68]]);
        if item == 0 || rate == 0 || end == u32::MAX || (end != 0 && end <= now) {
            continue;
        }
        if let Some(applies) = table().get(&item) {
            out.extend(applies.iter().map(|apply| (*apply, rate)));
        }
    }
    out
}

/// What the equipment adds to the status `apply` of a Tamer whose own value is `base`.
pub fn status_bonus(equipment: &[u8], now: u32, apply: i32, base: i32) -> i32 {
    active(equipment, now)
        .into_iter()
        .filter(|([a, _, _], _)| *a == apply)
        .map(|([_, kind, b], rate)| {
            let value = match kind {
                FLAT => i64::from(b),
                PERCENT => i64::from(base) * i64::from(b) / 100,
                _ => 0,
            };
            (value * i64::from(rate) / 100) as i32
        })
        .sum()
}

/// EXP bonus in percent from the equipment (a costume with EXP+1000% gives 1000).
pub fn exp_percent(equipment: &[u8], now: u32) -> i64 {
    active(equipment, now)
        .into_iter()
        .filter(|([a, kind, _], _)| *a == APPLY_EXP && *kind == BONUS_PERCENT)
        .map(|([_, _, b], rate)| i64::from(b) * i64::from(rate) / 100)
        .sum()
}

/// `gain` raised by the equipment's EXP bonus.
pub fn with_exp_bonus(equipment: &[u8], now: u32, gain: i64) -> i64 {
    gain.saturating_add(gain.saturating_mul(exp_percent(equipment, now)) / 100)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn wearing(item: u32, rate: u8, end: u32) -> Vec<u8> {
        let mut equipment = vec![0u8; 16 * RECORD_LEN];
        let costume = 5 * RECORD_LEN;
        equipment[costume..costume + 4].copy_from_slice(&item.to_le_bytes());
        equipment[costume + 6] = rate;
        equipment[costume + 65..costume + 69].copy_from_slice(&end.to_le_bytes());
        equipment
    }

    #[test]
    fn newbies_yellow_soccer_uniform_gives_its_skill() {
        // 17102 -> skill 2000026: MaxDS+1000 / MS+77% / EXP+1000%.
        let equipment = wearing(17102, 100, 2_000_000_000);
        assert_eq!(status_bonus(&equipment, 1_000, APPLY_MAXDS, 500), 1000);
        assert_eq!(status_bonus(&equipment, 1_000, 9, 600), 462);
        assert_eq!(exp_percent(&equipment, 1_000), 1000);
        assert_eq!(with_exp_bonus(&equipment, 1_000, 50), 550);
    }

    #[test]
    fn expired_unrated_or_missing_costume_gives_nothing() {
        assert_eq!(exp_percent(&wearing(17102, 100, 999), 1_000), 0);
        assert_eq!(exp_percent(&wearing(17102, 0, 2_000_000_000), 1_000), 0);
        assert_eq!(exp_percent(&wearing(0, 100, 0), 1_000), 0);
        assert_eq!(with_exp_bonus(&[], 1_000, 50), 50);
    }
}
