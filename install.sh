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

if grep -qF -- "$BEGIN" "$BINDINGS"; then
  echo "==> Bloco do Hyprland já existe em $BINDINGS (não mexi)"
else
  echo "==> Adicionando a regra e o atalho Super+N em $BINDINGS"
  cp "$BINDINGS" "$BINDINGS.bak.$(date +%s)"
  # The Wayland class is the binary name (GTK prgname), not the bundle id.
  # float = true (not the floating-window tag): Omarchy's tag also forces 875x600,
  # which would override the 300x300 notes and the 380x560 list.
  cat >> "$BINDINGS" <<LUA

$BEGIN
o.window("^(notas-seguras)\$", { float = true })
o.bind("SUPER + N", "Notas Seguras", { launch = "notas-seguras" })
$END
LUA
fi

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
