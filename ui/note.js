// Note window: a contenteditable sticky note that saves itself.
(() => {
  'use strict';
  const { invoke } = window.__TAURI__.core;
  const { listen, emit } = window.__TAURI__.event;
  const janela = window.__TAURI__.window.getCurrentWindow();
  const $ = (id) => document.getElementById(id);

  const CORES = ['verde', 'amarelo', 'vermelho', 'azul'];
  const DEBOUNCE_MS = 1000;
  const MSG_CONFLITO = 'Esta nota foi alterada em outro PC. As duas versões estão na lista.';

  const params = new URLSearchParams(location.search);
  let file = params.get('file');
  const id = params.get('id');
  let cor = 'amarelo';
  let carregada = false;
  let dirty = false;
  let timer = null;
  let salvando = Promise.resolve();
  let ultimoSalvo = 0;      // time of our last save, to ignore our own folder events
  let falhouAoFechar = false;
  let emVoo = false;        // a save is in flight
  // Hash of the version the editor shows (from the last read it applied, or its last save).
  // Sent with every save as the expected version: a read that was not applied never counts.
  let base = null;
  let recarga = null;       // reload scheduled for after the 2 s own-save window
  const editor = $('editor');

  function faixa(msg) {
    $('faixa').hidden = !msg;
    $('faixa').textContent = msg || '';
  }

  function aplicarCor(c) {
    cor = CORES.includes(c) ? c : 'amarelo';
    document.body.classList.remove(...CORES);
    document.body.classList.add(cor);
    for (const b of document.querySelectorAll('.cor')) b.classList.toggle('ativa', b.dataset.cor === cor);
  }

  // WebKit writes <strike> for strikeThrough (and may write strong/em); the backend only
  // keeps b, i, u, s, ul, li, br, div, p. Map them before saving so nothing is lost.
  function htmlParaSalvar() {
    const copia = editor.cloneNode(true);
    const troca = { STRIKE: 's', DEL: 's', STRONG: 'b', EM: 'i' };
    for (const velho of copia.querySelectorAll('strike, del, strong, em')) {
      const novo = document.createElement(troca[velho.tagName]);
      while (velho.firstChild) novo.appendChild(velho.firstChild);
      velho.replaceWith(novo);
    }
    return copia.innerHTML;
  }

  function cursorNoFim() {
    editor.focus();
    const r = document.createRange();
    r.selectNodeContents(editor);
    r.collapse(false);
    const s = window.getSelection();
    s.removeAllRanges();
    s.addRange(r);
  }

  function agendarRecarga(ms) {
    clearTimeout(recarga);
    recarga = setTimeout(() => {
      recarga = null;
      if (!dirty && !emVoo && timer === null) carregar(false);
    }, ms);
  }

  async function carregar(inicial) {
    try {
      const n = await invoke('ler_nota', { file });
      if (!inicial) {
        if (n.hash === base) return; // nothing new (usually our own save)
        // Unsaved edits: keep them. The next save still sends the old base, so the backend
        // writes a conflict copy instead of overwriting the version we did not show.
        if (dirty || emVoo || timer !== null) return;
        // Right after our own save: try again once the window is over.
        const espera = 2000 - (Date.now() - ultimoSalvo);
        if (espera > 0) {
          agendarRecarga(espera + 50);
          return;
        }
      }
      aplicarCor(n.cor);
      // n.html comes from the backend, which sanitized it after decrypting.
      if (editor.innerHTML !== n.html) {
        const tinhaFoco = document.activeElement === editor;
        editor.innerHTML = n.html;
        if (tinhaFoco && !inicial) cursorNoFim();
      }
      base = n.hash;
      if (inicial) {
        // Editable only now: typing before the first load would be dropped.
        editor.contentEditable = 'true';
        cursorNoFim();
      }
      carregada = true;
      if (inicial) faixa('');
    } catch (e) {
      if (inicial) faixa(String(e));
    }
  }

  function marcar() {
    if (!carregada) return;
    dirty = true;
    clearTimeout(timer);
    timer = setTimeout(salvar, DEBOUNCE_MS);
  }

  // Saves are chained so two never run at once; resolves to an error string or null.
  function salvar() {
    clearTimeout(timer);
    timer = null;
    salvando = salvando.then(async () => {
      if (!dirty || !carregada) return null;
      const html = htmlParaSalvar();
      dirty = false; // typing during the save marks it dirty again
      emVoo = true;
      try {
        const r = await invoke('salvar_nota', { file, id, cor, html, base });
        ultimoSalvo = Date.now();
        base = r.hash;
        if (r.file !== file) file = r.file;
        if (r.conflito) faixa(MSG_CONFLITO);
        else if ($('faixa').textContent !== MSG_CONFLITO) faixa('');
        return null;
      } catch (e) {
        dirty = true;
        faixa(String(e));
        return String(e);
      } finally {
        emVoo = false;
      }
    });
    return salvando;
  }

  editor.addEventListener('input', marcar);

  // Paste as plain text: rich HTML from other apps would carry styles the note cannot keep.
  editor.addEventListener('paste', (ev) => {
    ev.preventDefault();
    const texto = (ev.clipboardData && ev.clipboardData.getData('text/plain')) || '';
    document.execCommand('insertText', false, texto);
  });
  editor.addEventListener('drop', (ev) => ev.preventDefault());

  // Remember the editor's last selection, so a toolbar button reached with the keyboard
  // (focus leaves the editor) still formats the text that was selected.
  let ultimaSelecao = null;
  document.addEventListener('selectionchange', () => {
    const s = window.getSelection();
    if (s.rangeCount && editor.contains(s.anchorNode)) ultimaSelecao = s.getRangeAt(0).cloneRange();
  });
  function focarComSelecao() {
    if (document.activeElement === editor) return;
    editor.focus();
    if (ultimaSelecao) {
      const s = window.getSelection();
      s.removeAllRanges();
      s.addRange(ultimaSelecao);
    }
  }

  for (const b of document.querySelectorAll('.barra-baixo [data-cmd]')) {
    b.addEventListener('mousedown', (ev) => ev.preventDefault()); // keep the selection
    b.addEventListener('click', () => {
      focarComSelecao();
      document.execCommand(b.dataset.cmd, false, null);
      marcar();
    });
  }

  for (const b of document.querySelectorAll('.cor')) {
    b.addEventListener('mousedown', (ev) => ev.preventDefault());
    b.addEventListener('click', () => {
      if (!carregada || b.dataset.cor === cor) return;
      aplicarCor(b.dataset.cor);
      dirty = true;
      salvar();
    });
  }

  $('b-nova').addEventListener('click', () => invoke('nova_nota').catch((e) => faixa(String(e))));
  $('b-lista').addEventListener('click', () => invoke('abrir_lista').catch((e) => faixa(String(e))));
  // Only the × removes the note from the set reopened at the next unlock; any other close
  // (Super+W, shutdown/logout closing every window, lock) keeps it.
  $('b-fechar').addEventListener('click', async () => {
    await invoke('fechar_pelo_x', { sim: true }).catch(() => {});
    janela.close();
  });
  $('alca').addEventListener('mousedown', (ev) => {
    ev.preventDefault();
    janela.startResizeDragging('SouthEast').catch(() => {});
  });

  // Close (× or the compositor): save first. If the save fails, keep the window open once
  // so the text is not lost silently; a second close discards.
  janela.onCloseRequested(async (ev) => {
    const err = await salvar();
    if (err && err !== 'Bloqueado' && !falhouAoFechar) {
      falhouAoFechar = true;
      ev.preventDefault();
      invoke('fechar_pelo_x', { sim: false }).catch(() => {});
      faixa(err + ' Feche de novo para descartar.');
    }
  });

  // Lock: the backend asks every note to save now and waits for one "salvo" per window.
  listen('salvar-agora', async () => {
    await salvar();
    await emit('salvo', { label: janela.label });
  });

  listen('notas-mudaram', () => {
    if (!dirty && !emVoo && timer === null) carregar(false);
  });

  aplicarCor('amarelo');
  if (file && id) carregar(true);
  else faixa('Nota inválida');
})();
