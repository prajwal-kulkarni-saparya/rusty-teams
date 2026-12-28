use std::collections::HashSet;
use std::fmt::Write as _;

use app_base::downloads;
use chrono::{DateTime, Duration, Local, NaiveDate, TimeZone, Utc};
use gpui_kit::component::button::{Button, ButtonVariants as _};
use gpui_kit::component::checkbox::Checkbox;
use gpui_kit::component::dialog::{Dialog, DialogFooter};
use gpui_kit::component::input::{Input, InputEvent, InputState};
use gpui_kit::component::scroll::ScrollableElement as _;
use gpui_kit::component::{WindowExt as _, h_flex, v_flex};
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::*;
use store::{MemberRecord, MessageRecord};

use crate::app_state::AppState;
use crate::i18n::tr;
use crate::theme;

const DIALOG_WIDTH: f32 = 440.;
const MEMBERS_MAX_HEIGHT: f32 = 160.;

#[derive(Clone)]
struct MemberOption {
    user_id: Option<String>,
    display_name: String,
    selected: bool,
}

pub struct ExportChatForm {
    state: Entity<AppState>,
    chat_id: String,
    chat_title: String,
    is_group: bool,
    start_input: Entity<InputState>,
    end_input: Entity<InputState>,
    everyone: bool,
    members: Vec<MemberOption>,
    error: Option<String>,
    _subscriptions: [Subscription; 2],
}

impl ExportChatForm {
    fn new(
        state: Entity<AppState>,
        chat_id: String,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Self {
        let today = Local::now().date_naive();
        let month_ago = today - Duration::days(30);

        let start_input = cx.new(|cx| {
            InputState::new(window, cx)
                .placeholder("YYYY-MM-DD")
                .default_value(month_ago.format("%Y-%m-%d").to_string())
        });
        let end_input = cx.new(|cx| {
            InputState::new(window, cx)
                .placeholder("YYYY-MM-DD")
                .default_value(today.format("%Y-%m-%d").to_string())
        });

        let start_sub = cx.subscribe_in(&start_input, window, Self::on_input_event);
        let end_sub = cx.subscribe_in(&end_input, window, Self::on_input_event);

        let (chat_title, is_group, members) = {
            let app = state.read(cx);
            let chat = app.sidebar.chats.iter().find(|c| c.id == chat_id);
            let title = chat
                .map(|c| c.title.clone())
                .filter(|t| !t.is_empty())
                .unwrap_or_else(|| "Chat".to_owned());
            let group = chat.is_some_and(|c| c.kind != "oneOnOne" || c.members.len() > 2);
            let member_options = if group {
                collect_members(chat.map(|c| c.members.as_slice()).unwrap_or(&[]))
            } else {
                Vec::new()
            };
            (title, group, member_options)
        };

        ExportChatForm {
            state,
            chat_id,
            chat_title,
            is_group,
            start_input,
            end_input,
            everyone: true,
            members,
            error: None,
            _subscriptions: [start_sub, end_sub],
        }
    }

    fn on_input_event(
        &mut self,
        _: &Entity<InputState>,
        event: &InputEvent,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if matches!(event, InputEvent::Change) && self.error.is_some() {
            self.error = None;
            cx.notify();
        }
        if matches!(event, InputEvent::PressEnter { .. }) {
            self.submit(window, cx);
        }
    }

    fn submit(&mut self, window: &mut Window, cx: &mut Context<Self>) -> bool {
        let start_raw = self.start_input.read(cx).value().to_string();
        let end_raw = self.end_input.read(cx).value().to_string();
        let (from_utc, to_utc) = match parse_date_range(&start_raw, &end_raw) {
            Ok(range) => range,
            Err(message) => {
                self.error = Some(message);
                cx.notify();
                return false;
            }
        };

        if self.is_group && !self.everyone && !self.members.iter().any(|m| m.selected) {
            self.error = Some("Select at least one member or choose Everyone.".to_owned());
            cx.notify();
            return false;
        }

        let app = self.state.read(cx);
        let account_label = app
            .account
            .name()
            .map(str::to_owned)
            .unwrap_or_else(|| "Primary".to_owned());
        let messages = match app.store.messages_between(&self.chat_id, from_utc, to_utc) {
            Ok(messages) => messages,
            Err(error) => {
                self.error = Some(format!("Failed to read messages: {error}"));
                cx.notify();
                return false;
            }
        };

        let selected_members: Vec<&MemberOption> = if !self.is_group || self.everyone {
            Vec::new()
        } else {
            self.members.iter().filter(|m| m.selected).collect()
        };

        let filtered: Vec<&MessageRecord> = messages
            .iter()
            .filter(|msg| message_matches_members(msg, &selected_members))
            .collect();

        let filter_label = if !self.is_group || self.everyone {
            "Everyone".to_owned()
        } else {
            selected_members
                .iter()
                .map(|m| m.display_name.as_str())
                .collect::<Vec<_>>()
                .join(", ")
        };

        let text = format_export_txt(
            &self.chat_title,
            &account_label,
            start_raw.trim(),
            end_raw.trim(),
            &filter_label,
            &filtered,
        );
        let count = filtered.len();
        let filename = default_export_filename(&self.chat_title, start_raw.trim(), end_raw.trim());
        let directory = downloads::downloads_directory();
        let receiver = cx.prompt_for_new_path(&directory, Some(&filename));
        let state = self.state.clone();

        cx.spawn(async move |_, cx| {
            if let Ok(Ok(Some(target))) = receiver.await {
                let result = std::fs::write(&target, text.as_bytes());
                cx.update(|cx| {
                    state.update(cx, |state, cx| match result {
                        Ok(()) => state.raise_notice(
                            format!("Exported {count} messages to {}", target.display()),
                            None,
                            cx,
                        ),
                        Err(error) => {
                            state.raise_notice(format!("Export failed: {error}"), None, cx)
                        }
                    });
                });
            }
        })
        .detach();

        window.close_dialog(cx);
        true
    }
}

impl Render for ExportChatForm {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let error = self.error.clone();
        let is_group = self.is_group;
        let everyone = self.everyone;

        v_flex()
            .gap(px(12.))
            .child(
                div()
                    .text_size(px(12.))
                    .text_color(theme::text_soft())
                    .child(format!("Chat: {}", self.chat_title)),
            )
            .child(
                h_flex()
                    .gap(px(10.))
                    .child(
                        v_flex()
                            .flex_1()
                            .gap(px(4.))
                            .child(
                                div()
                                    .text_size(px(12.))
                                    .font_weight(FontWeight::MEDIUM)
                                    .text_color(theme::text())
                                    .child("Start date (YYYY-MM-DD)"),
                            )
                            .child(Input::new(&self.start_input)),
                    )
                    .child(
                        v_flex()
                            .flex_1()
                            .gap(px(4.))
                            .child(
                                div()
                                    .text_size(px(12.))
                                    .font_weight(FontWeight::MEDIUM)
                                    .text_color(theme::text())
                                    .child("End date (YYYY-MM-DD)"),
                            )
                            .child(Input::new(&self.end_input)),
                    ),
            )
            .when(is_group, |column| {
                let member_rows: Vec<AnyElement> = self
                    .members
                    .iter()
                    .enumerate()
                    .map(|(index, member)| {
                        let label = member.display_name.clone();
                        let checked = everyone || member.selected;
                        Checkbox::new(SharedString::from(format!("export-member-{index}")))
                            .label(label)
                            .checked(checked)
                            .on_click(cx.listener(move |this, is_checked: &bool, _, cx| {
                                if this.everyone {
                                    this.everyone = false;
                                    for item in &mut this.members {
                                        item.selected = false;
                                    }
                                    if let Some(item) = this.members.get_mut(index) {
                                        item.selected = true;
                                    }
                                } else if let Some(item) = this.members.get_mut(index) {
                                    item.selected = *is_checked;
                                }
                                this.error = None;
                                cx.notify();
                            }))
                            .into_any_element()
                    })
                    .collect();

                column.child(
                    v_flex()
                        .gap(px(6.))
                        .child(
                            div()
                                .text_size(px(12.))
                                .font_weight(FontWeight::MEDIUM)
                                .text_color(theme::text())
                                .child("Members"),
                        )
                        .child(
                            Checkbox::new("export-members-everyone")
                                .label("Everyone")
                                .checked(everyone)
                                .on_click(cx.listener(|this, is_checked: &bool, _, cx| {
                                    this.everyone = *is_checked;
                                    for item in &mut this.members {
                                        item.selected = *is_checked;
                                    }
                                    this.error = None;
                                    cx.notify();
                                })),
                        )
                        .when(!member_rows.is_empty(), |box_col| {
                            box_col.child(
                                v_flex()
                                    .max_h(px(MEMBERS_MAX_HEIGHT))
                                    .overflow_y_scrollbar()
                                    .pl(px(8.))
                                    .gap(px(4.))
                                    .children(member_rows),
                            )
                        }),
                )
            })
            .when_some(error, |column, message| {
                column.child(
                    div()
                        .text_size(px(12.))
                        .text_color(theme::red())
                        .child(message),
                )
            })
    }
}

pub fn open_export_chat_dialog(
    state: Entity<AppState>,
    chat_id: String,
    window: &mut Window,
    cx: &mut App,
) {
    let form = cx.new(|cx| ExportChatForm::new(state, chat_id, window, cx));
    let start_field = form.read(cx).start_input.clone();

    window.open_dialog(cx, move |dialog: Dialog, _, _| {
        let submit_form = form.clone();
        let footer = DialogFooter::new()
            .child(
                Button::new("export-chat-cancel")
                    .label(tr("common.cancel"))
                    .on_click(|_, window, cx| window.close_dialog(cx)),
            )
            .child(
                Button::new("export-chat-confirm")
                    .primary()
                    .label("Export .txt")
                    .on_click(move |_, window, cx| {
                        submit_form.update(cx, |form, cx| {
                            form.submit(window, cx);
                        });
                    }),
            );
        dialog
            .title("Export Chat")
            .w(px(DIALOG_WIDTH))
            .child(form.clone())
            .footer(footer)
    });

    window.defer(cx, move |window, cx| {
        start_field.update(cx, |input, cx| input.focus(window, cx));
    });
}

fn collect_members(raw: &[MemberRecord]) -> Vec<MemberOption> {
    let mut seen = HashSet::new();
    let mut out = Vec::new();
    for member in raw {
        let name = member.display_name.trim();
        if name.is_empty() {
            continue;
        }
        let key = member
            .user_id
            .as_deref()
            .map(str::to_ascii_lowercase)
            .unwrap_or_else(|| name.to_ascii_lowercase());
        if seen.insert(key) {
            out.push(MemberOption {
                user_id: member.user_id.clone(),
                display_name: name.to_owned(),
                selected: true,
            });
        }
    }
    out.sort_by(|a, b| {
        a.display_name
            .to_ascii_lowercase()
            .cmp(&b.display_name.to_ascii_lowercase())
    });
    out
}

pub fn parse_date_range(start: &str, end: &str) -> Result<(DateTime<Utc>, DateTime<Utc>), String> {
    let start_date = NaiveDate::parse_from_str(start.trim(), "%Y-%m-%d")
        .map_err(|_| "Enter a valid start date (YYYY-MM-DD).".to_owned())?;
    let end_date = NaiveDate::parse_from_str(end.trim(), "%Y-%m-%d")
        .map_err(|_| "Enter a valid end date (YYYY-MM-DD).".to_owned())?;
    if start_date > end_date {
        return Err("Start date must be on or before end date.".to_owned());
    }
    let start_local = start_date
        .and_hms_opt(0, 0, 0)
        .and_then(|dt| Local.from_local_datetime(&dt).earliest())
        .ok_or_else(|| "Invalid start date.".to_owned())?;
    let end_local = end_date
        .and_hms_opt(23, 59, 59)
        .and_then(|dt| Local.from_local_datetime(&dt).latest())
        .ok_or_else(|| "Invalid end date.".to_owned())?;
    Ok((
        start_local.with_timezone(&Utc),
        end_local.with_timezone(&Utc) + Duration::milliseconds(999),
    ))
}

fn message_matches_members(msg: &MessageRecord, selected: &[&MemberOption]) -> bool {
    if selected.is_empty() {
        return true;
    }
    selected.iter().any(|member| {
        if let (Some(mid), Some(sid)) = (&member.user_id, &msg.sender_id)
            && mid.eq_ignore_ascii_case(sid)
        {
            return true;
        }
        msg.sender_name
            .as_deref()
            .is_some_and(|name| name.trim().eq_ignore_ascii_case(&member.display_name))
    })
}

pub fn format_export_txt(
    chat_title: &str,
    account_label: &str,
    start_date: &str,
    end_date: &str,
    filter_label: &str,
    messages: &[&MessageRecord],
) -> String {
    let mut out = String::new();
    let exported_at = Local::now().format("%Y-%m-%d %H:%M:%S");
    let _ = writeln!(
        out,
        "============================================================"
    );
    let _ = writeln!(out, "Chat: {chat_title}");
    let _ = writeln!(out, "Account: {account_label}");
    let _ = writeln!(out, "Date range: {start_date} to {end_date}");
    let _ = writeln!(out, "Filter: {filter_label}");
    let _ = writeln!(out, "Exported: {exported_at}");
    let _ = writeln!(out, "Messages: {}", messages.len());
    let _ = writeln!(
        out,
        "============================================================\n"
    );

    for msg in messages {
        let timestamp = msg
            .created_at
            .with_timezone(&Local)
            .format("%Y-%m-%d %H:%M:%S");
        let sender = msg
            .sender_name
            .as_deref()
            .filter(|s| !s.trim().is_empty())
            .unwrap_or("Unknown");
        let edited = if msg.edited_at.is_some() {
            " (edited)"
        } else {
            ""
        };
        let _ = writeln!(out, "[{timestamp}] {sender}{edited}:");
        if let Some(subject) = msg.subject.as_deref().filter(|s| !s.trim().is_empty()) {
            let _ = writeln!(out, "Subject: {subject}");
        }
        if msg.deleted {
            let _ = writeln!(out, "[Message deleted]");
        } else {
            let body = html_to_plain_text(&msg.body_html);
            if !body.is_empty() {
                let _ = writeln!(out, "{body}");
            }
            for attachment in attachment_names(&msg.attachments_json) {
                let _ = writeln!(out, "[Attachment: {attachment}]");
            }
        }
        let _ = writeln!(out);
    }
    out
}

fn attachment_names(attachments_json: &str) -> Vec<String> {
    let Ok(serde_json::Value::Array(items)) = serde_json::from_str(attachments_json) else {
        return Vec::new();
    };
    items
        .into_iter()
        .filter_map(|item| {
            item.get("name")
                .and_then(|v| v.as_str())
                .map(str::to_owned)
        })
        .collect()
}

pub fn html_to_plain_text(html: &str) -> String {
    let mut with_breaks = html
        .replace("<br>", "\n")
        .replace("<br/>", "\n")
        .replace("<br />", "\n")
        .replace("</p>", "\n")
        .replace("</div>", "\n")
        .replace("</li>", "\n");
    // Strip tags
    let mut stripped = String::with_capacity(with_breaks.len());
    let mut in_tag = false;
    for ch in with_breaks.drain(..) {
        match ch {
            '<' => in_tag = true,
            '>' => in_tag = false,
            _ if !in_tag => stripped.push(ch),
            _ => {}
        }
    }
    let decoded = stripped
        .replace("&nbsp;", " ")
        .replace("&amp;", "&")
        .replace("&lt;", "<")
        .replace("&gt;", ">")
        .replace("&quot;", "\"")
        .replace("&#39;", "'")
        .replace("&#x27;", "'");
    decoded
        .lines()
        .map(str::trim_end)
        .collect::<Vec<_>>()
        .join("\n")
        .trim()
        .to_owned()
}

fn default_export_filename(chat_title: &str, start: &str, end: &str) -> String {
    let safe_title: String = chat_title
        .chars()
        .map(|c| {
            if c.is_ascii_alphanumeric() || c == '-' || c == '_' {
                c
            } else {
                '_'
            }
        })
        .collect();
    let trimmed = safe_title.trim_matches('_');
    let base = if trimmed.is_empty() { "chat" } else { trimmed };
    format!("{base}_{start}_to_{end}.txt")
}

#[cfg(test)]
mod tests {
    use store::MessageRecord;

    use super::{
        MemberOption, format_export_txt, html_to_plain_text, message_matches_members,
        parse_date_range,
    };

    #[test]
    fn parses_valid_and_invalid_date_ranges() {
        let (from, to) = parse_date_range("2026-12-01", "2026-12-22").unwrap();
        assert!(from < to);
        assert!(parse_date_range("2026-12-22", "2026-12-01").is_err());
        assert!(parse_date_range("bad-date", "2026-12-22").is_err());
    }

    #[test]
    fn converts_html_and_filters_group_members() {
        assert_eq!(
            html_to_plain_text("<p>Hello &amp; welcome<br/>Line 2</p>"),
            "Hello & welcome\nLine 2"
        );

        let alice = MemberOption {
            user_id: Some("u1".into()),
            display_name: "Alice".into(),
            selected: true,
        };
        let msg_alice = MessageRecord {
            sender_id: Some("u1".into()),
            sender_name: Some("Alice".into()),
            body_html: "<p>Hi team</p>".into(),
            ..Default::default()
        };
        let msg_bob = MessageRecord {
            sender_id: Some("u2".into()),
            sender_name: Some("Bob".into()),
            body_html: "<p>Hey</p>".into(),
            ..Default::default()
        };

        assert!(message_matches_members(&msg_alice, &[&alice]));
        assert!(!message_matches_members(&msg_bob, &[&alice]));
        assert!(message_matches_members(&msg_bob, &[]));

        let txt = format_export_txt(
            "Project Sync",
            "Primary",
            "2026-12-01",
            "2026-12-22",
            "Alice",
            &[&msg_alice],
        );
        assert!(txt.contains("Chat: Project Sync"));
        assert!(txt.contains("Alice:"));
        assert!(txt.contains("Hi team"));
    }
}
