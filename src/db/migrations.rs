use anyhow::Result;
use sqlx::{Row, SqlitePool};
use tracing::{error, info};

use crate::db::helpers::MigrationHelpers;
use crate::{add_columns, DEFAULT_CONFIRM_TIME, DEFAULT_QUEUE_EXPIRATION, DEFAULT_QUOTA};

macro_rules! add_column {
  ($self:ident, $table:literal, $name:literal, $type:literal, $default:literal) => {
    if !$self.check_column($table, $name).await? {
      sqlx::query(&format!("ALTER TABLE {} ADD COLUMN {} {} DEFAULT {}", $table, $name, $type, $default)).execute(&$self.pool).await?;
    }
  };
}

// Canonical table schemas: column/constraint definitions without the CREATE TABLE wrapper.
// These are the single source of truth — fresh creation and table rebuilds both use them,
// so the two paths can never diverge.

const GUILDS_SCHEMA: &str = "
  id       INTEGER PRIMARY KEY,
  guild_id INTEGER NOT NULL,
  name     TEXT    NOT NULL,
  nick     TEXT,
  UNIQUE(guild_id)
";

const RANKS_SCHEMA: &str = "
  id         INTEGER PRIMARY KEY,
  guild_id   INTEGER NOT NULL,
  name       TEXT    NOT NULL,
  elo        INTEGER NOT NULL,
  role_id    INTEGER NOT NULL,
  off_region INTEGER NOT NULL DEFAULT 0,
  FOREIGN KEY (guild_id) REFERENCES guilds(guild_id) ON DELETE CASCADE
";

const CONFIG_SCHEMA: &str = "
  guild_id             INTEGER NOT NULL,
  runner_id            INTEGER,
  admin_id             INTEGER,
  active_elo           INTEGER DEFAULT 0,
  default_rank         INTEGER,
  elo_ranks_linked     INTEGER DEFAULT 1,
  post_game_auto_leave INTEGER DEFAULT 1,
  team_balance_method  TEXT    DEFAULT 'bch',
  hide_elo             INTEGER DEFAULT 0,
  PRIMARY KEY(guild_id),
  FOREIGN KEY (guild_id)     REFERENCES guilds(guild_id) ON DELETE CASCADE,
  FOREIGN KEY (default_rank) REFERENCES ranks(id)        ON DELETE SET NULL
";

fn users_schema() -> String {
  format!(
    "
  user_id                  INTEGER PRIMARY KEY,
  steam_id                 INTEGER,
  discord_tag              TEXT    DEFAULT NULL,
  pm_hot_alert             INTEGER DEFAULT 1,
  pm_queue_alert_threshold INTEGER DEFAULT NULL,
  queue_expiration         INTEGER DEFAULT {DEFAULT_QUEUE_EXPIRATION},
  vc_auto_join             INTEGER DEFAULT 0,
  join_alert_title         TEXT    DEFAULT NULL,
  join_alert               TEXT    DEFAULT NULL,
  join_alert_color         INTEGER DEFAULT 3447003,
  join_alert_img           TEXT    DEFAULT NULL,
  join_alert_footer        TEXT    DEFAULT NULL,
  join_alert_footer_img    TEXT    DEFAULT NULL,
  vc_auto_leave            INTEGER DEFAULT 0,
  vc_leave_queue           INTEGER DEFAULT 0,
  post_game_auto_leave     INTEGER DEFAULT 1,
  leave_alert_title        TEXT    DEFAULT NULL,
  leave_alert              TEXT    DEFAULT NULL,
  leave_alert_color        INTEGER DEFAULT 3447003,
  leave_alert_img          TEXT    DEFAULT NULL,
  leave_alert_footer       TEXT    DEFAULT NULL,
  leave_alert_footer_img   TEXT    DEFAULT NULL
"
  )
}

const USER_SERVER_PREFS_SCHEMA: &str = "
  user_id                   INTEGER NOT NULL,
  guild_id                  INTEGER NOT NULL,
  vc_auto_join              INTEGER DEFAULT NULL,
  vc_auto_leave             INTEGER DEFAULT NULL,
  vc_leave_queue            INTEGER DEFAULT NULL,
  ping_notification_enabled INTEGER DEFAULT NULL,
  PRIMARY KEY (user_id, guild_id)
";

fn categories_schema() -> String {
  format!(
    "
  id                    INTEGER PRIMARY KEY,
  guild_id              INTEGER NOT NULL,
  category_id           INTEGER DEFAULT 0,
  name                  TEXT,
  confirm_time          INTEGER DEFAULT {DEFAULT_CONFIRM_TIME},
  category              INTEGER DEFAULT 0,
  dashboard             INTEGER NOT NULL UNIQUE,
  chat                  INTEGER NOT NULL UNIQUE,
  queue                 INTEGER NOT NULL UNIQUE,
  ping                  INTEGER DEFAULT 1,
  dashboard_msg         INTEGER DEFAULT 0,
  game                  INTEGER DEFAULT 0,
  game_increment        INTEGER DEFAULT 0,
  quota                 INTEGER DEFAULT {DEFAULT_QUOTA},
  connect_info          TEXT,
  dm_alert_enabled      INTEGER DEFAULT 0,
  dm_alert_threshold    INTEGER DEFAULT 0,
  dm_alert_users        TEXT    DEFAULT '[]',
  team_vc_create_policy TEXT    DEFAULT 'on_hot',
  team_vc_destroy_policy TEXT   DEFAULT 'after_pull',
  team_vc_keep_minimum  INTEGER DEFAULT 1,
  require_score_report  INTEGER DEFAULT 0,
  enable_competitive    INTEGER DEFAULT 1,
  FOREIGN KEY (guild_id) REFERENCES guilds(guild_id) ON DELETE CASCADE
"
  )
}

const TEAMS_SCHEMA: &str = "
  id          INTEGER PRIMARY KEY,
  guild_id    INTEGER NOT NULL,
  category_id INTEGER NOT NULL,
  set_index   INTEGER NOT NULL,
  session_id  TEXT,
  red         INTEGER NOT NULL,
  blu         INTEGER NOT NULL,
  created_at  INTEGER DEFAULT (strftime('%s', 'now')),
  UNIQUE(guild_id, category_id, set_index)
";

const FORMATS_SCHEMA: &str = "
  id           INTEGER PRIMARY KEY,
  guild_id     INTEGER NOT NULL,
  category_id  INTEGER NOT NULL,
  format_id    INTEGER NOT NULL DEFAULT 0,
  name         TEXT    NOT NULL,
  quota        INTEGER NOT NULL DEFAULT 12,
  connect_info TEXT,
  UNIQUE(guild_id, category_id, format_id),
  FOREIGN KEY (guild_id) REFERENCES guilds(guild_id) ON DELETE CASCADE
";

const ELO_SCHEMA: &str = "
  id                  INTEGER PRIMARY KEY,
  guild_id            INTEGER NOT NULL,
  user_id             INTEGER NOT NULL,
  elo                 INTEGER NOT NULL DEFAULT 50,
  rank                INTEGER NOT NULL,
  games               INTEGER NOT NULL DEFAULT 0,
  wins                INTEGER NOT NULL DEFAULT 0,
  dynamic_elo         INTEGER DEFAULT NULL,
  last_game_timestamp INTEGER DEFAULT NULL,
  UNIQUE(guild_id, user_id),
  FOREIGN KEY (rank)     REFERENCES ranks(id)        ON DELETE RESTRICT,
  FOREIGN KEY (user_id)  REFERENCES users(user_id)   ON DELETE CASCADE,
  FOREIGN KEY (guild_id) REFERENCES guilds(guild_id) ON DELETE CASCADE
";

const MATCHES_SCHEMA: &str = "
  id            INTEGER PRIMARY KEY,
  guild_id      INTEGER NOT NULL,
  category_id   INTEGER NOT NULL,
  format_id     INTEGER NOT NULL DEFAULT 0,
  session_id    TEXT,
  started_at    INTEGER NOT NULL,
  ended_at      INTEGER NOT NULL,
  duration_secs INTEGER NOT NULL,
  result        TEXT,
  FOREIGN KEY (guild_id) REFERENCES guilds(guild_id) ON DELETE CASCADE
";

const MATCH_PLAYERS_SCHEMA: &str = "
  id         INTEGER PRIMARY KEY,
  match_id   INTEGER NOT NULL,
  user_id    INTEGER NOT NULL,
  team       TEXT NOT NULL CHECK(team IN ('red', 'blu')),
  elo_before INTEGER NOT NULL,
  elo_after  INTEGER,
  FOREIGN KEY (match_id) REFERENCES matches(id)    ON DELETE CASCADE,
  FOREIGN KEY (user_id)  REFERENCES users(user_id) ON DELETE CASCADE
";

const FATKIDS_SCHEMA: &str = "
  id                INTEGER PRIMARY KEY AUTOINCREMENT,
  guild_id          INTEGER NOT NULL,
  user_id           INTEGER NOT NULL,
  immunity_level    INTEGER NOT NULL DEFAULT 0,
  last_fatkidded_at INTEGER,
  UNIQUE(guild_id, user_id),
  FOREIGN KEY (user_id)  REFERENCES users(user_id)   ON DELETE CASCADE,
  FOREIGN KEY (guild_id) REFERENCES guilds(guild_id) ON DELETE CASCADE
";

const BOT_STATE_SCHEMA: &str = "
  id           INTEGER PRIMARY KEY CHECK (id = 1),
  manager_json TEXT NOT NULL,
  saved_at     INTEGER NOT NULL,
  version      TEXT NOT NULL
";

const GAME_READY_NOTIFS_SCHEMA: &str = "
  id         INTEGER PRIMARY KEY,
  channel_id INTEGER NOT NULL,
  message_id INTEGER NOT NULL,
  created_at INTEGER NOT NULL,
  UNIQUE(channel_id, message_id)
";

const CAPTAIN_DRAFTS_SCHEMA: &str = "
  id          INTEGER PRIMARY KEY,
  guild_id    INTEGER NOT NULL,
  category_id INTEGER NOT NULL,
  format_id   INTEGER NOT NULL,
  channel_id  INTEGER NOT NULL,
  message_id  INTEGER NOT NULL,
  created_at  INTEGER NOT NULL,
  FOREIGN KEY (guild_id) REFERENCES guilds(guild_id) ON DELETE CASCADE
";

fn create_table_sql(table: &str, schema_body: &str) -> String {
  format!("CREATE TABLE {table} ({schema_body})")
}

fn quote_ident(ident: &str) -> String {
  format!("\"{}\"", ident.replace('"', "\"\""))
}

/// Database migration system for managing schema changes
pub struct DatabaseMigrations {
  pool: SqlitePool,
}

impl DatabaseMigrations {
  /// Runtime version of add_column that doesn't require literals
  async fn add_column_runtime(&self, table: &str, name: &str, sql_type: &str, default: &str) -> Result<()> {
    if !self.check_column(table, name).await? {
      let query = format!("ALTER TABLE {} ADD COLUMN {} {} DEFAULT {}", table, name, sql_type, default);
      sqlx::query(&query).execute(&self.pool).await?;
    }
    Ok(())
  }
}

impl MigrationHelpers for DatabaseMigrations {
  /// Add a column if it doesn't exist
  async fn add_column_if_missing(&self, table: &str, column: &str, column_type: &str, default: &str) -> Result<()> {
    if !self.check_column(table, column).await? {
      sqlx::query(&format!("ALTER TABLE {} ADD COLUMN {} {} DEFAULT {}", table, column, column_type, default)).execute(&self.pool).await?;
    }
    Ok(())
  }

  /// Add multiple columns from a list of (column, type, default) tuples
  async fn add_columns_if_missing(&self, table: &str, columns: &[(&str, &str, &str)]) -> Result<()> {
    for (column, column_type, default) in columns {
      self.add_column_if_missing(table, column, column_type, default).await?;
    }
    Ok(())
  }
}

impl DatabaseMigrations {
  pub fn new(pool: &SqlitePool) -> Self {
    Self { pool: pool.clone() }
  }

  // MASTERS

  /// Run all migrations in order
  pub async fn create_tables(&self) -> Result<()> {
    self.create_table_if_missing("guilds", GUILDS_SCHEMA).await?;
    self.create_table_if_missing("ranks", RANKS_SCHEMA).await?;
    self.create_table_if_missing("config", CONFIG_SCHEMA).await?;
    self.create_users_table().await?;
    self.create_user_server_prefs_table().await?;
    self.create_categories_table().await?;
    self.create_teams_table().await?;
    self.create_table_if_missing("formats", FORMATS_SCHEMA).await?;
    self.create_table_if_missing("elo", ELO_SCHEMA).await?;
    self.create_table_if_missing("matches", MATCHES_SCHEMA).await?;
    self.create_table_if_missing("match_players", MATCH_PLAYERS_SCHEMA).await?;
    self.create_table_if_missing("fatkids", FATKIDS_SCHEMA).await?;
    self.create_table_if_missing("bot_state", BOT_STATE_SCHEMA).await?;
    self.create_table_if_missing("game_ready_notifs", GAME_READY_NOTIFS_SCHEMA).await?;
    self.create_table_if_missing("captain_drafts", CAPTAIN_DRAFTS_SCHEMA).await?;

    // Data-preserving rebuilds for tables whose constraints changed after creation.
    // Each is a no-op when the table already matches the canonical schema.
    self.migrate_config_schema().await?;
    self.migrate_categories_schema().await?;
    self.migrate_elo_schema().await?;

    Ok(())
  }

  pub async fn verify_schemas(&self) -> Result<()> {
    self.verify_config().await?;
    self.verify_users().await?;
    self.verify_categories().await?;
    self.verify_teams().await?;
    self.verify_formats().await?;
    self.verify_elos().await?;
    self.verify_ranks().await?;
    self.verify_matches().await?;
    self.verify_match_players().await?;
    self.verify_fatkids().await?;
    self.verify_guilds().await?;
    self.verify_bot_state().await?;
    self.verify_game_ready_notifs().await?;
    self.verify_captain_drafts().await?;
    Ok(())
  }

  // CREATE TABLES

  async fn create_table_if_missing(&self, table: &str, schema_body: &str) -> Result<()> {
    if !self.check_table(table).await? {
      sqlx::query(&create_table_sql(table, schema_body)).execute(&self.pool).await?;
    }
    Ok(())
  }

  async fn create_users_table(&self) -> Result<()> {
    if !self.check_table("users").await? {
      sqlx::query(&create_table_sql("users", &users_schema())).execute(&self.pool).await?;
    } else {
      // Verify schema integrity
      let has_unique = self.check_unique("users", "user_id").await?;
      let has_user_id = self.check_column("users", "user_id").await?;
      let has_steam_id = self.check_column("users", "steam_id").await?;
      let has_pm_hot_alert = self.check_column("users", "pm_hot_alert").await?;

      // Add pm_hot_alert column if missing
      if has_user_id && !has_pm_hot_alert {
        add_column!(self, "users", "pm_hot_alert", "INTEGER", "0");
      }

      // Add new settings columns if missing
      if has_user_id {
        // Manually added columns (not in config_schema)
        add_column!(self, "users", "discord_tag", "TEXT", "NULL");
        add_column!(self, "users", "pm_queue_alert_threshold", "INTEGER", "NULL");
        add_column!(self, "users", "join_alert_title", "TEXT", "NULL");
        add_column!(self, "users", "join_alert", "TEXT", "NULL");
        add_column!(self, "users", "join_alert_color", "INTEGER", "3447003");
        add_column!(self, "users", "join_alert_img", "TEXT", "NULL");
        add_column!(self, "users", "join_alert_footer", "TEXT", "NULL");
        add_column!(self, "users", "join_alert_footer_img", "TEXT", "NULL");
        add_column!(self, "users", "post_game_auto_leave", "INTEGER", "1");
        add_column!(self, "users", "leave_alert_title", "TEXT", "NULL");
        add_column!(self, "users", "leave_alert", "TEXT", "NULL");
        add_column!(self, "users", "leave_alert_color", "INTEGER", "3447003");
        add_column!(self, "users", "leave_alert_img", "TEXT", "NULL");
        add_column!(self, "users", "leave_alert_footer", "TEXT", "NULL");
        add_column!(self, "users", "leave_alert_footer_img", "TEXT", "NULL");

        // Automatically add columns from user_preferences schema
        use crate::config_schema::{sql_default_for_value, sql_type_for_rust_type, user_preferences};
        for (column, rust_type, global_table, _override_table, default_value) in user_preferences::COLUMNS {
          if *global_table == "users" {
            let sql_type = sql_type_for_rust_type(rust_type);
            let sql_default = sql_default_for_value(default_value, rust_type);
            self.add_column_runtime("users", column, sql_type, &sql_default).await?;
          }
        }
      }

      // Drop old elo column if it exists (ELO is now in elo table)
      if has_user_id && self.check_column("users", "elo").await? {
        sqlx::query("ALTER TABLE users DROP COLUMN elo").execute(&self.pool).await.ok();
        // Ignore errors if column doesn't exist
      }

      if !has_user_id || !has_steam_id || !has_unique {
        self.rebuild_table("users", &users_schema()).await?;
      }
    }
    Ok(())
  }

  async fn verify_users(&self) -> Result<()> {
    let required_columns = vec![
      "user_id",
      "steam_id",
      "discord_tag",
      "pm_hot_alert",
      "pm_queue_alert_threshold",
      "queue_expiration",
      "vc_auto_join",
      "join_alert_title",
      "join_alert",
      "join_alert_color",
      "join_alert_img",
      "join_alert_footer",
      "join_alert_footer_img",
      "vc_auto_leave",
      "vc_leave_queue",
      "post_game_auto_leave",
      "leave_alert_title",
      "leave_alert",
      "leave_alert_color",
      "leave_alert_img",
      "leave_alert_footer",
      "leave_alert_footer_img",
    ];
    self.verify_columns("users", &required_columns).await?;
    Ok(())
  }

  async fn create_categories_table(&self) -> Result<()> {
    self.create_table_if_missing("categories", &categories_schema()).await?;

    if self.check_table("categories").await? {
      // Add multiple columns using helper macro
      add_columns!(self, "categories",
        "name":                   "TEXT"    => "NULL",
        "connect_info":           "TEXT"    => "NULL",
        "dm_alert_enabled":       "INTEGER" => "0",
        "dm_alert_threshold":     "INTEGER" => "0",
        "category":               "INTEGER" => "0",
        "dm_alert_users":         "TEXT"    => "'[]'",
        "team_vc_create_policy":  "TEXT"    => "'on_hot'",
        "team_vc_destroy_policy": "TEXT"    => "'after_pull'",
        "team_vc_keep_minimum":   "INTEGER" => "1",
        "require_score_report":   "INTEGER" => "0",
        "enable_competitive":     "INTEGER" => "1",
      );
    }
    Ok(())
  }

  async fn verify_categories(&self) -> Result<()> {
    // Add name column if missing
    add_column!(self, "categories", "name", "TEXT", "NULL");
    // Add ping column if missing
    add_column!(self, "categories", "ping", "INTEGER", "1");

    // Base columns not in config_schema
    let mut required_columns = vec![
      "id",
      "guild_id",
      "category_id",
      "category",
      "dashboard",
      "chat",
      "queue",
      "dashboard_msg",
      "game",
      "game_increment",
      "connect_info",
      "dm_alert_users",
      "dm_alert_threshold",
      "team_vc_create_policy",
      "team_vc_destroy_policy",
    ];

    // Automatically add columns from category_config schema
    use crate::config_schema::{category_config, sql_default_for_value, sql_type_for_rust_type};
    for (column, rust_type, default_value) in category_config::COLUMNS {
      required_columns.push(column);
      let sql_type = sql_type_for_rust_type(rust_type);
      let sql_default = sql_default_for_value(default_value, rust_type);
      self.add_column_runtime("categories", column, sql_type, &sql_default).await?;
    }

    self.verify_columns("categories", &required_columns).await?;
    Ok(())
  }

  async fn create_teams_table(&self) -> Result<()> {
    if !self.check_table("teams").await? {
      // Legacy teams tables predate set_index/session_id, so create the canonical schema only
      // when absent entirely; partial schemas are upgraded column-by-column in verify_teams.
      sqlx::query(&create_table_sql("teams", TEAMS_SCHEMA)).execute(&self.pool).await?;
    }
    Ok(())
  }

  async fn verify_teams(&self) -> Result<()> {
    // First, migrate existing data to add set_index and session_id if needed
    if !self.check_column("teams", "set_index").await? {
      info!("Migrating teams table to add set_index and session_id...");

      // Add new columns
      sqlx::query("ALTER TABLE teams ADD COLUMN set_index INTEGER DEFAULT 1").execute(&self.pool).await?;
      sqlx::query("ALTER TABLE teams ADD COLUMN session_id TEXT").execute(&self.pool).await?;
      sqlx::query("ALTER TABLE teams ADD COLUMN created_at INTEGER DEFAULT 0").execute(&self.pool).await?;

      // Update created_at for existing records to current timestamp
      sqlx::query("UPDATE teams SET created_at = strftime('%s', 'now') WHERE created_at = 0").execute(&self.pool).await?;

      // Update existing records to have sequential set_index within each guild/category
      let rows = sqlx::query("SELECT id, guild_id, category_id FROM teams ORDER BY id").fetch_all(&self.pool).await?;

      let mut current_set: std::collections::HashMap<(i64, i64), i32> = std::collections::HashMap::new();

      for row in rows {
        let guild_id: i64 = row.get("guild_id");
        let category_id: i64 = row.get("category_id");
        let id: i64 = row.get("id");

        let set_index = current_set.entry((guild_id, category_id)).or_insert(1);
        sqlx::query("UPDATE teams SET set_index = ? WHERE id = ?").bind(*set_index).bind(id).execute(&self.pool).await?;

        *set_index += 1;
      }

      info!("Teams table migration completed");
    }

    // Now verify all required columns exist
    let required_columns = vec!["id", "guild_id", "category_id", "set_index", "session_id", "red", "blu", "created_at"];
    self.verify_columns("teams", &required_columns).await?;

    Ok(())
  }

  async fn verify_formats(&self) -> Result<()> {
    let required_columns = vec!["id", "guild_id", "category_id", "format_id", "name", "quota", "connect_info"];
    self.verify_columns("formats", &required_columns).await?;
    Ok(())
  }

  async fn verify_elos(&self) -> Result<()> {
    add_column!(self, "elo", "dynamic_elo", "INTEGER", "NULL");
    add_column!(self, "elo", "last_game_timestamp", "INTEGER", "NULL");

    let required_columns = vec!["id", "guild_id", "user_id", "elo", "rank", "games", "wins", "dynamic_elo", "last_game_timestamp"];
    self.verify_columns("elo", &required_columns).await?;

    // Update NULL dynamic_elo values to 1500 (default for unmigrated players)
    self.migrate_dynamic_elo_defaults().await?;

    Ok(())
  }

  /// Migrate NULL dynamic_elo values to 1500 (default for unmigrated players)
  async fn migrate_dynamic_elo_defaults(&self) -> Result<()> {
    if !self.check_table("elo").await? {
      return Ok(());
    }

    let null_count: i64 = sqlx::query_scalar("SELECT COUNT(*) FROM elo WHERE dynamic_elo IS NULL").fetch_optional(&self.pool).await?.unwrap_or(0);

    if null_count > 0 {
      info!("Found {} players with NULL dynamic_elo, setting to 1500", null_count);
      sqlx::query("UPDATE elo SET dynamic_elo = 1500 WHERE dynamic_elo IS NULL").execute(&self.pool).await?;
      info!("Updated {} players to default dynamic_elo of 1500", null_count);
    }

    Ok(())
  }

  async fn verify_config(&self) -> Result<()> {
    // Base columns that are not in config_schema (roles, etc.)
    let mut required_columns = vec!["guild_id", "runner_id", "admin_id", "active_elo", "default_rank", "system_message_channel", "community_updates_channel"];

    // Add system_message_channel manually (not a boolean toggle)
    add_column!(self, "config", "system_message_channel", "INTEGER", "NULL");

    // Add community_updates_channel manually (not a boolean toggle)
    add_column!(self, "config", "community_updates_channel", "INTEGER", "NULL");

    // Automatically add all columns from config_schema
    use crate::config_schema::{server_config, sql_default_for_value, sql_type_for_rust_type};
    for (column, rust_type, default_value) in server_config::COLUMNS {
      required_columns.push(column);
      let sql_type = sql_type_for_rust_type(rust_type);
      let sql_default = sql_default_for_value(default_value, rust_type);
      self.add_column_runtime("config", column, sql_type, &sql_default).await?;
    }

    self.verify_columns("config", &required_columns).await?;
    Ok(())
  }

  async fn verify_guilds(&self) -> Result<()> {
    let required_columns = vec!["id", "guild_id", "name", "nick"];
    self.verify_columns("guilds", &required_columns).await?;

    Ok(())
  }

  async fn verify_bot_state(&self) -> Result<()> {
    let required_columns = vec!["id", "manager_json", "saved_at", "version"];
    self.verify_columns("bot_state", &required_columns).await?;
    Ok(())
  }

  async fn verify_ranks(&self) -> Result<()> {
    add_column!(self, "ranks", "off_region", "INTEGER NOT NULL", "0");
    let required_columns = vec!["id", "guild_id", "name", "elo", "role_id", "off_region"];
    self.verify_columns("ranks", &required_columns).await?;
    Ok(())
  }

  async fn verify_matches(&self) -> Result<()> {
    // Migrate from red_score/blu_score to result column
    if !self.check_column("matches", "result").await? {
      // Add result column
      sqlx::query("ALTER TABLE matches ADD COLUMN result TEXT").execute(&self.pool).await?;

      // Convert existing scores to result
      if self.check_column("matches", "red_score").await? {
        sqlx::query(
          "UPDATE matches SET result = CASE
            WHEN red_score > blu_score THEN 'red'
            WHEN blu_score > red_score THEN 'blu'
            WHEN red_score IS NOT NULL AND blu_score IS NOT NULL THEN 'draw'
            ELSE NULL
          END",
        )
        .execute(&self.pool)
        .await?;
      }
    }

    let required_columns = vec!["id", "guild_id", "category_id", "format_id", "session_id", "started_at", "ended_at", "duration_secs", "result"];
    self.verify_columns("matches", &required_columns).await?;
    Ok(())
  }

  async fn verify_match_players(&self) -> Result<()> {
    let required_columns = vec!["id", "match_id", "user_id", "team", "elo_before", "elo_after"];
    self.verify_columns("match_players", &required_columns).await?;
    Ok(())
  }

  async fn verify_fatkids(&self) -> Result<()> {
    let required_columns = vec!["id", "guild_id", "user_id", "immunity_level", "last_fatkidded_at"];
    self.verify_columns("fatkids", &required_columns).await?;
    Ok(())
  }

  async fn verify_game_ready_notifs(&self) -> Result<()> {
    let required_columns = vec!["id", "channel_id", "message_id", "created_at"];
    self.verify_columns("game_ready_notifs", &required_columns).await?;

    // One-time cleanup: Check if table has any entries, if so delete all (migration cleanup)
    let count: i64 = sqlx::query_scalar("SELECT COUNT(*) FROM game_ready_notifs").fetch_optional(&self.pool).await?.unwrap_or(0);
    if count > 0 {
      info!("Found {} existing game_ready_notifs entries, performing migration cleanup", count);
      sqlx::query("DELETE FROM game_ready_notifs").execute(&self.pool).await?;
      info!("Cleared all game_ready_notifs entries for migration");
    }

    Ok(())
  }

  async fn verify_captain_drafts(&self) -> Result<()> {
    let required_columns = vec!["id", "guild_id", "category_id", "format_id", "channel_id", "message_id", "created_at"];
    self.verify_columns("captain_drafts", &required_columns).await?;
    Ok(())
  }

  // REBUILD MIGRATIONS

  /// Rebuild config when its foreign keys predate the canonical schema.
  /// The rebuild copies every column, including ones added after the table was created,
  /// so no configuration values are lost.
  async fn migrate_config_schema(&self) -> Result<()> {
    if !self.check_table("config").await? {
      return Ok(());
    }

    let fks = self.fk_signature("config").await?;
    let has_guilds_fk = fks.iter().any(|fk| fk.table == "guilds" && fk.from == "guild_id" && fk.on_delete == "CASCADE");
    let has_rank_fk = fks.iter().any(|fk| fk.table == "ranks" && fk.from == "default_rank");

    if !has_guilds_fk || !has_rank_fk {
      info!("Config table foreign keys are outdated, rebuilding table (data is preserved)...");
      self.rebuild_table("config", CONFIG_SCHEMA).await?;
    }

    Ok(())
  }

  /// Rebuild categories when it predates the guild foreign key. Skipped with an error
  /// log when duplicate channel IDs make the UNIQUE constraints impossible — the old
  /// schema remains functional in that case.
  async fn migrate_categories_schema(&self) -> Result<()> {
    if !self.check_table("categories").await? {
      return Ok(());
    }

    let fks = self.fk_signature("categories").await?;
    let has_guilds_fk = fks.iter().any(|fk| fk.table == "guilds" && fk.from == "guild_id");

    if has_guilds_fk {
      return Ok(());
    }

    let duplicates: i64 = sqlx::query_scalar(
      "SELECT COUNT(*) FROM (
        SELECT dashboard FROM categories GROUP BY dashboard HAVING COUNT(*) > 1
        UNION ALL
        SELECT chat      FROM categories GROUP BY chat      HAVING COUNT(*) > 1
        UNION ALL
        SELECT queue     FROM categories GROUP BY queue     HAVING COUNT(*) > 1
      )",
    )
    .fetch_one(&self.pool)
    .await
    .unwrap_or(0);

    if duplicates > 0 {
      error!("Categories table has duplicate channel IDs in {duplicates} group(s); skipping schema rebuild. Deduplicate the channels to allow migration.");
      return Ok(());
    }

    info!("Categories table schema is outdated, rebuilding table (data is preserved)...");
    self.rebuild_table("categories", &categories_schema()).await?;

    Ok(())
  }

  /// Rebuild elo when its foreign keys are outdated: the original schema referenced
  /// ranks(role_id), later versions used ON DELETE SET NULL on a NOT NULL column and
  /// lacked the guild FK entirely. Converts legacy role_id values to rank ids first.
  async fn migrate_elo_schema(&self) -> Result<()> {
    if !self.check_table("elo").await? {
      return Ok(());
    }

    // Convert legacy role_id values in elo.rank to rank rowids before rebuilding
    if let Some(sql) = self.table_sql("elo").await? {
      if sql.contains("REFERENCES \"ranks\"(\"role_id\")") || sql.contains("REFERENCES ranks(role_id)") {
        info!("Converting legacy role_id values in elo.rank to rank ids...");
        // FK enforcement must be off for this: the old FK references ranks(role_id) but we
        // are writing ranks.id values, which violate it until the rebuild replaces the FK.
        use sqlx::Connection;
        let mut conn = self.pool.acquire().await?;
        sqlx::query("PRAGMA foreign_keys = OFF").execute(&mut *conn).await?;
        let mut tx = conn.begin().await?;
        let update_result = sqlx::query(
          "UPDATE elo SET rank = (
            SELECT r.id FROM ranks r WHERE r.role_id = elo.rank AND r.guild_id = elo.guild_id
          )
          WHERE EXISTS (
            SELECT 1 FROM ranks r2 WHERE r2.role_id = elo.rank AND r2.guild_id = elo.guild_id
          )",
        )
        .execute(&mut *tx)
        .await;
        match update_result {
          Ok(_) => {
            tx.commit().await?;
          }
          Err(e) => {
            let _ = tx.rollback().await;
            let _ = sqlx::query("PRAGMA foreign_keys = ON").execute(&mut *conn).await;
            return Err(e.into());
          }
        }
        let _ = sqlx::query("PRAGMA foreign_keys = ON").execute(&mut *conn).await;
      }
    }

    let fks = self.fk_signature("elo").await?;
    let has_rank_fk = fks.iter().any(|fk| fk.table == "ranks" && fk.from == "rank" && fk.to == "id" && fk.on_delete == "RESTRICT");
    let has_user_fk = fks.iter().any(|fk| fk.table == "users" && fk.on_delete == "CASCADE");
    let has_guild_fk = fks.iter().any(|fk| fk.table == "guilds" && fk.on_delete == "CASCADE");

    if !has_rank_fk || !has_user_fk || !has_guild_fk {
      info!("Elo table foreign keys are outdated, rebuilding table (data is preserved)...");
      self.rebuild_table("elo", ELO_SCHEMA).await?;
    }

    Ok(())
  }

  // HELPERS

  /// Rebuild a table from its canonical schema body without losing data:
  ///
  /// 1. Creates `<table>_rebuild_new` with the canonical schema on one dedicated
  ///    connection with foreign key enforcement disabled.
  /// 2. Re-adds any columns the old table had but the canonical schema lacks
  ///    (introspected type/default), so nothing added by later migrations is dropped.
  /// 3. Copies every column present in both, then swaps the tables atomically
  ///    in one transaction.
  async fn rebuild_table(&self, table: &str, schema_body: &str) -> Result<()> {
    use sqlx::Connection;

    info!("Rebuilding {table} table...");

    let mut conn = self.pool.acquire().await?;
    sqlx::query("PRAGMA foreign_keys = OFF").execute(&mut *conn).await?;

    let result = async {
      let tmp = format!("{table}_rebuild_new");
      let mut tx = conn.begin().await?;

      let old_columns = Self::column_defs(&mut *tx, table).await?;

      sqlx::query(&format!("DROP TABLE IF EXISTS {}", quote_ident(&tmp))).execute(&mut *tx).await?;
      sqlx::query(&create_table_sql(&quote_ident(&tmp), schema_body)).execute(&mut *tx).await?;

      let canonical_columns = Self::column_defs(&mut *tx, &tmp).await?;
      let canonical_names: Vec<&str> = canonical_columns.iter().map(|c| c.name.as_str()).collect();

      // Re-add old columns the canonical schema doesn't know about, so their data survives
      for col in old_columns.iter().filter(|c| !canonical_names.contains(&c.name.as_str())) {
        let mut alter = format!("ALTER TABLE {} ADD COLUMN {} {}", quote_ident(&tmp), quote_ident(&col.name), if col.sql_type.is_empty() { "TEXT" } else { &col.sql_type });
        if let Some(dflt) = &col.dflt_value {
          if !dflt.contains('(') {
            alter.push_str(&format!(" DEFAULT {dflt}"));
          }
        }
        sqlx::query(&alter).execute(&mut *tx).await?;
      }

      let final_columns = Self::column_defs(&mut *tx, &tmp).await?;
      let final_names: Vec<&str> = final_columns.iter().map(|c| c.name.as_str()).collect();
      let copy_columns: Vec<&str> = old_columns.iter().map(|c| c.name.as_str()).filter(|name| final_names.contains(name)).collect();

      if !copy_columns.is_empty() {
        let cols = copy_columns.iter().map(|c| quote_ident(c)).collect::<Vec<_>>().join(", ");
        sqlx::query(&format!("INSERT INTO {} ({cols}) SELECT {cols} FROM {}", quote_ident(&tmp), quote_ident(table))).execute(&mut *tx).await?;
      }

      sqlx::query(&format!("DROP TABLE {}", quote_ident(table))).execute(&mut *tx).await?;
      sqlx::query(&format!("ALTER TABLE {} RENAME TO {}", quote_ident(&tmp), quote_ident(table))).execute(&mut *tx).await?;

      tx.commit().await?;
      Ok::<(), anyhow::Error>(())
    }
    .await;

    let _ = sqlx::query("PRAGMA foreign_keys = ON").execute(&mut *conn).await;

    result?;
    info!("Rebuilt {table} table successfully");
    Ok(())
  }

  /// Column definitions of a table as reported by PRAGMA table_info
  async fn column_defs<'e>(executor: impl sqlx::Executor<'e, Database = sqlx::Sqlite>, table: &str) -> Result<Vec<ColumnDef>> {
    let rows = sqlx::query(&format!("PRAGMA table_info({})", quote_ident(table))).fetch_all(executor).await?;
    Ok(
      rows
        .into_iter()
        .map(|row| ColumnDef {
          name: row.try_get("name").unwrap_or_default(),
          sql_type: row.try_get("type").unwrap_or_default(),
          dflt_value: row.try_get("dflt_value").ok(),
        })
        .collect(),
    )
  }

  /// Foreign keys of a table as (referenced table, from column, to column, on delete action)
  async fn fk_signature(&self, table: &str) -> Result<Vec<FkRef>> {
    let rows = sqlx::query(&format!("PRAGMA foreign_key_list({})", quote_ident(table))).fetch_all(&self.pool).await?;
    Ok(
      rows
        .into_iter()
        .filter_map(|row| {
          Some(FkRef {
            table: row.try_get("table").ok()?,
            from: row.try_get("from").ok()?,
            to: row.try_get("to").ok()?,
            on_delete: row.try_get::<String, _>("on_delete").unwrap_or_else(|_| "NO ACTION".to_string()),
          })
        })
        .collect(),
    )
  }

  /// The CREATE TABLE statement sqlite_master holds for a table
  async fn table_sql(&self, table: &str) -> Result<Option<String>> {
    Ok(sqlx::query_scalar("SELECT sql FROM sqlite_master WHERE type='table' AND name=?").bind(table).fetch_optional(&self.pool).await?)
  }

  /// Verify that a table has all required columns
  async fn verify_columns(&self, table_name: &str, required_columns: &[&str]) -> Result<()> {
    let existing_cols: Vec<String> =
      sqlx::query(&format!("PRAGMA table_info({table_name})")).fetch_all(&self.pool).await?.into_iter().filter_map(|row| row.try_get::<String, _>("name").ok()).collect();

    for required_col in required_columns {
      if !existing_cols.contains(&required_col.to_string()) {
        return Err(anyhow::anyhow!("{} in {}", required_col, table_name));
      }
    }
    Ok(())
  }

  /// Check if table exists
  async fn check_table(&self, table_name: &str) -> Result<bool> {
    let result = sqlx::query("SELECT name FROM sqlite_master WHERE type='table' AND name=?").bind(table_name).fetch_optional(&self.pool).await?;

    Ok(result.is_some())
  }

  /// Check if column exists in table
  async fn check_column(&self, table_name: &str, column_name: &str) -> Result<bool> {
    let existing_cols: Vec<String> =
      sqlx::query(&format!("PRAGMA table_info({table_name})")).fetch_all(&self.pool).await?.into_iter().filter_map(|row| row.try_get::<String, _>("name").ok()).collect();

    Ok(existing_cols.contains(&column_name.to_string()))
  }

  /// Create user_server_prefs table for per-server, per-user preferences
  async fn create_user_server_prefs_table(&self) -> Result<()> {
    if !self.check_table("user_server_prefs").await? {
      sqlx::query(&create_table_sql("user_server_prefs", USER_SERVER_PREFS_SCHEMA)).execute(&self.pool).await?;
      info!("Created user_server_prefs table");
    } else {
      // Add ping_notification_enabled column if missing
      add_column!(self, "user_server_prefs", "ping_notification_enabled", "INTEGER", "NULL");
    }
    Ok(())
  }

  /// Check if a unique constraint exists on a column
  async fn check_unique(&self, table: &str, column: &str) -> Result<bool> {
    // INTEGER PRIMARY KEY is the rowid alias in SQLite and won't appear in index_list,
    // so check table_info for the pk flag first.
    let table_info = sqlx::query(&format!("PRAGMA table_info({table})")).fetch_all(&self.pool).await?;

    let is_pk = table_info.iter().any(|row| {
      let name: String = row.try_get("name").unwrap_or_default();
      let pk: i64 = row.try_get("pk").unwrap_or(0);
      name == column && pk > 0
    });

    if is_pk {
      return Ok(true);
    }

    let index_info = sqlx::query(&format!("PRAGMA index_list({table})")).fetch_all(&self.pool).await?;

    for idx in index_info {
      let unique: i64 = idx.try_get("unique").unwrap_or(0);
      let name: String = idx.try_get("name").unwrap_or_default();
      if unique == 1 {
        let cols = sqlx::query(&format!("PRAGMA index_info({name})")).fetch_all(&self.pool).await?;
        if cols.iter().any(|c| c.try_get::<String, _>("name").unwrap_or_default() == column) {
          return Ok(true);
        }
      }
    }
    Ok(false)
  }
}

struct ColumnDef {
  name: String,
  sql_type: String,
  dflt_value: Option<String>,
}

struct FkRef {
  table: String,
  from: String,
  to: String,
  on_delete: String,
}
