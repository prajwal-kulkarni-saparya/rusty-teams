//! Multiple Microsoft accounts hosted inside the **single** main window.
//!
//! Mirrors [`crate::loaded_orgs`]: each account keeps its own isolated [`AccountSession`],
//! `store::Store`, WebView2 profile, and `Entity<AppState>`. Switching swaps the shown
//! `AppShell` in place while previously opened accounts stay connected and syncing behind it.

use std::sync::Arc;

use app_base::presence_link;
use app_base::user_activity;
use gpui_kit::*;
use store::account::Account;

use crate::Arguments;
use crate::account_session::AccountSession;
use crate::app_state::{AppEvent, AppHandle, AppState};

pub enum LoadedAccountsEvent {
    Shown(Entity<AppState>),
    UnreadChanged,
}

impl EventEmitter<LoadedAccountsEvent> for LoadedAccounts {}

pub struct LoadedAccounts {
    user_input: Arc<user_activity::UserInput>,
    demo: bool,
    accounts: Vec<(Option<String>, Entity<AppState>)>,
    shown_id: Option<String>,
    previous_id: Option<String>,
    shown: Entity<AppState>,
    presences: Vec<presence_link::Unregister>,
}

struct LoadedAccountsHandle(Entity<LoadedAccounts>);

impl Global for LoadedAccountsHandle {}

pub fn install(
    initial_id: Option<String>,
    initial_state: Entity<AppState>,
    user_input: Arc<user_activity::UserInput>,
    demo: bool,
    cx: &mut App,
) -> Entity<LoadedAccounts> {
    let entity = cx.new(|cx| {
        cx.subscribe(&initial_state, |_, _, event: &AppEvent, cx| {
            if matches!(
                event,
                AppEvent::Sidebar
                    | AppEvent::Directory
                    | AppEvent::Messages(_)
                    | AppEvent::Call
                    | AppEvent::Refresh
            ) {
                cx.emit(LoadedAccountsEvent::UnreadChanged);
            }
        })
        .detach();
        LoadedAccounts {
            user_input,
            demo,
            accounts: vec![(initial_id.clone(), initial_state.clone())],
            shown_id: initial_id.clone(),
            previous_id: initial_id,
            shown: initial_state,
            presences: Vec::new(),
        }
    });
    cx.set_global(LoadedAccountsHandle(entity.clone()));
    entity
}

pub fn handle(cx: &App) -> Option<Entity<LoadedAccounts>> {
    cx.try_global::<LoadedAccountsHandle>()
        .map(|handle| handle.0.clone())
}

/// Switches the active account **inside the same window**. Opens and starts its isolated
/// `AccountSession` on first switch, then keeps it syncing in the background.
pub fn switch(id: Option<String>, cx: &mut App) {
    let Some(accounts) = handle(cx) else {
        return;
    };
    accounts.update(cx, |accounts, cx| accounts.show(id, cx));
}

/// Cancels an in-progress secondary account addition, removing it from the registry and
/// returning to the previously active account.
pub fn cancel_add_account(id: &str, cx: &mut App) {
    let Some(accounts) = handle(cx) else {
        return;
    };
    accounts.update(cx, |accounts, cx| accounts.cancel_add(id, cx));
}

/// Returns the account ID currently shown in the main window (if `LoadedAccounts` is active).
pub fn shown_id(cx: &App) -> Option<String> {
    handle(cx).and_then(|accounts| accounts.read(cx).shown_id.clone())
}

/// Returns the `Entity<AppState>` for a loaded account, if it has been opened in this window.
pub fn state_for(id: Option<&str>, cx: &App) -> Option<Entity<AppState>> {
    let accounts = handle(cx)?;
    accounts
        .read(cx)
        .accounts
        .iter()
        .find(|(known_id, _)| known_id.as_deref() == id)
        .map(|(_, state)| state.clone())
}

/// Returns the live unread message count for an account (0 if not yet opened).
pub fn unread_count_for(id: Option<&str>, cx: &App) -> u32 {
    state_for(id, cx)
        .map(|state| state.read(cx).total_unread_count())
        .unwrap_or(0)
}

/// Summary of an active call across any connected account.
#[derive(Clone)]
pub struct ActiveCallBadge {
    pub account_id: Option<String>,
    pub account_label: String,
    pub presenting: bool,
    pub state: Entity<AppState>,
}

/// Returns the currently active call across all loaded accounts, if any.
pub fn active_call(cx: &App) -> Option<ActiveCallBadge> {
    let accounts = handle(cx)?;
    let reg = app_base::accounts_registry::load();
    for (id, state) in &accounts.read(cx).accounts {
        let app = state.read(cx);
        if let Some(call) = &app.call {
            let account_label = reg
                .display_name_for(id.as_deref())
                .map(str::to_owned)
                .unwrap_or_else(|| "Primary".to_owned());
            return Some(ActiveCallBadge {
                account_id: id.clone(),
                account_label,
                presenting: call.model.screen_sharer.is_some(),
                state: state.clone(),
            });
        }
    }
    None
}

/// Every loaded account's `AppState` (used on quit to flush call reports).
pub fn all_states(cx: &App) -> Vec<Entity<AppState>> {
    handle(cx)
        .map(|accounts| {
            accounts
                .read(cx)
                .accounts
                .iter()
                .map(|(_, state)| state.clone())
                .collect()
        })
        .unwrap_or_default()
}

/// Unregisters presence endpoints for all accounts loaded inside this process.
pub fn unregister_all_on_exit(timeout: std::time::Duration, cx: &App) {
    if let Some(accounts) = handle(cx) {
        for presence in &accounts.read(cx).presences {
            presence.on_exit(timeout);
        }
    }
}

impl LoadedAccounts {
    pub fn show(&mut self, id: Option<String>, cx: &mut Context<Self>) {
        if self.shown_id == id {
            return;
        }
        let target = match self
            .accounts
            .iter()
            .find(|(known_id, _)| *known_id == id)
            .map(|(_, state)| state.clone())
        {
            Some(existing) => existing,
            None => match self.open_account(id.clone(), cx) {
                Some(created) => created,
                None => return,
            },
        };

        let previous = std::mem::replace(&mut self.shown, target.clone());
        self.previous_id = self.shown_id.clone();
        self.shown_id = id.clone();

        previous.update(cx, |state, cx| {
            state.set_shown(false);
            cx.notify();
        });
        target.update(cx, |state, cx| {
            state.set_shown(true);
            cx.emit(AppEvent::Status);
            cx.notify();
        });
        let target_store = target.read(cx).store.clone();
        crate::active_appearance::switch_to_account(&target_store, id.as_deref(), cx);
        cx.set_global(AppHandle(target.clone()));
        if let Some(center) = crate::views::shell::notification_center(cx) {
            center.update(cx, |center, cx| center.show(&target, cx));
        }
        cx.emit(LoadedAccountsEvent::Shown(target));
        cx.notify();
    }

    fn open_account(
        &mut self,
        id: Option<String>,
        cx: &mut Context<Self>,
    ) -> Option<Entity<AppState>> {
        let account = match id.as_deref() {
            Some(name) => Account::named(name).ok()?,
            None => Account::default(),
        };
        let mut arguments = Arguments::default();
        arguments.demo = self.demo;
        arguments.account = id.clone();

        let mut session = AccountSession::open(account, &arguments);
        let store = session.store.clone();
        #[cfg(windows)]
        session.start(
            &arguments,
            &self.user_input,
            format!(
                "{} - {}",
                app_base::app_name(),
                app_base::ui_locale::tr("auth.sign_in")
            ),
        );
        #[cfg(not(windows))]
        session.start(&arguments, &self.user_input);

        let mode = session.mode;
        self.presences.push(session.presence());

        let mut events = None;
        let state = cx.new(|_| {
            let mut state = AppState::new(store, mode);
            events = session.connect(&mut state);
            state
        });
        if self.demo {
            crate::demo::start_session(&state, cx);
        }
        if let Some(center) = crate::views::shell::notification_center(cx) {
            center.update(cx, |center, cx| center.watch_org(&state, cx));
        }
        if let Some(events) = events {
            events.forward(state.clone(), cx);
        }
        cx.subscribe(&state, |this, _, event: &AppEvent, cx| {
            if let AppEvent::RelaunchAccount(relaunch_id) = event {
                this.reopen_account(relaunch_id.clone(), cx);
            } else if matches!(
                event,
                AppEvent::Sidebar
                    | AppEvent::Directory
                    | AppEvent::Messages(_)
                    | AppEvent::Call
                    | AppEvent::Refresh
            ) {
                cx.emit(LoadedAccountsEvent::UnreadChanged);
            }
        })
        .detach();
        self.accounts.push((id, state.clone()));
        Some(state)
    }

    fn cancel_add(&mut self, id: &str, cx: &mut Context<Self>) {
        if let Some((_, state)) = self
            .accounts
            .iter()
            .find(|(known_id, _)| known_id.as_deref() == Some(id))
            .cloned()
        {
            #[cfg(any(target_os = "linux", target_os = "macos"))]
            state.update(cx, |s, _| {
                if let Some(browser) = &s.browser {
                    browser.stop();
                }
            });
            #[cfg(windows)]
            let _ = state;
        }
        self.accounts
            .retain(|(known_id, _)| known_id.as_deref() != Some(id));
        let mut reg = app_base::accounts_registry::load();
        if reg.remove_account(id) {
            let _ = app_base::accounts_registry::save(&reg);
        }
        if let Ok(account) = Account::named(id) {
            if let Some(dir) = account.data_local_dir() {
                let _ = std::fs::remove_dir_all(dir);
            }
        }
        let return_to = self
            .previous_id
            .clone()
            .filter(|prev| prev != id)
            .filter(|prev| {
                self.accounts
                    .iter()
                    .any(|(known_id, _)| known_id.as_deref() == Some(prev.as_str()))
            });
        if self.shown_id.as_deref() == Some(id) {
            self.show(return_to, cx);
        }
    }

    fn reopen_account(&mut self, id: Option<String>, cx: &mut Context<Self>) {
        self.accounts.retain(|(known_id, _)| *known_id != id);
        let Some(target) = self.open_account(id.clone(), cx) else {
            return;
        };
        if self.shown_id == id {
            self.shown = target.clone();
            target.update(cx, |state, cx| {
                state.set_shown(true);
                cx.emit(AppEvent::Status);
                cx.notify();
            });
            cx.set_global(AppHandle(target.clone()));
            if let Some(center) = crate::views::shell::notification_center(cx) {
                center.update(cx, |center, cx| center.show(&target, cx));
            }
            cx.emit(LoadedAccountsEvent::Shown(target));
            cx.notify();
        }
    }
}
