//! Validation harness for testing migrations against a real production DB copy.
//! Run with: QBOT_LIVE_DB=/path/to/copy.db cargo test --test live_db_validation
//! Skips silently when the env var is unset. Single test: parallel tests would
//! fight over the same SQLite file.
use qbot::Database;
use sqlx::Row;

#[tokio::test]
async fn production_copy_migrates_and_preserves_data() {
  let Some(path) = std::env::var("QBOT_LIVE_DB").ok().filter(|p| !p.is_empty()) else { return };
  let db = Database::new(&format!("sqlite:{path}")).await.expect("migrations must succeed against the production copy");
  let pool = db.pool();

  for (table, expected) in [("categories", 14i64), ("elo", 2607), ("users", 2353), ("config", 6), ("matches", 1333), ("fatkids", 242), ("ranks", 78), ("guilds", 10)] {
    let count: i64 = sqlx::query_scalar(&format!("SELECT COUNT(*) FROM {table}")).fetch_one(pool).await.unwrap();
    assert_eq!(count, expected, "{table} rows must survive migration");
  }

  // Config settings added post-creation must survive any rebuild
  let row = sqlx::query("SELECT system_message_channel, ping_user_cooldown FROM config LIMIT 1").fetch_optional(pool).await.unwrap();
  assert!(row.is_some(), "config settings columns must be readable");

  // Both category identifiers must survive
  let cat = sqlx::query("SELECT category_id, category FROM categories LIMIT 1").fetch_one(pool).await.unwrap();
  cat.try_get::<i64, _>("category_id").expect("category_id preserved");
  cat.try_get::<i64, _>("category").expect("category (channel id) preserved");

  // FK correctness after rebuilds
  let elo_fks: Vec<String> = sqlx::query("PRAGMA foreign_key_list(elo)").fetch_all(pool).await.unwrap().iter().map(|r| format!("{}:{}", r.get::<String, _>("table"), r.get::<String, _>("on_delete"))).collect();
  assert!(elo_fks.iter().any(|f| f == "ranks:RESTRICT"), "elo->ranks must be RESTRICT, got {elo_fks:?}");
  assert!(elo_fks.iter().any(|f| f == "guilds:CASCADE"), "elo->guilds must be CASCADE");
  let cat_fks: Vec<String> = sqlx::query("PRAGMA foreign_key_list(categories)").fetch_all(pool).await.unwrap().iter().map(|r| r.get::<String, _>("table")).collect();
  assert!(cat_fks.iter().any(|t| t == "guilds"), "categories must reference guilds");

  // Category data spot-check: channel ids intact, settings intact
  let (dashboard, chat, quota): (i64, i64, i64) = sqlx::query_as("SELECT dashboard, chat, quota FROM categories LIMIT 1").fetch_one(pool).await.unwrap();
  assert!(dashboard > 0 && chat > 0 && quota > 0, "channel ids and quota must be intact");
}
