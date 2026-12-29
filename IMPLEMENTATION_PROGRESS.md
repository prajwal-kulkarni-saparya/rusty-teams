# Implementation Progress & QA Audit — `feat/issue-resolution-20`

**Branch**: `feat/issue-resolution-20`  
**Pushed HEAD**: `ebd610b` + Windows Installer pending push (tags `v0.11.11` and `v0.11.12` preserved; no release published)  
**Latest CI Runs (`800e1af`)**:
- `Build` (`52331121099`): **PASSED** (`success` on `Linux`, `Windows`, `Windows ARM64`; `macOS` skipped; `Release` skipped)
- `Test` (`52331121154`): **FAILED** (`Linux` & `Windows` failed at `Tests` (`cargo test`); `Code changed` & `PR gate rules` passed)
- **Additional Post-Audit Changes**:
  - `ebd610b`: Fixed persistent startup re-login prompt in `crates/app/src/account_session.rs` (`login_hint` only sent on initial sign-in before `me_email` is saved).
  - Windows Inno Setup installer added (`packaging/windows/saparya-teams.iss` + `.github/workflows/build.yml`): builds standalone `Saparya-Teams-<version>-windows-amd64-setup.exe` (`PrivilegesRequired=lowest`, installs to `{localappdata}\Programs\Saparya Teams\Saparya Teams.exe`, preserves `%LOCALAPPDATA%\rusty-teams` session data, and keeps bare `Saparya-Teams-<version>-windows-amd64.exe` for in-app GitHub self-updates).

---

## 1. Honest Audit of All 20 Issues

### Implemented / Modified in This Cycle
| # | Issue | Commits | Status |
|---|---|---|---|
| 01 | Screen-sharing notification suppression | `179e44a`, `35282a3`, `b170e81` | Implemented, pending CI & manual verification |
| 02 | Unread counts beside account tags | `179e44a`, `35282a3` | Implemented, pending CI & manual verification |
| 03 | Account-specific themes | `179e44a`, `35282a3` | Implemented, pending CI & manual verification |
| 04 | Notification navigation & duplicate windows | `a9b531b` | Implemented, pending CI & manual verification |
| 05 | Switch Account functionality | `6ec8ca9` | Implemented, pending CI & manual verification |
| 06 | Cancel during account addition | `a6bf7b5` | Implemented, pending CI & manual verification |
| 07 | Repeated Microsoft sign-in prompts | `301b64f`, `211cb99` | Implemented, pending CI & manual verification |
| 09 | Custom chat groups | `179e44a`, `35282a3` | Implemented, pending CI & manual verification |
| 10 | Fix Favorites & section movement | `179e44a` | Implemented, pending CI & manual verification |
| 11 | Double-click to open chat in new window | `179e44a`, `a9b531b` | Implemented, pending CI & manual verification |
| 15 | Incoming call window (all accounts) | `f08f9a9` | Implemented, pending CI & manual verification |
| 16 | End Call & visible call status | `0c02aea` | Implemented, pending CI & manual verification |
| 17 | Presenting & cross-account call status | `0c02aea` | Implemented, pending CI & manual verification |
| 18 | Meeting participant count visibility | `b6fdb3b` | Implemented, pending CI & manual verification |
| 19 | Open received documents with desktop apps | `4d4afe9`, `b170e81` | Implemented, pending CI & manual verification |
| 20 | Cross-account file attachment guard | `eea56fc` | Implemented, pending CI & manual verification |

### Investigated / Already Present in Codebase
| # | Issue | Finding | Status |
|---|---|---|---|
| 08 | Account names, logos & external identification | Domain-default naming + `Option 1C` icon applied (`f0c9d7b`); `External` badge across `saparya.co.in` ↔ `neoapps.biz` is genuine M365 cross-tenant classification. | Implemented / verified by inspection, pending manual verification |
| 12 | Right-click Open in New Window | Existing **Pop out chat** menu item in `chat_menu.rs` calls `chat_pop_out::pop_out_chat` (now isolated by `(EntityId, String)`). | Implemented / reused, pending manual verification |
| 13 | Last-message previews | Controlled per-account by Teams server setting `hasUserEnabledMessagePreviews` (`chatsvc/src/settings.rs`) and toggled via Chat `...` → **Show message previews**. | Investigated / existing behaviour verified |
| 14 | Secondary-window controls | Single-window `LoadedAccounts` (`5b2ef68`) unifies rail, pills, and settings across all accounts; popped-out single-chat windows intentionally omit the sidebar. | Resolved via single-window architecture |

---

## 2. Reproducible Manual Test Cases (Requires Live M365 Accounts)
1. **Multi-Account Isolation & Cancel (Issues 06, 07, 08)**: Click `+` → enter email → click **Cancel** (verify account is removed and returns to previous account). Click `+` again → sign into second tenant → verify separate chats, no stuck `"Sign-in required"` banner, and domain label appears.
2. **Unread Counts & Notifications (Issues 02, 04)**: Switch to Account A, receive a message on Account B → verify `(1)` on Account B pill; click the notification → verify app switches to Account B and selects the exact chat (or focuses existing popped-out window without duplicates).
3. **Screen-Share Suppression (Issue 01)**: Start screen sharing in Zoom / Google Meet / Teams → send a message and place a call to Saparya Teams → verify toast & ringtone are suppressed while messages/calls are still recorded; stop sharing → verify notifications resume.
4. **Custom Groups & Favorites (Issues 09, 10)**: Click **Create Group** (folder icon) in Chat header → create group → drag a chat into **Favorites** and use right-click → **Move to section** → verify immediate move and persistence after restart.
5. **Themes & Pop-Out Windows (Issues 03, 11, 12)**: Set Account A = Light, Account B = Dark in **Settings → General → Accounts** → switch accounts and verify immediate theme change; double-click a chat and use right-click **Pop out chat** → verify no duplicate windows.
6. **Incoming Call, End Call, Presenting, Participants (Issues 15–18)**: Receive a call on Secondary account → verify incoming call card appears and **Accept** switches to that account; verify title bar shows `In a call · <account>` / `Presenting · <account>` and **End Call** hangs up the right account; check **People** toolbar badge count.
7. **Desktop Open & Attachments (Issues 19, 20)**: Download a `.pdf`/`.docx` → click **Open with Desktop App** (`ExternalLink` accent button) → verify OS default app opens; verify intra-tenant chat allows upload while genuine cross-tenant chat preserves restriction.
