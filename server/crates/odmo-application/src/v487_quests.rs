//! Quest catalog of the v487 client (Quest.bin of the bench Pack03, active
//! quests only), written by LDMO/tools/extract_v487_quests_20261212.py.
//!
//! The v487 client runs the quest flow itself: it hands out the accept items,
//! removes the delivered items and adds the reward items and bits on its own
//! side, and tells the server with 11002 (accept), 11001 (condition) and 11004
//! (complete). The server mirrors those changes, counts monster kills (sent back
//! as 11001) and pays the EXP.

use std::collections::HashMap;
use std::sync::OnceLock;

use serde::Deserialize;

/// CsQuestCompRequire::MONSTER.
pub const GOAL_MONSTER: u32 = 0;
/// CsQuestCompRequire::ITEM.
pub const GOAL_ITEM: u32 = 1;
/// CsQuestRequite::MONEY, EXP, ITEM.
pub const REWARD_MONEY: u32 = 0;
pub const REWARD_EXP: u32 = 1;
pub const REWARD_ITEM: u32 = 2;

/// nQuest::MaxCondition.
pub const MAX_CONDITION: usize = 5;

#[derive(Debug, Deserialize)]
pub struct QuestDef {
    /// Items given on accept: (item, count).
    #[serde(rename = "a")]
    pub apply: Vec<(i32, i32)>,
    /// Completion goals: (kind, target, count, other monster types that count).
    #[serde(rename = "g")]
    pub goals: Vec<(u32, u32, i32, Vec<u32>)>,
    /// Rewards: (kind, id or amount, count).
    #[serde(rename = "r")]
    pub rewards: Vec<(u32, u32, i32)>,
}

impl QuestDef {
    pub fn exp(&self) -> i64 {
        self.rewards.iter().filter(|r| r.0 == REWARD_EXP).map(|r| i64::from(r.1)).sum()
    }

    pub fn bits(&self) -> i64 {
        self.rewards.iter().filter(|r| r.0 == REWARD_MONEY).map(|r| i64::from(r.1)).sum()
    }

    pub fn reward_items(&self) -> Vec<(i32, i32)> {
        self.rewards
            .iter()
            .filter(|r| r.0 == REWARD_ITEM && r.2 > 0)
            .filter_map(|r| Some((i32::try_from(r.1).ok()?, r.2)))
            .collect()
    }

    /// Items the client removes on delivery: (item, count).
    pub fn delivered_items(&self) -> Vec<(i32, i32)> {
        self.goals
            .iter()
            .filter(|g| g.0 == GOAL_ITEM && g.2 > 0)
            .filter_map(|g| Some((i32::try_from(g.1).ok()?, g.2)))
            .collect()
    }

    /// Goal slots that a kill of `monster_type` advances, with their target count.
    pub fn monster_goals(&self, monster_type: u32) -> impl Iterator<Item = (usize, i32)> + '_ {
        self.goals.iter().enumerate().filter_map(move |(index, goal)| {
            (goal.0 == GOAL_MONSTER
                && index < MAX_CONDITION
                && (goal.1 == monster_type || goal.3.contains(&monster_type)))
                .then_some((index, goal.2))
        })
    }
}

pub fn catalog() -> &'static HashMap<i32, QuestDef> {
    static CATALOG: OnceLock<HashMap<i32, QuestDef>> = OnceLock::new();
    CATALOG.get_or_init(|| {
        serde_json::from_str(include_str!("../../../data/server-assets/v487_quests.json"))
            .expect("validated v487 quest catalog")
    })
}

pub fn quest(quest_id: i32) -> Option<&'static QuestDef> {
    catalog().get(&quest_id)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn takashi_quest_asks_for_five_kunemon_and_pays_the_client_reward() {
        let quest = quest(43).expect("quest 43");
        assert_eq!(quest.monster_goals(30291).collect::<Vec<_>>(), vec![(0, 5)]);
        // The Yokohama Kunemon is another type of the same creature.
        assert_eq!(quest.monster_goals(71500).collect::<Vec<_>>(), vec![(0, 5)]);
        assert_eq!(quest.monster_goals(71011).count(), 0);
        assert_eq!(quest.exp(), 1390);
        assert_eq!(quest.bits(), 150);
    }
}
