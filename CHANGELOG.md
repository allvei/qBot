# v0.18.0

__03.12.26__

## Users & Admins

__Added__

- __Regional queue priority__ - Servers can now give regional players priority before a match starts. When enabled, a regional player joining behind an off-region player can move into the open ready-game slot, while the off-region player moves back in line.
- __Off-region ranks__ - Individual ranks can now be marked as off-region in rank settings, and the rank overview shows which ones they are.

## Developers

__Improved__

- __Ready-game teams__ - Team previews are refreshed for every waiting-to-start game when the queue changes, not only the first one.

# v0.17.3

__28.11.26__

## Admins

__Fixed__

- __Settings reset on startup__ - Server and category settings can no longer be silently reset to defaults when the bot starts. The database upgrade logic now preserves every stored value instead of only the few it knew about.
- __Fresh installs failed to start__ - The bot no longer crashes with a database error when setting up a brand new database.
- __Rank protection not applied to existing databases__ - The safeguard preventing rank deletion from breaking player ratings now applies to existing databases, not just new ones.

# v0.17.2

__27.11.26__

## Users & Admins

__Fixed__

- __Extending queue time__ - Pressing Join again when your queue time is about to run out now actually extends it. Before, the dashboard showed the new time but you were still removed at the old one.
- __Removed from the wrong queue__ - Leaving one format's queue no longer gets you removed from another queue later when the old timer runs out.
- __Ready ping__ - The ping now always lists exactly who is still missing from the queue channel, including after players are added to or removed from the ready game.

__Improved__

- __Dashboard updates__ - Busy queues refresh the dashboard at most every 5 seconds instead of on every change, so Discord no longer slows down dashboard edits.

# v0.17.1

__03.11.26__

## Admins

__Fixed__

- __High CPU usage__ - The bot no longer keeps a processor core busy while it waits for commands and dashboard updates.

# v0.17.0

__03.11.26__

## Admins

__Added__

- __Remote control__ - A running headless bot can now be controlled from the command line: `qbot ctl status`, `qbot ctl stop` and `qbot ctl restart`. Run `qbot ctl help` for all options.
- __Reason and ETA__ - `stop` and `restart` accept `--reason "<text>"` and `--eta <duration>` (e.g. `5m`), shown on the dashboards so players know why the bot is down and when it should be back.

__Changed__

- __Ctrl+C no longer stops the bot__ - Use `qbot ctl stop` instead. Service stops (SIGTERM) still shut down cleanly.
- __Restart keeps team VCs__ - A restart saves state and keeps team voice channels, which are restored on boot. A stop still removes empty team VCs.

## Developers

__Added__

- __Systemd unit__ - `deploy/qbot@.service` runs the bot headless as a service, one instance per service user (`qbot@<user>`). Restarts requested via `qbot ctl restart` exit with code 75 and are brought back up by systemd; stops stay down.

__Changed__

- __Headless command channel__ - Headless mode now routes stop/restart through the same command task as the GUI.
- __Client errors__ - A Discord client failure now exits with an error instead of a clean exit, so systemd restarts the service.

# v0.16.3

__03.11.26__

## Users & Admins

__Fixed__

- __Waiting for next game__ - After a game ends, players sent to the back of the queue are now listed under the new team preview instead of only appearing once the next game starts.
- __Duplicate pings__ - Players missing from the queue channel are no longer pinged again when someone leaves a ready game or when two games are ready at once.
- __Runner queue actions on a ready game__ - Buffer, fatkid and clear queue now work while a game is ready to start: buffering a waiting player moves them into the game, fatkidding a player in the game moves them to the back of the queue, and clearing the queue also clears the ready game.

## Developers

__Improved__

- __Readable logs__ - Logs now show user names instead of user IDs, falling back to the ID only when the name can't be found.
- __Queue and ping logs__ - Join and leave logs are shorter (e.g. `#2 name joined [2/8]`), voice joins and leaves are marked `via VJ` / `via VL`, ping logs read `Ping sent by`, and guild names use the nickname when one is set.

# v0.16.2

__11.10.26__

## Users & Admins

__Fixed__

- __Lost queues__ - Queues and live games are now saved every few seconds, so a crash or unexpected shutdown no longer wipes them out. Saved state is also kept after a restart, so a crash right after the bot comes back still recovers everything.

## Developers

__Improved__

- __State persistence__ - Queue state is autosaved every 5s (only when it changes, with a heartbeat every 5 minutes) instead of only on graceful shutdown. Restore runs once per process, before autosave starts, and no longer clears the saved row.

# v0.16.1

__06.10.26__

## Users & Admins

__Fixed__

- __Queue size__ - The queue no longer fills past the player limit. Extra players now form the queue for the next match instead of being stuck in an oversized one.
- __Stuck queues__ - Players waiting for the next match are now pulled into the current queue when someone leaves, times out or is removed, so a full lobby can no longer sit idle without starting.

## Developers

__Refactored__

- __Queue sessions__ - Waiting players are packed into quota-sized sessions by a single rebalance step that every queue mutation (join, leave, removal, timeout, match start/end) now runs, replacing the scattered overflow and quota checks.

# v0.16.0

__06.10.26__

## Users & Admins

__Added__

- __Concurrent matches__ - A new match can now be started from the dashboard while another is still being played. Each live match gets its own Cancel and End buttons, so the right match is always the one affected.

__Improved__

- __Canceling a match__ - Players and spectators are now moved back to the queue voice channel and the team channels are freed, just like when a match ends normally.
- __Announcements__ - System messages and community updates now reach every server with a configured channel, not only the ones the bot had recently seen.
- __Competitive mode setting__ - The category toggle now shows its real on/off state and includes a short explanation in the help text.

__Fixed__

- __Join timer__ - Fixed the time to join a new match being cut short when it followed a previous match.
- __Missing players__ - Players sitting in their team voice channel are no longer wrongly shown as missing during a live match.
- __Ending matches__ - Fixed fast or repeated clicks on End or the winner buttons ending a match twice or undoing other changes.
- __Player ratings__ - Editing a player's rank or rating no longer overwrites their live rating when dynamic ratings are enabled.
- __Rank removal__ - Ranks still assigned to players can no longer be deleted, preventing those players from losing their rank.
- __Duplicate channel check__ - Fixed the startup check for duplicate dashboard, chat, and queue channels not working.

## Developers

__Fixed__

- __Desktop app crash__ - Fixed the desktop app aborting shortly after startup due to background tasks being split across two runtimes.

__Refactored__

- __Handler boilerplate__ - New macros for handler dispatch, custom identifier parsing, and admin/runner access checks; shared helpers for private replies, interaction locks, and player rating/mention formatting.
- __Dashboard diagnostics__ - Per-category locks around dashboard updates, per-category log files, timeouts on more Discord calls, and session transition logging.
- __Broadcast targets__ - Announcement recipients are now read from stored server settings instead of the list of servers the bot had recently seen.

# v0.15.0

__26.07.26__

## Users & Admins

__Added__

- __Ping notifications__ - Users can opt in to ping notifications when the queue is ready, with adjustable cooldowns per server. Configurable from the new Preferences menu.
- __Persistent match-ready alerts__ - Match ready notifications now survive bot restarts and properly clear when a game starts or ends.
- __Runner match controls__ - Runners can now end a match without reporting a score, force-end a stuck match, or pick the winner directly (Red/Draw/Blu) with ratings updated automatically.
- __Per-category competitive mode__ - Admins can disable score tracking for casual categories, so ratings only update for categories with competitive mode enabled.
- __Community updates channel__ - New server setting for a dedicated channel where community announcements are sent.

__Improved__

- __Preferences and settings menus__ - Redesigned with clearer navigation and consistent back buttons; settings are now only shown when relevant (e.g. server-only settings are hidden while messaging the bot directly).
- __Toggle buttons__ - Now show green when on and gray when off, instead of red/green, for clearer status at a glance.
- __Team shuffling__ - Rebalancing teams now produces more varied results while keeping matches fair.
- __Match results__:
  - __Reporting__ - Result confirmations are now private and visible only to the reporting runner; the public result is still posted for everyone else.
  - __Footers__ - Now labeled "Logged by" for consistency.
  - __Buttons__ - Reordered to match TF2's in-game team layout (Blu, Draw, Red).
- __Rating adjustments__ - Removed automatic bulk rating corrections so individual rating changes stay accurate over time.
- __Dashboard reliability__ - Fixed several cases where clicking Start or End quickly could move players twice or leave the dashboard stuck showing "Moving players to team channels...".

__Fixed__

- __Queue status__ - "In VC" status now updates correctly for all players, not just certain match types.
- __Duplicate players__ - Fixed players occasionally being queued twice after a match with overflow players was canceled.
- __Stuck queues__ - Fixed leftover empty sessions preventing a full queue from starting a match.
- __Overflow queue display__ - Players moved to a new queue during overflow now immediately show as waiting on the dashboard.
- __Match ready alerts__ - Fixed notifications getting stuck showing outdated player lists.
- __Category removal__ - Deleting a category now shows which channels failed to delete instead of silently reporting success.
- __Ping settings__ - Fixed an error when clearing a configured ping target back to default.
- __Post-cancel teams__ - Fixed teams not reverting correctly after a match was canceled.

## Developers

__Added__

- __Configuration schema system__ - New single source of truth for server, category, and user settings, generating storage and settings menus automatically.
- __Interaction lock system__ - Prevents duplicate destructive actions (double match starts, double results) with automatic cleanup of stale locks.
- __Unified menu framework__ - Shared foundation for building settings and preferences menus with consistent navigation.

__Refactored__

- __Desktop app__ - Broadcast, settings, and log panels rebuilt on the new menu framework; unused panels removed; terminal interface retired in favor of the desktop app.
- __Broadcast panel__ - Admins using the desktop app can compose and send announcements to a specific server or all servers at once.
- __Preferences and server settings__ - Migrated to the unified menu framework for consistent behavior.
- __Project naming__ - Continued cleanup from the qBot rename (color spelling, crate references, log filters).
- __Code quality__ - General clippy fixes and logging cleanups.

# v0.14.0

__21.05.26__

## Users & Admins

__Added__

- __Auto-leave queue on disconnect__ - New user preference to automatically leave the queue when disconnecting from the voice channel. Found in `/prefs` menu.
- __GUI user management__ - Desktop app now includes a panel for viewing and managing server users with guild activity indicators.
- __Guild-scoped deletion__ - Admins can delete all bot data for a specific server through the desktop app.

__Improved__

- __Dashboard ELO display__ - ELO values now consistently respect the dynamic ELO setting across all dashboard views.
- __Runner menu flow__ - ELO confirmation handling and runner menu interactions work more smoothly.
- __GUI integration__ - Desktop app now runs as part of the main application for live updates and better sync with Discord.

__Fixed__

- __Score submission freezing__ - Fixed a deadlock that could cause the bot to freeze when submitting match scores.
- __Player lookup reliability__ - Players with missing rank data now default to Unranked instead of causing lookup issues.

## Developers

__Added__

- __User search__ - Added user search functionality for easier player lookup.
- __Guild deletion helper__ - Added helper for complete guild data removal.

__Refactored__

- __Settings naming__ - Renamed "server settings" and "user settings" for clearer separation.
- __Code formatting__ - Standardized formatting with 2-space indentation across the entire codebase.

# v0.13.0

__18.05.26__

## Users & Admins

__Added__

- __Dynamic ELO admin controls__ - Server admins can now view and edit player dynamic ELO ratings through the `/edit` command. Shows current dynamic ELO value alongside regular ELO with an edit button for manual adjustments.
- __Skill selection for new players__ - First-time queue joiners are prompted to select their skill tier (Beginner, Intermediate, Expert, Veteran) to set their initial dynamic ELO rating.
- __Hiatus boost system__ - Players returning after inactivity receive increased ELO mobility, making it easier to recover their rating after a break.
- __Dynamic ELO system__ - Player ratings now adjust after each match based on team performance and opponent strength. Live toggle in guild config enables or disables the feature.
- __Match result reporting__ - Runners can report match scores through the dashboard, with ELO adjustments automatically calculated based on the result.
- __Match result correction__ - Incorrect match results can be changed through the runner menu, with automatic ELO re-calculation to correct player ratings.
- __ELO privacy option__ - Server setting to hide ELO values from dashboards while still using them internally for team balancing.
- __GUI admin panel__ - Complete desktop interface for managing queues, sessions, and testing. Includes buttons for all queue operations, session state controls, and recovery tools.
- __GUI queue panel__ - Desktop interface showing all categories and formats with live updates. Right-click players for quick actions like Remove, Buffer, or Fatkid.
- __Copy to clipboard__ - Right-click on guilds or players in the GUI to copy their identifiers. Hover tooltips show additional information.
- __Live dashboard sync__ - GUI actions immediately update Discord dashboard embeds, keeping both interfaces in sync.

__Improved__

- __Queue rank handling__ - Rank assignment now works even when Discord access is missing or not configured, falling back to the lowest rank automatically.
- __Admin access__ - Admins can now use runner menu commands and buttons without needing explicit runner access.
- __Channel creation reliability__ - Voice channels can now be created even when the bot lacks permission overwrite capabilities, preventing setup failures.
- __Dashboard responsiveness__ - Discord dashboard updates instantly after any GUI action, removing previous delay.
- __Player move logging__ - Consolidated log messages for player movement between voice channels for clearer tracking.

__Fixed__

- __Match ending deadlock__ - Fixed bot freezing when attempting to end a game through the dashboard. Runners can now reliably end matches without the console becoming unresponsive.
- __Queue button handling__ - Fixed double-acknowledgment errors when joining queue through dashboard buttons.
- __Balance menu routing__ - Guild config balance selection menu now correctly routes to its handler.
- __Unmigrated player ELO__ - Players without existing ELO data now default to 1500 instead of causing errors.

## Developers

__Added__

- __Inactivity tracking__ - Players now have last-game timestamps stored, enabling the hiatus boost calculation for returning players.
- __Dynamic ELO admin editing__ - Admin interface for viewing and modifying player dynamic ELO values directly through Discord commands.
- __Skill selection system__ - New player onboarding flow with tier-based initial ELO assignment.
- __Double-end protection__ - Guard against duplicate match result submissions preventing race conditions when ending games.
- __Dynamic ELO calculation__ - Complete ELO adjustment system with configurable K-factor, decay rate, and minimum/maximum bounds.
- __Match result tracking__ - Data storage for match outcomes and ELO changes with rollback capability.
- __GUI command system__ - Full command handler for desktop interface with queue, session, testing, and recovery operations.
- __Live ELO toggle__ - Runtime toggle for dynamic ELO system without requiring restart.
- __Headless mode__ - Command-line flag (-nogui) to run bot without desktop GUI.

__Refactored__

- __Guild config storage__ - Moved guild_name and team_balance_method to appropriate data storage for better data organization.
- __Queue panel structure__ - GUI queue panel restructured to show categories in main content instead of sidebar.
- __Logging consolidation__ - Player movement logs unified across different code paths for consistency.
- __Dynamic ELO constants__ - Configuration values extracted to dedicated constants module.

# v0.12.0

__25.03.26__

## Users & Admins

__Added__

- __Runner menu enhancements__ - Comprehensive runner controls with dedicated menu for match management, player administration, and queue operations.
- __Ping button__ - Dashboard button to ping all players in queue voice channel for immediate attention.
- __VC join notifications__ - Real-time alerts when players join queue voice channel during active sessions.
- __Forced score reporting__ - Optional per-category setting to require score submission before ending matches. End button becomes 'End & log score' with backup 'End without score' option in runner menu.

__Improved__

- __Dashboard interactions__ - Duplicate button presses now prevented with 2-second cooldown per session. Start/End actions include format name in logs for clarity.
- __Member lookup performance__ - Three-tier fallback pattern: Cache (fastest) → Database → Discord API (slowest). Reduces API calls and improves reliability during Discord outages.
- __Match notifications__ - Queue-full pings now only sent to players not already in queue voice channel, eliminating redundant notifications for players already present.
- __Parallel user movement__ - Moving users between voice channels now happens in parallel making it instant.

__Fixed__

- __Queue leave during matches__ - Players can no longer leave queue during live matches via Leave button. Must find substitutes manually.
- __Team voice channel handling__ - Players moved by bot from queue VC to team VC no longer incorrectly removed from queue. Prevents premature player ejection after match start.

# v0.11.0

__11.03.26__

## Users & Admins

__Added__

- __Fatkid immunity system__ - Players who finish a match are protected from being skipped when rejoining queue. First 2 games grant automatic immunity, then 3-day cooldown or until all others have immunity. Ensures fair rotation when queue exceeds capacity.
- __Help button__ - New Help button on dashboard provides clear explanation of queue mechanics, match flow, and bot features.

__Improved__

- __Queue re-entry after matches__ - When players finish a match and queue is full, bot now intelligently selects who gets added based on immunity status rather than random selection.
- __Log clarity__ - Dashboard creation and updates now show proper guild/category prefixes in logs for easier debugging.

## Developers

__Added__

- __Fatkid immunity tracking__ - Dedicated database table and repository for tracking player immunity status separately from ELO data.
- __Player immunity info__ - Combined immunity check function reduces database queries by 50% with single call returning both immunity status and level.

__Refactored__

- __Player selection logic__ - Extracted 80-line fatkid immunity selection into dedicated function for better testability and maintainability.
- __Dashboard footer buttons__ - Centralized Preferences/Runner Menu/Help button generation into single reusable function.
- __Match recording__ - Extracted match database recording into standalone function, reducing dash_end from 45 lines to 8-line function call.
- __Code organization__ - Improved separation of concerns across immunity system, dashboard components, and match recording.

# v0.10.0

__11.03.26__

## Users & Admins

__Added__

- __Match score reporting__ - Runners can now report final scores on match history messages using a Report Score button. Scores appear at the top of the match summary.
- __Team switch detection__ - Bot now detects when two players swap teams during a live match and automatically updates their assignments after 2 minutes.

__Improved__

- __Matched team order to in-game__ - Blue first, red second.
- __Player visibility__ - All players with team assignments now show correctly on dashboard. Previously, new players joining after someone left weren't displayed (showing 4v3 instead of 4v4).
- __Guild config info__ - Main settings screen now shows all config options for guidance.

__Fixed__

- __Command parsing__ - Fixed /fatkid and /buffer commands not parsing user mentions correctly.
- __Orphaned team channels__ - Players in orphaned team channels are now moved back to queue voice channel during cleanup.
- __Timeout behavior__ - Players in team channels are no longer removed by timeout system, only players in queue.
- __Post-game notifications__ - Players who just finished a match are no longer pinged when queue fills up. Only players who were waiting in queue get notified.

## Developers

__Added__

- __File logging system__ - Daily rotating log files in logs/ directory with structured output for debugging and auditing.
- __Log filtering__ - Separate console and file log levels to reduce noise from Discord and HTTP libraries.
- __Team switch tracking__ - New pending_team_switch field in Session to track and validate team swaps.
- __Modular settings system__ - Reorganized settings into logical modules (menu, ui, server, categories, ranks, player_admin, alerts, core, utils).

__Refactored__

- __Settings architecture__ - Complete restructure of settings system with AsSettingsMenu trait and organized component structure.
- __Naming conventions__ - Standardized category_id to ctg_id across codebase for consistency.
- __Shutdown logging__ - Improved dashboard offline messages with consistent prefix formatting.
- __Queue logging__ - Simplified log_queue_toggle to use Format, Player, and Action for cleaner code.
- __Timestamp utilities__ - Renamed now() to timestamp_now() for better clarity.

# v0.9.0

__19.02.26__

## Users & Admins

__Fixed__

- __Team voice channel protection__ - Properly track team voice channels to avoid deleting unrelated channels.

## Developers

__Added__

- __Team channel tracking__ - Voice channels are now tracked in persistent storage for better management
- __Settings abstraction helpers__ - Comprehensive macros and helper functions to reduce code duplication

__Refactored__

- __Settings system__ - Major code reduction with reusable patterns for modal interactions and data fetching
- __Directory structure__ - Shortened directory names to reduce log width and improve readability
- __Error handling__ - Consistent functional style patterns across settings components

# v0.7.0

__16.02.26__

## Users & Admins

__Fixed__

- __Queue display updates__ - Player count now shows correctly immediately after joining queue.
- __Alert message formatting__ - Fixed text handling that could cause overly long alert messages to break display.

## Developers

__Added__

- Updated rand dependency to version 0.10.0 for better speed and security.
- Error response helper functions to reduce code duplication across settings handlers.

__Refactored__

- Complete terminology change from "groups" to "categories" throughout the entire codebase for better consistency with user-facing features.
- Consolidated error response handling in settings component with reusable helper functions.
- Improved log formatting system with better subgroup support and clearer prefixes.

# v0.6.0

__12.02.26__

## Users & Admins

__Added__

- __/remove__ - Remove all players from queue, or remove a specific player when used with a user mention.

## New Commands

- __/remove__ - Remove all players from queue, or remove a specific player when used with a user mention.

## Developers

__Refactored__

- Updated internal terminology from "groups" to "categories" throughout the codebase for better consistency with user-facing features.

# v0.5.0

__12.02.26__

## Users & Admins

__Added__

- __Formats support__ - Categories can now contain multiple formats, each with their own quota, sessions, and settings.
- __Dynamic team voice channels__ - Automatic creation and cleanup of team voice channels based on configurable policies.
- __Rank-gated categories__ - Restrict channel category visibility by rank with access overwrites.
- __Automatic game ending__ - Games now end when all players leave team voice channels.
- __ELO-Rank independent mode__ - Option to decouple ELO from ranks for more flexible player management.
- __Category creation wizard__ - Create new categories with custom names, categories, and quotas through an intuitive menu system.
- __Complete category removal__ - Delete entire categories including all channels and categories with detailed feedback.
- __Alert rate limiting__ - Join/leave alerts are now buffered and rate-limited to prevent spam.
- __Offline mode indicators__ - Dashboard now shows when bot is offline and hides buttons during downtime.

__Improved__

- __Multi-format dashboard__ - Dashboard now displays and manages multiple formats within a category.
- __Team voice channel lifecycle__ - Configurable policies for when to create/destroy team channels (on join, on hot, on game start & on leave, after pull, after timeout).
- __Queue timeout refresh__ - Re-joining via dashboard button now refreshes your queue timeout.
- __Better setup flow__ - Enhanced 7-step setup process with queue voice channel configuration.
- __Player ELO validation__ - Automatic ELO normalization based on Discord rank ranges.
- __Cross-category player tracking__ - See in-game status across all formats on dashboards.

__Fixed__

- __Rank access matching__ - Better handling of duplicate rank names in dropdown menus.
- __ELO wipe__ - Fixed player ELO data being wiped on startup.
- __Player settings__ - Fixed rank determination to check Discord roles before data storage.
- __Steam profile links__ - Now hidden when no Steam identifier is configured.

## New Commands

- __/migrate__ - Bulk-assign ELO to all members with a specific Discord access.

## Developers

__Added__

- Format system with per-format session management.
- ConfigToggle system for declarative configuration options.
- Alert limiter component for rate-limiting notifications.
- DM tracker for proper cleanup of direct messages.
- Bulk update request system for dashboard efficiency.
- Pre-push Git hook to enforce changelog and version updates.

__Refactored__

- Complete settings system redesign with modular components.
- Data structure updates for formats and team VC persistence.
- Admin command consolidation with data-driven wizard steps.
- Enhanced error handling throughout the application.
- Improved voice state handling and rank assignment.

__05.02.26__

## Users & Admins

__Added__

- Offline indicator on dashboard when bot is shut down.
- Disabled dashboard buttons when bot is offline to prevent interactions during downtime.
- Confirmation prompt when changing player ELO outside their current rank range.
  - Shows current vs new rank and ELO values
  - Displays which Discord roles will be updated
  - Automatically removes old rank access and assigns new rank access on confirmation
- Rank selection dropdown in player settings for easier rank management.

__Improved__

- Player settings now show rank selection dropdown instead of manual entry.
- Steam profile links now hide when no Steam identifier is configured (shows "Not set").
- Dashboard updates immediately when admin changes player ELO or rank.
- Better error handling for missing ranks and configuration issues.

__Fixed__

- Player rank now correctly determined from Discord access instead of stale data storage entries.
- Players without data storage records can now be edited via `/edit`.
- Missing default rank configuration now shows helpful error message instead of crashing.
- ELO and rank assignment using invalid data storage entries resulting in incorrect values.
- Access checking logic for runner and admin control.

## Developers

__Added__

- Discord tag caching system for improved speed and reduced system calls.
- Pre-push Git hook to enforce changelog and version updates.

__Improved__

- ELO validation system ensures values stay within Discord rank ranges.
- ELO normalization system validates player ELO against Discord rank ranges.
- Player settings now check Discord permissions first before falling back to data storage.

__Fixed__

- Foreign key mismatch in config data storage for default rank reference.
- Data structure issues with foreign key constraints.

__Refactored__

- Data structure restructured for better foreign key integrity.
- Player.rank changed to Option<Rank> for safer null handling.
- Removed redundant identifier column from users data storage.
- Cleaned up deprecated configuration methods.
- Enabled foreign key constraints in SQLite.

__14.01.26__

## Users & Admins

__Added__

- DM notifications for when queue is almost full.
- Display "Offline" on dashboard when bot is shut down.
- Display when a game started on dashboard.
- Guild-specific ELO with ranks.

__Improved__

- More consistent and cleaner UI.
- ELO assignment beyond 100.

__Fixed__

- ELO and rank assignment using invalid data storage entries resulting in incorrect ELO values.
- Users no longer time out when in voice.

## Known Issues

- Auto-leave and auto-join are currently being overridden by voice verification.
  This means despite having disabled auto-leave queue, you would still be removed.
