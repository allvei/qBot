use std::collections::HashSet;

use qbot::models::{Format, Session, SessionPlayer, SessionStatus, Team};
use qbot::{Player, Rank};
use serenity::all::{GuildId, RoleId, UserId};

fn player(id: u64, role_id: u64) -> Player {
  Player::add(
    UserId::new(id),
    format!("p{id}"),
    0,
    None,
    Some(Rank {
      guild_id: GuildId::new(1),
      role_id: RoleId::new(role_id),
      name: format!("rank{role_id}"),
      elo: 50,
    }),
  )
}

fn pool(entries: &[(u64, u64)]) -> Vec<SessionPlayer> {
  entries
    .iter()
    .map(|(id, role_id)| SessionPlayer::add(player(*id, *role_id)))
    .collect()
}

fn ids(session: &Session) -> Vec<u64> {
  session
    .pool
    .iter()
    .map(|p| p.player.user_id.get())
    .collect()
}

fn fmt_with(sessions: Vec<Session>) -> Format {
  let mut fmt = Format::new(0, "4s".into(), 8);
  fmt.sessions = sessions;
  fmt
}

fn off_region_roles() -> HashSet<RoleId> {
  HashSet::from([RoleId::new(200)])
}

#[test]
fn regional_joiner_displaces_offregion_player_from_ready_game() {
  let mut hot = pool(&[
    (1, 100),
    (2, 100),
    (3, 100),
    (4, 100),
    (5, 100),
    (6, 100),
    (7, 100),
    (8, 200),
  ]);
  for player in &mut hot {
    player.team = Some(Team::Red);
  }
  let mut fmt = fmt_with(vec![
    Session::new(SessionStatus::Hot, hot),
    Session::new(SessionStatus::Idle, pool(&[(9, 100)])),
  ]);

  assert_eq!(
    fmt.prioritize_region_players(&off_region_roles()),
    Some(true)
  );
  assert_eq!(ids(&fmt.sessions[0]), vec![1, 2, 3, 4, 5, 6, 7, 9]);
  assert_eq!(fmt.sessions[1].status, SessionStatus::Idle);
  assert_eq!(ids(&fmt.sessions[1]), vec![8]);
  assert_eq!(fmt.sessions[1].pool[0].team, None);
}

#[test]
fn priority_is_stable_within_region_groups() {
  let mut fmt = fmt_with(vec![Session::new(
    SessionStatus::Hot,
    pool(&[(1, 100), (2, 200), (3, 200), (4, 100)]),
  )]);

  assert_eq!(
    fmt.prioritize_region_players(&off_region_roles()),
    Some(false)
  );
  assert_eq!(ids(&fmt.sessions[0]), vec![1, 4, 2, 3]);
}

#[test]
fn already_prioritized_queue_is_not_rewritten() {
  let mut fmt = fmt_with(vec![
    Session::new(SessionStatus::Hot, pool(&[(1, 100), (2, 100), (3, 200)])),
    Session::new(SessionStatus::Idle, pool(&[(4, 200)])),
  ]);
  let before_hot = ids(&fmt.sessions[0]);
  let before_idle = ids(&fmt.sessions[1]);

  assert_eq!(fmt.prioritize_region_players(&off_region_roles()), None);
  assert_eq!(ids(&fmt.sessions[0]), before_hot);
  assert_eq!(ids(&fmt.sessions[1]), before_idle);
}

#[test]
fn active_game_is_not_reordered() {
  let mut fmt = fmt_with(vec![
    Session::new(SessionStatus::Live, pool(&[(1, 200)])),
    Session::new(SessionStatus::Idle, pool(&[(2, 100)])),
  ]);

  assert_eq!(fmt.prioritize_region_players(&off_region_roles()), None);
  assert_eq!(fmt.sessions[0].status, SessionStatus::Live);
  assert_eq!(ids(&fmt.sessions[0]), vec![1]);
  assert_eq!(ids(&fmt.sessions[1]), vec![2]);
}
