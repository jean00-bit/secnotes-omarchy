// List window: every note as a card, newest first.
(() => {
  'use strict';
  const { invoke } = window.__TAURI__.core;
  const { listen } = window.__TAURI__.event;
  const $ = (id) => document.getElementById(id);

  let confirmando = null; // file whose delete confirmation is open
  let erroCard = null;    // { file, msg }
  let recarregando = false;
  let deNovo = false;

  const dois = (n) => String(n).padStart(2, '0');
  function data(ms) {
    const d = new Date(ms);
    return `${dois(d.getDate())}/${dois(d.getMonth() + 1)}/${d.getFullYear()} ${dois(d.getHours())}:${dois(d.getMinutes())}`;
  }

  function erroGeral(msg) {
    $('erro').hidden = !msg;
    $('erro').textContent = msg || '';
  }

  function el(tag, cls, texto) {
    const e = document.createElement(tag);
    if (cls) e.className = cls;
    if (texto !== undefined) e.textContent = texto;
    return e;
  }

  function card(n) {
    const c = el('article', 'card ' + n.cor);
    const preview = n.preview.trim();
    c.appendChild(el('div', 'preview' + (preview ? '' : ' sem-texto'), preview || 'Nota vazia'));

    const rodape = el('div', 'rodape');
    rodape.appendChild(el('span', null, data(n.editada_em)));
    if (n.conflito) rodape.appendChild(el('span', 'badge', 'conflito'));
    c.appendChild(rodape);

    const lixo = el('button', 'lixeira', '🗑');
    lixo.type = 'button';
    lixo.title = 'Excluir';
    lixo.addEventListener('click', (ev) => {
      ev.stopPropagation();
      confirmando = n.file;
      erroCard = null;
      render(ultimo);
    });
    c.appendChild(lixo);

    if (confirmando === n.file) {
      const box = el('div', 'confirmar');
      box.appendChild(el('span', null, 'Excluir esta nota de vez?'));
      const sim = el('button', 'btn', 'Excluir');
      sim.type = 'button';
      const nao = el('button', 'btn-claro', 'Cancelar');
      nao.type = 'button';
      box.addEventListener('click', (ev) => ev.stopPropagation());
      sim.addEventListener('click', () => excluir(n.file));
      nao.addEventListener('click', () => {
        confirmando = null;
        erroCard = null;
        render(ultimo);
      });
      box.appendChild(sim);
      box.appendChild(nao);
      c.appendChild(box);
      paraFocar = nao;
    }
    if (erroCard && erroCard.file === n.file) c.appendChild(el('p', 'erro', erroCard.msg));

    const abrir = () => invoke('abrir_nota', { file: n.file }).catch((e) => erroGeral(String(e)));
    c.tabIndex = 0;
    c.addEventListener('click', abrir);
    c.addEventListener('keydown', (ev) => {
      if (ev.target === c && (ev.key === 'Enter' || ev.key === ' ')) {
        ev.preventDefault();
        abrir();
      }
    });
    return c;
  }

  let ultimo = { notas: [], ilegiveis: 0, pasta_indisponivel: false };

  let paraFocar = null; // the confirmation's "Cancelar", focused after rendering

  function render(lista) {
    ultimo = lista;
    paraFocar = null;
    const box = $('notas');
    box.replaceChildren();
    if (confirmando && !lista.notas.some((n) => n.file === confirmando)) confirmando = null;
    if (lista.notas.length === 0) {
      box.appendChild(el('p', 'vazio', lista.pasta_indisponivel ? '' : 'Nenhuma nota ainda.'));
    }
    for (const n of lista.notas) box.appendChild(card(n));
    $('ilegiveis').hidden = !lista.ilegiveis;
    $('ilegiveis').textContent = `${lista.ilegiveis} arquivo(s) não puderam ser lidos`;
    $('indisponivel').hidden = !lista.pasta_indisponivel;
    if (paraFocar) paraFocar.focus();
  }

  // Serialized: a reload requested while one runs is done once more afterwards.
  async function recarregar() {
    if (recarregando) {
      deNovo = true;
      return;
    }
    recarregando = true;
    try {
      do {
        deNovo = false;
        try {
          render(await invoke('listar'));
          erroGeral('');
        } catch (e) {
          if (String(e) !== 'Bloqueado') erroGeral(String(e));
        }
      } while (deNovo);
    } finally {
      recarregando = false;
    }
  }

  async function excluir(file) {
    try {
      await invoke('excluir_nota', { file });
      confirmando = null;
      erroCard = null;
    } catch (e) {
      // Usually "alterada em outro PC": the reload below refreshes the hash, so the user
      // sees the newer text and can confirm again.
      erroCard = { file, msg: String(e) };
    }
    await recarregar();
  }

  $('b-nova').addEventListener('click', () => {
    invoke('nova_nota').catch((e) => erroGeral(String(e)));
  });
  $('b-bloquear').addEventListener('click', () => {
    invoke('bloquear').catch((e) => erroGeral(String(e)));
  });
  $('b-pasta').addEventListener('click', async () => {
    const painel = $('painel-pasta');
    if (!painel.hidden) {
      painel.hidden = true;
      return;
    }
    try {
      const { pasta } = await invoke('estado_inicial');
      $('pasta-atual').textContent = pasta || '';
    } catch (_) {
      $('pasta-atual').textContent = '';
    }
    painel.hidden = false;
  });
  $('b-fechar-painel').addEventListener('click', () => { $('painel-pasta').hidden = true; });
  $('b-trocar').addEventListener('click', async () => {
    try {
      // A different folder locks the app (this window closes); the same one changes nothing.
      await invoke('escolher_pasta');
      $('painel-pasta').hidden = true;
    } catch (e) {
      erroGeral(String(e));
    }
  });

  listen('notas-mudaram', recarregar);
  listen('nota-salva-conflito', recarregar);
  recarregar();
})();
