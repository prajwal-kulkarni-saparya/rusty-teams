use app_base::accounts_registry::{self, AccountEntry};
use gpui_kit::component::button::Button;
use gpui_kit::component::input::{Input, InputEvent, InputState};
use gpui_kit::component::{h_flex, v_flex};
use gpui_kit::*;

use super::rows::{caption, control_row};
use crate::app_state::AppState;

/// Interactive multi-account management section shown in Settings -> General.
/// Supports inline rename, accent color cycling, opening, removing, and adding named accounts.
pub struct AccountsView {
    app: Entity<AppState>,
    new_account_input: Entity<InputState>,
    editing: Option<(Option<String>, Entity<InputState>)>,
    _subscriptions: Vec<Subscription>,
}

impl AccountsView {
    pub fn new(app: Entity<AppState>, window: &mut Window, cx: &mut Context<Self>) -> Self {
        let new_account_input =
            cx.new(|cx| InputState::new(window, cx).placeholder("Account name (e.g. Work, Ravi)"));
        let add_sub = cx.subscribe_in(
            &new_account_input,
            window,
            |this, _, event: &InputEvent, window, cx| {
                if matches!(event, InputEvent::PressEnter { .. }) {
                    this.add_from_input(window, cx);
                }
            },
        );
        AccountsView {
            app,
            new_account_input,
            editing: None,
            _subscriptions: vec![add_sub],
        }
    }

    fn start_rename(
        &mut self,
        id: Option<String>,
        current_name: String,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let input = cx.new(|cx| {
            InputState::new(window, cx)
                .placeholder("Display name")
                .default_value(current_name)
        });
        let sub = cx.subscribe_in(&input, window, |this, _, event: &InputEvent, _, cx| {
            if matches!(event, InputEvent::PressEnter { .. }) {
                this.commit_rename(cx);
            }
        });
        input.update(cx, |state, cx| state.focus(window, cx));
        // Keep only the permanent new_account_input subscription + active rename subscription.
        self._subscriptions.truncate(1);
        self._subscriptions.push(sub);
        self.editing = Some((id, input));
        cx.notify();
    }

    fn commit_rename(&mut self, cx: &mut Context<Self>) {
        if let Some((id, input)) = self.editing.take() {
            let new_name = input.read(cx).value().to_string();
            let mut reg = accounts_registry::load();
            if reg.rename_account(id.as_deref(), &new_name).is_ok() {
                let _ = accounts_registry::save(&reg);
                self.app.update(cx, |_, cx| cx.notify());
            }
        }
        self._subscriptions.truncate(1);
        cx.notify();
    }

    fn cancel_rename(&mut self, cx: &mut Context<Self>) {
        self.editing = None;
        self._subscriptions.truncate(1);
        cx.notify();
    }

    fn add_from_input(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let name = self.new_account_input.read(cx).value().to_string();
        let mut reg = accounts_registry::load();
        if let Ok(entry) = reg.add_account(&name) {
            if accounts_registry::save(&reg).is_ok() {
                self.new_account_input
                    .update(cx, |state, cx| state.set_value("", window, cx));
                crate::loaded_accounts::switch(entry.id, cx);
                self.app.update(cx, |_, cx| cx.notify());
            }
        }
        cx.notify();
    }

    fn render_row(
        &self,
        index: usize,
        entry: AccountEntry,
        current_id: Option<&str>,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let active = entry.matches(current_id);
        let is_editing = self
            .editing
            .as_ref()
            .is_some_and(|(edit_id, _)| edit_id.as_deref() == entry.id.as_deref());

        let detail = match (&entry.id, active) {
            (None, true) => "Default account · Current window".to_owned(),
            (None, false) => "Default account".to_owned(),
            (Some(id), true) => format!("--account {id} · Current window"),
            (Some(id), false) => format!("--account {id}"),
        };

        let color_id = entry.id.clone();
        let color_app = self.app.clone();
        let dot = div()
            .id(SharedString::from(format!("settings-account-color-{index}")))
            .flex_none()
            .size(px(14.))
            .rounded_full()
            .cursor_pointer()
            .bg(rgb(entry.color))
            .on_click(cx.listener(move |_, _, _, cx| {
                let mut reg = accounts_registry::load();
                if reg.cycle_color(color_id.as_deref()).is_some() {
                    let _ = accounts_registry::save(&reg);
                    color_app.update(cx, |_, cx| cx.notify());
                }
                cx.notify();
            }));

        if is_editing && let Some((_, input)) = self.editing.as_ref() {
            let controls = h_flex()
                .gap(px(6.))
                .items_center()
                .child(dot)
                .child(div().w(px(160.)).child(Input::new(input)))
                .child(
                    Button::new(SharedString::from(format!("settings-account-save-{index}")))
                        .label("Save")
                        .on_click(cx.listener(|this, _, _, cx| this.commit_rename(cx))),
                )
                .child(
                    Button::new(SharedString::from(format!(
                        "settings-account-cancel-{index}"
                    )))
                    .label("Cancel")
                    .on_click(cx.listener(|this, _, _, cx| this.cancel_rename(cx))),
                );
            return control_row(entry.display_name, detail, controls).into_any_element();
        }

        let rename_id = entry.id.clone();
        let rename_name = entry.display_name.clone();
        let theme_id = entry.id.clone();
        let current_theme = crate::active_appearance::effective_account_theme(theme_id.as_deref(), cx);
        let (theme_label, next_theme) = match current_theme {
            crate::appearance::ThemeChoice::FollowOperatingSystem => {
                ("Theme: System", crate::appearance::ThemeChoice::Light)
            }
            crate::appearance::ThemeChoice::Light => {
                ("Theme: Light", crate::appearance::ThemeChoice::Dark)
            }
            crate::appearance::ThemeChoice::Dark => {
                ("Theme: Dark", crate::appearance::ThemeChoice::HighContrast)
            }
            crate::appearance::ThemeChoice::HighContrast => (
                "Theme: Contrast",
                crate::appearance::ThemeChoice::FollowOperatingSystem,
            ),
        };
        let mut controls = h_flex()
            .gap(px(6.))
            .items_center()
            .child(dot)
            .child(
                Button::new(SharedString::from(format!(
                    "settings-account-rename-{index}"
                )))
                .label("Rename")
                .on_click(cx.listener(move |this, _, window, cx| {
                    this.start_rename(rename_id.clone(), rename_name.clone(), window, cx);
                })),
            )
            .child(
                Button::new(SharedString::from(format!(
                    "settings-account-theme-{index}"
                )))
                .label(theme_label)
                .on_click(cx.listener(move |_, _, _, cx| {
                    crate::active_appearance::set_account_theme(theme_id.as_deref(), next_theme, cx);
                    cx.notify();
                })),
            );

        if !active {
            let launch_id = entry.id.clone();
            controls = controls.child(
                Button::new(SharedString::from(format!("settings-account-open-{index}")))
                    .label("Switch")
                    .on_click(move |_, _, cx| {
                        crate::loaded_accounts::switch(launch_id.clone(), cx);
                    }),
            );
            if let Some(remove_id) = entry.id.clone() {
                let remove_app = self.app.clone();
                controls = controls.child(
                    Button::new(SharedString::from(format!(
                        "settings-account-remove-{index}"
                    )))
                    .label("Remove")
                    .on_click(cx.listener(move |_, _, _, cx| {
                        let mut reg = accounts_registry::load();
                        if reg.remove_account(&remove_id) {
                            let _ = accounts_registry::save(&reg);
                            remove_app.update(cx, |_, cx| cx.notify());
                        }
                        cx.notify();
                    })),
                );
            }
        }

        control_row(entry.display_name, detail, controls).into_any_element()
    }
}

impl Render for AccountsView {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let registry = accounts_registry::load();
        let current_id = self.app.read(cx).account.name().map(str::to_owned);
        let rows: Vec<AnyElement> = registry
            .accounts
            .into_iter()
            .enumerate()
            .map(|(index, entry)| self.render_row(index, entry, current_id.as_deref(), cx))
            .collect();

        let add_controls = h_flex()
            .gap(px(8.))
            .items_center()
            .child(div().w(px(190.)).child(Input::new(&self.new_account_input)))
            .child(
                Button::new("settings-account-add")
                    .label("Add account")
                    .on_click(cx.listener(|this, _, window, cx| this.add_from_input(window, cx))),
            );

        v_flex()
            .w_full()
            .child(caption("Accounts"))
            .children(rows)
            .child(control_row(
                "Add Microsoft account",
                "Switches this window to sign in and saves the account to your shared list.",
                add_controls,
            ))
    }
}
