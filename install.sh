#!/usr/bin/env bash
# Instala o Notas Seguras no Omarchy: binário, atalho no launcher e regra/atalho no Hyprland.
#
#   ./install.sh                  compila, instala e atualiza o bloco no bindings.lua
#   ./install.sh --only-bindings  só atualiza o bloco (sem compilar e sem hyprctl reload)
#
# NS_BINDINGS=/outro/arquivo.lua troca o arquivo de atalhos (útil para testar).
set -euo pipefail

cd "$(dirname "$0")"

BIN_DIR="$HOME/.local/bin"
APP_DIR="$HOME/.local/share/applications"
BINDINGS="${NS_BINDINGS:-$HOME/.config/hypr/bindings.lua}"
BEGIN="-- notas-seguras: begin"
END="-- notas-seguras: end"

# The Wayland class is the binary name (GTK prgname), not the bundle id.
# float = true (not the floating-window tag): Omarchy's tag also forces 875x600,
# which would override the 300x300 notes and the 380x560 list.
# The GTK folder picker opens at about 1230x950, taller than a 768 px screen, which hides
# its "Abrir" button; give it a size that fits and centre it.
BLOCK="$(cat <<'LUA'
-- notas-seguras: begin
o.window("^(notas-seguras)$", { float = true })
o.window({ class = "^(notas-seguras)$", title = "^(Escolha a pasta das notas)$" }, { center = true, size = { 800, 560 } })
o.bind("SUPER + N", "Notas Seguras", { launch = "notas-seguras" })
-- notas-seguras: end
LUA
)"

# Markers are compared with trailing spaces/tabs/CR removed.
AWK_TRIM='function t(s) { sub(/[ \t\r]+$/, "", s); return s }'

# Prints "none" (no markers), "ok" (exactly one begin followed by exactly one end) or
# a pt-BR description of the problem.
marker_state() {
  awk -v b="$BEGIN" -v e="$END" "$AWK_TRIM"'
    t($0) == b { nb++; lb = NR }
    t($0) == e { ne++; le = NR }
    END {
      if (nb == 0 && ne == 0) print "none"
      else if (nb != 1 || ne != 1) printf "%d linha(s) \"%s\" e %d linha(s) \"%s\" (esperado: uma de cada)\n", nb, b, ne, e
      else if (le < lb) print "a linha de fim vem antes da linha de início"
      else print "ok"
    }' "$1"
}

# Writes $1 with the block between the markers (inclusive) replaced by $BLOCK, or with
# $BLOCK appended when there are no markers. "remove" as $3 drops the block instead.
# Refuses (returns 1, writes nothing useful) when the markers are not one well-ordered pair.
render_bindings() {
  local src="$1" out="$2" mode="${3:-replace}" state
  state="$(marker_state "$src")"
  if [ "$state" = "none" ]; then
    if [ "$mode" = "remove" ]; then cat "$src" > "$out"; else { cat "$src"; printf '\n%s\n' "$BLOCK"; } > "$out"; fi
    return 0
  fi
  if [ "$state" != "ok" ]; then
    echo "Erro: marcadores do notas-seguras inválidos em $src: $state." >&2
    echo "Corrija o arquivo à mão (deixe um único bloco \"$BEGIN\" ... \"$END\", ou nenhum). Nada foi alterado." >&2
    return 1
  fi
  BLOCK="$BLOCK" awk -v b="$BEGIN" -v e="$END" -v mode="$mode" "$AWK_TRIM"'
    !skip && t($0) == b { if (mode != "remove") print ENVIRON["BLOCK"]; skip = 1; next }
    skip && t($0) == e { skip = 0; next }
    !skip { print }
    END { if (skip) exit 1 }   # begin without end: never truncate the file
  ' "$src" > "$out"
}

# Applies render_bindings to $BINDINGS atomically-ish: the file is only rewritten (after a
# backup) when the new content is complete and different.
update_bindings() {
  local mode="${1:-replace}" tmp
  tmp="$(mktemp "$BINDINGS.XXXXXX")"
  if ! render_bindings "$BINDINGS" "$tmp" "$mode"; then
    rm -f "$tmp"
    return 1
  fi
  if cmp -s "$tmp" "$BINDINGS"; then
    echo "==> Bloco do notas-seguras em $BINDINGS já está atualizado"
  else
    echo "==> Gravando o bloco do notas-seguras em $BINDINGS"
    cp "$BINDINGS" "$BINDINGS.bak.$(date +%s)"
    cat "$tmp" > "$BINDINGS"
  fi
  rm -f "$tmp"
}

if [ "${1:-}" = "--only-bindings" ]; then
  [ -f "$BINDINGS" ] || { echo "Erro: $BINDINGS não existe." >&2; exit 1; }
  update_bindings
  exit 0
fi

echo "==> Compilando (cargo tauri build --no-bundle)"
cargo tauri build --no-bundle

echo "==> Instalando o binário em $BIN_DIR"
mkdir -p "$BIN_DIR"
# Copy to a temporary name and rename over the old binary, so a running instance keeps its
# (old) file and nothing ever sees a half-written binary.
tmp_bin="$(mktemp "$BIN_DIR/.notas-seguras.XXXXXX")"
install -m 0755 target/release/notas-seguras "$tmp_bin"
mv -f "$tmp_bin" "$BIN_DIR/notas-seguras"

echo "==> Instalando o atalho em $APP_DIR"
mkdir -p "$APP_DIR"
install -m 0644 packaging/notas-seguras.desktop "$APP_DIR/notas-seguras.desktop"
command -v update-desktop-database >/dev/null && update-desktop-database "$APP_DIR" >/dev/null 2>&1 || true

if [ ! -f "$BINDINGS" ]; then
  echo "Aviso: $BINDINGS não existe; pulei a regra e o atalho do Hyprland." >&2
  exit 0
fi

update_bindings

if command -v hyprctl >/dev/null && [ -n "${HYPRLAND_INSTANCE_SIGNATURE:-}" ]; then
  echo "==> hyprctl reload"
  hyprctl reload >/dev/null
  sleep 1
  erros="$(hyprctl configerrors)"
  if [ -n "$(printf '%s' "$erros" | tr -d '[:space:]')" ]; then
    echo "Erro: o Hyprland reportou problemas na configuração:" >&2
    printf '%s\n' "$erros" >&2
    echo "Removendo o bloco do notas-seguras de $BINDINGS" >&2
    update_bindings remove || true
    hyprctl reload >/dev/null
    exit 1
  fi
  echo "    sem erros de configuração"
fi

echo "Pronto. Abra com Super+N ou pelo launcher (Notas Seguras)."
