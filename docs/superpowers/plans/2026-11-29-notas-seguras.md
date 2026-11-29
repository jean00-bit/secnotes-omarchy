# Notas Seguras Implementation Plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:subagent-driven-development (recommended) or superpowers:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking.

**Goal:** Encrypted sticky-notes desktop app for Omarchy (Hyprland): one encrypted file per note in a user-chosen folder, password-only access, floating note windows.

**Architecture:** Tauri 2 app. The Rust core (`src-tauri/src/`) owns crypto, the vault/note file format, the folder scan and watch, conflict detection, HTML sanitizing, local per-PC state, Hyprland integration and lock detection. It has pure, unit-tested modules plus a thin layer of Tauri commands. The frontend is vanilla HTML/CSS/JS with no bundler and three pages (`unlock.html`, `list.html`, `note.html`), served from `ui/`. Each note is its own Tauri webview window, labelled `note-<id>`.

**Tech Stack:** Rust 1.99, Tauri 2 (`tauri`, `tauri-build`, `tauri-plugin-single-instance`, `tauri-plugin-dialog`), `argon2`, `chacha20poly1305` (XChaCha20Poly1305), `rand`, `zeroize`, `ammonia`, `notify` + `notify-debouncer-mini`, `serde`/`serde_json`, `sha2`, `hex`, `libc`, `thiserror`, `tempfile` (dev). Tauri CLI via `cargo install tauri-cli --version "^2" --locked`.

**Spec:** `docs/superpowers/specs/2026-11-29-notas-seguras-design.md`

## Global Constraints

- Linux/Omarchy only in this phase. The file format must stay platform-neutral: no OS-specific paths inside notes, little-endian, UTF-8 JSON.
- No network access of any kind. Do not enable Tauri plugins that use the network. CSP: `default-src 'self'; style-src 'self' 'unsafe-inline'`.
- No note text in plaintext anywhere on disk: no logs containing note text, temp files are already ciphertext, nothing in `local.json` except ids, folder path and geometry.
- Password and keys are never written to disk. The master key lives in an `mlock`ed buffer and is zeroized on lock and on exit.
- Argon2id: memory 65536 KiB, iterations 3, parallelism 1, output 32 bytes, salt 16 random bytes.
- AEAD: XChaCha20-Poly1305, nonce 24 random bytes per write.
- Note filename: 32 lowercase hex chars + `.note`. Vault file: `cofre.json`. Temp files: `.<name>.tmp`.
- Colors: exactly 4 values, `verde`, `amarelo`, `vermelho` and `azul`. New note default: `amarelo`.
- Allowed HTML tags: `b, i, u, s, ul, li, br, div, p`. No attributes.
- Autosave debounce: 1000 ms after the last keystroke, plus a save on close.
- Bundle identifier / Wayland app id: `com.jean.notasseguras`. Binary: `notas-seguras`.
- UI language: Portuguese (pt-BR). No browser `alert/confirm/prompt`, so confirmations are in-page.
- Never delete or overwrite a file the app could not decrypt.

## Review Focus

- Wrong password on a second PC: must show "Senha incorreta" and never create a second `cofre.json` or touch notes. Test in Task 3 (`unlock_wrong_password_errors_and_leaves_folder_untouched`).
- Remote change while the note is open with unsaved edits: the local save must become a new file with the same id, never an overwrite. Test in Task 4 (`save_after_external_change_writes_conflict_copy`).
- Sync-tool artifacts in the folder (`x (1).note`, `x.note.conflict1`, `.x.tmp`, half-written files, a foreign `cofre.json` copy such as `cofre (1).json`): conflict copies must load, and the rest must be ignored without crashing or deleting anything. Test in Task 4 (`scan_handles_sync_artifacts`).
- Hostile or corrupted HTML inside a decrypted note (`<img onerror>`, `<script>`, attributes): it must be stripped before display. Test in Task 2 (`sanitize_strips_scripts_and_attributes`).
- The chosen folder disappears (Drive not mounted) at startup: the unlock screen must show a clear error and offer to choose the folder again, not crash. Test in Task 3 (`open_missing_folder_returns_folder_missing`).

---

### Task 1: Project scaffold + crypto core

**Files:**
- Create: `Cargo.toml` (workspace pointing to `src-tauri`), `src-tauri/Cargo.toml`, `src-tauri/build.rs`, `src-tauri/tauri.conf.json`, `src-tauri/capabilities/default.json`, `src-tauri/src/main.rs`, `src-tauri/src/lib.rs`, `src-tauri/src/crypto.rs`, `ui/unlock.html` (placeholder), `.gitignore`
- Test: unit tests inside `src-tauri/src/crypto.rs`

**Interfaces:**
- Produces:
  - `pub struct SecretKey` (32 bytes, `mlock` on creation, `Zeroize` + `Drop` zeroizes, `munlock` on drop, no `Debug`/`Clone` that leaks)
  - `pub fn derive_key(password: &str, salt: &[u8; 16]) -> Result<SecretKey, CryptoError>`
  - `pub fn random_key() -> SecretKey`
  - `pub fn seal(key: &SecretKey, aad: &[u8], plaintext: &[u8]) -> Vec<u8>` (returns `nonce(24) || ciphertext`)
  - `pub fn open(key: &SecretKey, aad: &[u8], sealed: &[u8]) -> Result<Vec<u8>, CryptoError>`
  - `pub enum CryptoError { Kdf, Decrypt, Malformed }`
  - `pub fn harden_process()`: sets `RLIMIT_CORE` to 0 and `prctl(PR_SET_DUMPABLE, 0)`. Called first in `main`.

- [ ] **Step 1:** `git init` in `/home/jean/Work/notas-seguras` (the spec is already there), install the Tauri CLI, and scaffold by hand. Use `frontendDist: "../ui"`, no devUrl, and no windows declared in config, because windows are created from Rust. Set identifier `com.jean.notasseguras`, product name `Notas Seguras`, and bundle targets `[]` for now.
- [ ] **Step 2: Write failing tests** in `crypto.rs`:
  - `derive_key_is_deterministic`: same password and salt give equal bytes; a different salt gives different bytes.
  - `seal_open_roundtrip`: `open(k, b"h", &seal(k, b"h", b"oi"))` equals `b"oi"`.
  - `open_with_wrong_key_fails`: returns `Err(CryptoError::Decrypt)`.
  - `open_with_wrong_aad_fails`: returns `Err(CryptoError::Decrypt)`.
  - `seal_uses_fresh_nonce`: two seals of the same input differ.
  - `open_truncated_is_malformed`: input shorter than 24 + 16 bytes returns `Err(CryptoError::Malformed)`.
- [ ] **Step 3:** Run `cargo test -p notas-seguras crypto`. Expected: FAIL (not implemented).
- [ ] **Step 4:** Implement with the Global Constraints values.
- [ ] **Step 5:** Run `cargo test -p notas-seguras crypto`. Expected: 6 passed. Run `cargo build`. Expected: builds.
- [ ] **Step 6:** Commit: `feat: scaffold tauri app and crypto core`.

### Task 2: Note model + HTML sanitizer

**Files:**
- Create: `src-tauri/src/note.rs`, `src-tauri/src/sanitize.rs`
- Test: unit tests in both files

**Interfaces:**
- Consumes: `seal`, `open` and `SecretKey` from Task 1.
- Produces:
  - `#[derive(Serialize, Deserialize, Clone)] pub enum Color { Verde, Amarelo, Vermelho, Azul }`, serialized lowercase.
  - `#[derive(Serialize, Deserialize, Clone)] pub struct Note { pub id: String, pub cor: Color, pub html: String, pub criada_em: i64, pub editada_em: i64 }` (unix ms). `id` = 32 hex chars.
  - `pub fn new_note_id() -> String`
  - `pub const NOTE_MAGIC: &[u8; 4] = b"NSN1";` The header is `NOTE_MAGIC` followed by the format version `u16` LE (= 1), and it is the AAD.
  - `pub fn encode_note(key: &SecretKey, note: &Note) -> Vec<u8>` (header followed by sealed JSON)
  - `pub fn decode_note(key: &SecretKey, bytes: &[u8]) -> Result<Note, NoteError>`. It sanitizes `html` after decrypting and rejects an `id` that is not 32 hex chars.
  - `pub fn sanitize_html(input: &str) -> String`, using `ammonia` with the allowed tags only and no attributes.
  - `pub fn preview_text(html: &str, max_chars: usize) -> String`. It strips tags, turns block boundaries and `<br>` into `\n`, and is used by the list.

- [ ] **Step 1: Write failing tests:**
  - `encode_decode_roundtrip`
  - `decode_rejects_bad_magic`
  - `decode_rejects_tampered_header`: change the version byte, and decoding must fail.
  - `sanitize_strips_scripts_and_attributes`: `<b onclick="x">a</b><script>1</script><img src=x onerror=y>` becomes `<b>a</b>`.
  - `sanitize_keeps_allowed_formatting`: `<ul><li><s>x</s></li></ul><p><u>y</u></p>` stays unchanged.
  - `preview_text_flattens`: `<div>Comprar café</div><div>leite</div>` becomes `"Comprar café\nleite"`.
  - `color_serializes_lowercase`: `Color::Vermelho` becomes `"vermelho"`.
- [ ] **Step 2:** Run `cargo test note sanitize`. Expected: FAIL.
- [ ] **Step 3:** Implement.
- [ ] **Step 4:** Run the tests. Expected: all pass.
- [ ] **Step 5:** Commit: `feat: encrypted note format and html sanitizer`.

### Task 3: Vault (cofre.json): create, unlock, errors

**Files:**
- Create: `src-tauri/src/vault.rs`
- Test: unit tests using `tempfile::TempDir`

**Interfaces:**
- Consumes: Task 1.
- Produces:
  - `cofre.json` schema: `{"formato":1,"kdf":{"alg":"argon2id","m_kib":65536,"t":3,"p":1,"salt":"<hex16>"},"chave_mestra":"<hex of seal(pw_key, b\"NSV1\", master_key)>"}`
  - `pub enum FolderState { Missing, Empty, HasVault, NotEmptyNoVault }`. `Empty` means the folder has no `cofre.json` and no `*.note`; `NotEmptyNoVault` means it has other files but no `cofre.json`, which is allowed and treated like `Empty` by the UI with a warning.
  - `pub fn folder_state(dir: &Path) -> FolderState`
  - `pub fn create_vault(dir: &Path, password: &str) -> Result<SecretKey, VaultError>`. It refuses if `cofre.json` exists and writes atomically (temp + fsync + rename).
  - `pub fn unlock_vault(dir: &Path, password: &str) -> Result<SecretKey, VaultError>`. Returns the master key.
  - `pub enum VaultError { FolderMissing, AlreadyExists, NotFound, WrongPassword, Corrupt, Io(String) }` with `Display` in pt-BR (`"Senha incorreta"`, `"Pasta não encontrada"`, ...).
  - `pub fn write_atomic(dir: &Path, name: &str, bytes: &[u8]) -> io::Result<()>`, shared by Task 4. Writes `.<name>.tmp`, then fsync, then rename, then fsync of the dir.

- [ ] **Step 1: Write failing tests:**
  - `create_then_unlock_returns_same_master_key`
  - `unlock_wrong_password_errors_and_leaves_folder_untouched`: snapshot the directory listing and bytes before and after; they must be equal, and the call returns `WrongPassword`.
  - `create_refuses_when_vault_exists`
  - `open_missing_folder_returns_folder_missing`: both `folder_state` and `unlock_vault` on a nonexistent path.
  - `vault_json_contains_no_password_or_key`: the file bytes contain neither the password nor the master key bytes, in hex or raw.
  - `write_atomic_leaves_no_tmp`
- [ ] **Step 2:** Run `cargo test vault`. Expected: FAIL.
- [ ] **Step 3:** Implement. Tests may use a cheaper Argon2 config behind `#[cfg(test)]`, but production values must match Global Constraints.
- [ ] **Step 4:** Run the tests. Expected: all pass.
- [ ] **Step 5:** Commit: `feat: vault file with wrapped master key`.

### Task 4: Store: scan, save with conflict guard, delete, watch

**Files:**
- Create: `src-tauri/src/store.rs`
- Test: unit tests with `TempDir`

**Interfaces:**
- Consumes: Tasks 1–3 (`write_atomic`, `encode_note`, `decode_note`, `new_note_id`).
- Produces:
  - `pub struct Entry { pub file: String, pub note: Note, pub hash: [u8; 32], pub conflito: bool }`. `hash` is the sha256 of the file bytes as read, and `conflito` is true when another entry shares `note.id`.
  - `pub struct ScanResult { pub entries: Vec<Entry>, pub unreadable: usize }`
  - `pub fn scan(dir: &Path, key: &SecretKey) -> ScanResult`. It considers every regular file except `cofre*.json` and dotfiles. A file counts if it decodes; otherwise it is counted in `unreadable` if its name contains `.note`, and silently ignored if not. Results are sorted by `editada_em` descending.
  - `pub enum SaveOutcome { Saved { file: String, hash: [u8; 32] }, Conflict { file: String, hash: [u8; 32] } }`
  - `pub fn save(dir: &Path, key: &SecretKey, note: &Note, file: Option<&str>, expected_hash: Option<[u8; 32]>) -> io::Result<SaveOutcome>`. If `file` is `None`, it writes `<id>.note`. If the file on disk exists and its sha256 differs from `expected_hash`, or the file is gone while `expected_hash` was `Some`, it writes `<new random 32hex>.note` holding the same `note.id` and returns `Conflict`. Otherwise it overwrites atomically and returns `Saved`.
  - `pub fn delete(dir: &Path, file: &str) -> io::Result<()>`. It rejects names containing `/`, `\` or `..`.
  - `pub fn watch(dir: &Path, on_change: impl Fn() + Send + 'static) -> notify::Result<Debouncer>`, debounced at 500 ms and ignoring `.tmp` files.

- [ ] **Step 1: Write failing tests:**
  - `save_new_then_scan_finds_it`
  - `save_after_external_change_writes_conflict_copy`: save, then overwrite the file bytes with another encoded version, then save again with the old hash. The result must be `Conflict`, both files must exist, and `scan` must show 2 entries with the same id, both with `conflito == true`.
  - `save_with_matching_hash_overwrites`
  - `scan_handles_sync_artifacts`: the folder contains `a (1).note` (a valid copy), `b.note.conflict1` (valid), `.c.note.tmp`, `junk.note` (random bytes), `cofre (1).json` and `readme.txt`. The scan must return the 2 valid notes and `unreadable == 1`, and the folder must stay unchanged.
  - `delete_rejects_path_traversal`
  - `scan_sorted_by_edited_desc`
- [ ] **Step 2:** Run `cargo test store`. Expected: FAIL.
- [ ] **Step 3:** Implement.
- [ ] **Step 4:** Run the tests. Expected: all pass.
- [ ] **Step 5:** Commit: `feat: note store with conflict-safe saves`.

### Task 5: Local per-PC state + Hyprland + lock detection

**Files:**
- Create: `src-tauri/src/local.rs`, `src-tauri/src/hypr.rs`
- Test: unit tests (pure parsing and serialization; the `hyprctl` calls themselves are tested manually in Task 7)

**Interfaces:**
- Produces:
  - `#[derive(Serialize, Deserialize, Default)] pub struct LocalState { pub pasta: Option<PathBuf>, pub abertas: BTreeMap<String /*note id*/, Geometry> }`
  - `#[derive(Serialize, Deserialize, Clone, PartialEq)] pub struct Geometry { pub workspace: String, pub monitor: String, pub x: i32, pub y: i32, pub w: i32, pub h: i32 }`
  - `pub fn local_path() -> PathBuf` (`$XDG_CONFIG_HOME/notas-seguras/local.json`, falling back to `~/.config/...`)
  - `pub fn load_local() -> LocalState`. A missing or invalid file gives the default; an invalid file is renamed to `local.json.bad`, not deleted.
  - `pub fn save_local(s: &LocalState) -> io::Result<()>` (atomic, file mode 0600)
  - `pub fn parse_clients(json: &str, title_prefix: &str) -> Vec<(String /*title*/, String /*address*/, Geometry)>`. It reads `hyprctl -j clients` output (`title`, `address`, `at`, `size`, `workspace.name`, `monitor` by id resolved via `parse_monitor_names`).
  - `pub fn parse_locked(monitors_json: &str) -> Option<bool>`. Same rule as `/usr/share/omarchy/bin/omarchy-hyprland-session-locked`: any monitor whose `solitaryBlockedBy` contains `"LOCK"` means `Some(true)`; any monitor whose blockers lack `"WORKSPACE"` means `Some(false)`; otherwise `None`.
  - `pub fn place_window(address: &str, g: &Geometry)`. It runs `hyprctl dispatch` with the Lua API. First the workspace: `hl.dsp.window.move({ window = "address:<a>", workspace = "<ws>", follow = false })`. Then position: `hl.dsp.window.move({ window = "address:<a>", x = <x>, y = <y> })`. Then size: `hl.dsp.window.resize({ window = "address:<a>", x = <w>, y = <h> })`. If a Lua call fails, it falls back to the classic dispatchers `movetoworkspacesilent`, `movewindowpixel exact` and `resizewindowpixel exact`, the way `omarchy-launch-about` does.
  - `pub fn focus_window(address: &str)`, which switches to the window's workspace (`hl.dsp.window.focus`, with `focuswindow address:` as fallback).
  - `pub fn hyprctl_json(args: &[&str]) -> Option<String>`
  - Note window titles are `notas-seguras-nota-<id>`. The list window title is `notas-seguras-lista`. `title_prefix = "notas-seguras-nota-"`.

- [ ] **Step 1: Write failing tests:**
  - `local_state_roundtrip`
  - `load_local_invalid_file_is_preserved_as_bad`
  - `parse_clients_extracts_geometry` (fixture JSON: two clients, one ours and one foreign; only ours is returned, with the correct workspace name and monitor name)
  - `parse_locked_cases`: one fixture each for locked, unlocked and undetermined.
- [ ] **Step 2:** Run `cargo test local hypr`. Expected: FAIL.
- [ ] **Step 3:** Implement.
- [ ] **Step 4:** Run the tests. Expected: all pass.
- [ ] **Step 5:** Commit: `feat: local state, hyprland placement and lock detection`.

### Task 6: App state + Tauri commands + windows

**Files:**
- Create: `src-tauri/src/app.rs` (shared state and commands)
- Modify: `src-tauri/src/lib.rs`, `src-tauri/src/main.rs`, `src-tauri/capabilities/default.json`
- Test: `cargo test app` for the pure helpers; the rest is manual in Task 7

**Interfaces:**
- Consumes: Tasks 1–5.
- Produces (Tauri commands, called from JS via `window.__TAURI__.core.invoke`; set `app.withGlobalTauri: true`):
  - `estado_inicial() -> { pasta: Option<String>, pasta_estado: "missing"|"empty"|"has_vault"|"not_empty_no_vault"|"none" }`
  - `escolher_pasta() -> Option<String>`. Native folder dialog (`tauri-plugin-dialog`); saves to `LocalState.pasta`.
  - `criar_cofre(senha: String, confirmacao: String) -> Result<(), String>`. Requires both to be equal and at least 8 characters.
  - `desbloquear(senha: String) -> Result<(), String>`. On success: stores the key, starts the watcher and the lock poller, opens the list and reopens `LocalState.abertas`, then closes the unlock window.
  - `listar() -> { notas: Vec<{ id, file, cor, preview, editada_em, conflito }>, ilegiveis: usize }` (preview = `preview_text(html, 120)`)
  - `ler_nota(file: String) -> { id, file, cor, html }`
  - `salvar_nota(file: Option<String>, id: String, cor: String, html: String) -> { file, conflito: bool }`. Sanitizes before encoding, and uses the hash cached from the last read or save of `file`.
  - `nova_nota() -> ()`. Creates a note with color `amarelo` and empty html, saves it, and opens its window in the current workspace.
  - `abrir_nota(file: String) -> ()`. If the window is already open, it calls `focus_window`; otherwise it opens the window.
  - `excluir_nota(file: String) -> ()`. Closes the window if open, deletes the file and removes the note from `abertas`.
  - `abrir_lista() -> ()`, `bloquear() -> ()`
  - Events emitted to the frontend: `notas-mudaram` (watcher fired; the list reloads, and an open note reloads only if it is not dirty), `nota-salva-conflito` ({file}).
- Behavior:
  - `main` calls `harden_process()` first. It registers `tauri-plugin-single-instance`, so a second launch calls `abrir_lista` (or focuses the unlock window if locked).
  - Windows: `unlock`, 420×360, centered, title `notas-seguras-desbloquear`. `lista`, 380×560, title `notas-seguras-lista`. `note-<id>`, default 300×300, `decorations(false)`, title `notas-seguras-nota-<id>`.
  - After a note window is created, poll `hyprctl -j clients` (up to 2 s, every 100 ms) for its address. If `abertas` has a geometry for it, call `place_window`.
  - Every 3 s while unlocked, and on note window close, read `hyprctl -j clients`, update `Geometry` for open notes in `LocalState.abertas` and save if changed. When a note window is closed by the user, remove it from `abertas`. When notes close because of a lock, keep them.
  - Lock poller: every 2 s, `parse_locked(hyprctl -j monitors)`. On transition to `Some(true)`, call `bloquear()`. `bloquear()` asks every note window to flush via a `salvar-agora` event, waiting up to 1 s for each to answer `salvo`; then it closes all windows, drops the key (zeroize), stops the watcher and opens `unlock`.
  - App exits when the last window closes, unless a lock is in progress.
  - WebKit hardening on each webview: disable spell check from JS (`spellcheck="false"` on the editor), and set the webview data directory to a per-run directory under `$XDG_RUNTIME_DIR/notas-seguras` (tmpfs) via `WebviewWindowBuilder::data_directory`, removed on exit.
- [ ] **Step 1: Write failing tests** for the pure helper `fn closed_by_user_updates_open_set(...)`, or whatever pure logic is extracted (geometry diffing: `geometry_changed(old, new) -> bool`).
- [ ] **Step 2:** Run the tests. Expected: FAIL. **Step 3:** Implement the commands and windows. **Step 4:** `cargo test` all green; `cargo tauri build --no-bundle` builds.
- [ ] **Step 5:** Commit: `feat: tauri commands, windows and lock handling`.

### Task 7: Frontend (unlock, list, note) + Omarchy install + manual test pass

**Files:**
- Create: `ui/unlock.html`, `ui/list.html`, `ui/note.html`, `ui/style.css`, `ui/unlock.js`, `ui/list.js`, `ui/note.js`, `install.sh`, `packaging/notas-seguras.desktop`, `README.md`
- Modify: `~/.config/hypr/bindings.lua` (through `install.sh`; append the block between markers `-- notas-seguras: begin` and `-- notas-seguras: end`)

**Interfaces:**
- Consumes: Task 6 commands and events.
- UI copy (pt-BR, exact):
  - Unlock, first time: title "Notas Seguras", button "Escolher pasta das notas", fields "Crie uma senha" and "Repita a senha", button "Criar". Warning text: "Se você esquecer esta senha, as notas não podem ser recuperadas."
  - Unlock, existing vault: field "Senha", button "Abrir". Errors come from `VaultError` Display. Missing folder: "Pasta não encontrada: <caminho>", with the button "Escolher outra pasta".
  - List: buttons "+ Nova nota", "Bloquear" and "⚙" (folder). Card: preview, date `dd/mm/aaaa hh:mm`, badge "conflito" when true, and a 🗑 icon. Delete confirmation inline on the card: "Excluir esta nota de vez?" with "Excluir" / "Cancelar". Unreadable notice: "N arquivo(s) não puderam ser lidos".
  - Note: top bar with `+`, 4 color dots, `☰`, `×`. The top bar is a drag region (`data-tauri-drag-region`). Body: `contenteditable` with `spellcheck="false"`. Bottom bar: B I U S • using `document.execCommand` (`bold`, `italic`, `underline`, `strikeThrough`, `insertUnorderedList`). Ctrl+B, Ctrl+I and Ctrl+U are native.
  - Colors (my call, dark text `#1f1f1f` readable on all): verde `#c8f0c0`, amarelo `#fff6a8`, vermelho `#ffc2c2`, azul `#c4e1ff`. Top bar uses a slightly darker shade of the same hue.
- `note.js`: dirty flag; debounce save at 1000 ms; save on `salvar-agora` and on window close (`onCloseRequested`: save, then close). On `notas-mudaram`, if not dirty, reload via `ler_nota`. If a save returns `conflito: true`, switch this window's `file` to the new file and show a thin banner: "Esta nota foi alterada em outro PC. As duas versões estão na lista."
- `install.sh`: runs `cargo tauri build --no-bundle`, copies `target/release/notas-seguras` to `~/.local/bin/`, installs the `.desktop` file to `~/.local/share/applications/` (Exec=notas-seguras), and appends to `~/.config/hypr/bindings.lua` if the markers are absent:
  ```lua
  -- notas-seguras: begin
  o.window("^(com\\.jean\\.notasseguras)$", { tag = "+floating-window" })
  o.bind("SUPER + N", "Notas Seguras", { launch = "notas-seguras" })
  -- notas-seguras: end
  ```
  If `o.window` with a class regex doesn't match because the Wayland app id differs, check `hyprctl -j clients` for the real `class` and use it. Then it runs `hyprctl reload` and checks that `hyprctl configerrors` is empty. Note: Omarchy's `floating-window` tag also applies `center`; when a saved geometry exists, `place_window` overrides it afterwards.
- [ ] **Step 1:** Build the three pages and the CSS.
- [ ] **Step 2:** Run `./install.sh`. Expected: no config errors; `notas-seguras` is in `~/.local/bin`.
- [ ] **Step 3: Manual test pass** (record pass or fail for each, with a screenshot via `grim` where visual):
  1. First run with a new empty folder `~/NotasTeste`: create password, list appears, `cofre.json` exists and no plaintext appears in it (`grep` the password; no match).
  2. New note, type formatted text, change color to verde: the `.note` file updates within about 1 s; `grep -r "texto digitado" ~/NotasTeste ~/.config/notas-seguras $XDG_RUNTIME_DIR/notas-seguras` gives no match.
  3. The note floats. Move it to workspace 3, resize, close the app and reopen it: the note comes back on workspace 3 at the same place and size.
  4. Super+N with the app closed opens it; with it open, it brings the list forward.
  5. Wrong password gives "Senha incorreta".
  6. Lock the screen (`omarchy system lock`): within about 2 s the notes close. Unlock: the password screen appears, and after the password the notes come back.
  7. Simulated conflict: open a note, copy its file elsewhere, edit the note, put the old copy back, edit again: banner shown, list shows 2 "conflito" cards.
  8. Delete with confirmation: the file is gone from the folder.
  9. Rename the folder while the app is closed, then open: "Pasta não encontrada" plus "Escolher outra pasta".
  10. `coredumpctl` shows no dump if the process is killed with `kill -SEGV`.
- [ ] **Step 4:** Fix whatever fails, re-run the affected checks.
- [ ] **Step 5:** Commit: `feat: ui, omarchy install and manual test pass`.
