# Sec Notes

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

## Instalar / Atualizar / Desinstalar

Precisa de Rust, do `cargo tauri` (`cargo install tauri-cli`) e do ImageMagick
(`magick`, para os ícones).

**Instalar ou atualizar** (o mesmo comando; pode rodar quantas vezes quiser):

```bash
./install.sh
```

Ele compila o programa e instala:

- o comando `~/.local/bin/sec-notes`;
- o atalho do launcher `~/.local/share/applications/sec-notes.desktop`
  (aparece como "Sec Notes") e o ícone em
  `~/.local/share/icons/hicolor/<tamanho>/apps/sec-notes.png`;
- no `~/.config/hypr/bindings.lua`, entre as linhas `-- sec-notes: begin` e
  `-- sec-notes: end`, a regra que faz as janelas flutuarem e o atalho
  **Super+N**. Antes de mudar o arquivo, ele guarda uma cópia em
  `bindings.lua.bak.sec-notes` (sempre a mesma, sobrescrita). Depois roda
  `hyprctl reload` e confere `hyprctl configerrors`; se houver erro, tira o
  bloco de novo.

Se você tinha a versão antiga ("Notas Seguras"), o `install.sh` remove o
comando, o atalho, os ícones e o bloco `-- notas-seguras` antigos, e apaga os
backups `bindings.lua.bak.<número>` que ele mesmo tinha criado. Na primeira
vez que abrir, o programa move `~/.config/notas-seguras` para
`~/.config/sec-notes`. Feche a versão antiga antes de abrir a nova.

Opções: `./install.sh --sem-compilar` usa o binário já compilado e
`./install.sh --only-bindings` só atualiza o bloco no `bindings.lua`.

**Desinstalar:**

```bash
./uninstall.sh          # tira o programa, o atalho, os ícones e o bloco do Hyprland
./uninstall.sh --tudo   # também apaga ~/.config/sec-notes/local.json
```

Com `--tudo`, ele também apaga o `~/.config/notas-seguras/local.json` da versão
antiga, se ainda existir.

Nenhum dos dois apaga as notas nem o cofre: no fim ele mostra onde está a
pasta das notas.

## Uso

- **Super+N** abre o programa ou, se ele já estiver aberto, traz a lista para
  frente.
- Na primeira vez, escolha a pasta das notas e crie a senha (duas vezes).
- **Lista:** no topo, `+` cria uma nota, o cadeado bloqueia e `⚙` troca a
  pasta das notas. Arraste a lista pelo topo; a alça `◢` no canto muda o
  tamanho. Dá para escrever direto nos cartões da lista.
- **Cartão:** o marcador ● mostra a cor; clique nele para trocar. `↗` solta a
  nota na tela como janela flutuante; enquanto ela estiver solta, o cartão
  fica marcado "aberta" e só para leitura. A lixeira exclui (pede
  confirmação; se a nota mudou em outro PC, nada é excluído).
- **Nota solta:** arraste pela barra de cima; para mudar o tamanho, use a alça
  `◢` ou Super + botão direito do mouse. Na barra: ● troca a cor, `+` cria
  outra nota, `☰` abre a lista e `×` fecha (não exclui). Notas soltas reabrem
  no mesmo lugar da próxima vez; feche pelo `×` para ela não reabrir (Super+W
  ou desligar o PC mantém a nota entre as que reabrem).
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
