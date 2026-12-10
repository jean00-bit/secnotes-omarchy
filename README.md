# Sec Notes

<img src="ui/unlock-logo.png" alt="Logo do Sec Notes" width="96" height="96">

Notas adesivas (post-its) para o Omarchy, com o texto criptografado no disco.
O visual segue o tema atual do Omarchy (e muda junto quando você troca de
tema). Cada nota tem um marcador ● de cor viva (vermelho, amarelo, verde ou
azul) e formatação simples: negrito, itálico, sublinhado, riscado e lista.

- As notas ficam numa pasta escolhida por você, como arquivos `.note`
  criptografados (XChaCha20-Poly1305). A senha passa pelo Argon2id e nunca é
  gravada em lugar nenhum.
- O programa não usa a internet.
- Quando a tela do Omarchy bloqueia, as notas fecham e o programa pede a senha
  de novo. O botão "Bloquear" na lista faz o mesmo.

> **Se você esquecer a senha, as notas não têm recuperação.** Não existe senha
> mestra nem "esqueci minha senha".

## Instalar no Omarchy / Arch Linux

Instale o pacote `sec-notes-1.0.0-1-x86_64.pkg.tar.zst` pelo pacman:

```bash
sudo pacman -U ./sec-notes-1.0.0-1-x86_64.pkg.tar.zst
```

Abra **Sec Notes** pelo launcher. O computador de destino precisa das
dependências instaladas pelo pacman. Rust só é necessário para compilar.

Na primeira execução, escolha uma pasta:

- **Cofre novo:** escolha uma pasta vazia e crie a senha mestra.
- **Cofre existente:** disponibilize a pasta inteira, com `cofre.json` e os
  arquivos `.note`, e digite a senha mestra original. Se a pasta for
  sincronizada, espere a sincronização terminar antes de escolhê-la.

O pacote contém o programa, os ícones e a entrada do launcher. A seleção da
pasta ocorre no aplicativo. Para janelas flutuantes no Omarchy, copie a
regra de `/usr/share/doc/sec-notes/hyprland.lua` para seu
`~/.config/hypr/bindings.lua` e confira com `hyprctl reload` e
`hyprctl configerrors`. Se já houver um bloco `sec-notes`, substitua esse bloco.

**Desinstalar:** execute `sudo pacman -R sec-notes`. O cofre e as
preferências do usuário ficam disponíveis para uma reinstalação.

### Compilar e empacotar

Na raiz do repositório, rode `makepkg --syncdeps`. Para compilar sem
empacotar, rode `cargo build --release --locked --bin sec-notes --features
tauri/custom-protocol`.

Se o app foi instalado anteriormente com `./install.sh`, feche o programa e
rode `./uninstall.sh` antes de instalar o pacote. Isso evita que
`~/.local/bin/sec-notes` tenha prioridade sobre a versão do pacman e preserva
seu cofre e a pasta selecionada. Para persistir a regra flutuante, siga o
passo do Hyprland acima após a migração.

## Instalar no Windows 11 (x64)

Nas Releases, baixe o arquivo do Windows terminado em `_x64-setup.exe`.
Execute o instalador e abra **Sec Notes** no menu Iniciar. A instalação é por
usuário. Se o WebView2 estiver ausente, o instalador usa a internet para
obtê-lo.

Você pode criar um cofre vazio ou escolher a pasta de um cofre do Omarchy
com a senha mestra original. Mantenha juntos o `cofre.json` e os arquivos
`.note`. As preferências ficam em `%APPDATA%\sec-notes`.

Para desinstalar, use **Configurações → Aplicativos → Aplicativos instalados**.
A pasta escolhida para o cofre fica separada do programa.

## Uso

- Abra **Sec Notes** pelo launcher. Se o programa já estiver aberto, o launcher
  traz a lista para frente.
- **Lista:** no topo, `+` cria uma nota, o cadeado bloqueia e `⚙` troca a
  pasta das notas. Arraste a lista pelo topo; a alça `◢` no canto muda o
  tamanho. Dá para escrever direto nos cartões da lista.
- **Cartão:** o marcador ● mostra a cor; clique nele para trocar. `↗` solta a
  nota na tela como janela flutuante; enquanto ela estiver solta, o cartão
  fica marcado "aberta" e só para leitura. A lixeira exclui (pede
  confirmação; se a nota mudou em outro PC, nada é excluído).
- **Nota solta:** arraste pela barra de cima; para mudar o tamanho, use a alça
  `◢` ou Super + botão direito do mouse. Na barra: ● troca a cor, `+` cria
  outra nota e `☰` abre a lista. Use o fechamento da janela do sistema.
  Ao desbloquear, só a lista abre; cada nota abre quando você pede, ao lado da lista, na área de trabalho atual.
- A nota salva sozinha cerca de 1 segundo depois que você para de digitar, e
  ao fechar.
- Quando a tela do Omarchy bloqueia, as notas fecham e o programa pede a senha
  de novo.

## Onde ficam os dados

| O quê | Onde |
|---|---|
| Notas (criptografadas) | a pasta que você escolheu: `cofre.json` + `*.note` |
| Pasta escolhida, notas abertas e suas posições | `~/.config/sec-notes/local.json` (sem texto de nota) |
| Dados temporários do navegador interno | `$XDG_RUNTIME_DIR/sec-notes/` (na memória; apagado ao sair) |

O `cofre.json` guarda a chave das notas cifrada pela sua senha. Sem ele, as
notas não abrem: faça backup da pasta inteira.

## Sincronizar entre PCs (próximo passo)

Como a pasta só tem arquivos criptografados, ela pode ficar dentro de uma pasta
sincronizada com o Google Drive. Escolha a mesma pasta nos dois PCs e use a
mesma senha.

- **No segundo PC, espere a pasta terminar de sincronizar antes de abrir o
  programa.** Se ela ainda parecer vazia, o programa ofereceria criar um cofre
  novo, diferente do primeiro. Se aparecer uma cópia do cofre (por exemplo
  `cofre (1).json`), o programa avisa e não cria outro: confira a pasta.
- Recomendado: `rclone bisync`, que guarda as duas versões quando há conflito.
  `rclone mount` também funciona, com `--vfs-cache-mode writes`, mas uma nota
  aberta não se atualiza sozinha quando muda no outro PC: feche e abra de novo.
- O programa nunca sobrescreve uma versão que não leu: se a nota mudou no outro
  PC, ele grava uma cópia, e as duas aparecem na lista com a etiqueta
  "conflito". Abra as duas, junte o texto e exclua a que sobrar.
- Mas se a ferramenta de sincronização sobrescrever um arquivo sem fazer cópia,
  a edição mais antiga se perde. Isso só acontece se a mesma nota for editada
  nos dois PCs antes de sincronizar.

## Limites conhecidos

- O texto que aparece na tela pode ir para o swap. Para evitar isso, o swap do
  sistema precisa ser criptografado (configuração do sistema, não do programa).
