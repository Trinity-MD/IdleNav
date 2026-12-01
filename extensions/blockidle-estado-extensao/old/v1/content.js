(() => {
  if (window.__biCopiarEstadoInstalado) return;
  window.__biCopiarEstadoInstalado = true;

  let ultimoEstadoJson = null;

  // Escuta passivamente a resposta de /api/estado que o próprio jogo faz
  const fetchOriginal = window.fetch;
  window.fetch = async function (...args) {
    const resposta = await fetchOriginal.apply(this, args);
    try {
      const req = args[0];
      const url = typeof req === 'string' ? req : (req && req.url) || '';
      if (url.includes('/api/estado') && resposta && resposta.ok) {
        resposta.clone().text().then((txt) => {
          if (txt && txt.includes('"estado"')) {
            ultimoEstadoJson = txt;
            atualizarVisualBotao();
          }
        }).catch(() => {});
      }
    } catch (_) {}
    return resposta;
  };

  const CAMPOS_UTEIS = [
    'id', 'area', 'voltaCombate', 'ouro', 'gemas', 'bits', 'nivel', 'banco',
    'hp', 'hpMax', 'defesa', 'atributos', 'mana', 'classe', 'poderMagico',
    'espada', 'armas', 'armadura', 'estrelas', 'estrelasDragao',
    'reforjas', 'reforjasDe', 'reforjasArm', 'encantos', 'encantosDe',
    'acessorios', 'suporte', 'autoBeber', 'pocaoNivel',
    'habilidades', 'colecoes', 'slayer', 'prog',
    'picareta', 'machado', 'broca', 'mineracao', 'camada',
    'filtroPedra', 'filtroPedraLiberado', 'anas', 'forja',
    'pet', 'petXp', 'petRar', 'guardaPet',
    'compactador', 'autoCompactar', 'apagador', 'minions',
    'cataAndar', 'catacumbasFeitas', 'kuudraFeito',
    'inventario', 'guardado'
  ];

  function filtrarEstadoUtil(txt) {
    try {
      const dados = JSON.parse(txt);
      const est = dados && dados.estado ? dados.estado : dados;
      if (!est || typeof est !== 'object') return txt;

      const limpo = {};
      for (const k of CAMPOS_UTEIS) {
        if (est[k] !== undefined && est[k] !== null) {
          limpo[k] = est[k];
        }
      }
      if (limpo.colecoes && typeof limpo.colecoes === 'object') {
        limpo.colecoes = Object.fromEntries(
          Object.entries(limpo.colecoes).filter(([, v]) => Number(v) > 0)
        );
      }
      if (limpo.inventario && typeof limpo.inventario === 'object') {
        limpo.inventario = Object.fromEntries(
          Object.entries(limpo.inventario).filter(([, v]) => Number(v) > 0)
        );
      }
      return JSON.stringify(limpo, null, 2);
    } catch (_) {
      return txt;
    }
  }

  function copiarTexto(texto) {
    if (navigator.clipboard && navigator.clipboard.writeText) {
      return navigator.clipboard.writeText(texto).catch(() => copiarFallback(texto));
    }
    return Promise.resolve(copiarFallback(texto));
  }

  function copiarFallback(texto) {
    const ta = document.createElement('textarea');
    ta.value = texto;
    ta.style.position = 'fixed';
    ta.style.opacity = '0';
    document.body.appendChild(ta);
    ta.select();
    document.execCommand('copy');
    ta.remove();
  }

  let btn = null;

  function atualizarVisualBotao(mensagemTemp) {
    if (!btn) return;
    if (mensagemTemp) {
      btn.textContent = mensagemTemp;
      return;
    }
    btn.textContent = ultimoEstadoJson ? '📋 Copiar JSON' : '📋 Dê F5 1x';
    btn.style.borderColor = ultimoEstadoJson ? '#4ade80' : '#facc15';
  }

  function montarBotao() {
    if (btn || !document.body) return;
    btn = document.createElement('button');
    btn.type = 'button';
    btn.title = 'Copiar JSON do estado da conta (BlockIdle)';
    Object.assign(btn.style, {
      position: 'fixed',
      right: '10px',
      bottom: '10px',
      zIndex: '999999',
      padding: '6px 10px',
      fontSize: '12px',
      fontFamily: 'system-ui, sans-serif',
      fontWeight: '600',
      color: '#f8fafc',
      background: 'rgba(15, 23, 42, 0.82)',
      border: '1px solid #facc15',
      borderRadius: '8px',
      cursor: 'pointer',
      opacity: '0.65',
      transition: 'opacity 0.15s ease'
    });
    btn.addEventListener('mouseenter', () => { btn.style.opacity = '1'; });
    btn.addEventListener('mouseleave', () => { btn.style.opacity = '0.65'; });
    btn.addEventListener('click', async (ev) => {
      if (!ultimoEstadoJson) {
        atualizarVisualBotao('⚠️ Dê F5 1x primeiro');
        setTimeout(() => atualizarVisualBotao(), 2000);
        return;
      }
      const textoFinal = ev.shiftKey ? ultimoEstadoJson : filtrarEstadoUtil(ultimoEstadoJson);
      await copiarTexto(textoFinal);
      atualizarVisualBotao(ev.shiftKey ? '✅ Completo!' : '✅ Copiado!');
      setTimeout(() => atualizarVisualBotao(), 1800);
    });
    document.body.appendChild(btn);
    atualizarVisualBotao();
  }

  if (document.readyState === 'loading') {
    document.addEventListener('DOMContentLoaded', montarBotao, { once: true });
  } else {
    montarBotao();
  }
})();
