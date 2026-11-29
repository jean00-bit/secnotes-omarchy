#!/usr/bin/env bash
# Desinstala o Sec Notes: binário, ícones, atalho do launcher e o bloco no bindings.lua do
# Hyprland (e o que tiver sobrado da versão antiga "notas-seguras").
#
#   ./uninstall.sh          mantém as notas, o cofre e ~/.config/sec-notes/local.json
#   ./uninstall.sh --tudo   também apaga o local.json (pasta escolhida e posições das notas)
#
# Nunca apaga a pasta das notas nem o cofre, nem com --tudo.
# Para testes: NS_PREFIX, NS_BINDINGS e XDG_CONFIG_HOME (veja packaging/comum.sh).
set -euo pipefail

cd "$(dirname "$0")"
. packaging/comum.sh

tudo=0
case "${1:-}" in
  "") ;;
  --tudo) tudo=1 ;;
  *) err "opção desconhecida: $1"; exit 2 ;;
esac

# Check the markers first: a broken file stops everything before any file is removed.
if [ -f "$BINDINGS" ]; then check_markers "$BINDINGS" || exit 1; fi

n="$(remove_files "$NAME")"
o="$(remove_files "$OLD_NAME")"
if [ $((n + o)) -eq 0 ]; then
  say "==> Programa, ícones e atalho do launcher: nada instalado"
else
  say "==> Programa, ícones e atalho do launcher removidos ($((n + o)) arquivo(s))"
fi
refresh_caches

if [ -f "$BINDINGS" ]; then
  if [ "$(marker_state "$BINDINGS" "$BEGIN" "$END")" = "none" ] \
    && [ "$(marker_state "$BINDINGS" "$OLD_BEGIN" "$OLD_END")" = "none" ]; then
    say "==> Nenhum bloco do Sec Notes em $BINDINGS"
  else
    tmp_near new "$BINDINGS"
    without_blocks "$BINDINGS" > "$new"
    write_bindings "$new" || true
    say "==> Bloco do Sec Notes removido de $BINDINGS (cópia anterior: $(basename "$BACKUP"))"
    if hypr_live; then
      erros="$(hypr_reload)"
      if [ -n "$erros" ]; then
        say "Aviso: o Hyprland reportou problemas na configuração (não vêm do Sec Notes):" >&2
        printf '%s\n' "$erros" >&2
      else
        say "==> Hyprland recarregado, sem erros de configuração"
      fi
    fi
  fi
fi

# Reads "pasta" from local.json without parsing anything else (no note text is stored there).
pasta_de() {
  if command -v jq >/dev/null; then
    jq -r '.pasta // empty' "$1" 2>/dev/null || true
  else
    sed -n 's/^[[:space:]]*"pasta":[[:space:]]*"\(.*\)",\{0,1\}[[:space:]]*$/\1/p' "$1" | head -n 1
  fi
}

pasta=""
for dir in "$CONFIG_BASE/$NAME" "$CONFIG_BASE/$OLD_NAME"; do
  f="$dir/local.json"
  [ -f "$f" ] || continue
  [ -n "$pasta" ] || pasta="$(pasta_de "$f")"
  if [ "$tudo" -eq 1 ]; then
    rm -f -- "$f"
    rmdir -- "$dir" 2>/dev/null || true
    say "==> Removido $f"
  fi
done

if [ "$tudo" -eq 0 ]; then
  say "Mantidos: as notas, o cofre e a configuração em $CONFIG_BASE/$NAME (use --tudo para apagar a configuração)."
fi
if [ -n "$pasta" ]; then
  say "As notas e o cofre continuam em: $pasta"
else
  say "As notas e o cofre continuam na pasta que você escolheu (não foram tocados)."
fi
say "Pronto. Sec Notes desinstalado."
