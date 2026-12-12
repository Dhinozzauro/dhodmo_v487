//! Accessory identification (scan) for the v487 bench client.
//!
//! The client's `Accessory_Option` table (inside `ItemList.bin`) lists, for each
//! accessory skill code, how many options an identified accessory gains, how many
//! renewals it allows and the candidate options with their value ranges.
//! `LDMO/tools/extract_v487_accessories.py` exports it to the JSON named by
//! `ODMO_V487_ACCESSORIES`; without it nothing is rolled.

use std::collections::HashMap;
use std::sync::OnceLock;

use serde::Deserialize;

#[derive(Debug, Default, Clone, Deserialize)]
pub struct OptionRow {
    pub gain: i16,
    pub limit: i16,
    /// `[option, min, max]`
    pub options: Vec<[u32; 3]>,
}

#[derive(Debug, Default, Deserialize)]
pub struct AccessoryTable {
    pub items: HashMap<String, u32>,
    pub options: HashMap<String, OptionRow>,
}

/// Rolled result of an identification.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Identified {
    pub rate: u8,
    pub level: u8,
    pub options: Vec<(u16, u16)>,
}

impl AccessoryTable {
    pub fn row_for_item(&self, item_id: i32) -> Option<&OptionRow> {
        let code = self.items.get(&item_id.to_string())?;
        self.options.get(&code.to_string())
    }

    /// Roll digitary power (rate) and the gained options. `seed` drives a small
    /// xorshift so tests are deterministic.
    pub fn identify(&self, item_id: i32, seed: u64) -> Option<Identified> {
        let row = self.row_for_item(item_id)?;
        let mut state = seed | 1;
        let mut next = |bound: u32| -> u32 {
            state ^= state << 13;
            state ^= state >> 7;
            state ^= state << 17;
            if bound == 0 { 0 } else { (state % u64::from(bound)) as u32 }
        };
        let mut candidates = row.options.clone();
        let mut options = Vec::new();
        let gain = usize::try_from(row.gain.max(0)).unwrap_or(0).min(8);
        while options.len() < gain && !candidates.is_empty() {
            let pick = candidates.remove(next(candidates.len() as u32) as usize);
            let [option, min, max] = pick;
            let (low, high) = (min.min(max), min.max(max));
            let value = low + next(high - low + 1);
            options.push((option as u16, value.min(u32::from(u16::MAX)) as u16));
        }
        Some(Identified {
            // Digitary power is shown in percent; a fresh scan lands between 1 and 100.
            rate: (1 + next(100)) as u8,
            level: row.limit.clamp(0, 255) as u8,
            options,
        })
    }
}

/// The table named by `ODMO_V487_ACCESSORIES`, loaded once.
pub fn table() -> Option<&'static AccessoryTable> {
    static TABLE: OnceLock<Option<AccessoryTable>> = OnceLock::new();
    TABLE
        .get_or_init(|| {
            let path = std::env::var_os("ODMO_V487_ACCESSORIES")?;
            let text = std::fs::read_to_string(path).ok()?;
            serde_json::from_str(&text).ok()
        })
        .as_ref()
}

/// Store an identification in a 69-byte item record: rate at 6, level at 7 and
/// up to four `[i16 option]` at 9 followed by four `[i16 value]` at 17.
pub fn write_identified(record: &mut Vec<u8>, identified: &Identified) {
    if record.len() < 69 {
        record.resize(69, 0);
    }
    record[6] = identified.rate;
    record[7] = identified.level;
    for i in 0..4 {
        let (option, value) = identified.options.get(i).copied().unwrap_or((0, 0));
        record[9 + 2 * i..11 + 2 * i].copy_from_slice(&option.to_le_bytes());
        record[17 + 2 * i..19 + 2 * i].copy_from_slice(&value.to_le_bytes());
    }
}

/// True when the record already holds an identification (non-zero rate).
pub fn is_identified(record: &[u8]) -> bool {
    record.get(6).is_some_and(|rate| *rate != 0)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn identify_rolls_gain_options_within_range_and_stores_them() {
        let json = r#"{"items":{"45004":10000051},
            "options":{"10000051":{"gain":1,"limit":3,"options":[[3,3,50],[4,4,50],[2,2,3],[7,7,2]]}}}"#;
        let table: AccessoryTable = serde_json::from_str(json).unwrap();
        let rolled = table.identify(45_004, 12_345).unwrap();
        assert_eq!(rolled.options.len(), 1);
        assert!((1..=100).contains(&rolled.rate));
        assert_eq!(rolled.level, 3);
        let (option, value) = rolled.options[0];
        let row = table.options["10000051"].options.iter().find(|r| r[0] == u32::from(option)).unwrap();
        assert!(u32::from(value) >= row[1].min(row[2]) && u32::from(value) <= row[1].max(row[2]));
        assert!(table.identify(5101, 1).is_none());

        let mut record = vec![0; 69];
        write_identified(&mut record, &rolled);
        assert!(is_identified(&record));
        assert_eq!(u16::from_le_bytes([record[9], record[10]]), option);
        assert_eq!(u16::from_le_bytes([record[17], record[18]]), value);
    }
}
