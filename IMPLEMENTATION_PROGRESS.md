# Implementation Progress — 20-Issue Register

**Branch**: `feat/issue-resolution-20`  
**Base**: `feat/in-app-multi-account` (`35282a3`, preserving `v0.11.11` and `v0.11.12` tags)  
**Last Updated**: 2026-12-28

## CI Fix (Pre-Issue)
- **`db66525`**: Synced 16 workspace crate versions in `Cargo.lock` from `0.11.0` to `0.11.12` to resolve `--locked` build failure on Linux (`cargo build -p app --release --locked`).

## 20-Issue Register Status

| # | Issue | Commit | Status |
|---|---|---|---|
| 01 | Screen-sharing notification suppression | `179e44a`, `35282a3` | Implemented, pending CI & manual verification |
| 02 | Unread counts beside account tags | `179e44a`, `35282a3` | Implemented, pending CI & manual verification |
| 03 | Account-specific themes | `179e44a`, `35282a3` | Implemented, pending CI & manual verification |
| 04 | Notification navigation and duplicate windows | `a9b531b` | Implemented, pending CI & manual verification |
| 05 | Switch Account functionality | `6ec8ca9` | Implemented, pending CI & manual verification |
| 06 | Cancel during account addition | `a6bf7b5` | Implemented, pending CI & manual verification |
| 07 | Repeated Microsoft authentication prompts | `211cb99` | Implemented, pending CI & manual verification |
| 08 | Account names, logos and external identification | `f0c9d7b`, verified | Implemented / verified (genuine cross-tenant External badge) |
| 09 | Custom chat groups | `179e44a`, `35282a3` | Implemented, pending CI & manual verification |
| 10 | Fix Favorites and section movement | `179e44a` | Implemented, pending CI & manual verification |
| 11 | Double-click to open chat in a new window | `179e44a`, `a9b531b` | Implemented, pending CI & manual verification |
| 12 | Right-click Open in New Window | `chat_menu.rs` (`pop_out_chat`) | Implemented (existing `Pop out chat` + `(EntityId, String)` isolation), pending manual verification |
| 13 | Last-message previews | `chatsvc/settings.rs`, `sidebar.rs` | Investigated (`hasUserEnabledMessagePreviews` per-account server setting + Chat `...` toggle) |
| 14 | Secondary-window controls | `loaded_accounts.rs` | Resolved via single-window `LoadedAccounts` |
| 15 | Incoming call window | `f08f9a9` | Implemented, pending CI & manual verification |
| 16 | End Call and visible call status | `0c02aea` | Implemented, pending CI & manual verification |
| 17 | Presenting and cross-account call status | `0c02aea` | Implemented, pending CI & manual verification |
| 18 | Meeting participant visibility | `b6fdb3b` | Implemented, pending CI & manual verification |
| 19 | Open received documents with desktop applications | `4d4afe9` | Implemented, pending CI & manual verification |
| 20 | Correct file attachment handling between connected accounts | `eea56fc` | Implemented, pending CI & manual verification |
