#!/usr/bin/env bash
# Instala o Notas Seguras no Omarchy: binário, atalho no launcher e regra/atalho no Hyprland.
set -euo pipefail

cd "$(dirname "$0")"

BIN_DIR="$HOME/.local/bin"
APP_DIR="$HOME/.local/share/applications"
BINDINGS="$HOME/.config/hypr/bindings.lua"
BEGIN="-- notas-seguras: begin"
END="-- notas-seguras: end"

echo "==> Compilando (cargo tauri build --no-bundle)"
cargo tauri build --no-bundle

echo "==> Instalando o binário em $BIN_DIR"
mkdir -p "$BIN_DIR"
install -m 0755 target/release/notas-seguras "$BIN_DIR/notas-seguras"

echo "==> Instalando o atalho em $APP_DIR"
mkdir -p "$APP_DIR"
install -m 0644 packaging/notas-seguras.desktop "$APP_DIR/notas-seguras.desktop"
command -v update-desktop-database >/dev/null && update-desktop-database "$APP_DIR" >/dev/null 2>&1 || true

if [ ! -f "$BINDINGS" ]; then
  echo "Aviso: $BINDINGS não existe; pulei a regra e o atalho do Hyprland." >&2
  exit 0
fi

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

# Write the new file next to the old one; replace (with a backup) only if it changed.
tmp="$(mktemp "$BINDINGS.XXXXXX")"
if grep -qxF -- "$BEGIN" "$BINDINGS"; then
  # Replace everything between the markers (inclusive) with the current block.
  BLOCK="$BLOCK" awk -v b="$BEGIN" -v e="$END" '
    $0 == b { print ENVIRON["BLOCK"]; skip = 1; next }
    skip && $0 == e { skip = 0; next }
    !skip { print }
  ' "$BINDINGS" > "$tmp"
else
  { cat "$BINDINGS"; printf '\n%s\n' "$BLOCK"; } > "$tmp"
fi
if cmp -s "$tmp" "$BINDINGS"; then
  echo "==> Bloco do notas-seguras em $BINDINGS já está atualizado"
else
  echo "==> Gravando a regra e o atalho Super+N em $BINDINGS"
  cp "$BINDINGS" "$BINDINGS.bak.$(date +%s)"
  cat "$tmp" > "$BINDINGS"
fi
rm -f "$tmp"

if command -v hyprctl >/dev/null && [ -n "${HYPRLAND_INSTANCE_SIGNATURE:-}" ]; then
  echo "==> hyprctl reload"
  hyprctl reload >/dev/null
  sleep 1
  erros="$(hyprctl configerrors)"
  if [ -n "$(printf '%s' "$erros" | tr -d '[:space:]')" ]; then
    echo "Erro: o Hyprland reportou problemas na configuração:" >&2
    printf '%s\n' "$erros" >&2
    echo "Removendo o bloco do notas-seguras de $BINDINGS" >&2
    sed -i "/^$BEGIN\$/,/^$END\$/d" "$BINDINGS"
    hyprctl reload >/dev/null
    exit 1
  fi
  echo "    sem erros de configuração"
fi

echo "Pronto. Abra com Super+N ou pelo launcher (Notas Seguras)."
