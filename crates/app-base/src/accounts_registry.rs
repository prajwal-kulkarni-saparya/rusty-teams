//! Shared registry of Microsoft accounts configured in Rusty Teams.
//!
//! Stored in the default (unscoped) account's local data directory so every running
//! `--account <name>` instance sees the same account list, display names, and colors.

use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};
use store::account::{ACCOUNT_FLAG, Account};

pub const REGISTRY_FILE: &str = "accounts.json";
const MAX_SLUG_LENGTH: usize = 32;

/// Accent colors cycled when adding new accounts.
pub const PALETTE: &[u32] = &[
    0x5B5FC7, // Teams purple
    0x0078D4, // Blue
    0x107C41, // Green
    0xD83B01, // Orange
    0x881798, // Magenta
    0x004E8C, // Deep blue
    0xE3008C, // Pink
];

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct AccountEntry {
    /// `None` for the default (unscoped) account; `Some(slug)` for `--account <slug>`.
    #[serde(default)]
    pub id: Option<String>,
    pub display_name: String,
    #[serde(default = "default_color")]
    pub color: u32,
    /// `true` once the user explicitly set or renamed the label; `false` allows auto-naming from the email domain.
    #[serde(default)]
    pub custom_name: bool,
    /// Optional per-account theme override (`"system"`, `"light"`, or `"dark"`).
    #[serde(default)]
    pub theme: Option<String>,
}

fn default_color() -> u32 {
    PALETTE[0]
}

impl AccountEntry {
    pub fn matches(&self, id: Option<&str>) -> bool {
        self.id.as_deref() == id
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, Default)]
pub struct AccountsRegistry {
    #[serde(default)]
    pub accounts: Vec<AccountEntry>,
}

impl AccountsRegistry {
    /// Ensures the default account (`id: None`) is always present.
    pub fn ensure_default(&mut self) {
        if !self.accounts.iter().any(|entry| entry.id.is_none()) {
            self.accounts.insert(
                0,
                AccountEntry {
                    id: None,
                    display_name: "Primary".to_owned(),
                    color: PALETTE[0],
                    custom_name: false,
                    theme: None,
                },
            );
        }
    }

    pub fn display_name_for(&self, id: Option<&str>) -> Option<&str> {
        self.accounts
            .iter()
            .find(|entry| entry.matches(id))
            .map(|entry| entry.display_name.as_str())
    }

    pub fn next_color(&self) -> u32 {
        PALETTE
            .iter()
            .copied()
            .find(|color| !self.accounts.iter().any(|entry| entry.color == *color))
            .unwrap_or_else(|| PALETTE[self.accounts.len() % PALETTE.len()])
    }

    /// Adds a new named account, deriving a unique valid `--account` slug from `display_name`.
    pub fn add_account(&mut self, display_name: &str) -> Result<AccountEntry, String> {
        self.ensure_default();
        let trimmed = display_name.trim();
        let (label, custom_name) = if trimmed.is_empty() {
            (format!("Account {}", self.accounts.len() + 1), false)
        } else {
            (trimmed.to_owned(), true)
        };
        let base_slug = slugify(&label);
        let slug = self.unique_slug(&base_slug);
        // Double-check against store::account rules.
        let _ = Account::named(&slug)?;
        let entry = AccountEntry {
            id: Some(slug),
            display_name: label,
            color: self.next_color(),
            custom_name,
            theme: None,
        };
        self.accounts.push(entry.clone());
        Ok(entry)
    }

    pub fn rename_account(&mut self, id: Option<&str>, new_name: &str) -> Result<(), String> {
        self.ensure_default();
        let trimmed = new_name.trim();
        if trimmed.is_empty() {
            return Err("account name cannot be empty".to_owned());
        }
        let entry = self
            .accounts
            .iter_mut()
            .find(|entry| entry.matches(id))
            .ok_or_else(|| "account not found".to_owned())?;
        entry.display_name = trimmed.to_owned();
        entry.custom_name = true;
        Ok(())
    }

    /// Updates the account's display name to the email's domain (e.g. `saparya.co.in`) unless
    /// the user has explicitly set a custom name. Returns `true` if the registry changed.
    pub fn set_default_domain_if_not_custom(&mut self, id: Option<&str>, email: &str) -> bool {
        let Some(domain) = domain_from_email(email) else {
            return false;
        };
        self.ensure_default();
        let Some(entry) = self.accounts.iter_mut().find(|entry| entry.matches(id)) else {
            return false;
        };
        if entry.custom_name || entry.display_name == domain {
            return false;
        }
        entry.display_name = domain;
        true
    }

    /// Sets the per-account theme preference (`"system"`, `"light"`, or `"dark"`).
    pub fn set_theme(&mut self, id: Option<&str>, theme: Option<String>) -> bool {
        self.ensure_default();
        let Some(entry) = self.accounts.iter_mut().find(|entry| entry.matches(id)) else {
            return false;
        };
        if entry.theme == theme {
            return false;
        }
        entry.theme = theme;
        true
    }

    pub fn theme_for(&self, id: Option<&str>) -> Option<&str> {
        self.accounts
            .iter()
            .find(|entry| entry.matches(id))
            .and_then(|entry| entry.theme.as_deref())
    }

    /// Removes a named account from the registry. The default account cannot be removed.
    pub fn remove_account(&mut self, id: &str) -> bool {
        let before = self.accounts.len();
        self.accounts
            .retain(|entry| entry.id.as_deref() != Some(id));
        self.accounts.len() != before
    }

    /// Advances the accent color of an account to the next color in `PALETTE`.
    pub fn cycle_color(&mut self, id: Option<&str>) -> Option<u32> {
        let entry = self
            .accounts
            .iter_mut()
            .find(|entry| entry.matches(id))?;
        let index = PALETTE
            .iter()
            .position(|color| *color == entry.color)
            .unwrap_or(0);
        let next = PALETTE[(index + 1) % PALETTE.len()];
        entry.color = next;
        Some(next)
    }

    fn unique_slug(&self, base: &str) -> String {
        if !self
            .accounts
            .iter()
            .any(|entry| entry.id.as_deref() == Some(base))
        {
            return base.to_owned();
        }
        for n in 2..1000 {
            let suffix = format!("-{n}");
            let max_prefix = MAX_SLUG_LENGTH.saturating_sub(suffix.len());
            let prefix: String = base.chars().take(max_prefix).collect();
            let candidate = format!("{}{}", prefix.trim_end_matches(['-', '_']), suffix);
            if !self
                .accounts
                .iter()
                .any(|entry| entry.id.as_deref() == Some(candidate.as_str()))
            {
                return candidate;
            }
        }
        format!("acct-{}", self.accounts.len() + 1)
    }
}

/// Converts any display name into a valid `store::account` slug (`[a-z0-9-_]`, 1..=32 chars).
pub fn slugify(name: &str) -> String {
    let mut out = String::new();
    let mut last_dash = false;
    for ch in name.chars() {
        if out.len() >= MAX_SLUG_LENGTH {
            break;
        }
        if ch.is_ascii_alphanumeric() {
            out.push(ch.to_ascii_lowercase());
            last_dash = false;
        } else if !last_dash && !out.is_empty() && out.len() + 1 <= MAX_SLUG_LENGTH {
            out.push('-');
            last_dash = true;
        }
    }
    let trimmed = out.trim_end_matches('-');
    if trimmed.is_empty() {
        "account".to_owned()
    } else {
        trimmed.to_owned()
    }
}

/// Path to the shared `accounts.json` in the default (unscoped) data directory.
pub fn registry_path() -> Option<PathBuf> {
    Account::default()
        .data_local_dir()
        .map(|dir| dir.join(REGISTRY_FILE))
}

pub fn load_from(path: &Path) -> AccountsRegistry {
    let mut registry = std::fs::read_to_string(path)
        .ok()
        .and_then(|text| serde_json::from_str::<AccountsRegistry>(&text).ok())
        .unwrap_or_default();
    registry.ensure_default();
    registry
}

pub fn save_to(path: &Path, registry: &AccountsRegistry) -> Result<(), String> {
    if let Some(parent) = path.parent() {
        std::fs::create_dir_all(parent).map_err(|error| error.to_string())?;
    }
    let json = serde_json::to_string_pretty(registry).map_err(|error| error.to_string())?;
    std::fs::write(path, json).map_err(|error| error.to_string())
}

pub fn load() -> AccountsRegistry {
    let Some(path) = registry_path() else {
        let mut registry = AccountsRegistry::default();
        registry.ensure_default();
        return registry;
    };
    let mut registry = load_from(&path);
    // Ensure the currently running `--account` is visible even if launched from CLI.
    if let Some(current) = store::account::process().name()
        && !registry
            .accounts
            .iter()
            .any(|entry| entry.id.as_deref() == Some(current))
    {
        registry.accounts.push(AccountEntry {
            id: Some(current.to_owned()),
            display_name: current.to_owned(),
            color: registry.next_color(),
            custom_name: false,
            theme: None,
        });
        let _ = save_to(&path, &registry);
    }
    registry
}

pub fn save(registry: &AccountsRegistry) -> Result<(), String> {
    let path = registry_path().ok_or_else(|| "no local data directory".to_owned())?;
    save_to(&path, registry)
}

/// Launches (or focuses via single-instance claim) the requested account in its own process.
pub fn launch(id: Option<&str>) -> Result<(), std::io::Error> {
    let exe = std::env::current_exe()?;
    let mut command = std::process::Command::new(exe);
    if let Some(name) = id {
        command.arg(ACCOUNT_FLAG).arg(name);
    }
    command.spawn().map(|_| ())
}

/// Extracts the lowercase domain from an email address (e.g. `user@saparya.co.in` -> `saparya.co.in`).
pub fn domain_from_email(email: &str) -> Option<String> {
    let (_, domain) = email.trim().rsplit_once('@')?;
    let domain = domain.trim().to_ascii_lowercase();
    (!domain.is_empty()).then_some(domain)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn slugifies_and_deduplicates_names() {
        assert_eq!(slugify("Prajwal Kulkarni"), "prajwal-kulkarni");
        assert_eq!(slugify("   !!!   "), "account");
        assert_eq!(slugify("Ravi_Work 2026"), "ravi-work-2026");

        let mut registry = AccountsRegistry::default();
        let first = registry.add_account("Work").unwrap();
        let second = registry.add_account("Work").unwrap();
        assert_eq!(first.id.as_deref(), Some("work"));
        assert_eq!(second.id.as_deref(), Some("work-2"));
        assert_ne!(first.color, second.color);
    }

    #[test]
    fn rename_and_remove_protect_default_account() {
        let mut registry = AccountsRegistry::default();
        let added = registry.add_account("Ravi").unwrap();
        let added_id = added.id.as_deref().unwrap();

        registry.rename_account(None, "Personal").unwrap();
        assert_eq!(registry.display_name_for(None), Some("Personal"));

        registry
            .rename_account(Some(added_id), "Ravi (Saparya)")
            .unwrap();
        assert_eq!(
            registry.display_name_for(Some(added_id)),
            Some("Ravi (Saparya)")
        );

        assert!(registry.remove_account(added_id));
        assert!(!registry.remove_account("does-not-exist"));
        assert!(registry.accounts.iter().any(|entry| entry.id.is_none()));
    }

    #[test]
    fn persists_and_reloads_json() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join(REGISTRY_FILE);

        let mut registry = AccountsRegistry::default();
        registry.add_account("Prajwal").unwrap();
        registry.add_account("Ravi").unwrap();
        save_to(&path, &registry).unwrap();

        let reloaded = load_from(&path);
        assert_eq!(reloaded.accounts.len(), 3);
        assert_eq!(reloaded.display_name_for(Some("prajwal")), Some("Prajwal"));
        assert_eq!(reloaded.display_name_for(Some("ravi")), Some("Ravi"));
    }

    #[test]
    fn default_domain_applies_unless_custom_name_is_set() {
        let mut registry = AccountsRegistry::default();
        assert!(registry.set_default_domain_if_not_custom(None, "Prajwal@Saparya.co.in"));
        assert_eq!(registry.display_name_for(None), Some("saparya.co.in"));

        let auto = registry.add_account("").unwrap();
        let auto_id = auto.id.as_deref().unwrap();
        assert!(registry.set_default_domain_if_not_custom(Some(auto_id), "ravi@goflamingo.com"));
        assert_eq!(registry.display_name_for(Some(auto_id)), Some("goflamingo.com"));

        registry.rename_account(Some(auto_id), "Flamingo Work").unwrap();
        assert!(!registry.set_default_domain_if_not_custom(Some(auto_id), "other@example.com"));
        assert_eq!(registry.display_name_for(Some(auto_id)), Some("Flamingo Work"));
    }
}
