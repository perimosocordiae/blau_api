use std::ops::RangeInclusive;

use blau_api::{GameAPI, PlayerInfo};

struct TestAPI {
    players: Vec<PlayerInfo>,
    param: String,
    counter: u32,
}

impl GameAPI for TestAPI {
    fn player_count_range() -> RangeInclusive<usize> {
        2..=4
    }

    fn init(players: &[PlayerInfo], params: Option<&str>) -> blau_api::Result<Self> {
        if !Self::player_count_range().contains(&players.len()) {
            return Err("Invalid player count".into());
        }
        Ok(Self {
            players: players.to_vec(),
            param: params.unwrap_or("default").to_string(),
            counter: 0,
        })
    }

    fn restore(player_ids: &[String], final_state: &str) -> blau_api::Result<Self> {
        let parts: Vec<&str> = final_state.split(':').collect();
        if parts.len() != 3 || parts[0] != "final" {
            return Err("Invalid final state".into());
        }
        let param = parts[1].to_string();
        let counter: u32 = parts[2].parse().map_err(|_| "Invalid counter")?;
        Ok(Self {
            players: player_ids.iter().cloned().map(PlayerInfo::human).collect(),
            param,
            counter,
        })
    }

    fn start(
        &mut self,
        game_id: i64,
        notice_cb: &mut dyn FnMut(&str, &str),
    ) -> blau_api::Result<()> {
        let msg = format!("Game {game_id} started!");
        for player in &self.players {
            if player.level.is_none() {
                notice_cb(&player.id, &msg);
            }
        }
        Ok(())
    }

    fn process_action(
        &mut self,
        action: &str,
        notice_cb: &mut dyn FnMut(&str, &str),
    ) -> blau_api::Result<()> {
        self.counter += 1;
        for player in &self.players {
            if player.level.is_none() {
                let notice = format!("{} action={}", player.id, action);
                notice_cb(&player.id, &notice);
            }
        }
        Ok(())
    }

    fn is_game_over(&self) -> bool {
        self.counter >= 10
    }

    fn final_state(&self) -> blau_api::Result<String> {
        Ok(format!("final:{}:{}", self.param, self.counter))
    }

    fn player_view(&self, player_id: &str) -> blau_api::Result<String> {
        Ok(format!("view:{}:{}", player_id, self.counter))
    }

    fn current_player_id(&self) -> &str {
        let idx: usize = (self.counter as usize) % self.players.len();
        &self.players[idx].id
    }

    fn player_scores(&self) -> Vec<i32> {
        let n = self.players.len() as i32;
        (0..n).collect()
    }
}

#[test]
fn exercise() {
    let players = vec![
        PlayerInfo::human("alice"),
        PlayerInfo::ai("bot1", 1, 5),
        PlayerInfo::human("chaz"),
    ];
    let mut game: TestAPI = GameAPI::init(&players, Some("test_param")).unwrap();
    assert!(game.should_persist());

    let mut notices: Vec<(String, String)> = Vec::new();
    let mut notice_cb = |player_id: &str, msg: &str| {
        notices.push((player_id.to_string(), msg.to_string()));
    };
    game.start(1234, &mut notice_cb).unwrap();
    assert_eq!(game.current_player_id(), "alice");

    for i in 0..5 {
        game.process_action(&format!("action_{}", i), &mut notice_cb)
            .unwrap();
    }
    assert!(!game.is_game_over());
    assert_eq!(game.current_player_id(), "chaz");

    for i in 5..10 {
        game.process_action(&format!("action_{}", i), &mut notice_cb)
            .unwrap();
    }
    assert!(game.is_game_over());

    let final_state = game.final_state().unwrap();
    let player_ids: Vec<String> = players.iter().map(|p| p.id.clone()).collect();
    let restored_game = TestAPI::restore(&player_ids, &final_state).unwrap();
    assert_eq!(restored_game.counter, 10);

    let view = restored_game.player_view("alice").unwrap();
    assert_eq!(view, "view:alice:10");

    assert_eq!(game.player_scores(), vec![0, 1, 2]);
    assert_eq!(game.player_ranks(), vec![3, 2, 1]);

    let out = notices
        .iter()
        .map(|(p, m)| format!("{p}: {m}"))
        .collect::<Vec<_>>();
    assert_eq!(
        out,
        vec![
            "alice: Game 1234 started!",
            "chaz: Game 1234 started!",
            "alice: alice action=action_0",
            "chaz: chaz action=action_0",
            "alice: alice action=action_1",
            "chaz: chaz action=action_1",
            "alice: alice action=action_2",
            "chaz: chaz action=action_2",
            "alice: alice action=action_3",
            "chaz: chaz action=action_3",
            "alice: alice action=action_4",
            "chaz: chaz action=action_4",
            "alice: alice action=action_5",
            "chaz: chaz action=action_5",
            "alice: alice action=action_6",
            "chaz: chaz action=action_6",
            "alice: alice action=action_7",
            "chaz: chaz action=action_7",
            "alice: alice action=action_8",
            "chaz: chaz action=action_8",
            "alice: alice action=action_9",
            "chaz: chaz action=action_9"
        ]
    );
}

#[test]
fn dyn_safe() {
    fn assert_send<T: Send>() {}
    assert_send::<Box<dyn GameAPI>>();
    assert_send::<blau_api::Result<()>>();

    let players = vec![PlayerInfo::human("alice"), PlayerInfo::ai("bot1", 1, 5)];
    let mut game: Box<dyn GameAPI> = Box::new(TestAPI::init(&players, Some("test_param")).unwrap());

    let mut notices = Vec::new();
    let mut cb = |player_id: &str, msg: &str| {
        notices.push(format!("{player_id}: {msg}"));
    };
    game.start(42, &mut cb).unwrap();
    game.process_action("move", &mut cb).unwrap();

    assert!(!game.is_game_over());
    assert_eq!(game.current_player_id(), "bot1");
    assert_eq!(game.player_scores(), vec![0, 1]);
    assert_eq!(game.player_ranks(), vec![2, 1]);
    assert_eq!(
        notices,
        vec!["alice: Game 42 started!", "alice: alice action=move"]
    );
}
