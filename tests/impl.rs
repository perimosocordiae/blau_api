struct TestAPI {
    players: Vec<blau_api::PlayerInfo>,
    param: String,
    counter: u32,
}
impl blau_api::DynSafeGameAPI for TestAPI {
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
impl blau_api::GameAPI for TestAPI {
    fn init(players: &[blau_api::PlayerInfo], params: Option<&str>) -> blau_api::Result<Self>
    where
        Self: std::marker::Sized,
    {
        Ok(Self {
            players: players.to_vec(),
            param: params.unwrap_or("default").to_string(),
            counter: 0,
        })
    }

    fn restore(player_ids: &[blau_api::PlayerInfo], final_state: &str) -> blau_api::Result<Self>
    where
        Self: std::marker::Sized,
    {
        let parts: Vec<&str> = final_state.split(':').collect();
        if parts.len() != 3 || parts[0] != "final" {
            return Err("Invalid final state".into());
        }
        let param = parts[1].to_string();
        let counter: u32 = parts[2].parse().map_err(|_| "Invalid counter")?;
        Ok(Self {
            players: player_ids.to_vec(),
            param,
            counter,
        })
    }

    fn start<F: FnMut(&str, &str)>(
        &mut self,
        game_id: i64,
        mut notice_cb: F,
    ) -> blau_api::Result<()> {
        let msg = format!("Game {game_id} started!");
        for player in &self.players {
            if player.level.is_none() {
                notice_cb(&player.id, &msg);
            }
        }
        Ok(())
    }

    fn process_action<F: FnMut(&str, &str)>(
        &mut self,
        action: &str,
        mut notice_cb: F,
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
}

#[test]
fn exercise() {
    use blau_api::{DynSafeGameAPI, GameAPI};

    let players = vec![
        blau_api::PlayerInfo::human("alice".into()),
        blau_api::PlayerInfo::ai("bot1".into(), 1, 5),
        blau_api::PlayerInfo::human("chaz".into()),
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
    let restored_game = TestAPI::restore(&players, &final_state).unwrap();
    assert_eq!(restored_game.counter, 10);

    let view = restored_game.player_view("alice").unwrap();
    assert_eq!(view, "view:alice:10");

    assert_eq!(game.player_scores(), vec![0, 1, 2]);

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
    use blau_api::{DynSafeGameAPI, GameAPI};

    let players = vec![
        blau_api::PlayerInfo::human("alice".into()),
        blau_api::PlayerInfo::ai("bot1".into(), 1, 5),
    ];
    let game: Box<dyn DynSafeGameAPI> =
        Box::new(TestAPI::init(&players, Some("test_param")).unwrap());

    assert!(!game.is_game_over());
    assert_eq!(game.current_player_id(), "alice");
    assert_eq!(game.player_scores(), vec![0, 1]);
}
