use serenity::all::{Context, GuildId as GI, UserId as UI};
use std::collections::HashMap;
use std::sync::Arc;
use std::time::Duration;
use tokio::sync::Mutex;
use tokio::task::JoinHandle;
use tracing::info;

use crate::models::Manager;
use crate::{Database, Player};

/// Key for identifying a player's timeout task
#[derive(Debug, Clone, Hash, Eq, PartialEq)]
pub struct QueueExpirationKey {
  pub guild_id: GI,
  pub category_id: u8,
  pub format_id: u8,
  pub user_id: UI,
}

impl QueueExpirationKey {
  pub fn new(guild_id: GI, category_id: u8, format_id: u8, user_id: UI) -> Self {
    Self { guild_id, category_id, format_id, user_id }
  }
}

/// Manages per-player timeout tasks for accurate queue expiry
pub struct QueueExpirationScheduler {
  tasks: HashMap<QueueExpirationKey, JoinHandle<()>>,
  manager: Arc<Mutex<Manager>>,
  db: Arc<Database>,
  ctx: Context,
}

impl QueueExpirationScheduler {
  pub fn new(manager: Arc<Mutex<Manager>>, db: Arc<Database>, ctx: Context) -> Self {
    Self { tasks: HashMap::new(), manager, db, ctx }
  }

  /// Schedule a timeout for a player. Cancels any existing timeout for this player.
  pub fn schedule_queue_expiration(&mut self, guild_id: GI, category_id: u8, format_id: u8, player: Player, queue_expiration_minutes: u8) {
    let key = QueueExpirationKey::new(guild_id, category_id, format_id, player.user_id);

    // Cancel existing timeout if any
    if let Some(handle) = self.tasks.remove(&key) {
      handle.abort();
    }

    // Don't schedule if timeout is 0 or below minimum
    if queue_expiration_minutes < crate::models::constants::MIN_QUEUE_EXPIRATION {
      return;
    }

    let duration = Duration::from_secs(queue_expiration_minutes as u64 * 60);
    let manager = self.manager.clone();
    let rebalance_manager = self.manager.clone();
    let db = self.db.clone();
    let ctx = self.ctx.clone();

    // Capture player data for the async block
    let player_user_id = player.user_id;
    let player_tag = player.tag.clone();

    let handle = tokio::spawn(async move {
      tokio::time::sleep(duration).await;

      // Player may already be gone (left queue, game started) if the task was not cancelled in time
      let mut mgr = manager.lock().await;
      let Ok(server) = mgr.get_qguild(guild_id) else { return };
      let Some(category) = server.categories.iter_mut().find(|c| c.id == category_id) else { return };
      let category_name = category.name();
      let Some(format) = category.format_mut(format_id) else { return };
      let format_name = format.name().to_string();
      let Some(session) = format.sessions.iter_mut().find(|s| s.is_idle() && s.pool.iter().any(|p| p.player.user_id == player_user_id)) else { return };
      session.remove_player(player_user_id);

      let guild_name = crate::models::constants::guild_name(&ctx, &db, guild_id).await;
      info!("{} Timeout {} after {}m", crate::log::log_prefix_format(&guild_name, &category_name, &format_name), player_tag, queue_expiration_minutes);

      // Pull players waiting for the next game forward into the queue we just shrank
      if let Err(e) = category.rebalance_fmt(format_id, &ctx, Some(guild_id), Some(&db), Some(rebalance_manager), false).await {
        tracing::warn!("Failed to rebalance queues after timeout: {e}");
      }
      category.queue_dash_update(&ctx, guild_id).await;
    });

    self.tasks.insert(key, handle);
  }

  /// Cancel a player's timeout (e.g., when they leave the queue or game starts)
  pub fn cancel_queue_expiration(&mut self, guild_id: GI, category_id: u8, format_id: u8, user_id: UI) {
    let key = QueueExpirationKey { guild_id, category_id, format_id, user_id };
    if let Some(handle) = self.tasks.remove(&key) {
      handle.abort();
    }
  }

  /// Cancel all timeouts for a guild (e.g., when a game starts)
  pub fn cancel_all_for_guild(&mut self, guild_id: GI) {
    let keys_to_remove: Vec<_> = self.tasks.keys().filter(|k| k.guild_id == guild_id).cloned().collect();

    for key in keys_to_remove {
      if let Some(handle) = self.tasks.remove(&key) {
        handle.abort();
      }
    }
  }

  /// Reschedule a timeout with a new duration (e.g., when player changes their timeout setting)
  pub fn reschedule_queue_expiration(&mut self, guild_id: GI, category_id: u8, format_id: u8, player: Player, new_expiration_duration_minutes: u8) {
    self.schedule_queue_expiration(guild_id, category_id, format_id, player, new_expiration_duration_minutes);
  }
}

/// TypeMapKey for TimeoutScheduler
pub struct QueueExpirationSchedulerKey;
impl serenity::prelude::TypeMapKey for QueueExpirationSchedulerKey {
  type Value = Arc<Mutex<QueueExpirationScheduler>>;
}
