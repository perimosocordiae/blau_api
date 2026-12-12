use std::ops::RangeInclusive;

pub type Result<T> = std::result::Result<T, Box<dyn std::error::Error + Send + Sync>>;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct AiLevel {
    level: u8,
    max: u8,
}

impl AiLevel {
    /// Creates a new `AiLevel`, clamping `level` to `max`.
    pub fn new(level: u8, max: u8) -> Self {
        Self {
            level: level.min(max),
            max,
        }
    }

    /// Zero-based difficulty index: 0 is easiest, `max()` is hardest.
    pub fn level(self) -> u8 {
        self.level
    }

    /// Inclusive upper bound on `level()` (e.g. 5 for a 6-bot roster).
    pub fn max(self) -> u8 {
        self.max
    }

    /// Maps `0..=max` onto `0..num_tiers` using endpoint-preserving rounding:
    /// - `level == 0` always maps to `0`
    /// - `level == max` (when `max > 0`) always maps to `num_tiers - 1`
    pub fn to_index(self, num_tiers: usize) -> usize {
        if num_tiers <= 1 || self.max == 0 {
            return 0;
        }
        let lvl = self.level as usize;
        let max = self.max as usize;
        (lvl * (num_tiers - 1) + max / 2) / max
    }

    /// Normalized difficulty in `[0.0, 1.0]` for parameterized agents
    /// (e.g. search budget, rollout count, or epsilon-greedy mixing).
    pub fn normalized(self) -> f64 {
        if self.max == 0 {
            0.0
        } else {
            f64::from(self.level) / f64::from(self.max)
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PlayerInfo {
    /// Unique username for the player.
    pub id: String,
    /// If `Some(level)`, this is an AI.
    /// If `None`, this is a human player.
    pub level: Option<AiLevel>,
}
impl PlayerInfo {
    /// Make a human player.
    pub fn human(id: impl Into<String>) -> Self {
        Self {
            id: id.into(),
            level: None,
        }
    }
    /// Make an AI player.
    pub fn ai(id: impl Into<String>, level: u8, max: u8) -> Self {
        Self {
            id: id.into(),
            level: Some(AiLevel::new(level, max)),
        }
    }
}

/// Computes 1-based standard competition ranks (`1` = 1st place) from
/// comparable keys where larger keys rank higher.
///
/// Tied keys receive the same rank (e.g. `[90, 55, 58, 58]` -> `[1, 4, 2, 2]`).
pub fn ranks_from_keys<K: Ord>(keys: &[K]) -> Vec<usize> {
    keys.iter()
        .map(|k| 1 + keys.iter().filter(|other| *other > k).count())
        .collect()
}

pub trait GameAPI: Send {
    /// Valid number of players for this game (inclusive).
    fn player_count_range() -> RangeInclusive<usize>
    where
        Self: Sized;

    /// Initializes a new game.
    fn init(players: &[PlayerInfo], params: Option<&str>) -> Result<Self>
    where
        Self: Sized;

    /// Restores a finished game for viewing/scoring.
    /// Not expected to be playable at this point.
    fn restore(player_ids: &[String], final_state: &str) -> Result<Self>
    where
        Self: Sized;

    /// Starts the game.
    fn start(&mut self, game_id: i64, notice_cb: &mut dyn FnMut(&str, &str)) -> Result<()>;

    /// Applies the player action.
    /// This continues running any AI moves, firing off notices along the way.
    fn process_action(&mut self, action: &str, notice_cb: &mut dyn FnMut(&str, &str))
    -> Result<()>;

    /// Checks if the game is over.
    fn is_game_over(&self) -> bool;

    /// Produces a serialized final_state object.
    fn final_state(&self) -> Result<String>;

    /// Produces a serialized player view object.
    fn player_view(&self, player_id: &str) -> Result<String>;

    /// Returns the ID of the current player.
    fn current_player_id(&self) -> &str;

    /// Final scores for each player.
    fn player_scores(&self) -> Vec<i32>;

    /// Final 1-based placement for each player (`1` = 1st place).
    ///
    /// Tied players receive the same rank. By default this ranks players by
    /// `player_scores()` descending; games with tie-breaking rules should
    /// override this method (e.g. using [`ranks_from_keys`]).
    fn player_ranks(&self) -> Vec<usize> {
        ranks_from_keys(&self.player_scores())
    }

    /// True if the game is "valid" for recording in the database.
    fn should_persist(&self) -> bool {
        true
    }
}

#[cfg(test)]
mod tests {
    use std::cmp::Reverse;

    use super::*;

    #[test]
    fn ai_level_to_index_scaling() {
        let map_all = |max: u8, num_tiers: usize| -> Vec<usize> {
            (0..=max)
                .map(|lvl| AiLevel::new(lvl, max).to_index(num_tiers))
                .collect()
        };

        assert_eq!(map_all(5, 0), vec![0, 0, 0, 0, 0, 0]);
        assert_eq!(map_all(5, 1), vec![0, 0, 0, 0, 0, 0]);
        assert_eq!(map_all(5, 2), vec![0, 0, 0, 1, 1, 1]);
        assert_eq!(map_all(5, 3), vec![0, 0, 1, 1, 2, 2]);
        assert_eq!(map_all(5, 4), vec![0, 1, 1, 2, 2, 3]);
        assert_eq!(map_all(5, 5), vec![0, 1, 2, 2, 3, 4]);
        assert_eq!(map_all(5, 6), vec![0, 1, 2, 3, 4, 5]);
        assert_eq!(map_all(5, 7), vec![0, 1, 2, 4, 5, 6]);
    }

    #[test]
    fn ai_level_edge_cases() {
        // max == 0 avoids division by zero.
        let zero = AiLevel::new(0, 0);
        assert_eq!(zero.level(), 0);
        assert_eq!(zero.max(), 0);
        assert_eq!(zero.to_index(4), 0);
        assert_eq!(zero.normalized(), 0.0);

        // Clamps level > max.
        let clamped = AiLevel::new(9, 5);
        assert_eq!(clamped.level(), 5);
        assert_eq!(clamped.max(), 5);
        assert_eq!(clamped.to_index(4), 3);
        assert_eq!(clamped.normalized(), 1.0);
    }

    #[test]
    fn ai_level_normalized() {
        assert_eq!(AiLevel::new(0, 4).normalized(), 0.0);
        assert_eq!(AiLevel::new(2, 4).normalized(), 0.5);
        assert_eq!(AiLevel::new(4, 4).normalized(), 1.0);
    }

    #[test]
    fn player_info_constructors() {
        assert_eq!(
            PlayerInfo::human("alice"),
            PlayerInfo::human(String::from("alice"))
        );
        assert_eq!(
            PlayerInfo::ai("bot", 2, 5),
            PlayerInfo {
                id: "bot".to_string(),
                level: Some(AiLevel::new(2, 5)),
            }
        );
    }

    #[test]
    fn ranks_from_keys_handles_ties_and_tiebreakers() {
        assert_eq!(ranks_from_keys::<i32>(&[]), Vec::<usize>::new());
        assert_eq!(ranks_from_keys(&[42]), vec![1]);
        assert_eq!(ranks_from_keys(&[1, 2, 3]), vec![3, 2, 1]);
        assert_eq!(ranks_from_keys(&[1, 2, 2]), vec![3, 1, 1]);
        assert_eq!(ranks_from_keys(&[1, 1, 1]), vec![1, 1, 1]);
        assert_eq!(ranks_from_keys(&[90, 55, 58, 58]), vec![1, 4, 2, 2]);
        // Tuple tie-breakers (e.g. score + fewest cards via Reverse).
        assert_eq!(
            ranks_from_keys(&[(15, Reverse(15)), (15, Reverse(5))]),
            vec![2, 1]
        );
    }
}
