pub type Result<T> = std::result::Result<T, Box<dyn std::error::Error>>;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct AiLevel {
    /// Zero-based difficulty index: 0 is easiest, `max` is hardest.
    pub level: u8,
    /// Inclusive upper bound on `level` (e.g. 5 for a 6-bot roster).
    pub max: u8,
}

impl AiLevel {
    /// Creates a new `AiLevel`, clamping `level` to `max`.
    pub fn new(level: u8, max: u8) -> Self {
        Self {
            level: level.min(max),
            max,
        }
    }

    /// Maps `0..=max` onto `0..num_tiers` using endpoint-preserving rounding:
    /// - `level == 0` always maps to `0`
    /// - `level == max` (when `max > 0`) always maps to `num_tiers - 1`
    pub fn to_index(self, num_tiers: usize) -> usize {
        if num_tiers <= 1 || self.max == 0 {
            return 0;
        }
        let lvl = self.level.min(self.max) as usize;
        let max = self.max as usize;
        (lvl * (num_tiers - 1) + max / 2) / max
    }

    /// Normalized difficulty in `[0.0, 1.0]` for parameterized agents
    /// (e.g. search budget, rollout count, or epsilon-greedy mixing).
    pub fn normalized(self) -> f64 {
        if self.max == 0 {
            0.0
        } else {
            f64::from(self.level.min(self.max)) / f64::from(self.max)
        }
    }
}

#[derive(Debug, Clone)]
pub struct PlayerInfo {
    /// Unique username for the player.
    pub id: String,
    /// If `Some(level)`, this is an AI.
    /// If `None`, this is a human player.
    pub level: Option<AiLevel>,
}
impl PlayerInfo {
    /// Make a human player.
    pub fn human(id: String) -> Self {
        Self { id, level: None }
    }
    /// Make an AI player.
    pub fn ai(id: String, level: u8, max: u8) -> Self {
        Self {
            id,
            level: Some(AiLevel::new(level, max)),
        }
    }
}

pub trait DynSafeGameAPI {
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

    /// True if the game is "valid" for recording in the database.
    fn should_persist(&self) -> bool {
        true
    }
}

pub trait GameAPI: DynSafeGameAPI {
    /// Initializes a new game.
    fn init(players: &[PlayerInfo], params: Option<&str>) -> Result<Self>
    where
        Self: std::marker::Sized;

    /// Restores a finished game.
    /// Not expected to be playable at this point.
    fn restore(player_ids: &[PlayerInfo], final_state: &str) -> Result<Self>
    where
        Self: std::marker::Sized;

    /// Starts the game.
    fn start<F: FnMut(&str, &str)>(&mut self, game_id: i64, notice_cb: F) -> Result<()>;

    /// Applies the player action.
    /// This continues running any AI moves, firing off notices along the way.
    fn process_action<F: FnMut(&str, &str)>(&mut self, action: &str, notice_cb: F) -> Result<()>;
}

#[cfg(test)]
mod tests {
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
        assert_eq!(zero.to_index(4), 0);
        assert_eq!(zero.normalized(), 0.0);

        // Clamps level > max both in constructor and on direct struct literals.
        assert_eq!(AiLevel::new(9, 5), AiLevel { level: 5, max: 5 });
        let unclamped = AiLevel { level: 9, max: 5 };
        assert_eq!(unclamped.to_index(4), 3);
        assert_eq!(unclamped.normalized(), 1.0);
    }

    #[test]
    fn ai_level_normalized() {
        assert_eq!(AiLevel::new(0, 4).normalized(), 0.0);
        assert_eq!(AiLevel::new(2, 4).normalized(), 0.5);
        assert_eq!(AiLevel::new(4, 4).normalized(), 1.0);
    }
}
