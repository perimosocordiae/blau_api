pub type Result<T> = std::result::Result<T, Box<dyn std::error::Error>>;

#[derive(Debug, Clone)]
pub struct PlayerInfo {
    // Unique username for the player.
    pub id: String,
    // If Some(level), this is an AI.
    // If None, this is a human player.
    pub level: Option<u8>,
}
impl PlayerInfo {
    /// Make a human player.
    pub fn human(id: String) -> Self {
        Self { id, level: None }
    }
    // Make an AI player.
    pub fn ai(id: String, level: u8) -> Self {
        Self {
            id,
            level: Some(level),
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
