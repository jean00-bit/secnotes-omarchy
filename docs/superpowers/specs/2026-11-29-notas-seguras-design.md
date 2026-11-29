# Notas Seguras — design

Data: 2026-11-29

## Intenção

O Jean usa o Notas Autoadesivas do Windows, mas não quer as notas guardadas na
Microsoft. Quer um programa igual, simples, em que **as notas ficam com ele e
criptografadas**. O programa precisa rodar no Windows e no Omarchy (Arch +
Hyprland). Quem sincroniza é o Google Drive: o cliente oficial no Windows e o
rclone no Omarchy. Cada um sincroniza uma pasta local, e o programa só lê e
grava nessa pasta. **O programa não faz login em nada e não acessa a rede.**

Nesta fase: **só o Omarchy**. O Jean quer testar e ajustar até o programa ficar
do jeito que ele quer. Windows e rclone ficam para depois.

## Objetivos

- Notas que flutuam na tela, cada uma na sua janela, como post-its.
- Texto com formatação: negrito, itálico, sublinhado, riscado e lista com
  marcadores, pelos botões e por Ctrl+B, Ctrl+I e Ctrl+U.
- 4 cores: **verde, amarelo, vermelho e azul**, uma por nota, escolhida na
  própria nota.
- Uma janela com a lista de todas as notas: criar, abrir e excluir.
- Cada nota é um arquivo criptografado próprio, dentro de uma pasta que o Jean
  escolhe nas configurações.
- Só dá para abrir com a senha mestra.
- O mesmo formato de pasta e arquivos deve funcionar depois no Windows, com a
  mesma senha.

## Não objetivos (agora)

- Minimizar ou recolher notas (o Jean recusou).
- Build e instalador para Windows, e configuração do rclone. São etapas
  futuras, mas o design não pode impedir nenhuma das duas.
- Imagens, lembretes, busca, tags, celular.
- Qualquer conexão de rede, conta ou login.

## Anti-objetivos (é falha mesmo que funcione)

- Texto da nota em claro em qualquer lugar do disco: cache, log, arquivo
  temporário ou nome de arquivo.
- Senha ou chave gravada em disco.
- Perder uma nota por causa de um conflito de sincronização.
- Ficar pesado, ou parecer "app de empresa". Tem que ser leve e direto.

## Restrições

- Omarchy: Hyprland (Wayland). Tiling por padrão, então as janelas precisam de
  regra de flutuar. Já tem webkit2gtk-4.1, gtk3, Rust/cargo, node e rclone.
- A pasta vai ser sincronizada por terceiros (Drive/rclone). Arquivos podem
  aparecer, mudar ou sumir a qualquer momento, e podem surgir cópias de
  conflito com nomes diferentes. Exemplos: `x (1).note` no Drive e
  `x.note.conflict1` no rclone bisync.

## Abordagens consideradas

1. **Tauri 2 (Rust + interface web) — escolhida.** É leve (cerca de 10 MB) e
   aguenta várias janelas. A criptografia fica no Rust (crates `argon2` e
   `chacha20poly1305`). A edição com formatação usa a interface web. Gera
   pacote para Linux agora e `.exe` para Windows depois.
2. Qt: é nativo e combina com o Omarchy, mas o empacotamento para Windows dá
   mais trabalho e o editor de texto com formatação é mais limitado.
3. Electron: é fácil de fazer, mas são uns 150 MB e cada janela de nota pesa na
   memória.

Escolha minha (Claude). O Jean deixou o "como" comigo e não contestou o Tauri.

## O que o Jean decidiu

- Um arquivo criptografado por nota, todos numa pasta escolhida por ele.
- Abre só com senha. Sem login, sem Google dentro do programa.
- Cores: verde, amarelo, vermelho e azul.
- Sem minimizar.
- Janela com a lista de todas as notas.
- Agora só Omarchy, para testar e iterar.

## Design (minhas propostas, marcadas)

### Fluxo de uso
- **Primeira vez (proposta):** a tela pede a pasta das notas. Se a pasta está
  vazia, pede para **criar** a senha (digitada duas vezes) e avisa, em letras
  claras, que sem a senha as notas não têm recuperação. Se a pasta já tem um
  cofre (outro PC), pede a senha existente.
- **Todo dia (proposta):** o programa abre e pede a senha. A chave fica só na
  memória. Errou a senha: mensagem de erro e tenta de novo.
- A lista de notas abre depois da senha. As notas que estavam abertas da última
  vez nesse PC reabrem na mesma posição e tamanho.
- **Fechar a lista não fecha o programa (proposta):** as notas continuam na
  tela. O programa termina quando todas as janelas fecham. Abrir o programa de
  novo (ou o atalho) com ele já rodando traz a lista para frente. Ele roda numa
  instância só.
- **Atalho Super+N (proposta)** abre o programa ou traz a lista para frente.
  Também aparece no launcher do Omarchy.
- **Bloquear (proposta):** botão na lista que fecha todas as notas, apaga a
  chave da memória e volta para a tela de senha.

### Áreas de trabalho e bloqueio automático (decisão do Jean)
- **Cada nota fica na área de trabalho onde foi criada.** Uma nota nova abre na
  área atual. O `local.json` guarda, para cada nota aberta, a área de trabalho,
  o monitor, a posição e o tamanho. Ao reabrir, o programa as restaura com
  comandos do Hyprland (`hyprctl dispatch`), já que no Wayland o próprio
  programa não pode posicionar as janelas. Se o Jean mover a nota para outra
  área, o programa guarda a nova área. Abrir uma nota pela lista leva até a
  área dela.
- **Bloqueia junto com a tela do Omarchy.** Quando a tela é bloqueada
  (hyprlock, manualmente ou por inatividade), o programa faz o mesmo que o
  botão "Bloquear": fecha as notas, zera a chave e, quando a tela desbloqueia,
  pede a senha. As notas que estavam abertas voltam depois da senha. Como
  detectar o bloqueio (sinal do logind ou outro meio) fica com quem construir,
  desde que funcione com o bloqueio padrão do Omarchy.

### Nota (janela)
- Sem a borda do sistema. Barra de cima na cor da nota com: `+` (nova nota),
  as 4 bolinhas de cor, `☰` (abre a lista) e `×` (fecha a nota, sem excluir).
- Corpo: editor de texto. Embaixo, barra de formatação B I U S •.
- Arrastar pela barra move a nota. Ela pode ser redimensionada.
- Salva sozinha, cerca de 1 segundo depois que você para de digitar, e ao
  fechar.

### Lista (janela)
- Botão "Nova nota", "Bloquear" e "Configurações" (trocar a pasta).
- Um cartão por nota, na cor dela, com as primeiras linhas e a data da última
  edição, da mais recente para a mais antiga. Clicar abre a nota ou traz para
  frente.
- Excluir: ícone de lixeira no cartão, com confirmação dentro do próprio
  programa ("Excluir esta nota de vez?"). Apaga o arquivo da pasta.

### Armazenamento
- **Pasta:** escolhida pelo Jean. Contém `cofre.json` e os arquivos `*.note`.
- **`cofre.json`:** versão do formato, salt aleatório de 16 bytes, parâmetros
  do Argon2id e um "verificador". O verificador é um texto conhecido, cifrado
  com a chave, e serve para saber se a senha está certa. Não contém nada
  secreto em claro.
- **Chaves (minha decisão, após revisão):** o cofre tem uma **chave mestra
  aleatória** de 32 bytes. Ela fica guardada no `cofre.json`, cifrada
  (XChaCha20-Poly1305) por uma chave derivada da senha com Argon2id(senha,
  salt). Os parâmetros do Argon2id são fortes (64 MiB, 3 iterações) e iguais
  no Windows. As notas são cifradas com a chave mestra. Assim, trocar a senha
  só reescreve o `cofre.json` e não precisa recifrar as notas. A troca de
  senha fica fora desta fase, mas o formato já permite. Decifrar a chave mestra
  com sucesso faz o papel do "verificador".
- **Arquivo de nota:** nome = 32 caracteres hex aleatórios + `.note`. Conteúdo
  = cabeçalho (magic + versão) + nonce de 24 bytes + XChaCha20-Poly1305 de um
  JSON `{id, cor, html, criada_em, editada_em}`. O cabeçalho entra como dado
  associado (AAD).
- **Gravação atômica:** grava em `.<nome>.tmp` na mesma pasta, faz fsync e
  depois rename. O arquivo temporário já é cifrado.
- **Estado local por PC (proposta):** quais notas estão abertas, a posição e o
  tamanho de cada uma e o caminho da pasta ficam em
  `~/.config/notas-seguras/local.json`. Isso não vai para o Drive, porque as
  telas dos PCs são diferentes. O arquivo não tem texto de nota.
- **Formatação:** salva como HTML restrito (b, i, u, s, ul, li, br, div, p).
  Tudo o que sai do arquivo passa por um filtro antes de ser exibido.

### Sincronização e conflitos
- O programa observa a pasta. Se um arquivo muda por fora (o Drive trouxe uma
  edição do outro PC), a nota se atualiza na tela, se não estiver sendo
  editada naquele momento.
- **Conflito (proposta):** qualquer arquivo da pasta que decifra com a chave
  vira uma nota, seja qual for o nome dele. Se dois arquivos têm o mesmo `id`
  interno, os dois aparecem na lista com uma etiqueta "conflito". O Jean abre,
  compara e exclui o que não quer. Nada é mesclado nem apagado sozinho.
- **Mudança de fora durante a edição (minha decisão, após revisão):** o
  programa guarda o hash do arquivo que leu. Antes de salvar, confere de novo.
  Se o arquivo mudou por fora desde a leitura, não sobrescreve. Nesse caso,
  grava a versão local num arquivo novo com o mesmo `id`, e as duas aparecem
  como "conflito". O programa nunca sobrescreve uma versão que não leu.
- **Limite aceito:** se o Drive ou o rclone sobrescreverem uma versão sozinhos,
  sem criar cópia, o programa não tem como evitar. Isso só acontece editando a
  mesma nota nos dois PCs antes de sincronizar.
- Arquivo que não decifra (corrompido ou de outro cofre): é ignorado e não é
  apagado. A lista mostra um aviso discreto ("1 arquivo não pôde ser lido").

### Proteção da memória (minha decisão, após revisão)
- Desligar o core dump do processo e dos processos filhos: `RLIMIT_CORE=0` e
  `PR_SET_DUMPABLE=0`.
- Manter a chave mestra fora do swap com `mlock`. Zerar a chave ao bloquear e
  ao sair, usando o crate `zeroize`.
- WebKit sem cache em disco, sem localStorage e sem corretor ortográfico que
  grave em disco. Nada de texto de nota em logs.
- Fora do escopo: o texto exibido pelo WebKit ainda pode ir para o swap. Para
  fechar isso de vez, o swap do sistema precisa ser criptografado, e isso é
  configuração do sistema, não do programa.

### Omarchy
- Instalação local, sem pacote do Arch por enquanto: binário em
  `~/.local/bin/notas-seguras`, atalho `.desktop` em
  `~/.local/share/applications` e regra no Hyprland para as janelas do
  programa flutuarem.

## Fica a critério de quem construir

- Estrutura do projeto, crate de observar pasta, framework da interface web (ou
  nenhum), testes.
- Visual exato das cores (tons de verde, amarelo, vermelho e azul legíveis com
  texto escuro), fonte e tamanhos.
- Tamanho padrão da nota nova e onde ela aparece.
