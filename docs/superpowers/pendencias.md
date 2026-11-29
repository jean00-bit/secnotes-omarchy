# Pendências conhecidas (achados menores adiados nas revisões)

Gerado a partir do registro de construção em 2026-11-29. Nenhum item bloqueia o uso; revisar antes da versão Windows.

- Ruling R1: T5 signature becomes `parse_monitor_names(monitors_json:&str)->HashMap<i64,String>` and `parse_clients(clients_json:&str, monitor_names:&HashMap<i64,String>, title_prefix:&str)` — plan referenced an undefined helper — cost if wrong: trivial signature churn in T6.
- Ruling R2: run one cargo test filter per module (e.g. `cargo test note::` then `cargo test sanitize::`) — cargo takes a single filter — no cost.
- Ruling R3: T6 pure-logic test is `geometry_changed(old:Option<&Geometry>, new:&Geometry)->bool` with tests `geometry_changed_detects_move_and_ws` and `geometry_unchanged_is_false` — plan left it vague — cost: minimal.
- Task 2: review needs fixes (2 Important test gaps). Ruling (plan-mandated tampered-header test): keep it as-is (version check is valid behavior) AND add a separate AAD-binding test expecting Decrypt — spec wants header authenticated — cost: one extra test.
- Task 2: minor (deferred): preview_text edge-case tests; nested blocks give repeated \n; trailing whitespace after truncation; textarea/title text kept; Debug on Note can print plaintext; rand 0.10 duplicate RNG stack.
- Task 2: complete (commits d4fd9dc..8f750ea, review clean). minor (deferred): uppercase-id test flaky ~1e-7.
- Task 3: minor (deferred): write_atomic truncate vs create_new (stale tmp symlink); no tmp-cleanup-on-error test; folder_state read_dir error → Missing (misleading); HasVault by exists(); no NFC normalization of password (cross-PC é risk — consider for final review); OsRng from aead crate.
- Task 3: complete (commits 8f750ea..6a5389e, review clean). minor (deferred): O_EXCL fallback non-atomic (crash leaves partial cofre.json → AlreadyExists); write_atomic fixed tmp name + truncate (carry to Task 4).
- Ruling (plan-mandated scan signature): add `pub pasta_indisponivel: bool` to ScanResult, true when read_dir fails — spec requires clear "Pasta não encontrada" not empty list — cost: one field T6 must read.
- Ruling: delete signature becomes delete(dir, file, expected_hash: Option<[u8;32]>) — refuses (io ErrorKind::Other w/ msg "changed") when hash on disk differs; T6 passes cached hash — cost: T6 interface change.
- Task 4: minor (deferred): symlinks/non-UTF8 names ignored; watcher Err swallowed (should trigger on_change); own-save echo rescans; dotfile-only watch silence untested; Some(file),None branch untested; stale .tmp never cleaned; save reads file unbounded.
- Task 5: minor (deferred): dispatch_ok "error" substring; comma in workspace breaks classic; dir mode only on creation; local_path untested. (bundled into round 1: w/h>0, load_local NotFound-only, return bool)
- Task 5: complete (commits 8c4831c..51ac93e, review clean). minor (deferred): moveworkspacetomonitor result discarded; spaces allowed in ws names for classic; load_local() defaults on unreadable (T6 must use load_local_from and not save on Err).
- Task 6: minor (deferred): window created racing a lock can survive it (is_unlocked ignores locking; post_unlock may destroy unlock window); excluir_nota destroys window before hash check (unsaved edits lost if refused); string-matched error "nota alterada por fora"; geometry poller can overwrite saved geometry if placement times out; Arc key outlives lock on hung I/O; nova_nota orphan on gen mismatch; Ctrl+Alt+Del close-all removes all from abertas; criar_cofre accepts not_empty_no_vault (UI must warn); capabilities could scope drag/close to note-*; flush counts any salvo.
- Task 7: minor (deferred): unlock.js error-string matching; install.sh rollback removes block on unrelated config errors + blank lines + sed -i symlink; w{n} data dirs not removed per window; remote change within 2s of own save ignored; paraFocar declaration order.
- Task 7: complete (commits b6dcc46..d0cc6f3, review clean). minor (deferred): cat > not atomic; .bak never pruned; leading whitespace on markers.
- Ruling: fix wave includes Important 1–2 and Minors 3,4,5,6,8,9; Minor 7 (cfg(unix)) deferred to Windows phase — not compiled for Windows now — cost: small port work later.

## Ajustes v2 (2026-11-29)

- Task 1: fix round 1/5 (all addressed); complete (6118fc2..e64e388). minor (deferred): truncated colors.toml mid-write parses to default (flash).
- Task 2: review needs fixes — C1 marker invisible in note bar (CSS specificity); I1 serial IPC queue blocks lock flush/saves; I2 list not flushed on lock/close; I3 aberta stale → dual editors; I4 color change on aberta card w/ stale base. Bundled minors M1 palette clipped, M2 extra reload, M5 make `tema` async (likely root cause of hang). M6 (conflict copy gets own card) is intended per spec. M3/M4 deferred.
- Task 2: fix round 3/5 all addressed; complete (e64e388..0f81762). minor (deferred): salvar-agora lock path unbounded in JS (backend caps 1s); stale placeholder after retried load; bare error replaces "feche de novo" hint; tema.js comment references transient report files.
- Task 3: fix round 1 verified by controller (README/install order); complete (0f81762..b5b2d4b). Final whole-branch review deferred until user's test feedback (user asked for speed).
