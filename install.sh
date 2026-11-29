#!/usr/bin/env bash
# Instala ou atualiza o Sec Notes no Omarchy: binário, ícones, atalho no launcher e o bloco
# de regras/atalho no bindings.lua do Hyprland. Pode rodar quantas vezes quiser.
#
#   ./install.sh                  compila e instala
#   ./install.sh --sem-compilar   instala o binário já compilado (target/release/sec-notes)
#   ./install.sh --only-bindings  só atualiza o bloco no bindings.lua (sem hyprctl reload)
#
# Também remove a instalação antiga com o nome "notas-seguras".
# Para testes: NS_PREFIX (padrão ~/.local) e NS_BINDINGS (padrão ~/.config/hypr/bindings.lua);
# com NS_BINDINGS definido, o hyprctl não é chamado.
set -euo pipefail

cd "$(dirname "$0")"
. packaging/comum.sh

# The Wayland class is the binary name (GTK prgname from argv[0]), not the bundle id.
# float = true (not the floating-window tag): Omarchy's tag also forces 875x600,
# which would override the 300x300 notes and the 380x560 list.
# border_size = 1: a hairline contour instead of Omarchy's 2 px window border.
# The GTK folder picker opens at about 1230x950, taller than a 768 px screen, which hides
# its "Abrir" button; give it a size that fits and centre it.
BLOCK="$(cat <<'LUA'
-- sec-notes: begin
o.window("^(sec-notes)$", { float = true, border_size = 1 })
o.window({ class = "^(sec-notes)$", title = "^(Escolha a pasta das notas)$" }, { center = true, size = { 800, 560 } })
o.bind("SUPER + N", "Sec Notes", { launch = "sec-notes" })
-- sec-notes: end
LUA
)"
export BLOCK

# Writes the bindings file with the old notas-seguras block gone and the sec-notes block in
# place (where the old block was, or appended). Prints a status line; fails, changing
# nothing, if the markers are broken.
update_bindings() {
  local new old_state new_state
  check_markers "$BINDINGS" || return 1
  old_state="$(marker_state "$BINDINGS" "$OLD_BEGIN" "$OLD_END")"
  new_state="$(marker_state "$BINDINGS" "$BEGIN" "$END")"
  tmp_near new "$BINDINGS"
  if [ "$new_state" = "ok" ]; then
    block_filter "$OLD_BEGIN" "$OLD_END" remove < "$BINDINGS" | block_filter "$BEGIN" "$END" replace > "$new"
  elif [ "$old_state" = "ok" ]; then
    block_filter "$OLD_BEGIN" "$OLD_END" replace < "$BINDINGS" > "$new"
  else
    { cat -- "$BINDINGS"; printf '\n%s\n' "$BLOCK"; } > "$new"
  fi
  remove_old_backups
  if write_bindings "$new"; then
    say "==> Atalho Super+N e regras gravados em $BINDINGS (cópia anterior: $(basename "$BACKUP"))"
  else
    say "==> Atalho Super+N e regras já estavam em $BINDINGS"
  fi
}

# Removes the sec-notes block (after a config error reported by Hyprland).
remove_block() {
  local new
  tmp_near new "$BINDINGS"
  block_filter "$BEGIN" "$END" remove < "$BINDINGS" > "$new" && cat -- "$new" > "$BINDINGS"
}

install_icons() {
  local n dir tmp
  command -v magick >/dev/null || { say "Aviso: magick (ImageMagick) não encontrado; ícones não instalados." >&2; return 0; }
  for n in $ICON_SIZES; do
    dir="$ICON_DIR/${n}x${n}/apps"
    mkdir -p "$dir"
    tmp_near tmp "$dir/.$NAME"
    magick packaging/icon.png -resize "${n}x${n}" -strip "png:$tmp"
    chmod 0644 "$tmp"
    mv -f -- "$tmp" "$dir/$NAME.png"
  done
  # A scalable copy (the 512 px PNG wrapped in SVG): the omarchy-shell icon index, which the
  # dock uses, keeps the first file it finds per name and lists SVGs first, so without it the
  # dock may get a small PNG that looks blurry when scaled up.
  dir="$ICON_DIR/scalable/apps"
  mkdir -p "$dir"
  tmp_near tmp "$dir/.$NAME"
  {
    printf '<svg xmlns="http://www.w3.org/2000/svg" xmlns:xlink="http://www.w3.org/1999/xlink" width="512" height="512" viewBox="0 0 512 512">'
    printf '<image width="512" height="512" xlink:href="data:image/png;base64,'
    magick packaging/icon.png -resize 512x512 -strip png:- | base64 -w0
    printf '"/></svg>\n'
  } > "$tmp"
  chmod 0644 "$tmp"
  mv -f -- "$tmp" "$dir/$NAME.svg"
}

mode="${1:-}"
case "$mode" in
  "" | --sem-compilar | --only-bindings) ;;
  *) err "opção desconhecida: $mode"; exit 2 ;;
esac

if [ "$mode" = "--only-bindings" ]; then
  [ -f "$BINDINGS" ] || { err "$BINDINGS não existe."; exit 1; }
  update_bindings
  exit 0
fi

# Check the markers before touching anything, so a broken file stops the whole install.
if [ -f "$BINDINGS" ]; then check_markers "$BINDINGS" || exit 1; fi

if [ "$mode" != "--sem-compilar" ]; then
  say "==> Compilando (cargo tauri build --no-bundle; leva alguns minutos)"
  if ! log="$(cargo tauri build --no-bundle 2>&1)"; then
    printf '%s\n' "$log" | tail -n 40 >&2
    err "a compilação falhou; nada foi instalado."
    exit 1
  fi
fi
[ -x target/release/sec-notes ] || { err "target/release/sec-notes não existe; rode sem --sem-compilar."; exit 1; }

say "==> Instalando o programa em $BIN_DIR/$NAME"
mkdir -p "$BIN_DIR"
# Copy to a temporary name and rename over the old binary, so a running instance keeps its
# (old) file and nothing ever sees a half-written binary.
tmp_near tmp_bin "$BIN_DIR/.$NAME"
install -m 0755 target/release/sec-notes "$tmp_bin"
mv -f -- "$tmp_bin" "$BIN_DIR/$NAME"

say "==> Instalando o ícone e o atalho do launcher"
install_icons
mkdir -p "$APP_DIR"
install -m 0644 packaging/sec-notes.desktop "$APP_DIR/$NAME.desktop"

# Only now that the new files are in place: remove the old notas-seguras install.
old="$(remove_files "$OLD_NAME")"
[ "$old" -eq 0 ] || say "==> Instalação antiga (notas-seguras) removida: $old arquivo(s)"
refresh_caches

if [ ! -f "$BINDINGS" ]; then
  say "Aviso: $BINDINGS não existe; pulei a regra e o atalho do Hyprland." >&2
  exit 0
fi
update_bindings

if hypr_live; then
  erros="$(hypr_reload)"
  if [ -n "$erros" ]; then
    err "o Hyprland reportou problemas na configuração:"
    printf '%s\n' "$erros" >&2
    say "Removendo o bloco do sec-notes de $BINDINGS" >&2
    remove_block || true
    hyprctl reload >/dev/null
    exit 1
  fi
  say "==> Hyprland recarregado, sem erros de configuração"
elif [ -n "${NS_BINDINGS:-}" ]; then
  say "    (NS_BINDINGS definido: hyprctl reload não foi chamado)"
fi

say "Pronto. Abra o Sec Notes com Super+N ou pelo launcher."
