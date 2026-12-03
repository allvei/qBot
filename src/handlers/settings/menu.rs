use serenity::all::{
  ButtonStyle as BS, CreateActionRow as CAR, CreateButton as CB, CreateEmbed as CE, CreateEmbedFooter, CreateSelectMenu as CSM, CreateSelectMenuKind as CSMK,
  CreateSelectMenuOption as CSMO, RoleId,
};

use crate::Ephemeral as Eph;

const DISCORD_MAX_ACTION_ROWS: usize = 5;
const DISCORD_MAX_BUTTONS_PER_ROW: usize = 5;

/// Ensures the component list stays within Discord's 5-row limit.
/// Automatically combines button rows from the end to fit within the limit.
/// Returns an error if it's impossible to fit within the limit.
pub fn ensure_component_limit(components: Vec<CAR>) -> Result<Vec<CAR>, String> {
  if components.len() <= DISCORD_MAX_ACTION_ROWS {
    return Ok(components);
  }

  // Try to combine button rows from the end to fit within the limit
  let mut result = components.clone();
  let mut attempts = 0;
  const MAX_ATTEMPTS: usize = 10;

  while result.len() > DISCORD_MAX_ACTION_ROWS && attempts < MAX_ATTEMPTS {
    attempts += 1;

    // Find the last two button rows that can be combined
    let mut combined = false;
    for i in (1..result.len()).rev() {
      if let (CAR::Buttons(ref row1), CAR::Buttons(ref row2)) = (&result[i - 1], &result[i]) {
        if row1.len() + row2.len() <= DISCORD_MAX_BUTTONS_PER_ROW {
          // Combine the two rows
          let mut combined_row = row1.clone();
          combined_row.extend(row2.clone());
          result[i - 1] = CAR::Buttons(combined_row);
          let _ = result.remove(i);
          combined = true;
          break;
        }
      }
    }

    if !combined {
      break; // Cannot combine further
    }
  }

  if result.len() > DISCORD_MAX_ACTION_ROWS {
    Err(format!(
      "Component limit exceeded: {} rows (max {}). Cannot fit within Discord's limit even after combining rows.",
      components.len(),
      DISCORD_MAX_ACTION_ROWS
    ))
  } else {
    Ok(result)
  }
}

// ============================================================================
// Core Types and Constants
// ============================================================================

const LIST_THRESHOLD: usize = 5;

// ============================================================================
// Settings Menu Components
// ============================================================================

/// A field displayed in the settings embed
pub struct SettingsField {
  pub name: String,
  pub value: String,
  pub inline: bool,
}

type SF = SettingsField;

impl SettingsField {
  pub fn new(name: impl Into<String>, value: impl Into<String>) -> Self {
    Self { name: name.into(), value: value.into(), inline: true }
  }

  pub fn inline(mut self, inline: bool) -> Self {
    self.inline = inline;
    self
  }
}

/// A row of components (buttons or select menu)
pub enum SettingsRow {
  Buttons(Vec<SettingsButton>),
  RoleSelect { id: String, placeholder: String, default: Option<RoleId> },
  StringSelect { id: String, placeholder: String, options: Vec<(String, String)> },
}

type SR = SettingsRow;

/// A button in the settings menu
#[derive(Clone)]
pub struct SettingsButton {
  pub id: String,
  pub label: String,
  pub style: SettingsButtonStyle,
  pub disabled: bool,
}

type SB = SettingsButton;

impl SettingsButton {
  pub fn toggle(id: impl Into<String>, label: impl Into<String>, enabled: bool) -> Self {
    Self { id: id.into(), label: label.into(), style: if enabled { SettingsButtonStyle::Success } else { SettingsButtonStyle::Danger }, disabled: false }
  }

  pub fn edit(id: impl Into<String>, label: impl Into<String>) -> Self {
    Self { id: id.into(), label: label.into(), style: SettingsButtonStyle::Primary, disabled: false }
  }

  pub fn action(id: impl Into<String>, label: impl Into<String>, style: SettingsButtonStyle) -> Self {
    Self { id: id.into(), label: label.into(), style, disabled: false }
  }

  pub fn disabled(mut self, disabled: bool) -> Self {
    self.disabled = disabled;
    self
  }

  /// Create an edit button scoped to a category: `category_settings_{action}_{category_id}`
  pub fn category_edit(action: &str, label: impl Into<String>, category_id: u8) -> Self {
    Self::edit(format!("category_settings_{action}_{category_id}"), label)
  }

  /// Create an action button scoped to a category: `category_settings_{action}_{category_id}`
  pub fn category_action(action: &str, label: impl Into<String>, style: SettingsButtonStyle, category_id: u8) -> Self {
    Self::action(format!("category_settings_{action}_{category_id}"), label, style)
  }

  /// Create a toggle button scoped to a category: `category_settings_{action}_{category_id}`
  pub fn category_toggle(action: &str, on_label: impl Into<String>, off_label: impl Into<String>, enabled: bool, category_id: u8) -> Self {
    Self::toggle(format!("category_settings_{action}_{category_id}"), if enabled { on_label.into() } else { off_label.into() }, enabled)
  }
}

#[derive(Clone, Copy)]
pub enum SettingsButtonStyle {
  Primary,
  Secondary,
  Success,
  Danger,
}

type Sbs = SettingsButtonStyle;

impl From<SettingsButtonStyle> for BS {
  fn from(style: SettingsButtonStyle) -> Self {
    match style {
      SettingsButtonStyle::Primary => BS::Primary,
      SettingsButtonStyle::Secondary => BS::Secondary,
      SettingsButtonStyle::Success => BS::Success,
      SettingsButtonStyle::Danger => BS::Danger,
    }
  }
}

/// Universal settings menu configuration
pub struct SettingsMenu {
  pub title: String,
  pub description: Option<String>,
  pub color: u32,
  pub fields: Vec<SF>,
  pub rows: Vec<SR>,
  pub footer: Option<String>,
}

impl SettingsMenu {
  pub fn new(title: impl Into<String>) -> Self {
    Self {
      title: title.into(),
      description: None,
      color: 0x5865F2, // Discord blurple
      fields: Vec::new(),
      rows: Vec::new(),
      footer: None,
    }
  }

  pub fn description(mut self, desc: impl Into<String>) -> Self {
    self.description = Some(desc.into());
    self
  }

  pub fn color(mut self, color: u32) -> Self {
    self.color = color;
    self
  }

  pub fn field(mut self, field: SF) -> Self {
    self.fields.push(field);
    self
  }

  pub fn row(mut self, row: SR) -> Self {
    self.rows.push(row);
    self
  }

  pub fn footer(mut self, footer: impl Into<String>) -> Self {
    self.footer = Some(footer.into());
    self
  }

  /// Build the embed for this settings menu
  pub fn build_embed(&self) -> CE {
    let mut embed = CE::new().title(&self.title).color(self.color);

    if let Some(desc) = &self.description {
      embed = embed.description(desc);
    }

    for field in &self.fields {
      embed = embed.field(&field.name, &field.value, field.inline);
    }

    if let Some(footer) = &self.footer {
      embed = embed.footer(CreateEmbedFooter::new(footer));
    }

    embed
  }

  /// Build the component rows for this settings menu
  pub fn build_components(&self) -> Vec<CAR> {
    self
      .rows
      .iter()
      .map(|row| match row {
        SR::Buttons(buttons) => {
          let btns: Vec<CB> = buttons.iter().map(|b| CB::new(&b.id).label(&b.label).style(b.style.into()).disabled(b.disabled)).collect();
          CAR::Buttons(btns)
        }
        SR::RoleSelect { id, placeholder, default } => {
          CAR::SelectMenu(CSM::new(id, CSMK::Role { default_roles: default.map(|r| vec![r]) }).placeholder(placeholder).min_values(0).max_values(1))
        }
        SR::StringSelect { id, placeholder, options } => {
          let opts: Vec<CSMO> = options.iter().map(|(label, value)| CSMO::new(label, value)).collect();
          CAR::SelectMenu(CSM::new(id, CSMK::String { options: opts }).placeholder(placeholder).min_values(1).max_values(1))
        }
      })
      .collect()
  }
}

/// Create an intelligent selection menu that adapts based on the number of options
pub fn create_selection_menu(menu_id: &str, placeholder: &str, options: Vec<(String, String)>) -> Option<CAR> {
  if options.is_empty() {
    return None;
  }

  // Always create a button for single option
  if options.len() == 1 {
    let (label, value) = options.into_iter().next().unwrap();
    let button = CB::new(format!("{}_{}", menu_id, value)).label(label.as_str()).style(BS::Primary);

    return Some(CAR::Buttons(vec![button]));
  }

  // Use buttons if below threshold, otherwise use select menu
  if options.len() < LIST_THRESHOLD {
    let buttons: Vec<CB> = options.into_iter().map(|(label, value)| CB::new(format!("{}_{}", menu_id, value)).label(label.as_str()).style(BS::Secondary)).collect();

    Some(CAR::Buttons(buttons))
  } else {
    let select_options: Vec<CSMO> = options.into_iter().map(|(label, value)| CSMO::new(label, value)).collect();

    Some(CAR::SelectMenu(CSM::new(menu_id, CSMK::String { options: select_options }).placeholder(placeholder).min_values(1).max_values(1)))
  }
}

/// Create a multi-user select menu
pub fn create_multi_user_select_menu(menu_id: &str, placeholder: &str) -> CAR {
  CAR::SelectMenu(CSM::new(menu_id, CSMK::User { default_users: None }).placeholder(placeholder).min_values(1).max_values(25))
}

/// Trait for types that can be displayed as a settings menu
pub trait AsSettingsMenu {
  fn as_settings_menu(&self) -> SettingsMenu;
}

// ============================================================================
// UserPreferences implementation
// ============================================================================

impl AsSettingsMenu for crate::db::repo::UserPreferences {
  fn as_settings_menu(&self) -> SettingsMenu {
    // Keep the old implementation for backward compatibility
    // The new menu system is used in core.rs for navigation, but this
    // conversion is still needed for places that use build_settings_embed/buttons
    let queue_expiration_text = if self.queue_expiration >= 60 && self.queue_expiration.is_multiple_of(60) {
      let hours = self.queue_expiration / 60;
      format!("{}h", hours)
    } else {
      format!("{}m", self.queue_expiration)
    };

    SettingsMenu::new("qBot preferences")
      .description("Configure your queue preferences")
      .color(self.join_alert_color)
      .row(SR::Buttons(vec![SB::edit("settings_queue_expiration", format!("Timeout: {}", queue_expiration_text.as_str()))]))
      .row(SR::Buttons(vec![SB::toggle("settings_toggle_dm", "DM alerts", self.pm_hot_alert)]))
      .row(SR::Buttons(vec![
        SB::toggle("settings_vc_auto_join", "VC auto-join", self.vc_auto_join),
        SB::toggle("settings_vc_auto_leave", "Leave VC when leaving queue", self.vc_auto_leave),
      ]))
      .row(SR::Buttons(vec![
        SB::toggle("settings_vc_leave_queue", "Leave queue when leaving VC", self.vc_leave_queue),
        // Ping notifications toggle is added dynamically based on server state
      ]))
      .row(SR::Buttons(vec![SB::edit("settings_edit_alert", "Edit join alert"), SB::edit("settings_edit_leave_alert", "Edit leave alert")]))
  }
}

// ============================================================================
// ServerSettings implementation
// ============================================================================

/// All boolean toggles shown on the main guild config page.
/// These are automatically generated from config_schema.rs
/// To add a new toggle: add an entry to define_server_config! in config_schema.rs
pub use crate::config_schema::server_config::TOGGLES as SERVER_CONFIG_TOGGLES;

/// Guild config with guild name for display
pub struct ServerSettingsDisplay {
  pub guild_name: String,
  pub runner_role: Option<String>,
  pub admin_role: Option<String>,
  pub toggle_states: Vec<bool>,
  pub balance_method: String,
  pub post_game_confirm_time: u16,
}

impl AsSettingsMenu for ServerSettingsDisplay {
  fn as_settings_menu(&self) -> SettingsMenu {
    SettingsMenu::new(format!("{} - Guild config", self.guild_name))
            .color(0x5865F2)
            .description("**Configuration Overview:**\n\n**Server-wide settings**\n• Roles (runner/admin permissions)\n• Team balance method\n• ELO & Rank linking\n\n**Rank management**\n• Add, remove & link ranks\n• Set default rank\n\n**Category management**\n• Queue channels & voice channels\n• Team channels & game settings")
            .row(SR::Buttons(vec![
                SB::action("guild_config_roles",  "Server", Sbs::Secondary),
                SB::action("guild_config_ranks",  "Ranks", Sbs::Secondary),
                SB::action("guild_config_categories", "Categories", Sbs::Secondary),
            ]))
            .footer("Select a category to manage:")
  }
}

/// Server configuration display for guild config main menu
pub struct ServerConfigDisplay {
  pub guild_name: String,
}

impl AsSettingsMenu for ServerConfigDisplay {
  fn as_settings_menu(&self) -> SettingsMenu {
    SettingsMenu::new(format!("{} - Guild config", self.guild_name))
      .description("Configure server-wide settings")
      .color(0x5865F2)
      .footer("Select a category to configure")
      .row(SR::Buttons(vec![
        SB::action("guild_config_general_menu", "General",    Sbs::Primary),
        SB::action("guild_config_roles_menu",   "Roles",      Sbs::Primary),
        SB::action("guild_config_elo_menu",     "ELO",        Sbs::Primary),
        SB::action("guild_config_vc_menu",      "Voice chat", Sbs::Primary),
      ]))
      .row(SR::Buttons(vec![
        SB::action("guild_config_back", "Back", Sbs::Secondary),
      ]))
  }
}

impl ServerConfigDisplay {
  pub fn build_embed(&self) -> CE {
    self.as_settings_menu().build_embed()
  }

  pub fn build_components(&self) -> Vec<CAR> {
    self.as_settings_menu().build_components()
  }
}

/// Roles configuration sub-menu
pub struct RolesConfigDisplay {
  pub guild_name: String,
  pub runner_role: Option<String>,
  pub admin_role: Option<String>,
  pub ping_role: Option<String>,
}

impl AsSettingsMenu for RolesConfigDisplay {
  fn as_settings_menu(&self) -> SettingsMenu {
    let runner_default = self.runner_role.as_ref().and_then(|s| s.parse::<u64>().ok()).map(RoleId::new);
    let admin_default = self.admin_role.as_ref().and_then(|s| s.parse::<u64>().ok()).map(RoleId::new);
    let ping_default = self.ping_role.as_ref().and_then(|s| s.parse::<u64>().ok()).map(RoleId::new);

    let ping_role_buttons = if self.ping_role.is_some() && !self.ping_role.as_ref().map(|s| s.is_empty()).unwrap_or(true) {
      vec![
        SB::action("guild_config_assign_ping_role_all", "Assign ping role to all", Sbs::Success),
        SB::action("guild_config_remove_ping_role_all", "Remove ping role from all", Sbs::Danger),
      ]
    } else {
      vec![]
    };

    SettingsMenu::new(format!("{} - Roles config", self.guild_name))
      .description("Configure runner, admin, and ping roles")
      .color(0x5865F2)
      .row(SR::RoleSelect { id: "guild_config_runner_role".to_string(), placeholder: "Select runner role".to_string(), default: runner_default })
      .row(SR::RoleSelect { id: "guild_config_admin_role".to_string(), placeholder: "Select admin role".to_string(), default: admin_default })
      .row(SR::RoleSelect { id: "guild_config_ping_role".to_string(), placeholder: "Select ping role (empty for @here)".to_string(), default: ping_default })
      .row(SR::Buttons(vec![
        SB::action("guild_config_create_ping_role", "Create ping role", Sbs::Primary),
      ]))
      .row(SR::Buttons(ping_role_buttons))
      .row(SR::Buttons(vec![
        SB::action("guild_config_back", "Back", Sbs::Secondary),
      ]))
  }
}

impl RolesConfigDisplay {
  pub fn build_embed(&self) -> CE {
    self.as_settings_menu().build_embed()
  }

  pub fn build_components(&self) -> Vec<CAR> {
    self.as_settings_menu().build_components()
  }
}

/// ELO configuration sub-menu
pub struct EloConfigDisplay {
  pub guild_name: String,
  pub toggle_states: Vec<bool>,
  pub balance_method: String,
  pub page: usize,
}

impl AsSettingsMenu for EloConfigDisplay {
  fn as_settings_menu(&self) -> SettingsMenu {
    // Filter SERVER_CONFIG_TOGGLES for ELO-related columns
    let elo_toggles: Vec<&ConfigToggle> = SERVER_CONFIG_TOGGLES
      .iter()
      .filter(|t| t.column.contains("elo"))
      .collect();

    let total_pages = elo_toggles.len().div_ceil(DISCORD_MAX_BUTTONS_PER_ROW);
    let page_info = if total_pages > 1 {
      format!("Page {}/{}", self.page + 1, total_pages)
    } else {
      String::new()
    };

    let mut menu = SettingsMenu::new(format!("{} - ELO config", self.guild_name))
      .description("Configure ELO and team balance settings")
      .color(0x5865F2)
      .footer(if page_info.is_empty() { "Configure ELO settings below".to_string() } else { format!("Configure ELO settings below | {}", page_info) });

    // Add balance method select
    menu = menu.row(SR::StringSelect {
      id: "guild_config_balance".to_string(),
      placeholder: "Team balance method...".to_string(),
      options: vec![("Custom distribution algorithm".to_string(), "bch".to_string()), ("Average distribution".to_string(), "average".to_string())],
    });

    // Add ELO toggles (show only current page)
    if !self.toggle_states.is_empty() {
      let start_idx = self.page * DISCORD_MAX_BUTTONS_PER_ROW;
      let end_idx = (start_idx + DISCORD_MAX_BUTTONS_PER_ROW).min(elo_toggles.len());

      if start_idx < elo_toggles.len() {
        let toggle_buttons: Vec<SB> = elo_toggles
          .iter()
          .zip(self.toggle_states.iter())
          .skip(start_idx)
          .take(end_idx - start_idx)
          .map(|(toggle, &state)| SB::toggle(toggle.button_id, if state { toggle.label_on } else { toggle.label_off }, state))
          .collect();

        menu = menu.row(SR::Buttons(toggle_buttons));
      }
    }

    // Add action buttons with pagination
    let mut action_buttons = vec![
      SB::action("guild_config_migrate_elo", "Migrate ELO", Sbs::Primary),
    ];

    // Add pagination buttons if needed
    if total_pages > 1 {
      if self.page > 0 {
        action_buttons.push(SB::action(format!("guild_config_elo_page_{}", self.page - 1), "◀ Prev", Sbs::Secondary));
      }
      if self.page < total_pages - 1 {
        action_buttons.push(SB::action(format!("guild_config_elo_page_{}", self.page + 1), "Next ▶", Sbs::Secondary));
      }
    }

    action_buttons.push(SB::action("guild_config_back", "Back", Sbs::Secondary));
    menu = menu.row(SR::Buttons(action_buttons));

    menu
  }
}

impl EloConfigDisplay {
  pub fn build_embed(&self) -> CE {
    self.as_settings_menu().build_embed()
  }

  pub fn build_components(&self) -> Vec<CAR> {
    self.as_settings_menu().build_components()
  }
}

/// General configuration sub-menu
pub struct GeneralConfigDisplay {
  pub guild_name: String,
  pub post_game_confirm_time: u16,
  pub system_message_channel: Option<String>,
  pub community_updates_channel: Option<String>,
}

impl AsSettingsMenu for GeneralConfigDisplay {
  fn as_settings_menu(&self) -> SettingsMenu {
    let system_msg_display = self.system_message_channel.as_ref().map(|id| format!("<#{}>", id)).unwrap_or_else(|| "Not configured".to_string());
    let community_updates_display = self.community_updates_channel.as_ref().map(|id| format!("<#{}>", id)).unwrap_or_else(|| "Not configured".to_string());

    SettingsMenu::new(format!("{} - General config", self.guild_name))
      .description("Configure general server settings")
      .field(SF::new("Post-game confirm time", format!("{} seconds", self.post_game_confirm_time)))
      .field(SF::new("System message channel", system_msg_display))
      .field(SF::new("Community updates channel", community_updates_display))
      .color(0x5865F2)
      .row(SR::Buttons(vec![
        SB::action("guild_config_edit_post_game_confirm_time", "Edit timeout", Sbs::Secondary),
        SB::action("guild_config_edit_gamemode", "Edit gamemode", Sbs::Secondary),
        SB::action("guild_config_edit_system_msg_channel", "Edit system msg channel", Sbs::Secondary),
        SB::action("guild_config_edit_community_updates_channel", "Edit community updates channel", Sbs::Secondary),
        SB::action("guild_config_back", "Back", Sbs::Secondary),
      ]))
  }
}

/// VC configuration sub-menu
pub struct VcConfigDisplay {
  pub guild_name: String,
  pub toggle_states: Vec<bool>,
  pub page: usize,
}

impl AsSettingsMenu for VcConfigDisplay {
  fn as_settings_menu(&self) -> SettingsMenu {
    // Filter SERVER_CONFIG_TOGGLES for VC-related columns
    let vc_toggles: Vec<&ConfigToggle> = SERVER_CONFIG_TOGGLES
      .iter()
      .filter(|t| t.column.starts_with("default_vc_"))
      .collect();

    let total_pages = vc_toggles.len().div_ceil(DISCORD_MAX_BUTTONS_PER_ROW);
    let page_info = if total_pages > 1 {
      format!("Page {}/{}", self.page + 1, total_pages)
    } else {
      String::new()
    };

    let mut menu = SettingsMenu::new(format!("{} - VC config", self.guild_name))
      .description("Configure voice channel default settings")
      .color(0x5865F2)
      .footer(if page_info.is_empty() { "Configure VC settings below".to_string() } else { format!("Configure VC settings below | {}", page_info) });

    // Add VC toggles (show only current page)
    if !self.toggle_states.is_empty() {
      let start_idx = self.page * DISCORD_MAX_BUTTONS_PER_ROW;
      let end_idx = (start_idx + DISCORD_MAX_BUTTONS_PER_ROW).min(vc_toggles.len());

      if start_idx < vc_toggles.len() {
        let toggle_buttons: Vec<SB> = vc_toggles
          .iter()
          .zip(self.toggle_states.iter())
          .skip(start_idx)
          .take(end_idx - start_idx)
          .map(|(toggle, &state)| SB::toggle(toggle.button_id, if state { toggle.label_on } else { toggle.label_off }, state))
          .collect();

        menu = menu.row(SR::Buttons(toggle_buttons));
      }
    }

    // Add action buttons with pagination
    let mut action_buttons = vec![];

    // Add pagination buttons if needed
    if total_pages > 1 {
      if self.page > 0 {
        action_buttons.push(SB::action(format!("guild_config_vc_page_{}", self.page - 1), "◀ Prev", Sbs::Secondary));
      }
      if self.page < total_pages - 1 {
        action_buttons.push(SB::action(format!("guild_config_vc_page_{}", self.page + 1), "Next ▶", Sbs::Secondary));
      }
    }

    action_buttons.push(SB::action("guild_config_back", "Back", Sbs::Secondary));
    menu = menu.row(SR::Buttons(action_buttons));

    menu
  }
}

impl GeneralConfigDisplay {
  pub fn build_embed(&self) -> CE {
    self.as_settings_menu().build_embed()
  }

  pub fn build_components(&self) -> Vec<CAR> {
    self.as_settings_menu().build_components()
  }
}

impl VcConfigDisplay {
  pub fn build_embed(&self) -> CE {
    self.as_settings_menu().build_embed()
  }

  pub fn build_components(&self) -> Vec<CAR> {
    self.as_settings_menu().build_components()
  }
}

/// Describes a boolean toggle option in a config menu.
/// Adding a new toggle only requires:
/// 1. A DB column + migration
/// 2. An entry in the relevant TOGGLES array
/// 3. A handler match arm (or use the generic `handle_config_toggle`)
pub struct ConfigToggle {
  /// DB column name in the config table
  pub column: &'static str,
  /// Button custom_id prefix (e.g. "guild_config_dynamic_elo")
  pub button_id: &'static str,
  /// Label shown when enabled
  pub label_on: &'static str,
  /// Label shown when disabled
  pub label_off: &'static str,
  /// Default value when not set in DB
  pub default: bool,
}

/// All boolean toggles shown in the Rank configuration menu.
/// To add a new toggle: add a DB column, migration, and an entry here.
pub const RANK_CONFIG_TOGGLES: &[ConfigToggle] = &[
    // Note: ELO-Rank linking moved to Server menu
    // Note: Dynamic ELO moved to Server menu
  ConfigToggle {
    column: "region_priority_enabled",
    button_id: "server_cfg_region_priority",
    label_on: "Regional priority enabled",
    label_off: "Regional priority disabled",
    default: false,
  },
];

/// Rank configuration display for guild config sub-menu
pub struct RankConfigDisplay {
  pub guild_name: String,
  pub rank_roles: Vec<(String, u16, RoleId, bool)>, // (rank_name, elo, role_id, off_region)
  pub toggle_states: Vec<bool>,
  pub default_rank_role: Option<RoleId>, // Discord role ID of default rank
}

impl AsSettingsMenu for RankConfigDisplay {
  fn as_settings_menu(&self) -> SettingsMenu {
    // Build compact rank list: ELO rank1, rank2, rank3 <@&role_id1>, <@&role_id2>, <@&role_id3> (default)
    let description = if self.rank_roles.is_empty() {
      "No ranks configured yet. Click 'Add Rank' to create your first rank.".to_string()
    } else {
      // Category ranks by ELO
      use std::collections::HashMap;
      let mut elo_categories: HashMap<u16, Vec<(String, RoleId, bool)>> = HashMap::new();

      for (rank_name, elo, role_id, off_region) in &self.rank_roles {
        elo_categories.entry(*elo).or_default().push((rank_name.clone(), *role_id, *off_region));
      }

      // Sort ELO values
      let mut sorted_elos: Vec<u16> = elo_categories.keys().cloned().collect();
      sorted_elos.sort();

      let mut desc = String::new();
      for elo in sorted_elos {
        if let Some(ranks) = elo_categories.get(&elo) {
          let role_displays: Vec<String> = ranks.iter().map(|(_, role_id, off_region)| format!("<@&{}>{}", role_id.get(), if *off_region { " (off-region)" } else { "" })).collect();

          // Check if any of these ranks is the default
          let is_default = ranks.iter().any(|(_, role_id, _)| self.default_rank_role.map(|r| r == *role_id).unwrap_or(false));
          let default_marker = if is_default { " (default)" } else { "" };

          desc.push_str(&format!("‹**{elo}**› {}{}\n", role_displays.join(", "), default_marker));
        }
      }
      desc
    };

    let mut menu = SettingsMenu::new(format!("{} - Manage Ranks", self.guild_name)).description(description).color(0x5865F2).footer(if self.rank_roles.is_empty() {
      "Configure ranks by adding new ones below"
    } else {
      "Select a rank below to edit its name, ELO, or linked role"
    });

    // Add toggle buttons if any (split into rows of max 5 buttons due to Discord limit)
    if !self.toggle_states.is_empty() {
      let toggle_buttons: Vec<SB> =
        RANK_CONFIG_TOGGLES.iter().zip(self.toggle_states.iter()).map(|(toggle, &state)| SB::toggle(toggle.button_id, toggle.label_on, state)).collect();
      
      // Split into chunks of 5 buttons per row
      for chunk in toggle_buttons.chunks(5) {
        menu = menu.row(SR::Buttons(chunk.to_vec()));
      }
    }

    // Add rank selection dropdowns (always add with fallback when empty)
    let default_options: Vec<(String, String)> = if self.rank_roles.is_empty() {
      vec![("No ranks configured".to_string(), "none".to_string())]
    } else {
      // Detect duplicate rank names for default rank select
      let mut name_counts: std::collections::HashMap<&str, usize> = std::collections::HashMap::new();
      for (name, _, _, _) in &self.rank_roles {
        *name_counts.entry(name.as_str()).or_insert(0) += 1;
      }

      self.rank_roles
        .iter()
        .map(|(name, _, role_id, _)| {
          let is_default = self.default_rank_role.map(|r| r == *role_id).unwrap_or(false);
          let has_duplicate = name_counts.get(name.as_str()).copied().unwrap_or(0) > 1;
          let label = match (is_default, has_duplicate) {
            (true, true) => format!("{} (ID {}, current default)", name, role_id.get()),
            (true, false) => format!("{} (current default)", name),
            (false, true) => format!("{} (ID {})", name, role_id.get()),
            (false, false) => name.clone(),
          };
          (label, role_id.to_string())
        })
        .collect()
    };

    menu = menu.row(SR::StringSelect { id: "guild_config_default_rank_select".to_string(), placeholder: "Set default rank".to_string(), options: default_options });

    // Add rank edit select
    let edit_options: Vec<(String, String)> = if self.rank_roles.is_empty() {
      vec![("No ranks configured".to_string(), "none".to_string())]
    } else {
      // Detect duplicate rank names
      let mut name_counts: std::collections::HashMap<&str, usize> = std::collections::HashMap::new();
      for (name, _, _, _) in &self.rank_roles {
        *name_counts.entry(name.as_str()).or_insert(0) += 1;
      }

      self.rank_roles
        .iter()
        .map(|(name, _, role_id, _)| {
          let label = if name_counts.get(name.as_str()).copied().unwrap_or(0) > 1 { format!("{} (ID {})", name, role_id.get()) } else { name.clone() };
          (label, role_id.to_string())
        })
        .collect()
    };

    menu = menu.row(SR::StringSelect { id: "guild_config_rank_select".to_string(), placeholder: "Select rank to configure".to_string(), options: edit_options });

    // Add action buttons
    menu = menu.row(SR::Buttons(vec![
      SB::action("guild_config_rank_add", "Add rank", Sbs::Success),
      SB::action("guild_config_rank_link", "Link ranks", Sbs::Primary),
      SB::action("guild_config_ranks_back", "Back", Sbs::Secondary),
    ]));

    menu
  }
}

impl RankConfigDisplay {
  pub fn build_embed(&self) -> CE {
    self.as_settings_menu().build_embed()
  }

  pub fn build_components(&self) -> Vec<CAR> {
    // Build toggle buttons from RANK_CONFIG_TOGGLES
    let toggle_buttons: Vec<CB> = RANK_CONFIG_TOGGLES
      .iter()
      .zip(self.toggle_states.iter())
      .map(|(toggle, &state)| CB::new(toggle.button_id).label(if state { toggle.label_on } else { toggle.label_off }).style(if state { BS::Success } else { BS::Danger }))
      .collect();

    let mut components = Vec::new();

    // Split into chunks of 5 buttons per row (Discord limit)
    for chunk in toggle_buttons.chunks(5) {
      components.push(CAR::Buttons(chunk.to_vec()));
    }

    // Add rank selection menus (with fallback when empty)
    components.push({
      // Detect duplicate rank names for labeling
      let mut name_counts: std::collections::HashMap<&str, usize> = std::collections::HashMap::new();
      for (name, _, _, _) in &self.rank_roles {
        *name_counts.entry(name.as_str()).or_insert(0) += 1;
      }

      let options = if self.rank_roles.is_empty() {
        vec![CSMO::new("No ranks configured".to_string(), "none".to_string())]
      } else {
        self.rank_roles
          .iter()
          .map(|(name, _, role_id, _)| {
            let is_default = self.default_rank_role.map(|r| r == *role_id).unwrap_or(false);
            let has_duplicate = name_counts.get(name.as_str()).copied().unwrap_or(0) > 1;
            let label = match (is_default, has_duplicate) {
              (true, true) => format!("{} (ID {}, current default)", name, role_id.get()),
              (true, false) => format!("{} (current default)", name),
              (false, true) => format!("{} (ID {})", name, role_id.get()),
              (false, false) => name.clone(),
            };
            CSMO::new(label, role_id.to_string())
          })
          .collect()
      };

      CAR::SelectMenu(
        CSM::new(
          "guild_config_default_rank_select",
          CSMK::String { options },
        )
        .placeholder("Set default rank"),
      )
    });

    components.push({
      // Detect duplicate rank names
      let mut name_counts: std::collections::HashMap<&str, usize> = std::collections::HashMap::new();
      for (name, _, _, _) in &self.rank_roles {
        *name_counts.entry(name.as_str()).or_insert(0) += 1;
      }

      let options = if self.rank_roles.is_empty() {
        vec![CSMO::new("No ranks configured".to_string(), "none".to_string())]
      } else {
        self.rank_roles
          .iter()
          .map(|(name, _, role_id, _)| {
            let label = if name_counts.get(name.as_str()).copied().unwrap_or(0) > 1 { format!("{} (ID {})", name, role_id.get()) } else { name.clone() };
            CSMO::new(label, role_id.to_string())
          })
          .collect()
      };

      CAR::SelectMenu(
        CSM::new(
          "guild_config_rank_select",
          CSMK::String { options },
        )
        .placeholder("Select rank to configure"),
      )
    });

    components.push(CAR::Buttons(vec![
      CB::new("guild_config_rank_add").label("Add rank").style(BS::Success),
      CB::new("guild_config_rank_link").label("Link ranks").style(BS::Primary),
      Eph::back("guild_config_ranks_back"),
    ]));

    components
  }
}

/// Single rank configuration with Discord role linking
pub struct RankRoleConfigDisplay {
  pub guild_name: String,
  pub rank_name: String,
  pub rank_key: String,
  pub elo: u16,
  pub role_id: RoleId,
  pub off_region: bool,
}

impl RankRoleConfigDisplay {
  pub fn build_embed(&self) -> CE {
    let role_display = format!("<@&{}>", self.role_id.get());

    CE::new()
      .title(format!("{} - {} Rank", self.guild_name, self.rank_name))
      .field("Name", &self.rank_name, true)
      .field("ELO threshold", self.elo.to_string(), true)
      .field("Discord role", role_display, true)
      .field("Region", if self.off_region { "Off-region" } else { "Regional" }, true)
      .color(0x5865F2)
      .footer(CreateEmbedFooter::new("Edit name, ELO, link a Discord role, or toggle region"))
  }

  pub fn build_components(&self) -> Vec<CAR> {
    vec![
      CAR::SelectMenu(
        CSM::new(format!("guild_config_rank_role_{}", self.rank_key), CSMK::Role { default_roles: Some(vec![self.role_id]) })
          .placeholder("Link Discord Role")
          .min_values(0)
          .max_values(1),
      ),
      CAR::Buttons(vec![
        CB::new(format!("guild_config_rank_edit_{}", self.rank_key)).label("Edit name & ELO").style(BS::Primary),
        CB::new(format!("guild_config_rank_region_{}", self.rank_key))
          .label(if self.off_region { "Off-region: ON" } else { "Off-region: OFF" })
          .style(if self.off_region { BS::Success } else { BS::Danger }),
        CB::new(format!("guild_config_rank_delete_{}", self.rank_key)).label("Remove rank").style(BS::Danger),
        CB::new("guild_config_rank_back").label("Back to ranks").style(BS::Secondary),
      ]),
    ]
  }
}

// ============================================================================
// CategoryList implementation
// ============================================================================

/// Category list display for guild config sub-menu
pub struct CategoryListDisplay {
  pub guild_name: String,
  pub categories: Vec<crate::models::Category>,
}

impl AsSettingsMenu for CategoryListDisplay {
  fn as_settings_menu(&self) -> SettingsMenu {
    let mut description = String::new();
    description.push_str("**Active categories:**\n");

    if !self.categories.is_empty() {
      for category in &self.categories {
        let name = category.name();
        let _quota = category.quota();
        let _sessions = category.formats[0].sessions.len();
        description.push_str(&format!("- {}\n", name));
      }
    }

    let mut menu = SettingsMenu::new(format!("{} - Manage Categories", self.guild_name)).description(description).color(0x5865F2).footer("Select a category below to edit");

    // Add category selector if there are categories
    if !self.categories.is_empty() {
      let options: Vec<(String, String)> = self
        .categories
        .iter()
        .map(|g| {
          let label = g.name();
          let value = format!("{}_{}", g.id, g.channels.queue_vc.get());
          (label, value)
        })
        .collect();

      menu = menu.row(SR::StringSelect { id: "guild_config_category_select".to_string(), placeholder: "Select category to configure".to_string(), options });
    }

    // Add action buttons
    let mut buttons = vec![SB::action("guild_config_create_category", "Create a category", Sbs::Primary)];
    if !self.categories.is_empty() {
      buttons.push(SB::action("guild_config_remove_category", "Remove a category", Sbs::Danger));
    }
    buttons.push(SB::action("guild_config_back", "Back", Sbs::Secondary));
    menu = menu.row(SR::Buttons(buttons));

    menu
  }
}

impl CategoryListDisplay {
  pub fn build_embed(&self) -> CE {
    self.as_settings_menu().build_embed()
  }

  pub fn build_components(&self) -> Vec<CAR> {
    let mut components = Vec::new();

    // Add category selector using intelligent selection menu
    if !self.categories.is_empty() {
      // Use queue channel ID to ensure uniqueness even if category_id is duplicated
      let options: Vec<(String, String)> = self
        .categories
        .iter()
        .map(|g| {
          let label = g.name();
          // Use format "categoryid_queueid" to ensure uniqueness (each category has unique queue channel)
          let value = format!("{}_{}", g.id, g.channels.queue_vc.get());
          (label, value)
        })
        .collect();

      if let Some(selection_menu) = create_selection_menu("guild_config_category_select", "Select category to configure", options) {
        components.push(selection_menu);
      }
    }

    // Add create category, remove category, and back buttons
    let mut buttons = vec![CB::new("guild_config_create_category").label("Create a category").style(BS::Primary)];

    // Only show remove button if there are categories to remove
    if !self.categories.is_empty() {
      buttons.push(CB::new("guild_config_remove_category").label("Remove a category").style(BS::Danger));
    }

    buttons.push(Eph::back("guild_config_back"));
    components.push(CAR::Buttons(buttons));

    components
  }
}

// ============================================================================
// CategorySettings implementation
// ============================================================================

/// Category settings for display
pub struct CategorySettingsDisplay {
  pub category_id: u8,
  pub name: Option<String>,
  pub quota: u8,
  pub confirm_time: u16,
  pub connect_info: Option<String>,
  pub format_names: Vec<String>,
  pub vc_create: String,
  pub vc_destroy: String,
  pub vc_keep_min: bool,
  pub enable_competitive: bool,
}

impl AsSettingsMenu for CategorySettingsDisplay {
  fn as_settings_menu(&self) -> SettingsMenu {
    let name_display = self.name.as_ref().cloned().unwrap_or_else(|| format!("Category {}", self.category_id));
    let connect_display = self.connect_info.as_ref().filter(|s| !s.trim().is_empty()).map(|s| format!("`{s}`")).unwrap_or_else(|| "-".to_string());

    let gid = self.category_id;
    let competitive_desc = crate::config_schema::CATEGORY_CONFIG_DESCRIPTIONS
      .iter()
      .find(|(col, _)| *col == "enable_competitive")
      .map(|(_, desc)| *desc)
      .unwrap_or("No description");

    SettingsMenu::new(format!("{name_display} Settings"))
      .field(SF::new("Name", name_display.clone()))
      .field(SF::new("Quota", format!("{} players", self.quota)))
      .field(SF::new("Confirm expiry", format!("{} seconds", self.confirm_time)))
      .field(SF::new("Connect info", connect_display).inline(false))
      .field(
        SF::new("Formats", if self.format_names.is_empty() { "None".to_string() } else { self.format_names.iter().map(|n| format!("- {n}")).collect::<Vec<_>>().join("\n") })
          .inline(false),
      )
      .field(SF::new("Team VC create", &self.vc_create))
      .field(SF::new("Team VC destroy", &self.vc_destroy))
      .field(SF::new("Keep minimum VCs", if self.vc_keep_min { "Yes" } else { "No" }))
      .field(SF::new("Competitive mode", if self.enable_competitive { "Enabled" } else { "Disabled" }))
      .color(0x5865F2)
      .row(SR::Buttons(vec![
        SB::category_edit("edit_name", "Name", gid),
        SB::category_edit("edit_quota", "Quota", gid),
        SB::category_edit("edit_confirm_time", "Confirm expiry", gid),
      ]))
      .row(SR::Buttons(vec![
        SB::category_edit("edit_connect", "Connect info", gid),
        SB::category_action("formats", "Formats", Sbs::Primary, gid),
        SB::category_action("link_message", "Re-link dashboard", Sbs::Success, gid),
      ]))
      .row(SR::Buttons(vec![
        SB::category_edit("edit_vc_create", "VC create", gid),
        SB::category_edit("edit_vc_destroy", "VC destroy", gid),
        SB::category_edit("edit_vc_keepmin", "Keep min VCs", gid),
      ]))
      .row(SR::Buttons(vec![SB::category_toggle("toggle_enable_competitive", "Competitive", "Casual", self.enable_competitive, gid)]))
      .row(SR::Buttons(vec![SB::category_action("elo_gate", "ELO gate", Sbs::Primary, gid), SB::action("guild_config_categories", "Back", Sbs::Secondary)]))
      .field(SF::new("Help", format!("**Competitive mode**: {competitive_desc}")).inline(false))
  }
}

// ============================================================================
// FormatList implementation
// ============================================================================

/// Format list display for category settings sub-menu
pub struct FormatListDisplay {
  pub category_id: u8,
  pub category_name: String,
  pub formats: Vec<(u8, String, u8)>, // (id, name, quota)
}

impl FormatListDisplay {
  pub fn build_embed(&self) -> CE {
    let mut description = String::new();

    for (id, name, quota) in &self.formats {
      description.push_str(&format!("- **{}** (quota: {}, id: {})\n", name, quota, id));
    }

    if description.is_empty() {
      description.push_str("*No formats configured.*\n");
    }

    CE::new().title(format!("{} - Formats", self.category_name)).description(description).color(0x5865F2).footer(CreateEmbedFooter::new("Manage formats for this category"))
  }

  pub fn build_components(&self) -> Vec<CAR> {
    let gid = self.category_id;
    let can_add = self.formats.len() < 3;

    let mut buttons = Vec::new();

    if can_add {
      buttons.push(CB::new(format!("category_fmt_add_{gid}")).label("Add a format").style(BS::Primary));
    }

    if self.formats.len() > 1 {
      buttons.push(CB::new(format!("category_fmt_remove_{gid}")).label("Remove a format").style(BS::Danger));
    }

    buttons.push(Eph::back(format!("category_fmt_back_{gid}")));

    let mut components = vec![CAR::Buttons(buttons)];

    // Add select menu for editing if there are formats
    if !self.formats.is_empty() {
      let options: Vec<(String, String)> = self.formats.iter().map(|(id, name, quota)| (format!("{} (quota: {})", name, quota), format!("{}_{}", gid, id))).collect();

      if let Some(menu) = create_selection_menu("category_fmt_edit", "Select format to edit", options) {
        components.push(menu);
      }
    }

    components
  }
}

// ============================================================================
// PlayerSettings implementation
// ============================================================================

/// Player settings for admin editing
pub struct PlayerSettingsDisplay {
  pub user_id: serenity::all::UserId,
  pub username: String,
  pub steam_id: Option<u64>,
  pub elo: u16,
  pub dynamic_elo: Option<u16>,
  pub rank: String,
  pub games: u32,
  pub wins: u32,
}

impl AsSettingsMenu for PlayerSettingsDisplay {
  fn as_settings_menu(&self) -> SettingsMenu {
    let steam_display = self.steam_id.map(|id| format!("`{id}`")).unwrap_or_else(|| "*Not linked*".to_string());

    let winrate = if self.games > 0 { format!("{:.1}%", (self.wins as f64 / self.games as f64) * 100.0) } else { "N/A".to_string() };

    let uid = self.user_id.get();

    SettingsMenu::new(format!("{} - Player Settings", self.username))
      .field(SF::new("Steam ID", steam_display))
      .field(SF::new("ELO", format!("{}", self.elo)))
      .field(SF::new("Dynamic ELO", self.dynamic_elo.map(|e| e.to_string()).unwrap_or_else(|| "Not set".to_string())))
      .field(SF::new("Rank", &self.rank))
      .field(SF::new("Games", format!("{}", self.games)))
      .field(SF::new("Wins", format!("{}", self.wins)))
      .field(SF::new("Winrate", winrate))
      .color(0x5865F2)
      .row(SR::Buttons(vec![SB::edit(format!("player_settings_edit_steam_{uid}"), "Edit steam ID"), SB::edit(format!("player_settings_edit_elo_{uid}"), "Edit ELO")]))
      .row(SR::Buttons(vec![SB::edit(format!("player_settings_edit_alerts_{uid}"), "Edit alerts")]))
  }
}

/// Build the player settings embed and components, including rank dropdown if ranks exist.
pub async fn build_player_settings_menu(settings: &PlayerSettingsDisplay, db: &crate::Database, guild_id: serenity::all::GuildId) -> (CE, Vec<CAR>) {
  use crate::db::repo::rank::GuildRank;

  let uid = settings.user_id.get();
  let steam_display = settings.steam_id.filter(|&id| id != 0).map(|id| format!("https://steamcommunity.com/profiles/{}", id)).unwrap_or_else(|| "Not set".to_string());

  let winrate = if settings.games > 0 { format!("{:.1}%", (settings.wins as f64 / settings.games as f64) * 100.0) } else { "0%".to_string() };

  let ranks = db.ranks.get_ranks(guild_id).await.unwrap_or_default();

  let mut menu = SettingsMenu::new(format!("{} - Player Settings", settings.username))
    .field(SF::new("Steam ID", steam_display))
    .field(SF::new("ELO", format!("{}", settings.elo)))
    .field(SF::new("Dynamic ELO", settings.dynamic_elo.map(|e| e.to_string()).unwrap_or_else(|| "Not set".to_string())))
    .field(SF::new("Rank", &settings.rank))
    .field(SF::new("Games", format!("{}", settings.games)))
    .field(SF::new("Wins", format!("{}", settings.wins)))
    .field(SF::new("Winrate", winrate))
    .color(0x5865F2)
    .row(SR::Buttons(vec![
      SB::edit(format!("player_settings_edit_steam_{uid}"), "Edit steam ID"),
      SB::edit(format!("player_settings_edit_elo_{uid}"), "Edit ELO"),
      SB::edit(format!("player_settings_edit_dynamic_elo_{uid}"), "Edit dynamic ELO"),
    ]));

  if !ranks.is_empty() {
    // Detect duplicate rank names
    let mut name_counts: std::collections::HashMap<&str, usize> = std::collections::HashMap::new();
    for rank in ranks.iter().take(25) {
      *name_counts.entry(&rank.name).or_insert(0) += 1;
    }

    menu = menu.row(SR::StringSelect {
      id: format!("player_settings_rank_select_{uid}"),
      placeholder: "Edit rank...".to_string(),
      options: ranks
        .iter()
        .take(25)
        .map(|rank: &GuildRank| {
          let label = if name_counts.get(rank.name.as_str()).copied().unwrap_or(0) > 1 {
            format!("{} (ELO: {}, ID {})", rank.name, rank.elo, rank.role_id.get())
          } else {
            format!("{} (ELO: {})", rank.name, rank.elo)
          };
          (label, rank.role_id.get().to_string())
        })
        .collect(),
    });
  }

  menu = menu.row(SR::Buttons(vec![SB::edit(format!("player_settings_edit_alerts_{uid}"), "Edit alerts")]));

  (menu.build_embed(), menu.build_components())
}
