# qBot — Project Overview & Map

Discord PUG (pick-up game) bot for passtime.tf, written in Rust. Manages queues, balanced
team generation, team voice channels, match lifecycle, and per-guild configuration.
Includes an egui desktop management panel (default) and a headless mode.

- Crate: `qbot` (bin + lib), edition 2021, 2-space indentation.
- Stack: serenity 0.12 (Discord), tokio, sqlx + SQLite (`qbot.db`), eframe/egui 0.34 (GUI),
  tracing + tracing-appender (daily logs to `logs/qbot.YYYY-MM-DD`).
- Run: `cargo run` (GUI) or `cargo run -- -nogui` (headless). Env: `.env` (`DISCORD_TOKEN`,
  `DATABASE_URL`, `RUST_LOG`).
- Headless control: `qbot ctl status|stop|restart [--reason <text>] [--eta 5m]` talks to `./qbot.sock`
  (`src/control.rs`). Restart exits 75 (`deploy/qbot.service` relaunches); stop/exit 0 stays down.
  Ctrl+C is ignored; SIGTERM stops. Restart keeps team VCs, stop removes empty ones.
- Build: `cargo build` / `cargo check`. Tests in `tests/` (`cargo test`).

## Cache helpers (use these, not raw cache lookups)

`src/util.rs`: `cached_channel(cache, guild_id, channel_id)`, `cached_channel_any(cache, channel_id)`, `cached_channel_permissions(cache, guild_id, channel_id, user_id)`. Serenity 0.12 deprecated `Cache::channel`/`permissions_for_user`; direct `.unwrap()` on cache lookups panics when entities are missing.

## Verification (mandatory before marking a task done)

- `cargo test` must pass for any behavior change. `cargo check` alone is never
  sufficient — SQL strings, permissions logic and queue invariants are runtime behavior
  and compile clean even when broken.
- Any change to `src/db/` must pass `cargo test --test migrations`, which covers fresh
  database creation and legacy-schema rebuilds. Never trust CREATE TABLE branches alone;
  existing databases exercise different code paths than new ones.
- When fixing a bug, write the failing test first, then fix it.
- A fix is not done when table-creation SQL changes: existing databases must migrate too,
  or the fix only exists for fresh installs.

## Architecture

Two-thread model (`src/main.rs`):

- Main thread: egui app (`gui::app`) reading `GuiSharedState` (manager snapshot, log buffer,
  command channel).
- Bot thread: single tokio runtime running `Application` (serenity `EventHandler`).
  **Do not create a second runtime for DB setup** — pooled sqlx tasks panic across runtimes.

State hierarchy (all in-memory inside `Arc<Mutex<Manager>>`, persisted via repos):

```
Manager { qguilds: Vec<QGuild>, locks/trackers }
  └─ QGuild { id, roles: Roles {runner, admin}, categories: Vec<Category> }
       └─ Category { channels: Channels, formats: Vec<Format>, dashboard_msg, team_balance_method, dm_alerts }
            └─ Format { quota, sessions: Vec<Session>, captain_draft }
                 └─ Session { status, pool: Vec<SessionPlayer>, team_channels }
                      └─ SessionPlayer { player: Player, team, in_vc, in_queue }
```

- `SessionStatus`: `Idle → Hot → Push → Live → Pull` (queue fills → waiting runner →
  moving to team VCs → game live → moving back).
- `Channels`: category, queue_chat, queue_vc, ping_channel, dashboard, `teams: Vec<TeamChannel>`
  (each TeamChannel = red_vc + blu_vc).
- `Roles`: Runner and Admin gate privileged actions; IDs live in `config` DB table via
  `Role::ids()/save_id()`.

## Module map (`src/`)

| Path | Purpose |
| --- | --- |
| `main.rs` | Entry: GUI/headless split, shared-state wiring, single-runtime bot thread |
| `application.rs` | `Application` + serenity `EventHandler`: slash-command registration/dispatch, component & modal custom_id routing, VC join/leave tracking |
| `lib.rs` | Module decls + flat re-exports (`pub use models::*`, etc.) |
| `models/` | Domain types: `manager` (Manager), `server` (QGuild/Category/Format/Channels/Roles/TeamVcSettings/BCH balancing), `session` (Session/SessionPlayer/Team), `dashboard` (embed+buttons, `DashboardUpdateQueue` batching), `types` (Player, `CommandContext`, `ComponentContext`), `embeds`, `buttons`, `dynamic_elo`, `dm_tracker`, `alert_limiter`, `queue_expiration_scheduler`, `fatkid_immunity`, `setup_state`, `constants`, `colors` |
| `handlers/` | Interaction logic: `commands` (slash cmds), `player`, `admin`, `runner_menu(+end)`, `captain_mode`, `elo_confirmation`, `response_helpers`, `settings/` (menus: `menu`, `menu_system`, `unified_menu`, `categories`, `server`, `server_config_unified`, `ranks`, `alerts`, `player_admin`, `user_prefs_system`, `ui`, `core`, `utils`) |
| `db/` | `Database` facade over `repo/*` repositories; `migrations.rs` (idempotent CREATE/ALTER), `validator.rs`, `helpers.rs` (row-mapping macros) |
| `gui/` | egui panel: `app`, `state` (`GuiSharedState`), `commands` (`GuiCommand` enum over mpsc), `command_handler`, `log_layer`, `panels/{queue,users,admin,settings,broadcast,log}` |
| `services/` | `system_message` (cross-guild announcements) |
| `config_schema.rs` | Declarative config macros generating columns, getters, toggles, descriptions |
| `log.rs` | `cinfo!/cwarn!/cerror!/cdebug!` category-prefixed logging, `log_prefix_*`, usage logging |
| `state_transfer.rs` | `BotState` snapshot to `bot_state` table for graceful restart (1h TTL, version-checked) |
| `shutdown.rs` | `ShutdownHandler`: VC cleanup, dashboards → offline |
| `util.rs` | `Config` (env), `init_logging`, `FileManager`, `Style` timestamps |

## Key flows

- **Slash commands** (registered in `application.rs` via `cmd!` + `CmdOp` trait):
  `/buffer`, `/fatkid`, `/remove`, `/elo`, `/prefs`, `/config`, `/edit`, `/migrate`.
  Dispatched in `interaction_create` → `handlers/commands.rs` + `handlers/admin.rs`.
- **Components/modals**: routed by `custom_id` prefix in `application.rs` —
  `settings_*`, `server_cfg_*`, `guild_config_*`, `category_settings_*`, `category_link_msg_*`,
  `category_fmt_*`, `player_settings_*`, `runner_action_*`, `runner_player_*`, `captain_*`,
  `elo_gate_*`, `confirm_elo_change_*`, `link_ch_*`, dashboard `ButtonType` ids.
- **Dashboard** (`models/dashboard.rs`): one embed per category channel showing queues,
  sessions, buttons. Mutations must call `category.queue_dash_update(ctx, guild_id)` —
  requests batch into `DashboardUpdateQueue` (`DashboardQueueKey` in TypeMap), flushed every 5s by `coalesce_batches`. See
  `notes.md` "Dashboard Update Pattern" — every queue mutation must trigger an update.
- **Queue sizing**: a session never holds more than `Format.quota`; extras form the next
  game's queue. Every queue mutation must call `category.rebalance_fmt(fmt_id, ...)` (or
  `rebalance()` for all formats), which packs waiting players via
  `Format::pack_idle_sessions()` and promotes each full queue with `hot_fmt`. Joins route
  through `get_queue_fmt` (first Idle/Hot session under quota, opens a new one when all are
  full). Invariants covered by `tests/pack_idle_sessions.rs`.
- **Voice tracking**: `voice_state_update` auto-queues players joining queue VC, tracks
  `in_vc`, moves players to red/blu VCs on match start (`Push`), back on end (`Pull`),
  with `vc_leave_grace_until` grace handling.
- **Team balance**: `TeamBalanceMethod` — `Bch` (default; mean+median+stddev split, spec in
  `bch.md`) or `Average`; `CaptainDraft` mode in `handlers/captain_mode.rs`.
- **Persistence**: `Database` (`src/db/mod.rs`) wraps `SqlitePool` + repos:
  `guilds, players(user), categories, config, elo, ranks, teams, matches, fatkids,
  user_server_prefs, state, game_ready_notifs, captain_drafts`. FK pragma ON; migrations
  run idempotently in `DatabaseMigrations::create_tables`.
- **Persistence/Restart**: `StateRepository::run_autosave` (started once, after restore, in
  `Handler::ready`) writes `BotState` to `bot_state` every 5s when the JSON changed (300s
  heartbeat). Also saved on graceful shutdown/restart via `GuiCommand`. Restored on boot if
  <1h old and version matches; not cleared after restore.

## Reusable macros & helpers (use these before writing new boilerplate)

| Macro / helper | Where | Use |
| --- | --- | --- |
| `cmd!(name, desc)` + `CmdOp::{op_int,op_string,op_user,op_role}` | `application.rs` | Slash command registration |
| `dispatch_handler!(fut, label, custom_id)` | `application.rs` | Await handler + log error |
| `parse_id_part!(parts, idx, ty)` | `application.rs` | Decode `_`-delimited custom_ids |
| `require_admin!` / `require_runner!` / `require_runner_or_admin!` | `handlers/player.rs` | Permission gates |
| `respond_error!` / `respond_success!` | `handlers/response_helpers.rs` | Ephemeral responses (+ `InteractionHelpers` trait) |
| `cinfo!/cwarn!/cerror!/cdebug!` | `log.rs` | Category-prefixed logging; `log_prefix_{guild,category,format}`; `guild_name(ctx, db, id).await` (DB nick, else Discord name) |
| `get_user_tag` / `cached_user_tag` | `log.rs` | User names in logs, never raw user IDs (async: cache→DB→HTTP; sync: cache only) |
| `row![btns]` | `models/buttons.rs` | Action-row builder; `buttons::toggle` for on/off buttons |
| `define_server_config!/define_category_config!/define_user_preferences!` | `config_schema.rs` | Add config option → generates migration, accessors, UI |
| `define_menu_system!` | `handlers/settings/unified_menu.rs` | Declarative settings pages |
| `get_player_settings!`, `get_modal_input!`, `refresh_category_settings!`, `send_nav!`, `send_nav_modal!` | `handlers/settings/utils.rs` | Settings menu plumbing + `create_*_input*` modal field builders |
| `impl_row_mapping!`, `extract_opt_fields!`, `build_batch_insert!`, `add_columns!` | `db/helpers.rs` | sqlx repo boilerplate |
| `add_column!`, `add_column_not_null!` | `db/migrations.rs` | Idempotent schema changes |
| `Category::rebalance_fmt/rebalance`, `Format::pack_idle_sessions` | `models/server.rs` | Keep queues within quota + start full ones after any queue mutation |
| `Format::move_in_queue` / `Category::move_in_queue_fmt` | `models/server.rs` | Buffer/fatkid a waiting player across ready game + queue; refreshes teams, ping and dashboard |
| `Format::prioritize_region_players` / `Category::apply_region_priority_fmt` | `models/server.rs` | Stable regional/off-region reordering of waiting queues; `rebalance_fmt` applies it automatically when enabled |
| `Category::set_player_rejoin_expiration` / `refresh_player_expiration` / `cancel_player_rejoin_expiration` | `models/server.rs` | Queue timeout timers, keyed per (category, format, user). Resetting `joined_at` alone only moves the dashboard timer; use `refresh_player_expiration` to also reschedule |
| `Category::clear_waiting` | `models/server.rs` | Clear every waiting player (incl. ready games), cancel expirations, rebalance; active games untouched |
| `missing_from_hot` / `ready_ping_content` / `ready_ping_embed` | `models/server.rs` | Ready ping: players of Hot sessions (up to quota) not in queue VC, and the ping body/embed; used by `notify_fmt` and `on_player_joined_vc` (edits the ping on each join) |

Common aliases used throughout: `CI/GI/MI/RI/UI` (Channel/Guild/Message/Role/User Id),
`CC` (CreateCommand in application.rs; `CommandContext` in handlers — check imports),
`CE` (CreateEmbed), `CIR/CIRM` (interaction responses), `CAR` (CreateActionRow),
`DB` (Database), `Ctx` (Context).

## Conventions & gotchas

- **Search before adding** — `.devin/rules/feature-search.md`: duplicates exist (e.g.
  overlapping settings menu modules); verify which is live before editing.
- Logs print user names, never raw user IDs: use `user.tag()`, `player.tag`, `get_user_tag` (async) or `cached_user_tag` (sync). Keep IDs only where the log is about a failed fetch.
- Queue mutations → `queue_dash_update` immediately (non-blocking, batched).
- Dashboard button dispatch serializes per dashboard channel via
  `Manager::category_locks` (prevents stale-clone write-back resurrecting sessions).
- Serde-skipped fields are runtime-only and reset on restart (`last_action`,
  `pending_users`, `captain_draft`, Manager trackers).
- Git pre-push hook (`hooks/install.sh`) requires: CHANGELOG.md updated + `Cargo.toml`
  version bump per push (semver). See `.devin/workflows/changelog.md` and
  `scripts/validate-changelog.sh`.
- `.env`, `qbot.db`, `logs/`, `.devin/`, `Cargo.lock` are gitignored.
- `notes.md` = maintainer TODO + dashboard rules; `bch.md` = balancing spec;
  `CHANGELOG.md` uses user-facing language (template: `CHANGELOG_TEMPLATE.md`).

## GUI (egui panel)

`GuiSharedState` bridges bot ↔ UI: latest `Manager` snapshot, per-guild caches
(config, user search, system-message channels), log ring buffer (1000 lines),
`GuiCommand` mpsc → `gui/command_handler.rs`. Panels: queue (live sessions, player
ops), users, admin (force end/clear/reorder/session recovery/test tools), settings,
broadcast, log. `GuiCommand` also exposes recovery ops (`ResetCategoryState`,
`ClearAllTeamVCs`, `RecoverFromDatabase`) and load testing (`AddDummyPlayers`,
`SimulateGameFlow`).
