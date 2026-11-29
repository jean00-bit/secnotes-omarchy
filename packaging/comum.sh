# Shared by install.sh and uninstall.sh (sourced, not run). Paths, names and the safe
# marker-block editing of the Hyprland bindings file.
#
# Overrides (for tests): NS_PREFIX (default $HOME/.local) and NS_BINDINGS (default
# ~/.config/hypr/bindings.lua). When NS_BINDINGS is set, hyprctl is not called.

PREFIX="${NS_PREFIX:-$HOME/.local}"
BIN_DIR="$PREFIX/bin"
APP_DIR="$PREFIX/share/applications"
ICON_DIR="$PREFIX/share/icons/hicolor"
ICON_SIZES="16 32 48 64 128 256 512"
BINDINGS="${NS_BINDINGS:-$HOME/.config/hypr/bindings.lua}"
CONFIG_BASE="${XDG_CONFIG_HOME:-$HOME/.config}"

NAME="sec-notes"
OLD_NAME="notas-seguras"
BEGIN="-- sec-notes: begin"
END="-- sec-notes: end"
OLD_BEGIN="-- notas-seguras: begin"
OLD_END="-- notas-seguras: end"
# The single backup of the bindings file, overwritten on every change.
BACKUP="$BINDINGS.bak.$NAME"

say() { printf '%s\n' "$*"; }
err() { printf 'Erro: %s\n' "$*" >&2; }

# Temporary files are created next to their target and always removed on exit.
TMP_FILES=()
cleanup_tmp() { if [ "${#TMP_FILES[@]}" -gt 0 ]; then rm -f -- "${TMP_FILES[@]}"; fi; }
trap cleanup_tmp EXIT
# tmp_near VAR PATH: creates a temporary file beside PATH and stores its name in VAR (not via
# $(...), so the name is registered for cleanup in this shell).
tmp_near() { local t; t="$(mktemp "$2.XXXXXX")"; TMP_FILES+=("$t"); printf -v "$1" '%s' "$t"; }

# Markers are compared with trailing spaces/tabs/CR removed.
AWK_TRIM='function t(s) { sub(/[ \t\r]+$/, "", s); return s }'

# marker_state FILE BEGIN END: prints "none", "ok" (exactly one begin followed by exactly
# one end) or a pt-BR description of the problem.
marker_state() {
  awk -v b="$2" -v e="$3" "$AWK_TRIM"'
    t($0) == b { nb++; lb = NR }
    t($0) == e { ne++; le = NR }
    END {
      if (nb == 0 && ne == 0) print "none"
      else if (nb != 1 || ne != 1) printf "%d linha(s) \"%s\" e %d linha(s) \"%s\" (esperado: uma de cada)\n", nb, b, ne, e
      else if (le < lb) print "a linha de fim vem antes da linha de início"
      else print "ok"
    }' "$1"
}

# check_markers FILE: fails (with a pt-BR message) unless both the old and the new marker
# pairs are either absent or exactly one well-ordered pair.
check_markers() {
  local s
  for pair in "$BEGIN|$END" "$OLD_BEGIN|$OLD_END"; do
    s="$(marker_state "$1" "${pair%%|*}" "${pair##*|}")"
    if [ "$s" != "none" ] && [ "$s" != "ok" ]; then
      err "marcadores inválidos em $1: $s."
      say "Corrija o arquivo à mão (deixe um único bloco \"${pair%%|*}\" ... \"${pair##*|}\", ou nenhum). Nada foi alterado." >&2
      return 1
    fi
  done
}

# block_filter BEGIN END MODE: stdin -> stdout. MODE "replace" puts $BLOCK in place of the
# marked block; "remove" drops it together with one blank line right before it (the one an
# append adds). Only call after check_markers. Exits 1 if a block never ends.
block_filter() {
  BLOCK="${BLOCK:-}" awk -v b="$1" -v e="$2" -v mode="$3" "$AWK_TRIM"'
    function flush(n) { for (; pend > n; pend--) print "" ; pend = 0 }
    skip { if (t($0) == e) skip = 0; next }
    t($0) == b {
      if (mode == "remove") flush(1); else { flush(0); print ENVIRON["BLOCK"] }
      skip = 1; next
    }
    $0 == "" { pend++; next }
    { flush(0); print }
    END { flush(0); if (skip) exit 1 }
  '
}

# without_blocks FILE: FILE with both the old and the new block removed, on stdout.
without_blocks() {
  block_filter "$OLD_BEGIN" "$OLD_END" remove < "$1" | block_filter "$BEGIN" "$END" remove
}

# write_bindings NEWFILE: replaces $BINDINGS' content with NEWFILE (keeping its inode and
# permissions) after saving the single backup. Does nothing if the content is the same.
# Returns 0 if written, 1 if unchanged.
write_bindings() {
  if cmp -s "$1" "$BINDINGS"; then return 1; fi
  cp -p -- "$BINDINGS" "$BACKUP"
  cat -- "$1" > "$BINDINGS"
}

# remove_old_backups: removes the timestamped backups (`bindings.lua.bak.<digits>`) made by
# the old install script, and only those that can be told apart as its own:
#   - a backup that contains the notas-seguras or sec-notes marker block, or
#   - a backup identical to the current file without our blocks (the copy saved right
#     before the first install; it holds nothing the current file does not).
# Any other .bak file is left alone. Call before the bindings file is rewritten.
remove_old_backups() {
  local f suffix stripped removed=0
  tmp_near stripped "$BINDINGS"
  without_blocks "$BINDINGS" > "$stripped" || return 0
  for f in "$BINDINGS".bak.*; do
    [ -f "$f" ] || continue
    suffix="${f##*.bak.}"
    case "$suffix" in '' | *[!0-9]*) continue ;; esac
    if awk -v b1="$OLD_BEGIN" -v b2="$BEGIN" "$AWK_TRIM"'t($0) == b1 || t($0) == b2 { f = 1 } END { exit !f }' "$f" \
      || cmp -s "$f" "$stripped"; then
      rm -f -- "$f"
      removed=$((removed + 1))
    fi
  done
  [ "$removed" -eq 0 ] || say "    $removed backup(s) antigo(s) do bindings.lua removido(s)"
}

hypr_live() {
  [ -z "${NS_BINDINGS:-}" ] && command -v hyprctl >/dev/null && [ -n "${HYPRLAND_INSTANCE_SIGNATURE:-}" ]
}

# hypr_reload: reloads Hyprland and prints its config errors (empty output = none).
hypr_reload() {
  hyprctl reload >/dev/null
  sleep 1
  hyprctl configerrors | tr -d '\r' | awk 'NF' || true
}

refresh_caches() {
  if command -v update-desktop-database >/dev/null; then update-desktop-database "$APP_DIR" >/dev/null 2>&1 || true; fi
  if command -v gtk-update-icon-cache >/dev/null && [ -d "$ICON_DIR" ]; then
    gtk-update-icon-cache -f -t "$ICON_DIR" >/dev/null 2>&1 || true
  fi
}

# remove_files NAME: removes the binary, .desktop and hicolor icons (PNG and SVG) installed as NAME.
# Prints how many files went away.
remove_files() {
  local n=0 f
  for f in "$BIN_DIR/$1" "$APP_DIR/$1.desktop" "$ICON_DIR"/*/apps/"$1".png "$ICON_DIR"/*/apps/"$1".svg; do
    if [ -e "$f" ] || [ -L "$f" ]; then rm -f -- "$f"; n=$((n + 1)); fi
  done
  printf '%s' "$n"
}
