//! Per-level base stats for the v487 bench client.
//!
//! The v487 client only moves the level on 1019 and shows the stats the server
//! sends in 1043 (`RecvAllStat`). Its own formulas (FmTamer.cpp, FmDigimon.cpp)
//! read `DMBase.bin` by level and type, plus the digimon's `Digimon_List`
//! base stats. `LDMO/tools/extract_v487_base_stats.py` exports both tables to
//! the JSON named by `ODMO_V487_BASE_STATS`; without it nothing changes.

use std::collections::HashMap;
use std::sync::OnceLock;

use serde::Deserialize;

#[derive(Debug, Default, Clone, Copy, Deserialize)]
pub struct LevelRow {
    pub hp: i32,
    pub ds: i32,
    pub ms: i32,
    pub de: i32,
    pub ev: i32,
    pub cr: i32,
    pub at: i32,
    pub hr: i32,
    /// Experience needed to leave this level, in hundredths (the client shows
    /// exp / 100); 0 when the export predates the field.
    #[serde(default)]
    pub exp: i64,
}

#[derive(Debug, Default, Clone, Copy, Deserialize)]
pub struct DigimonBase {
    #[serde(rename = "type")]
    pub kind: u8,
    pub hp: i32,
    pub ds: i32,
    pub de: i32,
    pub ev: i32,
    pub ms: i32,
    pub cr: i32,
    pub at: i32,
    #[serde(rename = "as")]
    pub attack_speed: i32,
    pub ar: i32,
    pub ht: i32,
}

#[derive(Debug, Default, Deserialize)]
pub struct BaseStats {
    pub tamer: HashMap<String, HashMap<String, LevelRow>>,
    pub digimon_level: HashMap<String, HashMap<String, LevelRow>>,
    pub digimon: HashMap<String, DigimonBase>,
}

pub const LEVEL_CAP: u8 = 200;
const LAST_TABLE_LEVEL: u8 = 120;

fn ladmo_exp_required(level: u8, partner: bool) -> i64 {
    static CURVE: OnceLock<Vec<[i64; 2]>> = OnceLock::new();
    let rows = CURVE.get_or_init(|| serde_json::from_str(include_str!("v487_exp_curve.json"))
        .expect("validated LADMO experience curve"));
    let index = usize::from(level.max(1) - 1).min(rows.len() - 1);
    rows[index][usize::from(partner)] / 100
}

impl BaseStats {
    fn level_row(
        table: &HashMap<String, HashMap<String, LevelRow>>,
        kind: i32,
        level: u8,
    ) -> Option<LevelRow> {
        table.get(&kind.to_string())?.get(&level.min(LAST_TABLE_LEVEL).to_string()).copied()
    }

    /// Tamer type of a tamer model: 80001 is type 1 (Tamer.bin s_nTamerType).
    fn tamer_type(model: i32) -> i32 {
        if (80_001..80_100).contains(&model) {
            model - 80_000
        } else {
            1
        }
    }

    /// Add `gain` experience with the client's own per-level requirement
    /// (DMBase exp / 100). Returns None when a level has no requirement, so
    /// the caller can keep its own curve.
    fn gain_levels(
        table: &HashMap<String, HashMap<String, LevelRow>>,
        kind: i32,
        mut level: u8,
        mut exp: i64,
        gain: i64,
        ladmo_curve: Option<bool>,
    ) -> Option<(u8, i64, bool)> {
        exp = exp.saturating_add(gain.max(0));
        let mut leveled = false;
        while level < LEVEL_CAP {
            let needed = if let Some(partner) = ladmo_curve {
                ladmo_exp_required(level, partner)
            } else {
                Self::level_row(table, kind, level)?.exp / 100
            };
            if needed <= 0 {
                return None;
            }
            if exp < needed {
                break;
            }
            exp -= needed;
            level += 1;
            leveled = true;
        }
        Some((level.max(1), if level >= LEVEL_CAP { 0 } else { exp.max(0) }, leveled))
    }

    /// Tamer level gain on the client's curve.
    pub fn tamer_gain(&self, character: &odmo_types::CharacterSummary, gain: i64) -> Option<(u8, i64, bool)> {
        Self::gain_levels(
            &self.tamer,
            Self::tamer_type(character.model),
            character.level,
            character.current_experience,
            gain,
            Some(false),
        )
    }

    /// Partner level gain on the client's curve for the partner's digimon type.
    pub fn partner_gain(&self, character: &odmo_types::CharacterSummary, gain: i64) -> Option<(u8, i64, bool)> {
        let base = self
            .digimon
            .get(&character.partner_current_type.to_string())
            .or_else(|| self.digimon.get(&character.partner_model.to_string()))?;
        Self::gain_levels(
            &self.digimon_level,
            i32::from(base.kind),
            character.partner_level,
            character.partner_current_experience,
            gain,
            Some(true),
        )
    }

    /// Rewrite the tamer and partner stats from the tables for their current
    /// levels. Current HP and DS are kept, capped at the new maximum.
    pub fn apply(&self, character: &mut odmo_types::CharacterSummary) -> bool {
        let mut changed = false;
        if let Some(row) =
            Self::level_row(&self.tamer, Self::tamer_type(character.model), character.level)
        {
            // The client shows the Tamer's max HP/DS and AT/DE as the server sends
            // them (RecvAllStat), so the equipment and costume skills go in here,
            // as FMTamer::_CalEquip adds them on its side.
            let now = std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .map_or(0, |d| d.as_secs() as u32);
            use crate::v487_equipment::{status_bonus, APPLY_AP, APPLY_DP, APPLY_MAXDS, APPLY_MAXHP};
            let equipment = &character.equipment;
            let max_hp = row.hp + status_bonus(equipment, now, APPLY_MAXHP, row.hp);
            let max_ds = row.ds + status_bonus(equipment, now, APPLY_MAXDS, row.ds);
            let at = row.at + status_bonus(equipment, now, APPLY_AP, row.at);
            let de = row.de + status_bonus(equipment, now, APPLY_DP, row.de);
            character.hp = max_hp;
            character.ds = max_ds;
            character.at = at;
            character.ms = row.ms;
            character.de = de;
            character.current_hp = character.current_hp.clamp(0, max_hp);
            character.current_ds = character.current_ds.clamp(0, max_ds);
            changed = true;
        }

        let partner = self
            .digimon
            .get(&character.partner_current_type.to_string())
            .or_else(|| self.digimon.get(&character.partner_model.to_string()))
            .copied();
        if let Some(base) = partner {
            if let Some(row) = Self::level_row(
                &self.digimon_level,
                i32::from(base.kind),
                character.partner_level,
            ) {
                // FmDigimon: table value plus the digimon's base stat times its
                // scale; the size is stored in hundredths of a percent.
                let scale = if character.partner_size > 0 {
                    f64::from(character.partner_size) / 10_000.0
                } else {
                    1.0
                };
                let scaled = |value: i32| (f64::from(value) * scale).round() as i32;
                character.partner_hp = row.hp + scaled(base.hp);
                character.partner_ds = row.ds + scaled(base.ds);
                character.partner_at = row.at + scaled(base.at);
                character.partner_de = row.de + scaled(base.de);
                character.partner_cc = row.cr + scaled(base.cr);
                character.partner_ev = row.ev + scaled(base.ev);
                character.partner_ht = row.hr + scaled(base.ht);
                character.partner_as = base.attack_speed;
                character.partner_ar = base.ar;
                apply_accessories(character);
                character.partner_current_hp =
                    character.partner_current_hp.clamp(0, character.partner_hp);
                character.partner_current_ds =
                    character.partner_current_ds.clamp(0, character.partner_ds);
                changed = true;
            }
        }
        changed
    }
}

/// Equipment slots of the accessories (pTamer::eParts): necklace, ring, earring
/// and bracelet. Each slot holds a 69-byte item record.
const ACCESSORY_SLOTS: [usize; 4] = [7, 8, 9, 12];
const EQUIP_RECORD_LEN: usize = 69;

/// Add the options of the equipped accessories to the partner, as the client's
/// `FMDigimon::GetAccessoryEquipValue` does: value * digitary power / 100, with
/// critical, evade and block kept in hundredths of a percent.
pub fn apply_accessories(character: &mut odmo_types::CharacterSummary) {
    for slot in ACCESSORY_SLOTS {
        let start = slot * EQUIP_RECORD_LEN;
        let Some(record) = character.equipment.get(start..start + EQUIP_RECORD_LEN) else {
            continue;
        };
        let rate = f64::from(record[6]);
        if record[..4].iter().all(|b| *b == 0) || rate == 0.0 {
            continue;
        }
        for i in 0..4 {
            let option = u16::from_le_bytes([record[9 + 2 * i], record[10 + 2 * i]]);
            if option == 0 {
                break;
            }
            let raw = f64::from(u16::from_le_bytes([record[17 + 2 * i], record[18 + 2 * i]]));
            let value = (raw * rate * 0.01) as i32;
            match option {
                1 => character.partner_at += value,
                2 => character.partner_de += value,
                3 => character.partner_hp += value,
                4 => character.partner_ds += value,
                7 => character.partner_cc += (raw * rate) as i32,
                10 => character.partner_ev += (raw * rate) as i32,
                12 => character.partner_ht += value,
                // Skill, attribute and critical damage, attack speed and block
                // are applied by the client itself or have no status field.
                _ => {}
            }
        }
    }
}

/// The table named by `ODMO_V487_BASE_STATS`, loaded once.
pub fn base_stats() -> Option<&'static BaseStats> {
    static TABLE: OnceLock<Option<BaseStats>> = OnceLock::new();
    TABLE
        .get_or_init(|| {
            let path = std::env::var_os("ODMO_V487_BASE_STATS")?;
            let text = std::fs::read_to_string(path).ok()?;
            serde_json::from_str(&text).ok()
        })
        .as_ref()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn apply_uses_level_rows_and_digimon_base() {
        let json = r#"{
            "tamer": {"1": {"5": {"hp":130,"ds":120,"ms":550,"de":4,"ev":100,"cr":104,"at":16,"hr":0}}},
            "digimon_level": {"1": {"7": {"hp":66,"ds":51,"ms":580,"de":2,"ev":0,"cr":69,"at":8,"hr":0}}},
            "digimon": {"31001": {"type":1,"hp":520,"ds":170,"de":15,"ev":2230,"ms":580,"cr":620,"at":182,"as":2200,"ar":80,"ht":525}}
        }"#;
        let table: BaseStats = serde_json::from_str(json).unwrap();
        let mut character = odmo_types::CharacterSummary {
            model: 80_001,
            level: 5,
            current_hp: 500,
            partner_current_type: 31_001,
            partner_level: 7,
            partner_size: 10_000,
            partner_current_hp: 10,
            ..odmo_types::CharacterSummary::default()
        };
        assert!(table.apply(&mut character));
        assert_eq!((character.hp, character.at, character.current_hp), (130, 16, 130));
        assert_eq!(character.ms, 550);
        assert_eq!(character.partner_hp, 66 + 520);
        assert_eq!(character.partner_at, 8 + 182);
        assert_eq!(character.partner_as, 2200);
        assert_eq!(character.partner_current_hp, 10);

        // Rows without exp fall back to the caller's curve.
        assert_eq!(BaseStats::gain_levels(&table.tamer, 1, 5, 0, 10, None), None);
        let mut leveled: BaseStats = serde_json::from_str(
            r#"{"tamer":{"1":{"5":{"hp":1,"ds":1,"ms":1,"de":1,"ev":1,"cr":1,"at":1,"hr":0,"exp":50000},
                               "6":{"hp":1,"ds":1,"ms":1,"de":1,"ev":1,"cr":1,"at":1,"hr":0,"exp":60000}}},
                "digimon_level":{},"digimon":{}}"#,
        )
        .unwrap();
        character.current_experience = 100;
        assert_eq!(BaseStats::gain_levels(&leveled.tamer, 1, 5, 100, 450, None), Some((6, 50, true)));
        assert_eq!(BaseStats::gain_levels(&leveled.tamer, 1, 5, 100, 10, None), Some((5, 110, false)));
        leveled.tamer.clear();

        // Ring (slot 8) with 97% digitary power and Max DS 25 adds 24 DS.
        let mut ring = vec![0u8; 69];
        ring[..4].copy_from_slice(&45_004u32.to_le_bytes());
        ring[6] = 97;
        ring[9] = 4;
        ring[17] = 25;
        character.equipment = vec![0; 69 * 8];
        character.equipment.extend_from_slice(&ring);
        assert!(table.apply(&mut character));
        assert_eq!(character.partner_ds, 51 + 170 + 24);

        // A worn Yellow Soccer (costume slot 5, rate 100, still timed) lifts the
        // Tamer's max DS by 1000, which the client shows as the server sends it.
        let mut costume = vec![0u8; 69];
        costume[..4].copy_from_slice(&17_102u32.to_le_bytes());
        costume[6] = 100;
        costume[65..69].copy_from_slice(&u32::MAX.wrapping_sub(10).to_le_bytes());
        character.equipment = vec![0; 69 * 5];
        character.equipment.extend_from_slice(&costume);
        assert!(table.apply(&mut character));
        assert_eq!((character.hp, character.ds), (130, 120 + 1000));
        costume[65..69].copy_from_slice(&1u32.to_le_bytes());
        character.equipment.truncate(69 * 5);
        character.equipment.extend_from_slice(&costume);
        assert!(table.apply(&mut character));
        assert_eq!(character.ds, 120, "an expired costume adds nothing");
    }
}
