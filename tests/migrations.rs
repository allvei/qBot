use qbot::db::migrations::DatabaseMigrations;
use serenity::all::{GuildId, RoleId};
use qbot::Database;
use sqlx::{Row, SqlitePool};

/// Unique temporary SQLite file, pre-created so sqlx opens it without mode flags
struct TestDb {
  path: std::path::PathBuf,
  url:  String,
}

impl TestDb {
  fn new(label: &str) -> Self {
    let path = std::env::temp_dir().join(format!("qbot_migration_test_{}_{}.db", label, uuid::Uuid::new_v4()));
    std::fs::File::create(&path).expect("create temp db file");
    Self { url: format!("sqlite:{}", path.display()), path }
  }

  async fn pool(&self) -> SqlitePool {
    let pool = SqlitePool::connect(&self.url).await.expect("connect test db");
    // Match production: Database::new always enforces foreign keys
    sqlx::query("PRAGMA foreign_keys = ON").execute(&pool).await.expect("enable foreign keys");
    pool
  }

  async fn migrate(&self) -> SqlitePool {
    let pool = self.pool().await;
    let migrations = DatabaseMigrations::new(&pool);
    migrations.create_tables().await.expect("create_tables");
    migrations.verify_schemas().await.expect("verify_schemas");
    pool
  }
}

impl Drop for TestDb {
  fn drop(&mut self) {
    let _ = std::fs::remove_file(&self.path);
  }
}

async fn columns(pool: &SqlitePool, table: &str) -> Vec<String> {
  sqlx::query(&format!("PRAGMA table_info({table})"))
    .fetch_all(pool)
    .await
    .unwrap()
    .into_iter()
    .map(|row| row.get::<String, _>("name"))
    .collect()
}

async fn fk_tables(pool: &SqlitePool, table: &str) -> Vec<(String, String)> {
  sqlx::query(&format!("PRAGMA foreign_key_list({table})"))
    .fetch_all(pool)
    .await
    .unwrap()
    .into_iter()
    .map(|row| (row.get::<String, _>("table"), row.get::<String, _>("on_delete")))
    .collect()
}

#[tokio::test]
async fn fresh_database_initializes() {
  let db_file = TestDb::new("fresh");
  Database::new(&db_file.url).await.expect("fresh database must initialize");
}

#[tokio::test]
async fn migrations_are_idempotent() {
  let db_file = TestDb::new("idempotent");
  let pool = db_file.migrate().await;
  let migrations = DatabaseMigrations::new(&pool);
  migrations.create_tables().await.expect("second create_tables");
  migrations.verify_schemas().await.expect("second verify_schemas");
}

#[tokio::test]
async fn fresh_schema_has_all_expected_tables_and_columns() {
  let db_file = TestDb::new("schema");
  let pool = db_file.migrate().await;

  for table in [
    "guilds",
    "ranks",
    "config",
    "users",
    "user_server_prefs",
    "categories",
    "teams",
    "formats",
    "elo",
    "matches",
    "match_players",
    "fatkids",
    "bot_state",
    "game_ready_notifs",
    "captain_drafts",
  ] {
    let count: i64 = sqlx::query_scalar("SELECT COUNT(*) FROM sqlite_master WHERE type='table' AND name=?").bind(table).fetch_one(&pool).await.unwrap();
    assert_eq!(count, 1, "table {table} must exist");
  }

  let elo_cols = columns(&pool, "elo").await;
  for col in ["id", "guild_id", "user_id", "elo", "rank", "games", "wins", "dynamic_elo", "last_game_timestamp"] {
    assert!(elo_cols.contains(&col.to_string()), "elo.{col} missing");
  }

  let category_cols = columns(&pool, "categories").await;
  for col in ["id", "guild_id", "category_id", "dashboard", "chat", "queue", "ping", "quota", "team_vc_create_policy", "require_score_report", "enable_competitive"] {
    assert!(category_cols.contains(&col.to_string()), "categories.{col} missing");
  }

  let rank_cols = columns(&pool, "ranks").await;
  assert!(rank_cols.contains(&"off_region".to_string()), "ranks.off_region missing");

  let config_cols = columns(&pool, "config").await;
  assert!(config_cols.contains(&"region_priority_enabled".to_string()), "config.region_priority_enabled missing");

  // Fresh tables must carry the foreign keys, not just rebuilds of old ones
  let elo_fks = fk_tables(&pool, "elo").await;
  assert!(elo_fks.iter().any(|(t, d)| t == "ranks" && d == "RESTRICT"), "elo must reference ranks with RESTRICT");
  assert!(elo_fks.iter().any(|(t, d)| t == "guilds" && d == "CASCADE"), "elo must reference guilds with CASCADE");
  assert!(elo_fks.iter().any(|(t, d)| t == "users" && d == "CASCADE"), "elo must reference users with CASCADE");

  let config_fks = fk_tables(&pool, "config").await;
  assert!(config_fks.iter().any(|(t, _)| t == "guilds"), "config must reference guilds");
  assert!(config_fks.iter().any(|(t, _)| t == "ranks"), "config must reference ranks");

  let category_fks = fk_tables(&pool, "categories").await;
  assert!(category_fks.iter().any(|(t, _)| t == "guilds"), "categories must reference guilds");
}

#[tokio::test]
async fn user_insert_uses_schema_queue_expiration_default() {
  let db_file = TestDb::new("defaults");
  let pool = db_file.migrate().await;

  sqlx::query("INSERT INTO users (user_id, steam_id) VALUES (1, 0)").execute(&pool).await.unwrap();
  let expiration: i64 = sqlx::query_scalar("SELECT queue_expiration FROM users WHERE user_id = 1").fetch_one(&pool).await.unwrap();
  assert_eq!(expiration, qbot::DEFAULT_QUEUE_EXPIRATION as i64, "DDL default must match the application constant");
}

/// Config tables created before foreign keys existed must keep ALL their values
/// through the rebuild, including columns added by later migrations.
#[tokio::test]
async fn legacy_config_rebuild_preserves_all_values() {
  let db_file = TestDb::new("legacy_config");
  let pool = db_file.pool().await;

  sqlx::query("CREATE TABLE guilds (id INTEGER PRIMARY KEY, guild_id INTEGER NOT NULL, name TEXT NOT NULL, nick TEXT, UNIQUE(guild_id))").execute(&pool).await.unwrap();
  sqlx::query("INSERT INTO guilds (guild_id, name) VALUES (42, 'test guild')").execute(&pool).await.unwrap();

  sqlx::query(
    "CREATE TABLE config (
      guild_id               INTEGER NOT NULL,
      runner_id              INTEGER,
      admin_id               INTEGER,
      active_elo             INTEGER DEFAULT 0,
      default_rank           INTEGER,
      system_message_channel INTEGER DEFAULT NULL,
      ping_role              TEXT    DEFAULT NULL,
      ping_user_cooldown     INTEGER DEFAULT 30,
      PRIMARY KEY(guild_id)
    )",
  )
  .execute(&pool)
  .await
  .unwrap();

  sqlx::query("INSERT INTO config (guild_id, runner_id, admin_id, active_elo, system_message_channel, ping_role, ping_user_cooldown) VALUES (42, 7, 8, 1, 99, '123456', 45)")
    .execute(&pool)
    .await
    .unwrap();

  let migrations = DatabaseMigrations::new(&pool);
  migrations.create_tables().await.expect("create_tables");
  migrations.verify_schemas().await.expect("verify_schemas");

  let row = sqlx::query("SELECT runner_id, admin_id, active_elo, system_message_channel, ping_role, ping_user_cooldown FROM config WHERE guild_id = 42").fetch_one(&pool).await.expect("config row must survive rebuild");
  assert_eq!(row.get::<i64, _>("runner_id"), 7);
  assert_eq!(row.get::<i64, _>("admin_id"), 8);
  assert_eq!(row.get::<i64, _>("active_elo"), 1);
  assert_eq!(row.get::<i64, _>("system_message_channel"), 99);
  assert_eq!(row.get::<String, _>("ping_role"), "123456");
  assert_eq!(row.get::<i64, _>("ping_user_cooldown"), 45);

  let fks = fk_tables(&pool, "config").await;
  assert!(fks.iter().any(|(t, _)| t == "guilds"), "rebuilt config must gain the guilds FK");
  assert!(fks.iter().any(|(t, _)| t == "ranks"), "rebuilt config must gain the ranks FK");
}

/// Elo tables with the pre-fix foreign keys must be rebuilt to RESTRICT without
/// losing rows.
#[tokio::test]
async fn legacy_elo_rebuild_preserves_rows_and_fixes_constraint() {
  let db_file = TestDb::new("legacy_elo");
  let pool = db_file.pool().await;

  sqlx::query("CREATE TABLE guilds (id INTEGER PRIMARY KEY, guild_id INTEGER NOT NULL, name TEXT NOT NULL, nick TEXT, UNIQUE(guild_id))").execute(&pool).await.unwrap();
  sqlx::query("INSERT INTO guilds (guild_id, name) VALUES (42, 'test guild')").execute(&pool).await.unwrap();

  sqlx::query("CREATE TABLE users (user_id INTEGER PRIMARY KEY, steam_id INTEGER)").execute(&pool).await.unwrap();
  sqlx::query("CREATE TABLE ranks (id INTEGER PRIMARY KEY, guild_id INTEGER NOT NULL, name TEXT NOT NULL, elo INTEGER NOT NULL, role_id INTEGER NOT NULL)").execute(&pool).await.unwrap();
  sqlx::query("INSERT INTO ranks (id, guild_id, name, elo, role_id) VALUES (1, 42, 'low', 1000, 11), (2, 42, 'high', 2000, 22)").execute(&pool).await.unwrap();

  sqlx::query("CREATE TABLE elo (
    id       INTEGER PRIMARY KEY,
    guild_id INTEGER NOT NULL,
    user_id  INTEGER NOT NULL,
    elo      INTEGER NOT NULL DEFAULT 50,
    rank     INTEGER NOT NULL,
    games    INTEGER NOT NULL DEFAULT 0,
    wins     INTEGER NOT NULL DEFAULT 0,
    UNIQUE(guild_id, user_id),
    FOREIGN KEY(\"rank\")    REFERENCES \"ranks\"(\"id\")      ON DELETE SET NULL,
    FOREIGN KEY(\"user_id\") REFERENCES \"users\"(\"user_id\") ON DELETE CASCADE
  )")
  .execute(&pool)
  .await
  .unwrap();

  for (user, elo, rank) in [(101, 1500, 1), (102, 1600, 2), (103, 1400, 1)] {
    sqlx::query("INSERT INTO users (user_id, steam_id) VALUES (?, 0)").bind(user).execute(&pool).await.unwrap();
    sqlx::query("INSERT INTO elo (guild_id, user_id, elo, rank, games, wins) VALUES (42, ?, ?, ?, 10, 5)").bind(user).bind(elo).bind(rank).execute(&pool).await.unwrap();
  }

  let migrations = DatabaseMigrations::new(&pool);
  migrations.create_tables().await.expect("create_tables");
  migrations.verify_schemas().await.expect("verify_schemas");

  let count: i64 = sqlx::query_scalar("SELECT COUNT(*) FROM elo WHERE guild_id = 42").fetch_one(&pool).await.unwrap();
  assert_eq!(count, 3, "all elo rows must survive the rebuild");
  let elo: i64 = sqlx::query_scalar("SELECT elo FROM elo WHERE user_id = 102").fetch_one(&pool).await.unwrap();
  assert_eq!(elo, 1600);

  let fks = fk_tables(&pool, "elo").await;
  assert!(fks.iter().any(|(t, d)| t == "ranks" && d == "RESTRICT"), "rank FK must become ON DELETE RESTRICT");
  assert!(fks.iter().any(|(t, d)| t == "guilds" && d == "CASCADE"), "guilds FK must be added");
  assert!(fks.iter().any(|(t, d)| t == "users" && d == "CASCADE"), "users FK must be kept");

  let cols = columns(&pool, "elo").await;
  assert!(cols.contains(&"dynamic_elo".to_string()), "dynamic_elo must exist after verify");
}

/// Categories tables created before the guild foreign key must keep rows and
/// all later-added setting columns through the rebuild.
#[tokio::test]
async fn legacy_categories_rebuild_preserves_rows_and_settings() {
  let db_file = TestDb::new("legacy_categories");
  let pool = db_file.pool().await;

  sqlx::query("CREATE TABLE guilds (id INTEGER PRIMARY KEY, guild_id INTEGER NOT NULL, name TEXT NOT NULL, nick TEXT, UNIQUE(guild_id))").execute(&pool).await.unwrap();
  sqlx::query("INSERT INTO guilds (guild_id, name) VALUES (42, 'test guild')").execute(&pool).await.unwrap();

  sqlx::query(
    "CREATE TABLE categories (
      id                    INTEGER PRIMARY KEY,
      guild_id              INTEGER NOT NULL,
      category_id           INTEGER DEFAULT 0,
      name                  TEXT,
      confirm_time          INTEGER DEFAULT 300,
      category              INTEGER DEFAULT 0,
      dashboard             INTEGER NOT NULL UNIQUE,
      chat                  INTEGER NOT NULL UNIQUE,
      queue                 INTEGER NOT NULL UNIQUE,
      ping                  INTEGER DEFAULT 1,
      dashboard_msg         INTEGER DEFAULT 0,
      game                  INTEGER DEFAULT 0,
      game_increment        INTEGER DEFAULT 0,
      quota                 INTEGER DEFAULT 8,
      connect_info          TEXT,
      dm_alert_enabled      INTEGER DEFAULT 0,
      dm_alert_threshold    INTEGER DEFAULT 0,
      dm_alert_users        TEXT    DEFAULT '[]',
      team_vc_create_policy TEXT    DEFAULT 'on_hot',
      team_vc_destroy_policy TEXT   DEFAULT 'after_pull',
      team_vc_keep_minimum  INTEGER DEFAULT 1,
      require_score_report  INTEGER DEFAULT 0,
      enable_competitive    INTEGER DEFAULT 1
    )",
  )
  .execute(&pool)
  .await
  .unwrap();

  sqlx::query(
    "INSERT INTO categories (guild_id, category_id, name, dashboard, chat, queue, ping, quota, connect_info, team_vc_create_policy, team_vc_keep_minimum, require_score_report)
     VALUES (42, 0, 'main', 111, 222, 333, 444, 10, 'connect 1.2.3.4:27015', 'on_push', 0, 1)",
  )
  .execute(&pool)
  .await
  .unwrap();

  let migrations = DatabaseMigrations::new(&pool);
  migrations.create_tables().await.expect("create_tables");
  migrations.verify_schemas().await.expect("verify_schemas");

  let row = sqlx::query("SELECT name, quota, connect_info, team_vc_create_policy, team_vc_keep_minimum, require_score_report FROM categories WHERE guild_id = 42")
    .fetch_one(&pool)
    .await
    .expect("category row must survive rebuild");
  assert_eq!(row.get::<String, _>("name"), "main");
  assert_eq!(row.get::<i64, _>("quota"), 10);
  assert_eq!(row.get::<String, _>("connect_info"), "connect 1.2.3.4:27015");
  assert_eq!(row.get::<String, _>("team_vc_create_policy"), "on_push");
  assert_eq!(row.get::<i64, _>("team_vc_keep_minimum"), 0);
  assert_eq!(row.get::<i64, _>("require_score_report"), 1);

  let fks = fk_tables(&pool, "categories").await;
  assert!(fks.iter().any(|(t, _)| t == "guilds"), "rebuilt categories must gain the guilds FK");
}

/// Duplicate channel IDs make UNIQUE constraints impossible; the rebuild must be
/// skipped rather than fail or lose data, leaving the old schema in place.
#[tokio::test]
async fn categories_rebuild_skipped_when_channels_duplicated() {
  let db_file = TestDb::new("dup_categories");
  let pool = db_file.pool().await;

  sqlx::query(
    "CREATE TABLE categories (
      id          INTEGER PRIMARY KEY,
      guild_id    INTEGER NOT NULL,
      category_id INTEGER DEFAULT 0,
      dashboard   INTEGER NOT NULL,
      chat        INTEGER NOT NULL,
      queue       INTEGER NOT NULL
    )",
  )
  .execute(&pool)
  .await
  .unwrap();

  sqlx::query("INSERT INTO categories (guild_id, category_id, dashboard, chat, queue) VALUES (42, 0, 111, 222, 333), (42, 1, 111, 555, 666)").execute(&pool).await.unwrap();

  let migrations = DatabaseMigrations::new(&pool);
  migrations.create_tables().await.expect("create_tables must not fail on duplicated channels");

  let count: i64 = sqlx::query_scalar("SELECT COUNT(*) FROM categories").fetch_one(&pool).await.unwrap();
  assert_eq!(count, 2, "rows must remain when the rebuild is skipped");
}


#[tokio::test]
async fn legacy_ranks_gain_off_region_default_and_keep_values() {
  let db_file = TestDb::new("legacy_ranks");
  let pool = db_file.pool().await;

  sqlx::query("CREATE TABLE guilds (id INTEGER PRIMARY KEY, guild_id INTEGER NOT NULL, name TEXT NOT NULL, nick TEXT, UNIQUE(guild_id))").execute(&pool).await.unwrap();
  sqlx::query("INSERT INTO guilds (guild_id, name) VALUES (42, 'test guild')").execute(&pool).await.unwrap();
  sqlx::query("CREATE TABLE ranks (id INTEGER PRIMARY KEY, guild_id INTEGER NOT NULL, name TEXT NOT NULL, elo INTEGER NOT NULL, role_id INTEGER NOT NULL)").execute(&pool).await.unwrap();
  sqlx::query("INSERT INTO ranks (guild_id, name, elo, role_id) VALUES (42, 'regional', 50, 111), (42, 'visiting', 50, 222)").execute(&pool).await.unwrap();

  let migrations = DatabaseMigrations::new(&pool);
  migrations.create_tables().await.expect("create_tables");
  migrations.verify_schemas().await.expect("verify_schemas");

  let rank_cols = columns(&pool, "ranks").await;
  assert!(rank_cols.contains(&"off_region".to_string()), "legacy ranks must gain off_region");

  let rows = sqlx::query("SELECT name, off_region FROM ranks WHERE guild_id = 42 ORDER BY role_id").fetch_all(&pool).await.unwrap();
  assert_eq!(rows.len(), 2);
  assert_eq!(rows[0].get::<i64, _>("off_region"), 0);
  assert_eq!(rows[1].get::<i64, _>("off_region"), 0);

  let ranks = qbot::db::repo::rank::RankRepository::new(pool.clone());
  ranks.update_rank_off_region(GuildId::new(42), "visiting", true).await.expect("toggle off-region rank");
  let off_region_roles = ranks.get_off_region_role_ids(GuildId::new(42)).await.expect("load off-region roles");
  assert!(off_region_roles.contains(&RoleId::new(222)));
  assert!(!off_region_roles.contains(&RoleId::new(111)));
}
