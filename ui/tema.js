// Shared base for the windows: the Omarchy palette as CSS variables on :root, the window
// focus class, and the IPC queue (window.NotasIpc.invoke) used by the list and note windows.
// The backend sends every theme key already checked (per-key fallback); the fallback here
// only covers a failed call, so a window never renders without colors.
(() => {
  'use strict';
  const { invoke: invocar } = window.__TAURI__.core;
  const { listen } = window.__TAURI__.event;
  const janela = window.__TAURI__.window.getCurrentWindow();

  // One IPC call at a time per window. Several calls in flight at startup (the theme plus the
  // list or note loads) left the unlock window stuck, so the windows never overlap calls.
  let fila = Promise.resolve();
  function invoke(cmd, args) {
    const p = fila.then(() => invocar(cmd, args));
    fila = p.then(() => {}, () => {});
    return p;
  }
  window.NotasIpc = { invoke };

  const PADRAO = {
    background: '#121212',
    foreground: '#bebebe',
    accent: '#e68e0d',
    lighter_background: '#1e1e1e',
    muted: '#333333',
    selection: '#2a2a2a',
    light_foreground: '#8a8a8d',
    mode: 'dark',
  };
  const VARIAVEIS = {
    background: '--bg',
    foreground: '--fg',
    accent: '--accent',
    lighter_background: '--bg2',
    muted: '--muted',
    selection: '--sel',
    light_foreground: '--fg2',
  };
  const HEX = /^#[0-9a-fA-F]{6}$/;

  function aplicar(tema) {
    const raiz = document.documentElement;
    for (const chave of Object.keys(VARIAVEIS)) {
      const valor = tema && HEX.test(tema[chave]) ? tema[chave] : PADRAO[chave];
      raiz.style.setProperty(VARIAVEIS[chave], valor);
    }
    raiz.dataset.mode = tema && tema.mode === 'light' ? 'light' : 'dark';
  }

  // Window focus: the active window gets the accent border (see style.css).
  function marcarFoco(ativa) {
    document.body.classList.toggle('ativa', ativa);
  }

  // Read after the page's own first call was sent (see the note on the queue above).
  aplicar(PADRAO);
  window.addEventListener('load', () => invoke('tema').then(aplicar, () => {}));
  listen('tema-mudou', (ev) => aplicar(ev.payload));
  janela.onFocusChanged(({ payload }) => marcarFoco(payload)).catch(() => {});

  window.NotasTema = { aplicar };
})();
