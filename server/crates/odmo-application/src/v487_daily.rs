use std::sync::OnceLock;

use odmo_types::{DailyRewardStatus, V487DailyProgress};

type Step = (u32, Vec<[i32; 2]>);
const DAY_SECONDS: u64 = 86_400;

fn schedule() -> &'static [Step] {
    static SCHEDULE: OnceLock<Vec<Step>> = OnceLock::new();
    SCHEDULE.get_or_init(|| serde_json::from_str(include_str!("v487_daily_schedule.json"))
        .expect("Pack03 daily event schedule"))
}

fn steps(day: u64) -> (u8, usize, &'static [Step]) {
    // Unix epoch began on Thursday. Client weekdays start on Sunday.
    let week = ((day % 7 + 4) % 7) as u8;
    let (start, len) = match week {
        0 => (25, 5),
        6 => (20, 5),
        _ => ((usize::from(week) - 1) * 4, 4),
    };
    (week, start, &schedule()[start..start + len])
}

fn add_online(progress: &mut V487DailyProgress, until: u64, start: u64) {
    let start = start.max(progress.day * DAY_SECONDS).max(progress.accounted_until);
    let online = until.saturating_sub(start) as u32;
    let max_seconds: u32 = steps(progress.day).2.iter().map(|(minutes, _)| minutes * 60).sum();
    progress.seconds = progress.seconds.saturating_add(online).min(max_seconds);
    progress.accounted_until = until.max(progress.accounted_until);
}

pub(crate) fn credit(mut progress: V487DailyProgress, now: u64, online_seconds: u32) -> V487DailyProgress {
    let day = now / DAY_SECONDS;
    let start = now.saturating_sub(u64::from(online_seconds));
    if progress.day != day {
        let previous_day_end = (progress.day + 1) * DAY_SECONDS;
        add_online(&mut progress, now.min(previous_day_end), start);
        let undelivered: Vec<_> = earned(&progress).map(|index| index as u8).collect();
        progress.pending.extend(undelivered);
        progress.day = day;
        progress.seconds = 0;
        progress.delivered = 0;
    }
    add_online(&mut progress, now, start);
    progress
}

fn earned(progress: &V487DailyProgress) -> impl Iterator<Item = usize> {
    let (_, start, schedule) = steps(progress.day);
    let mut elapsed = 0;
    let seconds = progress.seconds;
    let delivered = usize::from(progress.delivered);
    schedule.iter().enumerate().filter_map(move |(index, (minutes, _))| {
        elapsed += minutes * 60;
        (index >= delivered && elapsed <= seconds).then_some(start + index)
    })
}

pub(crate) fn deliver(progress: &mut V487DailyProgress, mut place: impl FnMut(&[[i32; 2]]) -> bool) -> bool {
    let queued = progress.pending.iter()
        .take_while(|&&index| place(&schedule()[usize::from(index)].1))
        .count();
    progress.pending.drain(..queued);
    if !progress.pending.is_empty() {
        return queued > 0;
    }
    let completed = earned(progress).take_while(|&index| place(&schedule()[index].1)).count();
    progress.delivered += completed as u8;
    queued + completed > 0
}

pub(crate) fn has_earned_reward(progress: &V487DailyProgress) -> bool {
    !progress.pending.is_empty() || earned(progress).next().is_some()
}

pub(crate) fn status(progress: &V487DailyProgress) -> DailyRewardStatus {
    let (week, start, schedule) = steps(progress.day);
    let mut elapsed = 0;
    for (index, (minutes, _)) in schedule.iter().enumerate() {
        let total = minutes * 60;
        if progress.seconds < elapsed + total {
            return DailyRewardStatus {
                event_no: (start + index) as i32,
                remaining_seconds: (elapsed + total - progress.seconds) as i32,
                total_seconds: total as i32,
                week,
            };
        }
        elapsed += total;
    }
    DailyRewardStatus { event_no: -1, remaining_seconds: 0, total_seconds: 0, week }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn milestones_follow_the_pack_and_overlapping_sessions_do_not_double_count() {
        let start = 4 * DAY_SECONDS; // Monday
        let progress = credit(V487DailyProgress::default(), start + 1_799, 1_799);
        assert_eq!(status(&progress).remaining_seconds, 1);
        assert!(!has_earned_reward(&progress));
        let mut progress = credit(progress, start + 1_800, 16);
        assert_eq!(progress.seconds, 1_800);
        assert_eq!(status(&progress).event_no, 1);
        assert!(deliver(&mut progress, |items| {
            assert_eq!(items, [[71120, 10], [71121, 10], [6939, 3]]);
            true
        }));
        assert!(!has_earned_reward(&progress));
        let tomorrow = credit(progress, start + DAY_SECONDS + 5, 20);
        assert_eq!((tomorrow.seconds, tomorrow.delivered, status(&tomorrow).event_no), (5, 0, 4));
    }

    #[test]
    fn full_inventory_preserves_earned_items_across_midnight_and_reload() {
        let midnight = 5 * DAY_SECONDS; // Tuesday
        let mut progress = V487DailyProgress {
            day: 4, seconds: 1790, accounted_until: midnight - 10, ..Default::default()
        };
        assert!(!deliver(&mut progress, |_| false));
        let mut tomorrow = credit(progress, midnight + 5, 15);
        assert_eq!((tomorrow.seconds, tomorrow.pending.as_slice()), (5, &[0][..]));
        assert!(!deliver(&mut tomorrow, |_| false));
        let data = serde_json::to_vec(&tomorrow).unwrap();
        let mut reloaded = serde_json::from_slice(&data).unwrap();
        assert!(deliver(&mut reloaded, |items| {
            assert_eq!(items, [[71120, 10], [71121, 10], [6939, 3]]);
            true
        }));
        assert!(!deliver(&mut reloaded, |_| panic!("duplicate daily reward")));
    }
}
