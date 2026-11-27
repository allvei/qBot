//! Utility functions for common operations throughout the codebase

use chrono::Utc;
use std::io::Write;
use tracing::Metadata;
use tracing_appender::rolling::{daily, RollingFileAppender};
use tracing_subscriber::fmt::MakeWriter;

/// Writer wrapper that strips ANSI escape sequences before writing
struct StripAnsiWriter<W: Write>(W);

impl<W: Write> Write for StripAnsiWriter<W> {
  fn write(&mut self, buf: &[u8]) -> std::io::Result<usize> {
    let len = buf.len();
    let mut out = Vec::with_capacity(len);
    let mut i = 0;
    while i < len {
      if buf[i] == 0x1B && i + 1 < len && buf[i + 1] == b'[' {
        // Skip ESC[ and everything until the command letter
        i += 2;
        while i < len && !buf[i].is_ascii_alphabetic() {
          i += 1;
        }
        if i < len {
          i += 1;
        } // skip the command letter
      } else {
        out.push(buf[i]);
        i += 1;
      }
    }
    self.0.write_all(&out)?;
    Ok(len)
  }

  fn flush(&mut self) -> std::io::Result<()> {
    self.0.flush()
  }
}

/// MakeWriter wrapper that produces StripAnsiWriter instances
struct StripAnsiMakeWriter<M>(M);

impl<'a, M> MakeWriter<'a> for StripAnsiMakeWriter<M>
where
  M: MakeWriter<'a>,
{
  type Writer = StripAnsiWriter<M::Writer>;

  fn make_writer(&'a self) -> Self::Writer {
    StripAnsiWriter(self.0.make_writer())
  }

  fn make_writer_for(&'a self, meta: &Metadata<'_>) -> Self::Writer {
    StripAnsiWriter(self.0.make_writer_for(meta))
  }
}

/// Routes log events to a default file plus per-category files based on the `target`.
struct LogRouter {
  default: RollingFileAppender,
  categories: Vec<(&'static str, RollingFileAppender)>,
}

impl LogRouter {
  fn new() -> Self {
    let _ = std::fs::create_dir_all("logs/sessions");
    let _ = std::fs::create_dir_all("logs/db");
    let _ = std::fs::create_dir_all("logs/user_preferences");
    let _ = std::fs::create_dir_all("logs/server_config");

    Self {
      default: daily("logs", "qbot"),
      categories: vec![
        ("qbot::handlers::settings::user_prefs_system", daily("logs/user_preferences", "qbot")),
        ("qbot::handlers::settings", daily("logs/server_config", "qbot")),
        ("qbot::config_schema", daily("logs/server_config", "qbot")),
        ("qbot::db", daily("logs/db", "qbot")),
        ("qbot::models::session", daily("logs/sessions", "qbot")),
        ("qbot::models::server", daily("logs/sessions", "qbot")),
      ],
    }
  }
}

struct MultiWriter<'a> {
  writers: Vec<Box<dyn Write + 'a>>,
}

impl<'a> Write for MultiWriter<'a> {
  fn write(&mut self, buf: &[u8]) -> std::io::Result<usize> {
    for w in &mut self.writers {
      w.write_all(buf)?;
    }
    Ok(buf.len())
  }

  fn flush(&mut self) -> std::io::Result<()> {
    for w in &mut self.writers {
      w.flush()?;
    }
    Ok(())
  }
}

impl<'a> MakeWriter<'a> for LogRouter {
  type Writer = MultiWriter<'a>;

  fn make_writer(&'a self) -> Self::Writer {
    MultiWriter { writers: vec![Box::new(self.default.make_writer())] }
  }

  fn make_writer_for(&'a self, meta: &Metadata<'_>) -> Self::Writer {
    let target = meta.target();
    let mut writers: Vec<Box<dyn Write + 'a>> = vec![Box::new(self.default.make_writer())];
    for (prefix, appender) in &self.categories {
      if target.starts_with(prefix) {
        writers.push(Box::new(appender.make_writer()));
        break;
      }
    }
    MultiWriter { writers }
  }
}

/// Application configuration loaded from environment variables
pub struct Config {
  pub token: String,
  pub database_url: String,
}

impl Config {
  /// Load configuration from environment variables
  pub fn load() -> anyhow::Result<Self> {
    dotenvy::dotenv().ok();

    let token = std::env::var("DISCORD_TOKEN").map_err(|_| anyhow::anyhow!("DISCORD_TOKEN environment variable is required"))?;

    let db_file = std::env::var("DATABASE_URL").unwrap_or_else(|_| "./pf_pug_bot.db".to_string());
    let database_url = format!("sqlite:{db_file}");

    Ok(Self { token, database_url })
  }
}

/// Initialize tracing with both console and file output
pub fn init_logging(log_buffer: Option<std::sync::Arc<tokio::sync::Mutex<std::collections::VecDeque<String>>>>) {
  use std::fs;
  use tracing_subscriber::filter::EnvFilter;
  use tracing_subscriber::layer::SubscriberExt;
  use tracing_subscriber::util::SubscriberInitExt;
  use tracing_subscriber::Layer;

  // Create logs directory if it doesn't exist
  if let Err(e) = fs::create_dir_all("logs") {
    eprintln!("Failed to create logs directory: {}", e);
  }

  let timer = tracing_subscriber::fmt::time::UtcTime::new(time::format_description::parse("[hour]:[minute]:[second].[subsecond digits:4]").unwrap());

  // Console layer - filter out library spam
  let console_filter = EnvFilter::new("qbot=info")
    .add_directive("serenity=warn".parse().unwrap())
    .add_directive("tokio_tungstenite=warn".parse().unwrap())
    .add_directive("tokio=warn".parse().unwrap())
    .add_directive("hyper=warn".parse().unwrap())
    .add_directive("h2=warn".parse().unwrap())
    .add_directive("tower=warn".parse().unwrap())
    .add_directive("tracing=warn".parse().unwrap());

  let console_layer = tracing_subscriber::fmt::layer()
    .with_ansi(true)
    .with_target(true)
    .with_timer(timer.clone())
    .with_thread_ids(false)
    .with_thread_names(false)
    .with_file(true)
    .with_line_number(true)
    .with_level(false)
    .with_filter(console_filter);

  // File layer with application logs only - filter out spam
  let file_filter = EnvFilter::new("qbot=debug")
    .add_directive("serenity=warn".parse().unwrap())
    .add_directive("tokio_tungstenite=warn".parse().unwrap())
    .add_directive("tokio=warn".parse().unwrap())
    .add_directive("hyper=warn".parse().unwrap())
    .add_directive("h2=warn".parse().unwrap())
    .add_directive("tower=warn".parse().unwrap())
    .add_directive("tracing=warn".parse().unwrap());

  let file_layer = tracing_subscriber::fmt::layer()
    .with_ansi(false) // No colors in file
    .with_target(true) // Include target in file
    .with_timer(timer)
    .with_thread_ids(false)
    .with_thread_names(false)
    .with_file(true)
    .with_line_number(true)
    .with_level(true) // Include log level in file
    .with_writer(StripAnsiMakeWriter(LogRouter::new()))
    .with_filter(file_filter);

  // Initialize subscriber with both layers
  let registry = tracing_subscriber::registry().with(console_layer).with(file_layer);

  // Add GUI log layer if buffer is provided
  if let Some(buffer) = log_buffer {
    use crate::gui::log_layer::GuiLogLayer;
    let gui_layer = GuiLogLayer::new(buffer, 1000);
    registry.with(gui_layer).init();
  } else {
    registry.init();
  }
}

/// Discord timestamp styles
#[derive(Debug, Clone, Copy)]
pub enum Style {
  /// Short time (e.g., "15:32")
  Short,
  /// Long time (e.g., "15:32:45")
  Long,
  /// Short date (e.g., "21/02/2026")
  ShortDate,
  /// Long date (e.g., "21 February 2026")
  LongDate,
  /// Short date/time (e.g., "21/02/2026 15:32")
  ShortDateTime,
  /// Long date/time (e.g., "21 February 2026 15:32")
  LongDateTime,
  /// Relative time (e.g., "2 hours ago")
  Relative,
}

impl Style {
  /// Get the Discord timestamp format character
  pub fn as_char(self) -> &'static str {
    match self {
      Style::Short => "t",
      Style::Long => "T",
      Style::ShortDate => "d",
      Style::LongDate => "D",
      Style::ShortDateTime => "f",
      Style::LongDateTime => "F",
      Style::Relative => "R",
    }
  }
}

/// Create a Discord timestamp for the current time
pub fn timestamp_now(style: Style) -> String {
  format!("<t:{}:{}>", Utc::now().timestamp(), style.as_char())
}

/// Create a Discord timestamp for a specific Unix timestamp
pub fn timestamp_from_unix(timestamp: i64, style: Style) -> String {
  format!("<t:{}:{}>", timestamp, style.as_char())
}

/// Create a Discord timestamp for a specific chrono::DateTime
pub fn timestamp_from_datetime(datetime: &chrono::DateTime<chrono::Utc>, style: Style) -> String {
  format!("<t:{}:{}>", datetime.timestamp(), style.as_char())
}

/// Create a Discord timestamp for a SystemTime
pub fn timestamp_from_system_time(system_time: &std::time::SystemTime, style: Style) -> Option<String> {
  system_time.duration_since(std::time::SystemTime::UNIX_EPOCH).ok().map(|duration| format!("<t:{}:{}>", duration.as_secs(), style.as_char()))
}

/// Create a Discord timestamp for a future time (current time + duration)
pub fn future_timestamp(duration_secs: u64, style: Style) -> String {
  let future_timestamp = Utc::now().timestamp() + duration_secs as i64;
  format!("<t:{}:{}>", future_timestamp, style.as_char())
}


/// Look up a guild channel in the cache without hitting the HTTP API
pub fn cached_channel(cache: &serenity::all::Cache, guild_id: serenity::all::GuildId, channel_id: serenity::all::ChannelId) -> Option<serenity::all::GuildChannel> {
  cache.guild(guild_id).and_then(|guild| guild.channels.get(&channel_id).cloned())
}

/// Look up a channel in the cache when the guild is unknown (scans cached guilds)
pub fn cached_channel_any(cache: &serenity::all::Cache, channel_id: serenity::all::ChannelId) -> Option<serenity::all::GuildChannel> {
  cache.guilds().into_iter().find_map(|gid| cache.guild(gid).and_then(|g| g.channels.get(&channel_id).cloned()))
}

/// Compute a member's permissions in a channel from the cache, considering
/// channel permission overwrites. None when the guild, channel or member is uncached.
pub fn cached_channel_permissions(cache: &serenity::all::Cache, guild_id: serenity::all::GuildId, channel_id: serenity::all::ChannelId, user_id: serenity::all::UserId) -> Option<serenity::all::Permissions> {
  cache.guild(guild_id).and_then(|guild| {
    let channel = guild.channels.get(&channel_id)?;
    let member = guild.members.get(&user_id)?;
    Some(guild.user_permissions_in(channel, member))
  })
}

#[cfg(test)]
mod tests {
  use super::*;

  #[test]
  fn test_timestamp_formats() {
    let now = Utc::now().timestamp();

    assert_eq!(crate::timestamp_now(Style::ShortDateTime), format!("<t:{}:f>", now));
    assert_eq!(crate::timestamp_now(Style::Relative), format!("<t:{}:R>", now));
    assert_eq!(timestamp_from_unix(1234567890, Style::LongDateTime), "<t:1234567890:F>");
  }

  #[test]
  fn test_timestamp_styles() {
    assert_eq!(Style::Short.as_char(), "t");
    assert_eq!(Style::Long.as_char(), "T");
    assert_eq!(Style::ShortDate.as_char(), "d");
    assert_eq!(Style::LongDate.as_char(), "D");
    assert_eq!(Style::ShortDateTime.as_char(), "f");
    assert_eq!(Style::LongDateTime.as_char(), "F");
    assert_eq!(Style::Relative.as_char(), "R");
  }
}
