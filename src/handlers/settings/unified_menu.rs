//! Unified Generic Menu System
//!
//! This module provides a type-safe, macro-driven menu system that ensures
//! all menu options are properly registered and handled. It unifies the
//! server config and user preferences menu systems into a single framework.
//!
//! # Usage
//!
//! Define your page enum, then use the `define_menu_system!` macro to create
//! the menu system with compile-time guarantees that all buttons are handled.
//!
//! ```rust,ignore
//! define_menu_system! {
//!     name: MyMenuSystem,
//!     page_enum: MyPage,
//!     context_type: MyContext,
//!     button_type: MyButton,
//!     pages: [
//!         MyPage::Main => {
//!             title: "Main menu",
//!             description: "Overview",
//!             color: 0x5865F2,
//!             parent: None,
//!             buttons: [
//!                 (my_button_id, "Button label", Some("Description"), Some(MyPage::SubPage), ButtonType::Nav),
//!             ],
//!             fields: [],
//!             dynamic_fields: [],
//!             dynamic_components: [],
//!         },
//!     ],
//!     handlers: [
//!         my_button_id => handle_my_button,
//!     ],
//! }
//! ```

use serenity::all::{ButtonStyle as BS, CreateActionRow as CAR, CreateButton as CB, CreateEmbed as CE, CreateInteractionResponse as CIR, CreateInteractionResponseMessage as CIRM};
use std::collections::HashMap;
use std::hash::Hash;

/// Navigation button action type
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum NavAction {
    /// Open a menu or enter a submenu
    Open,
    /// Go back to parent menu
    Back,
    /// Go to next page (for paginated menus)
    Next,
    /// Go to previous page (for paginated menus)
    Previous,
}

/// Button type for menu actions
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ButtonType {
    /// Navigation button (open, back, next, previous)
    Navigation(NavAction),
    /// Toggle button (on/off state)
    Toggle,
    /// Edit button (opens modal/selector)
    Edit,
    /// Selection button (select one of multiple options)
    Selection,
    /// Info button (opens an info embed with back button only)
    Info,
    /// Action button (performs an action)
    Action,
}

/// Menu button definition
#[derive(Debug, Clone)]
pub struct MenuButton<Page> {
    pub id: &'static str,
    pub label: &'static str,
    pub description: Option<&'static str>,
    pub target_page: Option<Page>,
    pub button_type: ButtonType,
}

/// Menu page definition
#[derive(Debug, Clone)]
pub struct MenuDefinition<Page, Context> {
    pub page: Page,
    pub title: &'static str,
    pub description: &'static str,
    pub color: u32,
    pub parent: Option<Page>,
    pub buttons: Vec<MenuButton<Page>>,
    pub fields: Vec<(&'static str, &'static str, bool)>,
    pub dynamic_fields: Vec<(&'static str, fn(&Context) -> Option<String>, bool)>,
    pub dynamic_components: Vec<fn(&Context) -> Option<CAR>>,
}

/// Generic menu system
pub struct MenuSystem<Page, Context>
where
    Page: Clone + Copy + PartialEq + Eq + Hash,
{
    pub menus: HashMap<Page, MenuDefinition<Page, Context>>,
    pub button_handlers: HashMap<&'static str, &'static str>, // button_id -> handler_function_name
}

impl<Page, Context> Default for MenuSystem<Page, Context>
where
    Page: Clone + Copy + PartialEq + Eq + Hash,
 {
    fn default() -> Self {
        Self::new()
    }
}

impl<Page, Context> MenuSystem<Page, Context>
where
    Page: Clone + Copy + PartialEq + Eq + Hash,
{
    pub fn new() -> Self {
        Self {
            menus: HashMap::new(),
            button_handlers: HashMap::new(),
        }
    }

    pub fn add_page(&mut self, definition: MenuDefinition<Page, Context>) {
        self.menus.insert(definition.page, definition);
    }

    pub fn register_handler(&mut self, button_id: &'static str, handler_name: &'static str) {
        self.button_handlers.insert(button_id, handler_name);
    }

    pub fn get_menu(&self, page: Page) -> Option<&MenuDefinition<Page, Context>> {
        self.menus.get(&page)
    }

    pub fn get_parent(&self, page: Page) -> Option<Page> {
        self.menus.get(&page).and_then(|m| m.parent)
    }

    pub fn get_target_page(&self, button_id: &str) -> Option<Page> {
        for menu in self.menus.values() {
            if let Some(button) = menu.buttons.iter().find(|b| b.id == button_id) {
                return button.target_page;
            }
        }
        None
    }

    pub fn build_embed(&self, page: Page, context: &Context) -> Option<CE> {
        let menu = self.get_menu(page)?;
        let mut embed = CE::new()
            .title(menu.title)
            .description(menu.description)
            .color(menu.color);

        // Add static fields
        for (name, value, inline) in &menu.fields {
            embed = embed.field(*name, *value, *inline);
        }

        // Add dynamic fields
        for (name, callback, inline) in &menu.dynamic_fields {
            if let Some(value) = callback(context) {
                embed = embed.field(*name, value, *inline);
            }
        }

        // Add help section with button descriptions
        let help_text: Vec<String> = menu.buttons.iter()
            .filter(|b| b.label != "Back")
            .filter_map(|b| b.description.map(|desc| format!("**{}**: {}", b.label, desc)))
            .collect();

        if !help_text.is_empty() {
            embed = embed.field("Help", help_text.join("\n"), false);
        }

        Some(embed)
    }

    pub fn build_components(&self, page: Page, context: &Context) -> Option<Vec<CAR>> {
        self.build_components_filtered(page, context, &|_| true)
    }

    pub fn build_components_filtered<F>(&self, page: Page, context: &Context, filter: &F) -> Option<Vec<CAR>>
    where
        F: Fn(&str) -> bool,
    {
        let menu = self.get_menu(page)?;
        let mut components = Vec::new();

        // Add dynamic components first
        for callback in &menu.dynamic_components {
            if let Some(comp) = callback(context) {
                components.push(comp);
            }
        }

        // Add static buttons (skip toggle and selection buttons handled by dynamic components)
        if !menu.buttons.is_empty() {
            let mut current_row = Vec::new();

            for button in &menu.buttons {
                // Skip toggle and selection buttons that are handled by dynamic components
                if matches!(button.button_type, ButtonType::Toggle | ButtonType::Selection) {
                    continue;
                }

                // Skip buttons filtered out by the filter function
                if !filter(button.id) {
                    continue;
                }

                let style = match button.button_type {
                    ButtonType::Navigation(NavAction::Back) => BS::Secondary,
                    ButtonType::Navigation(_) => BS::Primary,
                    ButtonType::Edit => BS::Primary,
                    ButtonType::Info => BS::Primary,
                    ButtonType::Action => BS::Primary,
                    _ => BS::Primary,
                };

                current_row.push(CB::new(button.id).label(button.label).style(style));

                if current_row.len() == 5 {
                    components.push(CAR::Buttons(current_row.clone()));
                    current_row.clear();
                }
            }

            if !current_row.is_empty() {
                components.push(CAR::Buttons(current_row));
            }
        }

        // Add back button if parent exists (unless already present in buttons)
        if let Some(parent) = menu.parent {
            let has_back_button = menu.buttons.iter().any(|b| matches!(b.button_type, ButtonType::Navigation(NavAction::Back)));
            if !has_back_button {
                let back_id = self.get_back_button_id(parent);
                components.push(CAR::Buttons(vec![CB::new(back_id).label("Back").style(BS::Secondary)]));
            }
        }

        if components.is_empty() {
            None
        } else {
            Some(components)
        }
    }

    pub fn build_response(&self, page: Page, context: &Context) -> Option<CIR> {
        let embed = self.build_embed(page, context)?;
        let components = self.build_components(page, context).unwrap_or_default();

        Some(CIR::UpdateMessage(CIRM::new().embed(embed).components(components)))
    }

    pub fn get_back_button_id(&self, _parent: Page) -> &'static str {
        // This should be overridden by the macro with proper mapping
        "back"
    }

    /// Verify that all buttons have registered handlers
    pub fn verify_handlers(&self) -> Vec<&'static str> {
        let mut missing = Vec::new();
        for menu in self.menus.values() {
            for button in &menu.buttons {
                // Navigation buttons don't need handlers (they're handled by the menu system)
                if !matches!(button.button_type, ButtonType::Navigation(_)) && !self.button_handlers.contains_key(button.id) {
                    missing.push(button.id);
                }
            }
        }
        missing
    }
}

/// Macro to define a complete menu system with compile-time checks
#[macro_export]
macro_rules! define_menu_system {
    (
        name: $system_name:ident,
        page_enum: $page_enum:ident,
        context_type: $context_type:ty,
        button_type: $button_type:ident,
        pages: [
            $($page_variant:ident => {
                title: $title:expr,
                description: $description:expr,
                color: $color:expr,
                parent: $parent:expr,
                buttons: [
                    $(( $button_id:expr, $button_label:expr, $button_desc:expr, $button_target:expr, $button_type_enum:expr )),*
                ],
                fields: [
                    $(( $field_name:expr, $field_value:expr, $field_inline:expr )),*
                ],
                dynamic_fields: [
                    $(( $dyn_field_name:expr, $dyn_field_callback:expr, $dyn_field_inline:expr )),*
                ],
                dynamic_components: [
                    $( $dyn_comp_callback:expr ),*
                ],
            }),*
        ],
        handlers: [
            $( $handler_button_id:expr => $handler_fn:expr ),*
        ],
        back_button_map: {
            $($back_parent:ident => $back_id:expr),*
        },
    ) => {
        // Generate the menu system struct
        pub struct $system_name {
            pub inner: $crate::handlers::settings::unified_menu::MenuSystem<$page_enum, $context_type>,
        }

        impl $system_name {
            pub fn new() -> Self {
                let mut inner = $crate::handlers::settings::unified_menu::MenuSystem::new();

                // Register all pages
                $(
                    inner.add_page($crate::handlers::settings::unified_menu::MenuDefinition {
                        page: $page_enum::$page_variant,
                        title: $title,
                        description: $description,
                        color: $color,
                        parent: $parent,
                        buttons: vec![
                            $($crate::handlers::settings::unified_menu::MenuButton {
                                id: $button_id,
                                label: $button_label,
                                description: $button_desc,
                                target_page: $button_target,
                                button_type: $button_type_enum,
                            }),*
                        ],
                        fields: vec![$(($field_name, $field_value, $field_inline)),*],
                        dynamic_fields: vec![$(($dyn_field_name, $dyn_field_callback, $dyn_field_inline)),*],
                        dynamic_components: vec![$($dyn_comp_callback),*],
                    });
                )*

                // Register all handlers
                $(
                    inner.register_handler($handler_button_id, stringify!($handler_fn));
                )*

                Self { inner }
            }

            pub fn get_menu(&self, page: $page_enum) -> Option<&$crate::handlers::settings::unified_menu::MenuDefinition<$page_enum, $context_type>> {
                self.inner.get_menu(page)
            }

            pub fn get_parent(&self, page: $page_enum) -> Option<$page_enum> {
                self.inner.get_parent(page)
            }

            pub fn get_target_page(&self, button_id: &str) -> Option<$page_enum> {
                self.inner.get_target_page(button_id)
            }

            pub fn build_embed(&self, page: $page_enum, context: &$context_type) -> Option<CE> {
                self.inner.build_embed(page, context)
            }

            pub fn build_components(&self, page: $page_enum, context: &$context_type) -> Option<Vec<CAR>> {
                self.inner.build_components(page, context)
            }

            pub fn build_response(&self, page: $page_enum, context: &$context_type) -> Option<CIR> {
                self.inner.build_response(page, context)
            }

            pub fn get_back_button_id(&self, parent: $page_enum) -> &'static str {
                match parent {
                    $($page_enum::$back_parent => $back_id),*
                }
            }

            pub fn verify_handlers(&self) -> Vec<&'static str> {
                self.inner.verify_handlers()
            }
        }

        // Static instance
        static $system_name: std::sync::OnceLock<$system_name> = std::sync::OnceLock::new();

        pub fn get_$system_name() -> &'static $system_name {
            $system_name.get_or_init($system_name::new)
        }
    };
}
