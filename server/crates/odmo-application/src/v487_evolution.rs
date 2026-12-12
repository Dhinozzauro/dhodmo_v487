//! Evolution trees for the v487 bench client.
//!
//! The client draws the Evolution tab from its own `DigimonEvo.bin` and the
//! evolution units the server sends in the initial info (one per slot of the
//! tree). `LDMO/tools/extract_v487_evolutions.py` exports the trees to the JSON
//! named by `ODMO_V487_EVOLUTIONS`; without it the partner keeps no units.

use std::collections::HashMap;
use std::sync::OnceLock;

use serde::Deserialize;

#[derive(Debug, Default, Clone, Deserialize)]
pub struct EvolutionNode {
    pub slot: u16,
    pub enable: u16,
    pub level: u16,
    #[serde(default)]
    pub item: u16,
    /// `[slot, type, digimon]` reachable from this form.
    pub next: Vec<[u32; 3]>,
    /// Nine positions from the client quick evolution bar, including empty icons.
    #[serde(default)]
    pub quick_targets: Vec<u32>,
}

#[derive(Debug, Default, Deserialize)]
pub struct EvolutionTable {
    pub trees: HashMap<String, HashMap<String, EvolutionNode>>,
}

impl EvolutionTable {
    fn tree(&self, base: i32) -> Option<&HashMap<String, EvolutionNode>> {
        self.trees.get(&base.to_string())
    }

    /// One unit per slot of the tree (slot 1 first). Slots that need no item
    /// are opened; the client still checks the open level itself.
    pub fn units(&self, base: i32) -> Vec<odmo_types::PartnerEvolutionSnapshot> {
        let Some(tree) = self.tree(base) else {
            return Vec::new();
        };
        let max_slot = tree.values().map(|node| node.slot).max().unwrap_or(0);
        (1..=max_slot)
            .map(|slot| {
                let node = tree.iter().find(|(_, node)| node.slot == slot);
                let mut unit = odmo_types::PartnerEvolutionSnapshot::default();
                if let Some((id, node)) = node {
                    unit.evolution_type = id.parse().unwrap_or(0);
                    unit.unlocked = u8::from(node.enable == 1 && node.item == 0);
                    unit.skill_levels = vec![1; 5];
                    unit.max_skill_levels = vec![1; 5];
                }
                unit
            })
            .collect()
    }

    /// The unlock item section of a tree slot (0 when the slot opens by level).
    pub fn slot_item(&self, base: i32, slot: u16) -> Option<u16> {
        self.tree(base)?.values().find(|node| node.slot == slot).map(|node| node.item)
    }

    /// The form reached from `current` through `slot`, with its open level.
    pub fn target(&self, base: i32, current: i32, slot: u8) -> Option<(i32, u16, bool)> {
        let tree = self.tree(base)?;
        let node = tree.get(&current.to_string())?;
        let id = *node.quick_targets.get(usize::from(slot))?;
        let target = tree.get(&id.to_string())?;
        Some((id as i32, target.level, target.enable == 1 && target.item == 0))
    }
}

/// The table named by `ODMO_V487_EVOLUTIONS`, loaded once.
pub fn table() -> Option<&'static EvolutionTable> {
    static TABLE: OnceLock<Option<EvolutionTable>> = OnceLock::new();
    TABLE
        .get_or_init(|| {
            let path = std::env::var_os("ODMO_V487_EVOLUTIONS")?;
            let text = std::fs::read_to_string(path).ok()?;
            serde_json::from_str(&text).ok()
        })
        .as_ref()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn units_follow_slots_and_targets_follow_next_links() {
        let json = r#"{"trees":{"31001":{
            "31001":{"slot":1,"enable":1,"level":1,"item":0,"quick_targets":[41004,51007,0,0,0,0,0,0,0],"next":[[2,0,41004],[3,0,51007]]},
            "41004":{"slot":2,"enable":1,"level":11,"item":0,"quick_targets":[51007,0,0,0,0,0,0,0,31001],"next":[[3,0,51007],[1,1,31001]]},
            "51007":{"slot":3,"enable":1,"level":25,"item":0,"next":[[1,1,31001]]},
            "61012":{"slot":5,"enable":0,"level":41,"item":1666,"next":[]}}}}"#;
        let table: EvolutionTable = serde_json::from_str(json).unwrap();
        let units = table.units(31001);
        assert_eq!(units.len(), 5);
        assert_eq!((units[1].evolution_type, units[1].unlocked), (41004, 1));
        assert_eq!(units[3].evolution_type, 0);
        assert_eq!(units[4].unlocked, 0);
        assert_eq!(table.target(31001, 31001, 0), Some((41004, 11, true)));
        assert_eq!(table.target(31001, 41004, 8), Some((31001, 1, true)));
        assert_eq!(table.target(31001, 31001, 3), None);
        assert_eq!(table.target(31001, 31001, 7), None);
        assert_eq!(table.slot_item(31001, 5), Some(1666));
        assert_eq!(table.slot_item(31001, 2), Some(0));
        assert_eq!(table.slot_item(31900, 2), None);
    }
}
