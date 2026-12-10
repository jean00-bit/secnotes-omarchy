# Versão Windows: o que falta (branch `feat/visual-leve`)

Instruções para quem for continuar no PC Windows. Trabalhe no branch
`feat/visual-leve` (`git fetch origin && git switch feat/visual-leve`).

O commit `63d66d7` terminou a versão Linux (Omarchy):

- janelas transparentes e visual mais leve;
- desbloquear abre só a lista;
- cada nota abre ao lado da lista, sem lembrar onde estava;
- desempenho melhor.

Parte disso já vale no Windows, porque o código é comum. O resto foi
deixado de fora de propósito com `#[cfg(not(windows))]`, para portar
aqui.

## 1. Já está no código comum: só compilar e testar no Windows

Ninguém compilou essas mudanças no Windows ainda, porque o PC Linux não
tem o toolchain do Windows.

- **Desbloquear abre só a lista.** As notas não reabrem sozinhas
  (`post_unlock` em `src-tauri/src/app.rs`).
- **A nota abre ao lado da lista, sem posição salva.** É o
  `spawn_placement` do Windows em `src-tauri/src/app.rs`, perto da
  linha 654. O trecho que restaurava a posição salva foi removido.
- **CSS translúcido.** `ui/style.css` usa `color-mix()` com variáveis
  `--a-fundo`, `--a-painel` e `--a-linha`. No Windows elas valem 100%,
  então o resultado fica opaco como antes. O WebView2 suporta
  `color-mix()`.

Para verificar:

```
cargo test --release --locked --lib --features tauri/custom-protocol
```

Depois rode o workflow do Windows neste branch. Ele só roda sozinho no
`port/windows-11`:

```
gh workflow run windows.yml --ref feat/visual-leve
```

Teste à mão:

- desbloquear abre só a lista;
- uma nota aberta pela lista aparece ao lado da lista;
- o visual continua correto nos temas claro e escuro do Windows.

## 2. Transparência no Windows (o que o usuário quer portar)

**Feito, falta testar:** o bloco `#[cfg(windows)]` de `builder` já chama
`.transparent(true)` e o `tema.js` põe a classe `vidro` em todos os
sistemas. Ainda sem desfoque.

No Linux, a transparência tem duas partes:

1. `src-tauri/src/app.rs`, em `fn builder` (perto da linha 402). O bloco
   `#[cfg(not(windows))]` chama `.transparent(true)`. O bloco
   `#[cfg(windows)]` não chama.
2. `ui/tema.js`, linha 48. A classe `vidro` só é posta no `<html>` quando
   o user agent não é Windows. É ela que baixa a opacidade, em
   `ui/style.css`, `:root.vidro`: fundo 74%, painéis 35% e linhas 55%.

Para ligar no Windows:

- chame `.transparent(true)` também no bloco `#[cfg(windows)]` de
  `builder`;
- tire a condição do Windows em `ui/tema.js:48`.

Cuidados no Windows:

- **Borda nativa.** As notas e a lista usam
  `.decorations(cfg!(windows))`, ou seja, têm borda nativa no Windows.
  Uma janela transparente com borda nativa pode desenhar a barra de
  título opaca ou ficar com aparência estranha. Teste antes de decidir.
- **Desfoque (opcional).** Sem desfoque, o que fica atrás aparece
  nítido. No Windows 11 dá para usar Mica ou Acrylic com o crate
  `window-vibrancy` (`apply_acrylic` ou `apply_mica`), que deixa o texto
  mais legível. Isso adiciona uma dependência; combine antes com o
  usuário.
- **Opacidade.** Se ficar difícil de ler, aumente `--a-fundo` e
  `--a-painel` só para o Windows, por exemplo com uma classe própria.

## 3. Desempenho que ficou só no Linux (opcional)

- **Tema antes da primeira pintura.** No Linux, `theme_script()` em
  `app.rs` injeta `window.__SEC_NOTES_TEMA__` com
  `initialization_script`, e o `tema.js` usa esse valor. No Windows o
  tema vem de `theme::windows_theme(window.theme())`, em
  `src-tauri/src/theme.rs`. Para portar, injete o resultado de
  `windows_theme` com o tema do sistema no momento de criar a janela.
  Sem isso, o `tema.js` continua aplicando o tema de reserva e trocando
  depois do `load`, como antes.
- **Contexto do WebView compartilhado.** No Linux, todas as janelas
  usam um único contexto do WebKit numa pasta em memória. No Windows
  continua uma pasta de dados por janela, com `incognito`, por causa do
  problema descrito no comentário do bloco `#[cfg(windows)]` de
  `builder` (o esquema `tauri://` só é registrado no primeiro webview de
  cada pasta). **Não mude isso sem testar abrir duas ou mais notas.**
- **Pré-posicionamento pelo Hyprland** (`pre_place`,
  `hypr::set_place_rule` e `hypr::clear_place_rule`). Não se aplica ao
  Windows, que tem um `pre_place` vazio de propósito.

## Não alterar

- O formato dos arquivos das notas, a criptografia e o cofre
  (`crypto.rs`, `vault.rs`, `store.rs`).
- O comportamento combinado com o usuário: sem minimizar, quatro cores
  (verde, amarelo, vermelho e azul), uma lista com todas as notas, e
  notas que abrem só quando pedidas.
