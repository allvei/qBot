use qbot::models::{missing_from_hot, ready_ping_content, Format, Session, SessionPlayer, SessionStatus};
use qbot::Player;
use serenity::all::UserId;

fn pool(ids: &[u64]) -> Vec<SessionPlayer> {
  ids.iter().map(|id| SessionPlayer::add(Player::add(UserId::new(*id), format!("p{id}"), 0, None, None))).collect()
}

fn fmt_with(quota: u8, sessions: Vec<Session>) -> Format {
  let mut fmt = Format::new(0, "4s".into(), quota);
  fmt.sessions = sessions;
  fmt
}

fn in_vc(ids: &'static [u64]) -> impl Fn(UserId) -> bool {
  move |u| ids.contains(&u.get())
}

#[test]
fn missing_lists_hot_players_not_in_vc() {
  let fmt = fmt_with(4, vec![Session::new(SessionStatus::Hot, pool(&[1, 2, 3, 4]))]);
  assert_eq!(missing_from_hot(&[fmt], in_vc(&[1, 3])), vec![UserId::new(2), UserId::new(4)]);
}

#[test]
fn joined_player_drops_out_of_missing() {
  let fmt = fmt_with(4, vec![Session::new(SessionStatus::Hot, pool(&[1, 2, 3, 4]))]);
  let joiner = UserId::new(2);
  let missing = missing_from_hot(&[fmt], |u| u == joiner);
  assert_eq!(missing, vec![UserId::new(1), UserId::new(3), UserId::new(4)]);
  assert_eq!(ready_ping_content(&missing), "<@1> <@3> <@4>");
}

#[test]
fn everyone_in_vc_leaves_nothing_missing() {
  let fmt = fmt_with(2, vec![Session::new(SessionStatus::Hot, pool(&[1, 2]))]);
  assert!(missing_from_hot(&[fmt], in_vc(&[1, 2])).is_empty());
}

#[test]
fn only_quota_players_of_hot_sessions_are_pinged() {
  let fmt = fmt_with(2, vec![Session::new(SessionStatus::Hot, pool(&[1, 2, 3])), Session::new(SessionStatus::Idle, pool(&[4, 5]))]);
  assert_eq!(missing_from_hot(&[fmt], in_vc(&[])), vec![UserId::new(1), UserId::new(2)]);
}

#[test]
fn spans_formats_without_duplicates() {
  let a = fmt_with(2, vec![Session::new(SessionStatus::Hot, pool(&[1, 2]))]);
  let mut b = fmt_with(2, vec![Session::new(SessionStatus::Hot, pool(&[2, 3]))]);
  b.id = 1;
  assert_eq!(missing_from_hot(&[a, b], in_vc(&[1])), vec![UserId::new(2), UserId::new(3)]);
}

#[test]
fn no_hot_sessions_means_no_missing() {
  let fmt = fmt_with(2, vec![Session::new(SessionStatus::Idle, pool(&[1, 2]))]);
  assert!(missing_from_hot(&[fmt], in_vc(&[])).is_empty());
}
