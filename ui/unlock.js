// Unlock window: choose the folder, create the vault or open it.
(() => {
  'use strict';
  const { invoke } = window.__TAURI__.core;
  const $ = (id) => document.getElementById(id);

  const views = ['v-escolher', 'v-confirmar', 'v-parecido', 'f-criar', 'f-abrir'];
  let ocupado = false;

  function mostrar(id) {
    for (const v of views) $(v).hidden = v !== id;
    const desbloqueio = id === 'f-abrir';
    $('titulo').hidden = desbloqueio;
    document.body.classList.toggle('desbloqueio', desbloqueio);
  }

  function erro(msg) {
    $('erro').textContent = msg || '';
    $('erro').hidden = !msg;
  }

  function mostrarPasta(pasta) {
    $('pasta').hidden = !pasta;
    $('pasta').textContent = pasta ? 'Pasta: ' + pasta : '';
  }

  async function carregar() {
    erro('');
    let estado;
    try {
      estado = await invoke('estado_inicial');
    } catch (e) {
      erro(String(e));
      return;
    }
    const { pasta, pasta_estado } = estado;
    $('faltando').hidden = true;
    switch (pasta_estado) {
      case 'has_vault':
        mostrarPasta(null);
        mostrar('f-abrir');
        $('senha').value = '';
        $('senha').disabled = false;
        $('senha').focus();
        break;
      case 'empty':
        mostrarPasta(pasta);
        mostrar('f-criar');
        $('senha-nova').focus();
        break;
      case 'not_empty_no_vault':
        mostrarPasta(pasta);
        mostrar('v-confirmar');
        break;
      case 'vault_lookalike':
        // Never offer to create a second vault next to a copy of the first.
        mostrarPasta(pasta);
        mostrar('v-parecido');
        break;
      case 'missing':
        mostrarPasta(null);
        $('faltando').textContent = 'Pasta não encontrada: ' + pasta;
        $('faltando').hidden = false;
        $('b-escolher').textContent = 'Escolher outra pasta';
        mostrar('v-escolher');
        break;
      default:
        mostrarPasta(null);
        $('b-escolher').textContent = 'Escolher pasta das notas';
        mostrar('v-escolher');
    }
  }

  async function escolher() {
    if (ocupado) return;
    ocupado = true;
    erro('');
    try {
      const escolhida = await invoke('escolher_pasta');
      if (escolhida) await carregar();
    } catch (e) {
      erro(String(e));
    } finally {
      ocupado = false;
    }
  }

  // Disable the submit control while Argon2 runs.
  async function executar(controle, texto, cmd, args, limpar, atributo = 'textContent') {
    if (ocupado) return;
    ocupado = true;
    erro('');
    const original = controle[atributo];
    controle.disabled = true;
    controle[atributo] = texto;
    try {
      await invoke(cmd, args);
      // Success: the backend opens the list and destroys this window.
    } catch (e) {
      erro(String(e));
      const msg = String(e);
      if (msg.startsWith('Pasta não encontrada') || msg.startsWith('Nenhuma pasta') ||
          msg.startsWith('Já existe um cofre') || msg.startsWith('Nenhum cofre') ||
          msg.startsWith('Esta pasta tem um arquivo parecido')) {
        await carregar();
        erro(msg);
      }
    } finally {
      controle.disabled = false;
      controle[atributo] = original;
      limpar();
      ocupado = false;
    }
  }

  $('b-escolher').addEventListener('click', escolher);
  for (const b of document.querySelectorAll('.b-outra')) b.addEventListener('click', escolher);

  $('b-verificar').addEventListener('click', () => carregar());

  $('b-confirmar').addEventListener('click', () => {
    erro('');
    mostrar('f-criar');
    $('senha-nova').focus();
  });

  $('f-criar').addEventListener('submit', (ev) => {
    ev.preventDefault();
    const senha = $('senha-nova').value;
    const confirmacao = $('senha-repete').value;
    executar($('b-criar'), 'Criando…', 'criar_cofre', { senha, confirmacao }, () => {});
  });

  $('f-abrir').addEventListener('submit', (ev) => {
    ev.preventDefault();
    const campo = $('senha');
    const senha = campo.value;
    campo.value = '';
    executar(campo, 'Abrindo…', 'desbloquear', { senha }, () => campo.focus(), 'placeholder');
  });

  carregar();
})();
