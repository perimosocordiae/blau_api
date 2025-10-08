pub type Result<T> = std::result::Result<T, Box<dyn std::error::Error>>;
pub type NoticeCb = fn(&str) -> Result<String>;

#[derive(Debug, Clone)]
pub struct PlayerInfo {
    // Unique username for the player.
    pub id: String,
    // If Some(level), this is an AI.
    // If None, this is a human player.
    pub level: Option<u8>,
}

pub trait GameAPI {
    /// Initializes a new game.
    fn init(&mut self, players: &[PlayerInfo], params: Option<&str>) -> Result<()>;

    /// Restores a finished game.
    /// Not expected to be playable at this point.
    fn restore(&mut self, player_ids: &[PlayerInfo], final_state: &str) -> Result<()>;

    /// Starts the game.
    fn start(&mut self, notice_cb: &NoticeCb) -> Result<()>;

    /// Applies the player action.
    /// This continues running any AI moves, firing off notices along the way.
    fn process_action(&mut self, action: &str, notice_cb: &NoticeCb) -> Result<()>;

    /// Checks if the game is over.
    fn is_game_over(&self) -> bool;

    /// Produces a serialized final_state object.
    fn final_state(&self) -> Result<String>;

    /// Produces a serialized player view object.
    fn player_view(&self, player_id: &str) -> Result<String>;
}
