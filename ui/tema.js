// Shared base for the windows: the Omarchy palette as CSS variables on :root and the window
// focus class.
// The backend sends every theme key already checked (per-key fallback); the fallback here
// only covers a failed call, so a window never renders without colors.
(() => {
  'use strict';
  const { invoke } = window.__TAURI__.core;
  const { listen } = window.__TAURI__.event;
  const janela = window.__TAURI__.window.getCurrentWindow();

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

  // Translucent look (style.css `.vidro`) only where the window itself is transparent: the
  // backend makes it so everywhere but Windows.
  if (!/Windows/i.test(navigator.userAgent)) document.documentElement.classList.add('vidro');

  // The backend injects the current theme before any page script runs (Linux), so the first
  // paint already has the right colors. Otherwise the fallback is applied now and the real
  // theme is requested once the page has loaded.
  const inicial = window.__SEC_NOTES_TEMA__;
  aplicar(inicial || PADRAO);
  if (!inicial) {
    window.addEventListener('load', () => invoke('tema').then(aplicar, () => {}));
  }
  listen('tema-mudou', (ev) => aplicar(ev.payload));
  janela.onFocusChanged(({ payload }) => marcarFoco(payload)).catch(() => {});

  window.NotasTema = { aplicar };
})();
