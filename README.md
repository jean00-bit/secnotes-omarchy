# Notas Seguras

Notas adesivas (post-its) para o Omarchy, com o texto criptografado no disco.
Cada nota é uma janela flutuante, com 4 cores (verde, amarelo, vermelho e azul)
e formatação simples: negrito, itálico, sublinhado, riscado e lista.

- As notas ficam numa pasta escolhida por você, como arquivos `.note`
  criptografados (XChaCha20-Poly1305). A senha passa pelo Argon2id e nunca é
  gravada em lugar nenhum.
- O programa não usa a internet.
- Quando a tela do Omarchy bloqueia, as notas fecham e o programa pede a senha
  de novo. O botão "Bloquear" na lista faz o mesmo.

> **Se você esquecer a senha, as notas não têm recuperação.** Não existe senha
> mestra nem "esqueci minha senha".

## Instalar

Precisa de Rust e do `cargo tauri` (`cargo install tauri-cli`).

```bash
./install.sh
```

O script:

1. compila o programa (`cargo tauri build --no-bundle`);
2. copia o binário para `~/.local/bin/notas-seguras`;
3. instala o atalho `~/.local/share/applications/notas-seguras.desktop`
   (aparece no launcher como "Notas Seguras");
4. acrescenta ao `~/.config/hypr/bindings.lua`, entre as linhas
   `-- notas-seguras: begin` e `-- notas-seguras: end`, a regra que faz as
   janelas flutuarem e o atalho **Super+N**;
5. roda `hyprctl reload` e confere `hyprctl configerrors`. Se houver erro, ele
   tira o bloco de novo.

Para desinstalar: apague o binário, o `.desktop` e o bloco entre os marcadores.

## Uso

- **Super+N** abre o programa ou, se ele já estiver aberto, traz a lista para
  frente.
- Na primeira vez, escolha a pasta das notas e crie a senha (duas vezes).
- Na nota: `+` cria outra nota, as bolinhas trocam a cor, `☰` abre a lista e
  `×` fecha a nota (não exclui). Arraste pela barra de cima para mover. Para
  mudar o tamanho, use a alça `◢` no canto ou Super + botão direito do mouse.
- A nota salva sozinha cerca de 1 segundo depois que você para de digitar, e
  ao fechar.
- Para excluir, use a lixeira no cartão da lista.

## Onde ficam os dados

| O quê | Onde |
|---|---|
| Notas (criptografadas) | a pasta que você escolheu: `cofre.json` + `*.note` |
| Pasta escolhida, notas abertas e suas posições | `~/.config/notas-seguras/local.json` (sem texto de nota) |
| Dados temporários do navegador interno | `$XDG_RUNTIME_DIR/notas-seguras/` (na memória; apagado ao sair) |

O `cofre.json` guarda a chave das notas cifrada pela sua senha. Sem ele, as
notas não abrem: faça backup da pasta inteira.

## Sincronizar entre PCs (próximo passo)

Como a pasta só tem arquivos criptografados, ela pode ficar dentro de uma pasta
sincronizada com o Google Drive (por exemplo, montada com `rclone mount` ou
sincronizada com `rclone bisync`). Escolha a mesma pasta nos dois PCs e use a
mesma senha.

Se a mesma nota for editada nos dois PCs antes de sincronizar, nada se perde:
as duas versões aparecem na lista com a etiqueta "conflito". Abra as duas,
junte o texto e exclua a que sobrar.

## Limites conhecidos

- O texto que aparece na tela pode ir para o swap. Para evitar isso, o swap do
  sistema precisa ser criptografado (configuração do sistema, não do programa).
