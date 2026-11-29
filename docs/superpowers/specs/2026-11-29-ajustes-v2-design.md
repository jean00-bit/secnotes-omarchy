# Notas Seguras — ajustes v2 (depois do primeiro teste)

Data: 2026-11-29. Baseado no teste do Jean com a versão 2d404a2.

## O que o Jean pediu
1. A nota nova aparece em cima da lista e ele não consegue soltá-la para flutuar na tela.
2. Design "do Omarchy": as cores seguem o tema atual do Omarchy.
3. Editar a nota direto no cartão da lista.
4. Um marcador de cor (vermelho, amarelo, verde, azul) em forma de ícone, tanto na nota flutuante quanto no cartão da lista.
5. A janela da lista precisa poder ser movida e redimensionada.
6. O botão Bloquear vira só um ícone de cadeado.
7. O botão Nova nota vira só um "+".
8. Construir usando o agente mais barato.

## Decisões do Jean
- **Fundo do tema + ícone:** nota e lista usam o fundo, o texto e o destaque do tema do Omarchy. A cor da nota aparece apenas como um marcador colorido.
- **Editar direto no cartão:** o texto do cartão na lista é editável.

## Design (minhas propostas)
- **Tema:**
  - O backend lê `~/.local/state/omarchy/current/theme/colors.toml` (chaves `background`, `foreground`, `accent`, `lighter_background`, `muted`, `selection`, `light_foreground`, `red`, `yellow`, `green`, `blue` e `mode`) e entrega isso à interface como variáveis CSS.
  - Ele observa esse arquivo e, quando o Jean troca de tema, as janelas se atualizam.
  - Se o arquivo não existir, usa um tema escuro padrão.
  - Fonte: a monoespaçada do sistema (JetBrainsMono Nerd Font no Omarchy).
  - Visual Omarchy: cantos retos ou pouco arredondados, borda fina na cor `accent` na janela ativa e nada de gradiente.
- **Marcador de cor:** uma bolinha ● (ou uma faixa vertical à esquerda do cartão) na cor fixa da nota.
  - As cores são fixas e não vêm do tema, porque no tema atual o "yellow" é vermelho: vermelho `#ff3b30`, amarelo `#ffd60a`, verde `#34c759`, azul `#0a84ff`.
  - Clicar no marcador abre as 4 opções de cor, tanto na nota quanto no cartão.
- **Lista:**
  - Cabeçalho: `+`, ícone de cadeado e ⚙.
  - O cabeçalho é a área para arrastar a janela, e um puxador ◢ no canto redimensiona.
  - A lista também abre sem a borda do sistema, como as notas.
- **Cartão:**
  - Marcador de cor, texto completo editável (o mesmo editor da nota, com salvamento automático e a mesma proteção contra conflito), data, botão ↗ "soltar" (abre a nota flutuante) e 🗑.
  - Se a nota já estiver aberta flutuando, o cartão mostra o texto só para leitura, com "aberta"; clicar traz a nota para frente. Isso evita editar a mesma nota em dois lugares ao mesmo tempo.
- **Nota nova:** abre como nota flutuante ao lado da lista, sem ficar por cima dela. Se não couber à direita, vai à esquerda; se não couber dos dois lados, com um deslocamento.
- **Nota flutuante:**
  - Barra de cima: marcador ●, `+`, `☰` e `×`.
  - A barra de formatação embaixo continua igual, e o arrastar pela barra de cima continua.
- **Modelo:** implementação com o modelo mais barato, como o Jean pediu. As revisões também usam um modelo barato.

## Fora de escopo
- Mudanças no formato dos arquivos ou na criptografia: a cor continua sendo o campo `cor`.
