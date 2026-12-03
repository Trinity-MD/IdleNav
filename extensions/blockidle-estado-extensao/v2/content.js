(() => {
  const hasWindow = typeof window !== 'undefined';
  const hasDoc = typeof document !== 'undefined';

  if (hasWindow && window.__biExtV2Instalado) return;
  if (hasWindow) window.__biExtV2Instalado = true;

  // ---------------------------------------------------------------------------
  // 1. Catalogo de Crafts (carregado dinamicamente dos modulos do BlockIdle)
  // ---------------------------------------------------------------------------
  const FALLBACK_NAMES = {
    hot_potato_book: 'Livro de Batata Quente',
    ench_baked_potato: 'Batata Assada Encantada',
    ench_potato: 'Batata Encantada',
    baked_potato: 'Batata Assada',
    potato: 'Batata',
    paper: 'Papel',
    sugar_cane: 'Cana-de-Açúcar',
    wheat: 'Trigo',
    ench_wheat: 'Trigo Encantado',
    ench_hay_bale: 'Fardo de Feno Encantado',
    carrot: 'Cenoura',
    ench_carrot: 'Cenoura Encantada',
    ender_pearl: 'Pérola do End',
    ench_ender_pearl: 'Pérola Encantada',
    oak_log: 'Tronco de Carvalho',
    oak_planks: 'Tábuas de Carvalho',
    stick: 'Gravetos',
    cobblestone: 'Pedregulho',
    ench_cobblestone: 'Pedregulho Encantado',
    coal: 'Carvão',
    ench_coal: 'Carvão Encantado',
    diamond: 'Diamante',
    ench_diamond: 'Diamante Encantado',
    emerald: 'Esmeralda',
    ench_emerald: 'Esmeralda Encantada',
    lapis_lazuli: 'Lápis-Lazúli',
    ench_lapis_lazuli: 'Lápis Encantado',
    redstone: 'Redstone',
    ench_redstone: 'Redstone Encantada',
    rotten_flesh: 'Carne Podre',
    ench_rotten_flesh: 'Carne Podre Encantada',
    string: 'Linha',
    ench_string: 'Linha Encantada',
    ouro: 'Ouro (Moedas)',
  };

  function createFallbackRecipes() {
    const map = new Map();
    const put = (id, nome, categoria, outQty, ingredients, fonte, meta) => {
      map.set(id, { id, nome, categoria, outQty, ingredients, fonte, meta: meta || '' });
    };
    put('hot_potato_book', 'Livro de Batata Quente', 'Fazenda', 1, { ench_baked_potato: 1, paper: 3 }, 'CRAFTS_SB');
    put('ench_baked_potato', 'Batata Assada Encantada', 'Encantados', 1, { ench_potato: 160 }, 'ENCANTADOS');
    put('ench_potato', 'Batata Encantada', 'Encantados', 1, { potato: 160 }, 'ENCANTADOS');
    put('baked_potato', 'Batata Assada', 'Fornalha', 1, { potato: 1 }, 'FUNDICAO');
    put('paper', 'Papel', 'Mesa', 3, { sugar_cane: 3 }, 'RECEITAS');
    put('ench_wheat', 'Trigo Encantado', 'Encantados', 1, { wheat: 160 }, 'ENCANTADOS');
    put('ench_hay_bale', 'Fardo de Feno Encantado', 'Encantados', 1, { ench_wheat: 160 }, 'ENCANTADOS');
    put('ench_carrot', 'Cenoura Encantada', 'Encantados', 1, { carrot: 160 }, 'ENCANTADOS');
    put('ench_ender_pearl', 'Pérola Encantada', 'Encantados', 1, { ender_pearl: 160 }, 'ENCANTADOS');
    return map;
  }

  function formatIdTitle(id) {
    return String(id || '')
      .replace(/^sb_/, '')
      .replace(/^ench_block_/, 'Bloco Enc. ')
      .replace(/^ench_/, 'Enc. ')
      .replace(/_/g, ' ')
      .replace(/\b\w/g, (c) => c.toUpperCase());
  }

  function prettifyCategory(raw) {
    const m = {
      mineracao: 'Mineração',
      lenhador: 'Lenhador',
      combate: 'Combate',
      fazenda: 'Fazenda',
      pesca: 'Pesca',
      encantamento: 'Encantamento',
      catacumba: 'Catacumbas',
      forja: 'Forja',
      encantados: 'Encantados',
      mesa: 'Mesa',
      armaduras: 'Armaduras',
      gemas: 'Gemas',
      fornalha: 'Fornalha',
    };
    const key = String(raw || '').toLowerCase();
    return m[key] || (raw ? String(raw).replace(/\b\w/g, (c) => c.toUpperCase()) : 'Outros');
  }

  function cleanIngredients(obj) {
    const out = {};
    if (!obj || typeof obj !== 'object') return out;
    for (const [k, v] of Object.entries(obj)) {
      const q = Number(v);
      if (k && Number.isFinite(q) && q > 0) out[k] = q;
    }
    return out;
  }

  function buildCatalogFromModules(cat, sb, arm) {
    const names = new Map(Object.entries(FALLBACK_NAMES));
    const recipes = new Map();
    const prices = new Map();
    const sacks = {};
    let sackTiers = null;

    const getName = (id) => {
      if (cat && typeof cat.nomeItem === 'function') {
        try {
          const n = cat.nomeItem(id);
          if (n && n !== id) return n;
        } catch (_) {}
      }
      if (cat && cat.ITENS && cat.ITENS[id] && cat.ITENS[id].nome) return cat.ITENS[id].nome;
      if (sb && sb.FORJA_ITENS && sb.FORJA_ITENS[id] && sb.FORJA_ITENS[id].pt) return sb.FORJA_ITENS[id].pt;
      if (arm && arm.ARMADURAS_SB && arm.ARMADURAS_SB[id] && Array.isArray(arm.ARMADURAS_SB[id].n)) {
        return arm.ARMADURAS_SB[id].n[0] || formatIdTitle(id);
      }
      return names.get(id) || formatIdTitle(id);
    };

    if (cat && cat.ITENS) {
      for (const [id, info] of Object.entries(cat.ITENS)) {
        if (info && info.nome) names.set(id, info.nome);
        const p = Number(info && info.preco);
        if (Number.isFinite(p) && p > 0) prices.set(id, p);
      }
    }
    if (sb && sb.FORJA_ITENS) {
      for (const [id, info] of Object.entries(sb.FORJA_ITENS)) {
        if (info && info.pt) names.set(id, info.pt);
      }
    }
    if (arm && arm.ARMADURAS_SB) {
      for (const [id, info] of Object.entries(arm.ARMADURAS_SB)) {
        if (info && Array.isArray(info.n) && info.n[0]) names.set(id, info.n[0]);
      }
    }

    // 1. ENCANTADOS
    if (cat && cat.ENCANTADOS) {
      for (const [id, info] of Object.entries(cat.ENCANTADOS)) {
        if (!info || !info.base) continue;
        const qty = typeof cat.qtdCompactar === 'function' ? Number(cat.qtdCompactar(id)) : (info.qtd || cat.COMPACTAR || 160);
        const ing = cleanIngredients({ [info.base]: qty });
        if (Object.keys(ing).length > 0) {
          recipes.set(id, {
            id,
            nome: getName(id),
            categoria: 'Encantados',
            outQty: 1,
            ingredients: ing,
            fonte: 'ENCANTADOS',
            meta: info.nivel ? `Nível ${info.nivel}` : '',
          });
        }
      }
    }

    // 2. FORJA_ITENS
    if (sb && sb.FORJA_ITENS) {
      for (const [id, info] of Object.entries(sb.FORJA_ITENS)) {
        if (!info || !info.custo) continue;
        const ing = cleanIngredients(info.custo);
        if (Object.keys(ing).length > 0) {
          const meta = info.min ? `Forja · ${info.min >= 60 ? `${Math.round(info.min / 6) / 10}h` : `${info.min}m`}` : 'Forja';
          recipes.set(id, {
            id,
            nome: getName(id),
            categoria: 'Forja',
            outQty: Number(info.qtd) || 1,
            ingredients: ing,
            fonte: 'FORJA',
            meta,
          });
        }
      }
    }

    // 3. CRAFTS_SB
    if (cat && cat.CRAFTS_SB) {
      for (const [id, info] of Object.entries(cat.CRAFTS_SB)) {
        if (!info || !info.custo) continue;
        const ing = cleanIngredients(info.custo);
        if (info.consomeAtual && info.depois) {
          ing[info.depois] = (ing[info.depois] || 0) + 1;
        }
        if (Object.keys(ing).length > 0) {
          recipes.set(id, {
            id,
            nome: getName(id),
            categoria: prettifyCategory(info.categoria || 'SkyBlock'),
            outQty: Number(info.qtd) || 1,
            ingredients: ing,
            fonte: 'CRAFTS_SB',
            meta: info.depois ? `Evolui de ${getName(info.depois)}` : '',
          });
        }
      }
    }

    // 4. Armaduras SkyBlock craftaveis ou forjaveis (FONTES_ARMADURA + custoPeca)
    if (cat && cat.FONTES_ARMADURA && arm && arm.ARMADURAS_SB && typeof cat.custoPeca === 'function') {
      for (const [itemId, piece] of Object.entries(arm.ARMADURAS_SB)) {
        if (!piece || !piece.c || !piece.p) continue;
        const src = cat.FONTES_ARMADURA[piece.c];
        if (!src || (src.fonte !== 'craft' && src.fonte !== 'forja')) continue;
        try {
          const rawCost = cat.custoPeca(piece.c, piece.p);
          const ing = cleanIngredients(rawCost);
          if (Object.keys(ing).length > 0) {
            const isForge = src.fonte === 'forja';
            const forgeTime = isForge && src.min
              ? ` (${src.min >= 60 ? `${Math.round(src.min / 6) / 10}h` : `${src.min}m`})`
              : '';
            const meta = isForge
              ? `Forja · ${prettifyCategory(src.categoria || 'Armadura')}${forgeTime}`
              : prettifyCategory(src.categoria || 'Armadura');
            recipes.set(itemId, {
              id: itemId,
              nome: getName(itemId),
              categoria: 'Armaduras',
              outQty: 1,
              ingredients: ing,
              fonte: isForge ? 'ARMADURA_FORJA' : 'ARMADURA',
              meta,
            });
          }
        } catch (_) {}
      }
    }

    // 5. Gemas lapidadas (LAPIDAR = 80)
    if (cat && cat.ITENS && typeof cat.lapidaDe === 'function') {
      const lapidarQtd = Number(cat.LAPIDAR) || 80;
      for (const id of Object.keys(cat.ITENS)) {
        try {
          const prev = cat.lapidaDe(id);
          if (prev) {
            recipes.set(id, {
              id,
              nome: getName(id),
              categoria: 'Gemas',
              outQty: 1,
              ingredients: { [prev]: lapidarQtd },
              fonte: 'LAPIDAR',
              meta: `${lapidarQtd}x gema inferior`,
            });
          }
        } catch (_) {}
      }
    }

    // 6. RECEITAS (Mesa de trabalho / vanilla)
    if (cat && cat.RECEITAS) {
      for (const [rid, rec] of Object.entries(cat.RECEITAS)) {
        if (!rec || !rec.entra) continue;
        const ing = cleanIngredients(rec.entra);
        if (Object.keys(ing).length === 0) continue;
        const outputs = rec.sai && typeof rec.sai === 'object' ? Object.entries(rec.sai) : [[rid, 1]];
        for (const [outId, outQ] of outputs) {
          if (!recipes.has(outId)) {
            const nome = getName(outId) || rec.nome || formatIdTitle(outId);
            names.set(outId, nome);
            recipes.set(outId, {
              id: outId,
              nome,
              categoria: 'Mesa',
              outQty: Number(outQ) || 1,
              ingredients: ing,
              fonte: 'RECEITAS',
              meta: rec.precisaMesa ? 'Mesa de Trabalho' : 'Craft Rápido',
            });
          }
        }
      }
    }

    // 7. Armaduras vanilla (cat.ARMADURAS)
    if (cat && cat.ARMADURAS && cat.PESO_PECA) {
      for (const [matKey, armInfo] of Object.entries(cat.ARMADURAS)) {
        if (!armInfo || !armInfo.material || !armInfo.pontos) continue;
        for (const [peca, pts] of Object.entries(armInfo.pontos)) {
          const outId = `${matKey}_${peca}`;
          if (!recipes.has(outId) && Number(pts) > 0) {
            recipes.set(outId, {
              id: outId,
              nome: getName(outId),
              categoria: 'Armaduras',
              outQty: 1,
              ingredients: { [armInfo.material]: Number(pts) },
              fonte: 'VANILLA_ARMOR',
              meta: 'Armadura Básica',
            });
          }
        }
      }
    }

    // 8. FUNDICAO (somente se ainda nao houver receita)
    if (cat && cat.FUNDICAO) {
      for (const [rawId, info] of Object.entries(cat.FUNDICAO)) {
        if (!info || !info.sai) continue;
        if (!recipes.has(info.sai)) {
          recipes.set(info.sai, {
            id: info.sai,
            nome: getName(info.sai),
            categoria: 'Fornalha',
            outQty: 1,
            ingredients: { [rawId]: 1 },
            fonte: 'FUNDICAO',
            meta: 'Fornalha',
          });
        }
      }
    }

    // 9. COMPACTA_VANILLA (9 pepitas -> 1 barra, 9 barras -> 1 bloco)
    if (cat && cat.COMPACTA_VANILLA) {
      for (const [outId, info] of Object.entries(cat.COMPACTA_VANILLA)) {
        if (!info || !info.base || recipes.has(outId)) continue;
        recipes.set(outId, {
          id: outId,
          nome: getName(outId),
          categoria: 'Mesa',
          outQty: 1,
          ingredients: { [info.base]: Number(info.qtd) || 9 },
          fonte: 'COMPACTA_VANILLA',
          meta: 'Compactação',
        });
      }
    }

    // 10. MINIONS (Tiers I-XI)
    if (cat && cat.MINIONS && typeof cat.custoMinion === 'function') {
      const ROMAN = ['', 'I', 'II', 'III', 'IV', 'V', 'VI', 'VII', 'VIII', 'IX', 'X', 'XI'];
      for (const [tipo, mInfo] of Object.entries(cat.MINIONS)) {
        if (!mInfo) continue;
        const mLabel = mInfo.nome || formatIdTitle(tipo);
        for (let tier = 1; tier <= 11; tier++) {
          try {
            const rawCost = cat.custoMinion(tipo, tier);
            const ing = cleanIngredients(rawCost);
            if (Object.keys(ing).length === 0) continue;
            const id = `minion_${tipo}_t${tier}`;
            const nome = `Minion de ${mLabel} ${ROMAN[tier] || tier}`;
            names.set(id, nome);
            recipes.set(id, {
              id,
              nome,
              categoria: 'Minions',
              outQty: 1,
              ingredients: ing,
              fonte: 'MINION',
              meta: tier === 1 ? 'Criar Minion T1' : `Upgrade T${tier - 1} → T${tier}`,
            });
          } catch (_) {}
        }
      }
    }

    // 11. BOLSAS
    if (cat && Array.isArray(cat.BOLSAS)) {
      cat.BOLSAS.forEach((b, idx) => {
        if (!b || !b.custo) return;
        const ing = cleanIngredients(b.custo);
        if (Object.keys(ing).length === 0) return;
        const id = `bolsa_${idx + 1}`;
        const nome = b.nome || `Bolsa ${idx + 1}`;
        names.set(id, nome);
        recipes.set(id, {
          id,
          nome,
          categoria: 'Sacos/Bolsas',
          outQty: 1,
          ingredients: ing,
          fonte: 'BOLSA',
          meta: b.slots ? `${b.slots} slots` : 'Bolsa',
        });
      });
    }

    // 12. SACOS (temas x tamanhos)
    if (cat && cat.SACOS && Array.isArray(cat.TAMANHOS_SACO)) {
      for (const [tema, sInfo] of Object.entries(cat.SACOS)) {
        if (!sInfo) continue;
        const sLabel = sInfo.nome || formatIdTitle(tema);
        for (let k = 0; k < cat.TAMANHOS_SACO.length; k++) {
          const tam = cat.TAMANHOS_SACO[k];
          if (!tam || typeof tam.custo !== 'function') continue;
          try {
            const rawCost = tam.custo(tema);
            const ing = cleanIngredients(rawCost);
            if (Object.keys(ing).length === 0) continue;
            const id = `saco_${tema}_t${k + 1}`;
            const nome = `${sLabel} (${tam.nome || `T${k + 1}`})`;
            names.set(id, nome);
            recipes.set(id, {
              id,
              nome,
              categoria: 'Sacos/Bolsas',
              outQty: 1,
              ingredients: ing,
              fonte: 'SACO',
              meta: tam.cap ? `Cap. ${Number(tam.cap).toLocaleString('pt-BR')}` : 'Saco',
            });
          } catch (_) {}
        }
      }
    }

    if (cat && cat.SACOS && typeof cat.SACOS === 'object') {
      for (const [tema, sInfo] of Object.entries(cat.SACOS)) {
        if (!sInfo) continue;
        sacks[tema] = {
          nome: sInfo.nome || `Saco de ${formatIdTitle(tema)}`,
          itens: Array.isArray(sInfo.itens) ? sInfo.itens.slice() : [],
        };
      }
    }
    if (cat && Array.isArray(cat.TAMANHOS_SACO) && cat.TAMANHOS_SACO.length > 0) {
      sackTiers = cat.TAMANHOS_SACO.map((t, idx) => ({
        nome: (t && t.nome) || `Tier ${idx + 1}`,
        cap: Number(t && t.cap) || 640,
        encantados: Boolean(t && t.encantados),
      }));
    }

    return { names, recipes, prices, sacks, sackTiers };
  }

  const DEFAULT_SACK_TIERS = [
    { nome: 'Pequeno', cap: 640, encantados: false },
    { nome: 'Médio', cap: 2240, encantados: false },
    { nome: 'Grande', cap: 20160, encantados: false },
    { nome: 'Encantado', cap: 20160, encantados: true },
  ];

  const DEFAULT_SACKS_DEF = {
    mineracao: { nome: 'Saco de Mineração', itens: ['cobblestone', 'hard_stone', 'coal', 'raw_iron', 'raw_gold', 'raw_copper', 'redstone', 'lapis_lazuli', 'diamond', 'emerald', 'flint', 'obsidian', 'mithril', 'titanium'] },
    floresta: { nome: 'Saco do Lenhador', itens: ['oak_log', 'oak_sapling', 'apple'] },
    agronomia: { nome: 'Saco de Agronomia', itens: ['wheat', 'wheat_seeds', 'carrot', 'potato', 'egg', 'beef', 'leather', 'white_wool'] },
    combate: { nome: 'Saco de Combate', itens: ['rotten_flesh', 'bone', 'string', 'spider_eye', 'arrow'] },
    nether: { nome: 'Saco do Nether', itens: ['netherrack', 'quartz', 'gold_nugget', 'ghast_tear', 'ancient_debris', 'magma_cream', 'blaze_rod'] },
    pesca: { nome: 'Saco de Pesca', itens: ['cod', 'salmon', 'pufferfish', 'tropical_fish', 'ink_sac', 'lily_pad'] },
    lava: { nome: 'Saco da Lava', itens: ['magma_fish', 'moogma_pelt', 'lava_shell', 'horn_of_taurus', 'thunder_shards', 'magma_lord_fragment', 'flaming_heart'] },
    end: { nome: 'Saco do End', itens: ['ender_pearl', 'end_stone', 'chorus_fruit'] },
    gemas: {
      nome: 'Saco de Gemas',
      itens: ['ruby', 'amber', 'amethyst', 'jade', 'sapphire', 'topaz'].flatMap((g) =>
        ['rough', 'flawed', 'fine', 'flawless', 'perfect'].map((t) => `${g}_${t}`)
      ),
    },
    trofeu: { nome: 'Saco de Troféus', itens: [] },
  };

  let catalogNames = new Map(Object.entries(FALLBACK_NAMES));
  let catalogRecipes = createFallbackRecipes();
  let catalogPrices = new Map();
  let catalogSacks = { ...DEFAULT_SACKS_DEF };
  let catalogSackTiers = DEFAULT_SACK_TIERS.slice();
  let catalogLoadedFull = false;
  let catalogSource = 'minimal'; // 'minimal' | 'embedded' | 'live'
  let catalogLoadingPromise = null;

  function hydrateFromStaticCatalog() {
    const stat = (hasWindow && window.__biExtStaticCatalog)
      || (typeof globalThis !== 'undefined' && globalThis.__biExtStaticCatalog);
    if (!stat || !Array.isArray(stat.recipes) || stat.recipes.length === 0) return false;
    const names = new Map(Object.entries(FALLBACK_NAMES));
    if (stat.names && typeof stat.names === 'object') {
      for (const [k, v] of Object.entries(stat.names)) {
        if (k && v) names.set(k, v);
      }
    }
    const recipes = new Map();
    for (const r of stat.recipes) {
      if (r && r.id && r.ingredients) {
        recipes.set(r.id, r);
      }
    }
    if (recipes.size === 0) return false;
    const prices = new Map();
    if (stat.prices && typeof stat.prices === 'object') {
      for (const [k, v] of Object.entries(stat.prices)) {
        const p = Number(v);
        if (k && Number.isFinite(p) && p > 0) prices.set(k, p);
      }
    }
    catalogNames = names;
    catalogRecipes = recipes;
    catalogPrices = prices;
    catalogSource = 'embedded';
    return true;
  }

  const isIdleNavHost = Boolean(
    hasWindow
    && window.chrome
    && window.chrome.webview
    && typeof window.chrome.webview.postMessage === 'function'
  );

  if (!isIdleNavHost) {
    hydrateFromStaticCatalog();
  } else if (hasWindow && window.__biExtStaticCatalog) {
    // O painel dockado do IdleNav ja carrega catalog_fallback.js proprio; libera heap nas abas do jogo.
    try {
      delete window.__biExtStaticCatalog;
    } catch (_) {
      window.__biExtStaticCatalog = null;
    }
  }

  function itemName(id) {
    return catalogNames.get(id) || formatIdTitle(id);
  }

  function findEnchantedFor(baseId) {
    if (!baseId) return null;
    const directId = 'ench_' + baseId;
    const directRec = catalogRecipes.get(directId);
    if (directRec && directRec.ingredients && directRec.ingredients[baseId] > 0) {
      return { enchId: directId, ratio: Number(directRec.ingredients[baseId]) || 160 };
    }
    for (const r of catalogRecipes.values()) {
      if (r.fonte === 'ENCANTADOS' && r.ingredients && r.ingredients[baseId] > 0) {
        return { enchId: r.id, ratio: Number(r.ingredients[baseId]) || 160 };
      }
    }
    return null;
  }

  async function ensureCatalogLoaded() {
    if (catalogLoadedFull) return true;
    if (!hasWindow || !window.location || !/^https?:/i.test(window.location.origin)) return false;
    if (catalogLoadingPromise) return catalogLoadingPromise;

    catalogLoadingPromise = (async () => {
      try {
        const origin = window.location.origin;
        const [cat, sb, arm] = await Promise.all([
          import(new URL('/js/catalogo.js', origin).href),
          import(new URL('/js/sistemas_sb.js', origin).href).catch(() => null),
          import(new URL('/js/armaduras_sb.js', origin).href).catch(() => null),
        ]);
        if (cat && (cat.ITENS || cat.RECEITAS || cat.CRAFTS_SB || cat.ENCANTADOS)) {
          const built = buildCatalogFromModules(cat, sb, arm);
          catalogNames = built.names;
          catalogRecipes = built.recipes;
          catalogPrices = built.prices || new Map();
          if (built.sacks && Object.keys(built.sacks).length > 0) {
            catalogSacks = { ...DEFAULT_SACKS_DEF, ...built.sacks };
          }
          if (Array.isArray(built.sackTiers) && built.sackTiers.length > 0) {
            catalogSackTiers = built.sackTiers;
          }
          catalogLoadedFull = true;
          catalogSource = 'live';
          return true;
        }
      } catch (err) {
        console.warn('[BlockIdle Ext] Catálogo ao vivo indisponível, mantendo catálogo embutido:', err);
      }
      catalogLoadingPromise = null;
      return false;
    })();
    return catalogLoadingPromise;
  }

  // ---------------------------------------------------------------------------
  // 2. Agregador de Estoque + Calculador Recursivo de Craft ate o Item Base
  // ---------------------------------------------------------------------------
  function defaultSources() {
    return {
      inventario: true,
      baus: true,
      sacos: true,
      fazenda: true,
      minions: true,
    };
  }

  function addStockEntry(totals, locations, itemId, qty, locLabel) {
    const q = Math.floor(Number(qty) || 0);
    if (!itemId || q <= 0) return;
    totals.set(itemId, (totals.get(itemId) || 0) + q);
    if (!locations.has(itemId)) locations.set(itemId, []);
    locations.get(itemId).push({ label: locLabel, qty: q });
  }

  function formatStorageLabel(key) {
    if (key === 'saco') return 'Saco';
    if (key === 'ender') return 'Baú do End';
    if (key === 'aljava') return 'Aljava';
    if (key.startsWith('bolsa')) return `Bolsa ${key.slice(5)}`;
    if (key.startsWith('bau:')) return `Baú (${key.slice(4)})`;
    if (key.startsWith('fazenda:')) return `Fazenda (${key.slice(8)})`;
    return key;
  }

  function collectStock(estado, sources) {
    const cfg = Object.assign(defaultSources(), sources || {});
    const totals = new Map();
    const locations = new Map();
    if (!estado || typeof estado !== 'object') return { totals, locations };

    if (cfg.inventario && estado.inventario && typeof estado.inventario === 'object') {
      for (const [id, q] of Object.entries(estado.inventario)) {
        addStockEntry(totals, locations, id, q, 'Mochila');
      }
    }

    if (estado.guardado && typeof estado.guardado === 'object') {
      for (const [boxKey, items] of Object.entries(estado.guardado)) {
        if (!items || typeof items !== 'object') continue;
        const isBau = boxKey.startsWith('bau:');
        const isFazenda = boxKey.startsWith('fazenda:');
        const isSaco = !isBau && !isFazenda;
        if (isBau && !cfg.baus) continue;
        if (isFazenda && !cfg.fazenda) continue;
        if (isSaco && !cfg.sacos) continue;

        const label = formatStorageLabel(boxKey);
        for (const [id, q] of Object.entries(items)) {
          addStockEntry(totals, locations, id, q, label);
        }
      }
    }

    if (cfg.fazenda && estado.fazenda && estado.fazenda.estoque && estado.fazenda.estoque.colheita) {
      for (const [id, q] of Object.entries(estado.fazenda.estoque.colheita)) {
        addStockEntry(totals, locations, id, q, 'Colheita Pendente');
      }
    }

    if (cfg.minions && Array.isArray(estado.minions)) {
      estado.minions.forEach((m, idx) => {
        if (!m || typeof m !== 'object') return;
        const bag = m.armazem || m.estoque || m.itens || m.drops;
        if (bag && typeof bag === 'object') {
          for (const [id, q] of Object.entries(bag)) {
            addStockEntry(totals, locations, id, q, `Minion #${idx + 1}`);
          }
        }
      });
    }

    if (Number(estado.ouro) > 0) {
      addStockEntry(totals, locations, 'ouro', estado.ouro, 'Carteira');
    }
    if (estado.banco && Number(estado.banco.saldo) > 0) {
      addStockEntry(totals, locations, 'ouro', estado.banco.saldo, 'Banco');
    }

    // Ordena localizacoes por maior quantidade
    for (const list of locations.values()) {
      list.sort((a, b) => b.qty - a.qty);
    }

    return { totals, locations };
  }

  function solveCraftTree(targetId, desiredQty, stockTotals, recipeMap, namesMap) {
    const qty = Math.max(1, Math.floor(Number(desiredQty) || 1));
    const remaining = new Map(stockTotals || []);
    const missingBaseTotals = new Map();
    const totalOwnedById = stockTotals || new Map();

    const getName = (id) => (namesMap && namesMap.get(id)) || itemName(id);

    function expand(itemId, needed, depth, visited) {
      const avail = Math.max(0, Math.floor(remaining.get(itemId) || 0));
      const readyOwned = Math.min(needed, avail);
      remaining.set(itemId, avail - readyOwned);
      const missing = Math.max(0, needed - readyOwned);

      const recipe = recipeMap ? recipeMap.get(itemId) : null;
      const canExpand = Boolean(recipe && !visited.has(itemId) && depth < 14);
      const children = [];
      let craftsNeeded = 0;

      if (missing > 0 && canExpand) {
        const outQty = Math.max(1, Number(recipe.outQty) || 1);
        craftsNeeded = Math.ceil(missing / outQty);
        const nextVisited = new Set(visited);
        nextVisited.add(itemId);

        for (const [ingId, ingPerCraft] of Object.entries(recipe.ingredients || {})) {
          const childNeed = craftsNeeded * Number(ingPerCraft);
          if (childNeed > 0) {
            children.push(expand(ingId, childNeed, depth + 1, nextVisited));
          }
        }
      } else if (missing > 0) {
        missingBaseTotals.set(itemId, (missingBaseTotals.get(itemId) || 0) + missing);
      }

      return {
        id: itemId,
        name: getName(itemId),
        depth,
        needed,
        readyOwned,
        totalOwnedUnreserved: Math.floor(totalOwnedById.get(itemId) || 0),
        missing,
        craftsNeeded,
        outQty: recipe ? Number(recipe.outQty) || 1 : 1,
        hasRecipe: Boolean(recipe),
        isBaseLeaf: !canExpand,
        canCraftMissing: missing > 0 && children.length > 0 && children.every((c) => c.missing === 0 || c.canCraftMissing),
        children,
      };
    }

    const root = expand(targetId, qty, 0, new Set());

    // Calcula progresso ponderado nos itens base/faltantes
    let totalNeedLeaf = 0;
    let totalMissingLeaf = 0;
    function walkLeaves(node) {
      if (!node.children || node.children.length === 0) {
        totalNeedLeaf += node.needed;
        totalMissingLeaf += node.missing;
      } else {
        // O que ja existia pronto antes de expandir conta como progresso
        if (node.readyOwned > 0 && node.depth === 0) {
          totalNeedLeaf += node.readyOwned;
        }
        node.children.forEach(walkLeaves);
      }
    }
    walkLeaves(root);
    const readyPct = totalNeedLeaf > 0
      ? Math.max(0, Math.min(100, ((totalNeedLeaf - totalMissingLeaf) / totalNeedLeaf) * 100))
      : (root.missing === 0 ? 100 : 0);

    return {
      root,
      missingBaseTotals,
      readyPct,
      canCraftNow: missingBaseTotals.size === 0,
    };
  }

  function computeMaxCraftable(targetId, stockTotals, recipeMap, namesMap) {
    if (!targetId) return 0;
    const isFeasible = (n) => solveCraftTree(targetId, n, stockTotals, recipeMap, namesMap).canCraftNow;
    if (!isFeasible(1)) return 0;

    let low = 1;
    let high = 2;
    const MAX_CAP = 1000000;
    while (high <= MAX_CAP && isFeasible(high)) {
      low = high;
      high *= 2;
    }
    high = Math.min(high, MAX_CAP);
    while (low < high) {
      const mid = Math.floor((low + high + 1) / 2);
      if (isFeasible(mid)) low = mid;
      else high = mid - 1;
    }
    return low;
  }

  // ---------------------------------------------------------------------------
  // 3. Rastreador de Sessao / Metricas (por conta `estado.id`)
  // ---------------------------------------------------------------------------
  const STORAGE_PREFS_KEY = 'bi_v2_ui_prefs';
  const STORAGE_SESSION_PREFIX = 'bi_v2_sessao_';
  const STORAGE_LOST_HIST_PREFIX = 'bi_ext_v2_lost_hist_';

  function isMobileViewport() {
    if (!hasWindow) return false;
    const zoomScale = (Number(window.__idlenavZoomPct) || 100) / 100;
    const visualWidth = (window.innerWidth || 0) * zoomScale;
    return visualWidth <= 760 || (window.innerWidth || 0) <= 760;
  }

  function makeDefaultPrefs() {
    const mobile = isMobileViewport();
    return {
      panelOpen: !mobile,
      showMetrics: !mobile,
      showCraft: true,
      showLost: false,
      showSacks: false,
      showMiniHud: false,
      onDemand: false,
      period: 'session', // 'session' | 'hour'
      lostPeriod: 'all', // 'all' | '1440' | '720' | '360' | '180' | '60' | '30' | '15'
      selectedSacks: [], // [] = todos os sacos possuídos
      sacksHideEmpty: false,
      sacksSearch: '',
      tutorialSeen: false,
      selectedRecipeId: 'hot_potato_book',
      targetQty: 1,
      categoryFilter: 'Todos',
      searchQuery: '',
      favorites: ['hot_potato_book', 'ench_baked_potato', 'ench_potato'],
      sources: defaultSources(),
      miniHudPos: null,
    };
  }

  const DEFAULT_PREFS = makeDefaultPrefs();

  function loadPrefs() {
    const base = makeDefaultPrefs();
    if (!hasWindow || !window.localStorage) return base;
    try {
      const raw = window.localStorage.getItem(STORAGE_PREFS_KEY);
      if (!raw) return base;
      const parsed = JSON.parse(raw);
      const merged = {
        ...base,
        ...parsed,
        sources: { ...defaultSources(), ...(parsed.sources || {}) },
        favorites: Array.isArray(parsed.favorites) ? parsed.favorites : base.favorites,
        selectedSacks: Array.isArray(parsed.selectedSacks) ? parsed.selectedSacks : [],
      };
      if (isMobileViewport()) {
        // No mobile, garante somente 1 seção visível por vez para não empilhar/espremer
        if (merged.showCraft) {
          merged.showMetrics = false; merged.showLost = false; merged.showSacks = false;
        } else if (merged.showMetrics) {
          merged.showLost = false; merged.showSacks = false;
        } else if (merged.showLost) {
          merged.showSacks = false;
        } else if (!merged.showSacks) {
          merged.showCraft = true;
        }
      }
      return merged;
    } catch (_) {
      return base;
    }
  }

  function savePrefs(p) {
    if (!hasWindow || !window.localStorage) return;
    try {
      window.localStorage.setItem(STORAGE_PREFS_KEY, JSON.stringify(p));
    } catch (_) {}
  }

  let uiPrefs = loadPrefs();
  let ultimoEstadoRaw = null;
  let ultimoEstado = null;
  let hasPendingStateInOnDemand = false;
  let stockCache = { totals: new Map(), locations: new Map() };

  // Estado em memoria das sessoes por conta
  let currentAccountId = null;
  let sessionState = null;

  function sumSkillXp(estado) {
    if (!estado || !estado.habilidades || typeof estado.habilidades !== 'object') return 0;
    let sum = 0;
    for (const v of Object.values(estado.habilidades)) {
      const n = Number(v);
      if (Number.isFinite(n)) sum += n;
    }
    return sum;
  }

  function totalGoldEarned(estado) {
    const ouro = Number(estado?.ouro) || 0;
    const banco = Number(estado?.banco?.saldo) || 0;
    const autoV = Number(estado?.autoVendido?.ouro) || 0;
    return ouro + banco + autoV;
  }

  function snapshotRawCounts(estado) {
    const counts = {};
    if (estado?.colecoes && typeof estado.colecoes === 'object') {
      for (const [k, v] of Object.entries(estado.colecoes)) {
        const n = Number(v);
        if (Number.isFinite(n) && n > 0) counts[k] = n;
      }
    }
    // Complementa com itens fora de colecoes (ex: summoning_eye, foul_flesh) usando estoque total
    const st = collectStock(estado, defaultSources()).totals;
    for (const [k, n] of st.entries()) {
      if (k === 'ouro') continue;
      if (counts[k] === undefined && n > 0) {
        counts[k] = n;
      }
    }
    return counts;
  }

  function createFreshSession(estado) {
    const now = Number(estado?.agora) || Date.now();
    const rawCounts = snapshotRawCounts(estado);
    const xpTotal = sumSkillXp(estado);
    const goldTotal = totalGoldEarned(estado);
    const waveNum = Number(estado?.masmorra?.onda) || 0;

    return {
      accountId: String(estado?.id || 'conta'),
      startAt: now,
      lastTs: now,
      lastArea: String(estado?.area || '-'),
      lastWaveNum: waveNum,
      lastWaveTs: now,
      lastWaveXp: xpTotal,
      lastWaveCounts: { ...rawCounts },
      baseCounts: { ...rawCounts },
      latestCounts: { ...rawCounts },
      baseXp: xpTotal,
      latestXp: xpTotal,
      baseGold: goldTotal,
      latestGold: goldTotal,
      waves: [], // { ts, label, durationSec, xpGain, drops, totalDrops }
      samples: [{ ts: now, xpTotal, goldTotal, counts: { ...rawCounts } }],
    };
  }

  function loadOrCreateSession(estado) {
    const accId = String(estado?.id || 'conta');
    if (sessionState && currentAccountId === accId) return sessionState;
    currentAccountId = accId;

    if (hasWindow && window.localStorage) {
      try {
        const saved = window.localStorage.getItem(STORAGE_SESSION_PREFIX + accId);
        if (saved) {
          const parsed = JSON.parse(saved);
          if (parsed && parsed.accountId === accId && parsed.baseCounts) {
            sessionState = parsed;
            return sessionState;
          }
        }
      } catch (_) {}
    }

    sessionState = createFreshSession(estado);
    saveSessionState();
    return sessionState;
  }

  function saveSessionState() {
    if (!hasWindow || !window.localStorage || !sessionState) return;
    try {
      window.localStorage.setItem(STORAGE_SESSION_PREFIX + sessionState.accountId, JSON.stringify(sessionState));
    } catch (_) {}
  }

  function computeDropsDelta(prevCounts, nextCounts) {
    const out = {};
    let total = 0;
    for (const [k, v] of Object.entries(nextCounts || {})) {
      const delta = Math.floor(v - (prevCounts[k] || 0));
      if (delta > 0) {
        out[k] = delta;
        total += delta;
      }
    }
    return { drops: out, total };
  }

  function updateSessionMetrics(estado) {
    if (!estado || typeof estado !== 'object') return;
    const sess = loadOrCreateSession(estado);
    const now = Number(estado.agora) || Date.now();
    const curCounts = snapshotRawCounts(estado);
    const curXp = sumSkillXp(estado);
    const curGold = totalGoldEarned(estado);
    const curWave = Number(estado.masmorra?.onda) || 0;
    const curArea = String(estado.area || '-');

    // Se houver regressao estranha (ex: outro save), nao quebra
    if (curWave > sess.lastWaveNum && sess.lastWaveNum > 0) {
      const durationSec = Math.max(1, Math.round((now - sess.lastWaveTs) / 1000));
      const xpGain = Math.max(0, Math.round(curXp - sess.lastWaveXp));
      const { drops, total } = computeDropsDelta(sess.lastWaveCounts, curCounts);
      const completedNum = curWave - 1;
      sess.waves.unshift({
        ts: now,
        label: `Onda #${completedNum}`,
        durationSec,
        xpGain,
        drops,
        totalDrops: total,
      });
      if (sess.waves.length > 60) sess.waves.length = 60;
      sess.lastWaveTs = now;
      sess.lastWaveXp = curXp;
      sess.lastWaveCounts = { ...curCounts };
    } else if (curWave !== sess.lastWaveNum) {
      sess.lastWaveTs = now;
      sess.lastWaveXp = curXp;
      sess.lastWaveCounts = { ...curCounts };
    }

    sess.lastWaveNum = curWave;
    sess.lastArea = curArea;
    sess.lastTs = now;
    sess.latestCounts = { ...curCounts };
    sess.latestXp = curXp;
    sess.latestGold = curGold;

    // Buffer circular para filtro "Ultima Hora" (1 amostra a cada ~10s, max 360)
    const lastSample = sess.samples[sess.samples.length - 1];
    if (!lastSample || now - lastSample.ts >= 10000) {
      sess.samples.push({ ts: now, xpTotal: curXp, goldTotal: curGold, counts: { ...curCounts } });
      const cutoff = now - 3700000;
      while (sess.samples.length > 2 && sess.samples[0].ts < cutoff) {
        sess.samples.shift();
      }
      if (sess.samples.length > 360) sess.samples.shift();
    }

    saveSessionState();
    recordLostSnapshot(estado);
  }

  const LOST_PERIODS = [
    { key: 'all', label: 'Geral', mins: 0 },
    { key: '1440', label: '24h', mins: 1440 },
    { key: '720', label: '12h', mins: 720 },
    { key: '360', label: '6h', mins: 360 },
    { key: '180', label: '3h', mins: 180 },
    { key: '60', label: '1h', mins: 60 },
    { key: '30', label: '30m', mins: 30 },
    { key: '15', label: '15m', mins: 15 },
  ];

  function snapshotLostMap(estado) {
    const out = {};
    if (estado && estado.perdidos && typeof estado.perdidos === 'object') {
      for (const [k, v] of Object.entries(estado.perdidos)) {
        const n = Math.floor(Number(v) || 0);
        if (Number.isFinite(n) && n > 0) out[k] = n;
      }
    }
    return out;
  }

  function lostMapsEqual(a, b) {
    const ka = Object.keys(a || {});
    const kb = Object.keys(b || {});
    if (ka.length !== kb.length) return false;
    for (const k of ka) {
      if ((a[k] || 0) !== (b[k] || 0)) return false;
    }
    return true;
  }

  function loadLostHistory(accId) {
    if (!hasWindow || !window.localStorage) return [];
    try {
      const raw = window.localStorage.getItem(STORAGE_LOST_HIST_PREFIX + accId);
      if (!raw) return [];
      const arr = JSON.parse(raw);
      return Array.isArray(arr) ? arr : [];
    } catch (_) {
      return [];
    }
  }

  function saveLostHistory(accId, arr) {
    if (!hasWindow || !window.localStorage) return;
    try {
      window.localStorage.setItem(STORAGE_LOST_HIST_PREFIX + accId, JSON.stringify(arr));
    } catch (_) {}
  }

  function recordLostSnapshot(estado) {
    if (!estado || typeof estado !== 'object') return;
    const accId = String(estado.id || 'conta');
    const now = Number(estado.agora) || Date.now();
    const curMap = snapshotLostMap(estado);
    const hist = loadLostHistory(accId);
    const last = hist[hist.length - 1];
    if (!last || !lostMapsEqual(last.map, curMap) || now - last.ts >= 120000) {
      hist.push({ ts: now, map: curMap });
      const cutoff = now - 26 * 3600000;
      while (hist.length > 2 && hist[1].ts < cutoff) {
        hist.shift();
      }
      if (hist.length > 900) {
        hist.splice(0, hist.length - 900);
      }
      saveLostHistory(accId, hist);
    }
  }

  function computeLostReport(estado, periodKey) {
    if (!estado || typeof estado !== 'object') return null;
    const accId = String(estado.id || 'conta');
    const now = Number(estado.agora) || Date.now();
    const curMap = snapshotLostMap(estado);
    let totalOverall = 0;
    for (const v of Object.values(curMap)) totalOverall += v;

    const def = LOST_PERIODS.find((p) => p.key === periodKey) || LOST_PERIODS[0];
    if (def.key === 'all') {
      const rows = Object.entries(curMap)
        .map(([id, qty]) => ({ id, name: itemName(id), qty, totalQty: qty }))
        .sort((a, b) => b.qty - a.qty || a.name.localeCompare(b.name, 'pt-BR'));
      return {
        isGeneral: true,
        label: def.label,
        rows,
        totalQty: totalOverall,
        totalOverall,
        partialCoverage: false,
        coverageMins: 0,
      };
    }

    const cutoff = now - def.mins * 60000;
    const hist = loadLostHistory(accId);
    let refSnap = null;
    for (let i = 0; i < hist.length; i++) {
      if (hist[i].ts <= cutoff) {
        refSnap = hist[i];
      } else {
        break;
      }
    }
    let partialCoverage = false;
    let coverageMins = def.mins;
    if (!refSnap) {
      partialCoverage = true;
      refSnap = hist[0] || { ts: now, map: curMap };
      coverageMins = Math.max(1, Math.round((now - refSnap.ts) / 60000));
    }

    const rows = [];
    let totalDiff = 0;
    for (const [id, curQty] of Object.entries(curMap)) {
      const diff = Math.max(0, curQty - (Number(refSnap.map?.[id]) || 0));
      if (diff > 0) {
        totalDiff += diff;
        rows.push({ id, name: itemName(id), qty: diff, totalQty: curQty });
      }
    }
    rows.sort((a, b) => b.qty - a.qty || b.totalQty - a.totalQty || a.name.localeCompare(b.name, 'pt-BR'));

    return {
      isGeneral: false,
      label: def.label,
      periodMins: def.mins,
      rows,
      totalQty: totalDiff,
      totalOverall,
      partialCoverage,
      coverageMins,
    };
  }

  function computeSacksReport(estado) {
    if (!estado || typeof estado !== 'object') return null;
    const sacosOwned = estado.sacos && typeof estado.sacos === 'object' ? estado.sacos : {};
    const sacosN = estado.sacosN && typeof estado.sacosN === 'object' ? estado.sacosN : {};
    const sacoExtra = estado.sacoExtra && typeof estado.sacoExtra === 'object' ? estado.sacoExtra : {};
    const storedBag = estado.guardado && estado.guardado.saco && typeof estado.guardado.saco === 'object'
      ? estado.guardado.saco
      : {};

    const vagasMax = 9 + Math.min(18, Math.max(0, Number(estado.sacoVagasExtra) || 0));
    let vagasUsadas = 0;

    const sacks = [];
    for (const key of Object.keys(sacosOwned)) {
      const rawTier = sacosOwned[key];
      if (rawTier === undefined || rawTier === null) continue;
      const tierIdx = Math.max(0, Math.floor(Number(rawTier) || 0));
      const tierDef = catalogSackTiers[tierIdx] || catalogSackTiers[0] || { nome: `Tier ${tierIdx + 1}`, cap: 640, encantados: false };
      const count = Math.max(1, Math.floor(Number(sacosN[key]) || 1));
      const extraCap = Math.max(0, Math.floor(Number(sacoExtra[key]) || 0));
      const cap = (Number(tierDef.cap) || 640) * count + extraCap;
      vagasUsadas += count;

      const def = catalogSacks[key] || DEFAULT_SACKS_DEF[key] || { nome: `Saco ${formatIdTitle(key)}`, itens: [] };
      const baseItems = Array.isArray(def.itens) ? def.itens.slice() : [];
      const itemSet = new Set(baseItems);

      if (tierDef.encantados) {
        for (const baseId of baseItems) {
          const ench = findEnchantedFor(baseId);
          if (ench && ench.enchId && !itemSet.has(ench.enchId) && Number(storedBag[ench.enchId]) > 0) {
            itemSet.add(ench.enchId);
          }
        }
      }

      const items = Array.from(itemSet).map((itemId) => {
        const qty = Math.max(0, Math.floor(Number(storedBag[itemId]) || 0));
        const free = Math.max(0, cap - qty);
        const pct = cap > 0 ? Math.min(100, (qty / cap) * 100) : 0;
        const ench = findEnchantedFor(itemId);
        let enchPossible = null;
        if (ench && ench.ratio > 0) {
          enchPossible = {
            enchId: ench.enchId,
            enchName: itemName(ench.enchId),
            ratio: ench.ratio,
            possible: Math.floor(qty / ench.ratio),
            leftover: qty % ench.ratio,
          };
        }
        return {
          id: itemId,
          name: itemName(itemId),
          qty,
          cap,
          free,
          pct,
          enchPossible,
        };
      });

      sacks.push({
        key,
        name: def.nome || `Saco ${formatIdTitle(key)}`,
        tierIdx,
        tierName: tierDef.nome,
        count,
        cap,
        items,
      });
    }

    return { vagasUsadas, vagasMax, sacks };
  }

  const TUTORIAL_STEPS = [
    {
      title: '1. O que é a extensão BlockIdle?',
      body: 'A extensão faz leitura 100% passiva dos dados que o próprio jogo carrega (/api/estado), organizando métricas, crafts, perdidos e sacos em tempo real — sem clicar por você e sem enviar comandos extras.',
      bullets: [
        'Totalmente segura: apenas lê e calcula localmente no seu navegador.',
        'Histórico de sessão e de itens perdidos ficam salvos por conta no seu aparelho.',
      ],
    },
    {
      title: '2. Botões da Barra Superior',
      body: 'Cada botão no topo do painel controla uma função:',
      bullets: [
        '📊 Métricas · ⚒️ Craft · 💀 Perdidos · 🎒 Sacos: alternam ou exibem cada módulo.',
        '🎯 HUD: abre uma barrinha compacta flutuante na tela (você pode arrastá-la com o dedo/mouse!).',
        '⚡ AoVivo / 💤 SobDem: alterna entre atualizar sozinho ou pausar até clicar em ↻ Atualizar.',
        '📋 JSON: copia o estado útil da conta (F5 1x se ainda não capturou) · ❓ Ajuda: abre este guia · »: recolhe o painel.',
      ],
    },
    {
      title: '3. 📊 Métricas & Produtividade',
      body: 'Acompanhe seu ritmo de farm por sessão ou na última hora: ondas concluídas, tempo médio, XP/h, Ouro/h e drops com projeção horária.',
      bullets: [
        'Use o botão ↻ no topo de Métricas quando quiser zerar a contagem da sessão atual.',
        'Toque em 📋 F5 1x / recarregue o jogo 1x caso abra o painel após o login inicial.',
      ],
    },
    {
      title: '4. ⚒️ Objetivo / Craft Automático',
      body: 'Consulte 971+ receitas, filtre por categoria, marque ★ nos favoritos e use Máx para ver quantos já pode craftar agora.',
      bullets: [
        'Na árvore: ✅ Pronto (já tem feito), ⚒️ Craftar X (já tem todos os materiais, basta fabricar!) e Falta X (precisa farmar itens base).',
        'Soma automaticamente Mochila, Baús, Saco/Bolsas, Fazenda e Minions.',
      ],
    },
    {
      title: '5. 💀 Lista de Itens Perdidos',
      body: 'Exibe os itens descartados/perdidos (estado.perdidos) quando a mochila fica cheia, com alerta caso esteja perdendo itens agora.',
      bullets: [
        'Geral mostra todo o acumulado do save.',
        'Clique em 24h, 12h, 6h, 3h, 1h, 30m ou 15m para ver exatamente quanto foi perdido naquele período.',
      ],
    },
    {
      title: '6. 🎒 Monitor de Sacos',
      body: 'Mostra os itens dentro de cada saco que sua conta possui, quanto falta para encher e quantos encantados dá para compactar.',
      bullets: [
        'Clique nos chips no topo para selecionar 1 ou vários sacos ao mesmo tempo (ou Todos).',
        'A barra colorida indica lotação (verde, âmbar perto do limite e vermelho quando cheio).',
      ],
    },
  ];

  function getPeriodSummary() {
    if (!sessionState || !ultimoEstado) return null;
    const now = Number(ultimoEstado.agora) || sessionState.lastTs || Date.now();
    const isHour = uiPrefs.period === 'hour';

    let refTs = sessionState.startAt;
    let refCounts = sessionState.baseCounts;
    let refXp = sessionState.baseXp;
    let refGold = sessionState.baseGold;
    let wavesList = sessionState.waves;

    if (isHour && sessionState.samples.length > 0) {
      const hourAgo = now - 3600000;
      const sample = sessionState.samples.find((s) => s.ts >= hourAgo) || sessionState.samples[0];
      refTs = sample.ts;
      refCounts = sample.counts;
      refXp = sample.xpTotal;
      refGold = sample.goldTotal;
      wavesList = sessionState.waves.filter((w) => w.ts >= hourAgo);
    }

    const elapsedMs = Math.max(1000, now - refTs);
    const elapsedHours = elapsedMs / 3600000;
    const elapsedMins = elapsedMs / 60000;

    const xpGained = Math.max(0, sessionState.latestXp - refXp);
    const goldGained = Math.max(0, sessionState.latestGold - refGold);
    const { drops: dropsMap, total: dropsTotal } = computeDropsDelta(refCounts, sessionState.latestCounts);

    const avgWaveSec = wavesList.length > 0
      ? Math.round(wavesList.reduce((acc, w) => acc + w.durationSec, 0) / wavesList.length)
      : (wavesList.length === 0 ? 0 : 0);
    const wavesPerHour = avgWaveSec > 0 ? 3600 / avgWaveSec : (wavesList.length / Math.max(0.016, elapsedHours));

    const dropsSorted = Object.entries(dropsMap)
      .map(([id, total]) => ({
        id,
        name: itemName(id),
        total,
        perHour: total / elapsedHours,
        perMin: total / elapsedMins,
        perWave: wavesList.length > 0 ? total / wavesList.length : 0,
      }))
      .sort((a, b) => b.total - a.total);

    return {
      elapsedMs,
      elapsedHours,
      elapsedMins,
      xpGained,
      xpPerHour: xpGained / elapsedHours,
      goldGained,
      goldPerHour: goldGained / elapsedHours,
      wavesCount: wavesList.length,
      waves: wavesList,
      avgWaveSec,
      wavesPerHour,
      dropsSorted,
      dropsMap,
      dropsTotal,
    };
  }

  // ---------------------------------------------------------------------------
  // 4. Utilitarios de Formatacao & Copiar JSON
  // ---------------------------------------------------------------------------
  function escapeHtml(s) {
    return String(s == null ? '' : s)
      .replace(/&/g, '&amp;')
      .replace(/</g, '&lt;')
      .replace(/>/g, '&gt;')
      .replace(/"/g, '&quot;')
      .replace(/'/g, '&#39;');
  }

  function fmtInt(n) {
    return Math.round(Number(n) || 0).toLocaleString('pt-BR');
  }

  function fmtCompact(n) {
    const v = Number(n) || 0;
    if (v >= 1e6) return `${(v / 1e6).toFixed(2).replace('.', ',')}M`;
    if (v >= 1e4) return `${(v / 1e3).toFixed(1).replace('.', ',')}K`;
    if (v >= 100) return Math.round(v).toLocaleString('pt-BR');
    if (v >= 10) return v.toFixed(1).replace('.', ',');
    return v.toFixed(2).replace('.', ',');
  }

  function fmtEta(hours) {
    if (!Number.isFinite(hours) || hours <= 0) return '—';
    const totalSec = Math.round(hours * 3600);
    if (totalSec < 60) return `${totalSec}s`;
    const mins = Math.floor(totalSec / 60);
    if (mins < 60) return `${mins}m`;
    const h = Math.floor(mins / 60);
    const m = mins % 60;
    if (h >= 99) return `+99h`;
    return `${h}h${String(m).padStart(2, '0')}m`;
  }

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
    'inventario', 'guardado', 'perdidos', 'perdendo',
  ];

  function filtrarEstadoUtil(txt) {
    try {
      const dados = JSON.parse(txt);
      const est = dados && dados.estado ? dados.estado : dados;
      if (!est || typeof est !== 'object') return txt;
      const limpo = {};
      for (const k of CAMPOS_UTEIS) {
        if (est[k] !== undefined && est[k] !== null) limpo[k] = est[k];
      }
      if (limpo.colecoes && typeof limpo.colecoes === 'object') {
        limpo.colecoes = Object.fromEntries(Object.entries(limpo.colecoes).filter(([, v]) => Number(v) > 0));
      }
      if (limpo.inventario && typeof limpo.inventario === 'object') {
        limpo.inventario = Object.fromEntries(Object.entries(limpo.inventario).filter(([, v]) => Number(v) > 0));
      }
      return JSON.stringify(limpo, null, 2);
    } catch (_) {
      return txt;
    }
  }

  function copiarTexto(texto) {
    if (hasWindow && navigator.clipboard && navigator.clipboard.writeText) {
      return navigator.clipboard.writeText(texto).catch(() => copiarFallback(texto));
    }
    return Promise.resolve(copiarFallback(texto));
  }

  function copiarFallback(texto) {
    if (!hasDoc) return;
    const ta = document.createElement('textarea');
    ta.value = texto;
    ta.style.position = 'fixed';
    ta.style.opacity = '0';
    document.body.appendChild(ta);
    ta.select();
    document.execCommand('copy');
    ta.remove();
  }

  // ---------------------------------------------------------------------------
  // 5. Fetch Passivo + Ponte IdleNav (zero IPC com painel fechado) / Sob Demanda
  // ---------------------------------------------------------------------------
  let sentLiveCatalogToHost = false;
  let lastSentRaw = null;

  function isHostPanelOpen() {
    return Boolean(hasWindow && window.__idlenavPanelOpen === true);
  }

  function sendToIdleNavHost(msgObj) {
    if (!isIdleNavHost) return;
    try {
      window.chrome.webview.postMessage(JSON.stringify(msgObj));
    } catch (_) {}
  }

  function pushLiveCatalogToHost() {
    if (!isIdleNavHost || sentLiveCatalogToHost || !isHostPanelOpen()) return;
    ensureCatalogLoaded().then((ok) => {
      if (ok && !sentLiveCatalogToHost && isHostPanelOpen()) {
        sentLiveCatalogToHost = true;
        sendToIdleNavHost({
          type: 'bi_catalog',
          source: catalogSource,
          names: Object.fromEntries(catalogNames),
          prices: Object.fromEntries(catalogPrices),
          recipes: Array.from(catalogRecipes.values()),
          sacks: catalogSacks,
          sackTiers: catalogSackTiers,
        });
      }
    });
  }

  if (isIdleNavHost && hasWindow) {
    window.addEventListener('__idlenav_panel_open', (ev) => {
      if (ev && ev.detail) {
        if (ultimoEstadoRaw && ultimoEstadoRaw !== lastSentRaw) {
          lastSentRaw = ultimoEstadoRaw;
          sendToIdleNavHost({ type: 'bi_estado', raw: ultimoEstadoRaw });
        }
        pushLiveCatalogToHost();
      }
    });
  }

  // Intercepta passivamente EventSource('/api/eventos') para calcular DPS em tempo real
  function extractPlayerDamageHits(ev, outHits, now) {
    if (!ev) return;
    if (Array.isArray(ev)) {
      for (let i = 0; i < ev.length; i++) extractPlayerDamageHits(ev[i], outHits, now);
      return;
    }
    if (typeof ev !== 'object') return;
    const t = ev.t;
    if (t === 'golpe' || t === 'golpeDragao' || t === 'vgGolpe') {
      const dmg = Number(ev.dano);
      if (Number.isFinite(dmg) && dmg > 0) {
        outHits.push([now, Math.round(dmg), ev.critico ? 1 : 0]);
      }
      return;
    }
    if (t === 'golem') {
      const dmg = Number(ev.dano);
      if (Number.isFinite(dmg) && dmg > 0) {
        outHits.push([now, Math.round(dmg), 0]);
      }
      return;
    }
    if (t === 'detonou' && Array.isArray(ev.alvos)) {
      for (const a of ev.alvos) {
        const dmg = Number(a && a.dano);
        if (Number.isFinite(dmg) && dmg > 0) {
          outHits.push([now, Math.round(dmg), 0]);
        }
      }
      return;
    }
    if (t === 'cata' && Array.isArray(ev.evs)) {
      for (const e of ev.evs) {
        if (!e || typeof e !== 'object') continue;
        const dmg = Number(e.dano);
        if (!Number.isFinite(dmg) || dmg <= 0) continue;
        if (e.t === 'danoJogador' || e.t === 'ataque' || e.alvoJogador) continue;
        if (e.crit !== undefined || e.t === 'golpe' || e.t === 'hab' || e.t === 'balista' || e.t === 'atordoar') {
          outHits.push([now, Math.round(dmg), (e.crit || e.critico) ? 1 : 0]);
        }
      }
    }
  }

  if (hasWindow && isIdleNavHost && typeof window.EventSource === 'function') {
    const OrigES = window.EventSource;
    let pendingDpsHits = [];
    let dpsFlushTimer = 0;

    const flushDpsHits = () => {
      dpsFlushTimer = 0;
      if (pendingDpsHits.length === 0 || !isHostPanelOpen()) {
        pendingDpsHits.length = 0;
        return;
      }
      const batch = pendingDpsHits;
      pendingDpsHits = [];
      sendToIdleNavHost({ type: 'bi_dps', hits: batch });
    };

    const PatchedEventSource = function (url, cfg) {
      const es = cfg !== undefined ? new OrigES(url, cfg) : new OrigES(url);
      try {
        if (String(url || '').includes('/api/eventos')) {
          es.addEventListener('message', (msgEv) => {
            if (!isHostPanelOpen() || !msgEv || !msgEv.data) return;
            try {
              const ev = JSON.parse(msgEv.data);
              const before = pendingDpsHits.length;
              extractPlayerDamageHits(ev, pendingDpsHits, Date.now());
              if (pendingDpsHits.length > before && !dpsFlushTimer) {
                dpsFlushTimer = setTimeout(flushDpsHits, 250);
              }
            } catch (_) {}
          });
        }
      } catch (_) {}
      return es;
    };
    PatchedEventSource.prototype = OrigES.prototype;
    PatchedEventSource.CONNECTING = OrigES.CONNECTING;
    PatchedEventSource.OPEN = OrigES.OPEN;
    PatchedEventSource.CLOSED = OrigES.CLOSED;
    window.EventSource = PatchedEventSource;
  }

  function aplicarNovoEstado(txt) {
    if (!txt) return false;
    try {
      const parsed = JSON.parse(txt);
      const est = parsed && parsed.estado ? parsed.estado : parsed;
      if (!est || typeof est !== 'object') return false;
      ultimoEstado = est;
      stockCache = collectStock(est, uiPrefs.sources);
      updateSessionMetrics(est);
      hasPendingStateInOnDemand = false;
      ensureCatalogLoaded().then((ok) => {
        if (ok) renderVisibleUi();
      });
      renderVisibleUi();
      return true;
    } catch (_) {
      return false;
    }
  }

  if (hasWindow && typeof window.fetch === 'function') {
    const fetchOriginal = window.fetch;
    window.fetch = async function (...args) {
      const resposta = await fetchOriginal.apply(this, args);
      try {
        const req = args[0];
        const url = typeof req === 'string' ? req : (req && req.url) || '';
        if (url.includes('/api/estado') && resposta && resposta.ok) {
          resposta.clone().text().then((txt) => {
            if (txt && txt.includes('"estado"')) {
              ultimoEstadoRaw = txt;
              if (isIdleNavHost) {
                if (isHostPanelOpen() && txt !== lastSentRaw) {
                  lastSentRaw = txt;
                  sendToIdleNavHost({ type: 'bi_estado', raw: txt });
                  pushLiveCatalogToHost();
                }
              } else {
                const isFirst = !ultimoEstado;
                if (!uiPrefs.onDemand || isFirst) {
                  aplicarNovoEstado(txt);
                } else {
                  hasPendingStateInOnDemand = true;
                  atualizarBadgeSobDemanda();
                }
              }
            }
          }).catch(() => {});
        }
      } catch (_) {}
      return resposta;
    };
  }

  // ---------------------------------------------------------------------------
  // 6. Interface Lateral Retratil (Split / Full-Height estilo Inspetor)
  // ---------------------------------------------------------------------------
  let rootEl = null;
  let panelEl = null;
  let dockPillEl = null;
  let miniHudEl = null;
  let metricsBodyEl = null;
  let craftListEl = null;
  let craftResultEl = null;
  let lostBodyEl = null;
  let sacksBodyEl = null;
  let tutorialOverlayEl = null;
  let tutorialBannerEl = null;
  let tutorialStepIndex = 0;
  let jsonFeedbackTimer = null;
  let jsonBtnLabelOverride = null;

  const PANEL_CSS = `
    #bi-hud-root {
      position: fixed;
      top: 0;
      right: 0;
      height: 100vh;
      z-index: 999990;
      font-family: "Segoe UI", system-ui, -apple-system, sans-serif;
      color: #F1F5F9;
      pointer-events: none;
      font-size: 11px;
      line-height: 1.35;
    }
    #bi-hud-root * { box-sizing: border-box; }
    #bi-hud-panel {
      position: relative;
      width: 360px;
      max-width: 96vw;
      height: 100%;
      max-height: 100%;
      background: #12151E;
      border-left: 1px solid #262D42;
      box-shadow: -6px 0 24px rgba(0,0,0,0.45);
      display: flex;
      flex-direction: column;
      pointer-events: auto;
    }
    #bi-hud-panel.bi-hidden { display: none !important; }
    #bi-hud-root.bi-mobile #bi-hud-panel {
      width: 332px;
      max-width: 88vw;
      height: 100%;
      max-height: 100%;
    }
    #bi-hud-root.bi-mobile #bi-dock-pill {
      left: 10px;
      right: auto;
      bottom: 10px;
    }
    @media (max-width: 760px) {
      #bi-hud-panel {
        width: 88vw;
        max-width: 340px;
        height: 100%;
        max-height: 100%;
      }
      #bi-dock-pill {
        left: 10px;
        right: auto;
        bottom: 10px;
      }
    }
    .bi-top-bar {
      display: flex;
      align-items: center;
      gap: 4px;
      padding: 6px 8px;
      background: #0D0F14;
      border-bottom: 1px solid #262D42;
      flex-shrink: 0;
      flex-wrap: wrap;
    }
    .bi-brand {
      display: flex;
      align-items: center;
      gap: 5px;
      font-weight: 700;
      font-size: 12px;
      margin-right: auto;
      color: #F8FAFC;
    }
    .bi-dot {
      width: 7px;
      height: 7px;
      border-radius: 50%;
      background: #22C55E;
      display: inline-block;
    }
    .bi-dot.pending { background: #F59E0B; }
    .bi-dot.wait { background: #64748B; }
    .bi-chip {
      background: #191D2A;
      border: 1px solid #262D42;
      color: #94A3B8;
      border-radius: 5px;
      padding: 3px 7px;
      font-size: 10.5px;
      font-weight: 600;
      cursor: pointer;
      transition: all 0.12s ease;
    }
    .bi-chip:hover { border-color: #6366F1; color: #F8FAFC; background: #22283A; }
    .bi-chip.active { background: rgba(99, 102, 241, 0.22); border-color: #6366F1; color: #E0E7FF; }
    .bi-chip.warn { border-color: #F59E0B; color: #FCD34D; background: rgba(245, 158, 11, 0.15); }
    .bi-chip.primary { background: #6366F1; border-color: #6366F1; color: #FFFFFF; }
    .bi-split-body {
      flex: 1;
      min-height: 0;
      display: flex;
      flex-direction: column;
    }
    .bi-section {
      display: flex;
      flex-direction: column;
      min-height: 0;
      flex: 1 1 0;
    }
    .bi-section.bi-hidden { display: none !important; }
    .bi-section.bi-full { flex: 1 1 100%; }
    .bi-section + .bi-section:not(.bi-hidden) {
      border-top: 2px solid #262D42;
    }
    .bi-sec-head {
      display: flex;
      align-items: center;
      justify-content: space-between;
      padding: 6px 10px;
      background: #161A25;
      border-bottom: 1px solid #262D42;
      font-weight: 700;
      font-size: 11px;
      color: #CBD5E1;
      flex-shrink: 0;
    }
    .bi-scroll {
      flex: 1;
      min-height: 0;
      overflow-y: auto;
      padding: 8px 10px 12px 10px;
    }
    .bi-scroll::-webkit-scrollbar { width: 6px; }
    .bi-scroll::-webkit-scrollbar-thumb { background: #2D354C; border-radius: 3px; }
    .bi-scroll::-webkit-scrollbar-track { background: transparent; }
    .bi-kpi-grid {
      display: grid;
      grid-template-columns: 1fr 1fr;
      gap: 6px;
      margin-bottom: 8px;
    }
    .bi-card {
      background: #191D2A;
      border: 1px solid #262D42;
      border-radius: 6px;
      padding: 7px 8px;
      margin-bottom: 7px;
    }
    .bi-kpi-grid .bi-card { margin-bottom: 0; }
    .bi-card-title { font-size: 10px; color: #94A3B8; margin-bottom: 2px; }
    .bi-kpi-val { font-size: 15px; font-weight: 700; color: #38BDF8; }
    .bi-kpi-val.red { color: #F87171; }
    .bi-kpi-val.amber { color: #FBBF24; }
    .bi-kpi-val.green { color: #4ADE80; }
    .bi-kpi-sub { font-size: 10px; color: #64748B; margin-top: 2px; }
    .bi-row { display: flex; align-items: center; gap: 5px; }
    .bi-input, .bi-select {
      background: #0D0F14;
      border: 1px solid #262D42;
      color: #F8FAFC;
      border-radius: 5px;
      padding: 4px 7px;
      font-size: 11px;
      outline: none;
      width: 100%;
    }
    .bi-input:focus, .bi-select:focus { border-color: #6366F1; }
    .bi-cat-bar {
      display: flex;
      gap: 4px;
      flex-wrap: wrap;
      margin: 6px 0;
    }
    .bi-cat-pill {
      background: #191D2A;
      border: 1px solid #262D42;
      color: #94A3B8;
      border-radius: 4px;
      padding: 2px 6px;
      font-size: 10px;
      cursor: pointer;
    }
    .bi-cat-pill.active { background: #6366F1; border-color: #6366F1; color: #FFFFFF; }
    .bi-sources-bar {
      display: flex;
      flex-wrap: wrap;
      gap: 6px;
      font-size: 10px;
      color: #94A3B8;
      margin: 6px 0;
    }
    .bi-sources-bar label { display: inline-flex; align-items: center; gap: 3px; cursor: pointer; }
    .bi-banner {
      background: #191D2A;
      border: 1px solid #262D42;
      border-left: 3px solid #6366F1;
      border-radius: 6px;
      padding: 7px 8px;
      margin: 6px 0 8px 0;
    }
    .bi-progress-bg {
      height: 5px;
      background: #0D0F14;
      border-radius: 3px;
      overflow: hidden;
      margin-top: 5px;
    }
    .bi-progress-fill { height: 100%; background: #22C55E; transition: width 0.2s ease; }
    .bi-tree-node {
      border-left: 1px dashed #2E3650;
      padding: 4px 0 4px 8px;
      margin: 2px 0;
    }
    .bi-tree-node.depth-0 { border-left: none; padding-left: 0; }
    .bi-tree-head {
      display: flex;
      align-items: center;
      justify-content: space-between;
      gap: 4px;
    }
    .bi-tree-name { font-weight: 600; color: #E2E8F0; }
    .bi-tree-nums { font-size: 10.5px; color: #94A3B8; text-align: right; }
    .bi-ok { color: #4ADE80; font-weight: 600; }
    .bi-craftable { color: #38BDF8; font-weight: 600; }
    .bi-miss { color: #F87171; font-weight: 600; }
    .bi-warn { color: #FBBF24; font-weight: 600; }
    .bi-table { width: 100%; border-collapse: collapse; font-size: 10.5px; }
    .bi-table th {
      text-align: left;
      color: #64748B;
      font-weight: 600;
      padding: 3px 4px;
      border-bottom: 1px solid #262D42;
    }
    .bi-table td {
      padding: 4px;
      border-bottom: 1px solid rgba(38,45,66,0.55);
      color: #CBD5E1;
    }
    #bi-dock-pill {
      position: fixed;
      right: 10px;
      bottom: 10px;
      display: flex;
      gap: 6px;
      pointer-events: auto;
      z-index: 999995;
    }
    #bi-dock-pill.bi-hidden { display: none; }
    .bi-float-btn {
      background: rgba(18, 21, 30, 0.92);
      border: 1px solid #6366F1;
      color: #F8FAFC;
      border-radius: 7px;
      padding: 6px 10px;
      font-size: 11.5px;
      font-weight: 600;
      cursor: pointer;
      box-shadow: 0 4px 12px rgba(0,0,0,0.4);
    }
    .bi-float-btn:hover { background: #1E2436; }
    #bi-mini-hud {
      position: fixed;
      left: 10px;
      top: 56px;
      background: rgba(18, 21, 30, 0.94);
      border: 1px solid #262D42;
      border-left: 3px solid #6366F1;
      color: #F1F5F9;
      border-radius: 7px;
      padding: 5px 10px;
      font-size: 11px;
      display: flex;
      align-items: center;
      gap: 6px;
      pointer-events: auto;
      cursor: move;
      touch-action: none;
      user-select: none;
      z-index: 999994;
      box-shadow: 0 4px 16px rgba(0,0,0,0.45);
      white-space: nowrap;
      max-width: calc(100vw - 20px);
      overflow: hidden;
      text-overflow: ellipsis;
    }
    #bi-mini-hud.bi-hidden { display: none !important; }
    .bi-sack-group {
      background: rgba(16, 185, 129, 0.06);
      border: 1px solid rgba(16, 185, 129, 0.35);
      border-radius: 8px;
      padding: 8px;
      margin-bottom: 8px;
    }
    .bi-sack-head {
      display: flex;
      align-items: center;
      justify-content: space-between;
      gap: 6px;
      margin-bottom: 7px;
    }
    .bi-sack-title { font-size: 12px; font-weight: 700; color: #34D399; }
    .bi-sack-meta { font-size: 10px; color: #6EE7B7; }
    .bi-sack-grid {
      display: grid;
      grid-template-columns: 1fr 1fr;
      gap: 6px;
    }
    .bi-sack-item {
      background: #141926;
      border: 1px solid #262D42;
      border-radius: 6px;
      padding: 6px 7px;
      min-width: 0;
    }
    .bi-sack-top {
      display: flex;
      align-items: baseline;
      justify-content: space-between;
      gap: 4px;
      margin-bottom: 3px;
    }
    .bi-sack-name {
      font-size: 10.5px;
      font-weight: 600;
      color: #E2E8F0;
      overflow: hidden;
      text-overflow: ellipsis;
      white-space: nowrap;
    }
    .bi-sack-qty { font-size: 11px; font-weight: 700; color: #F8FAFC; white-space: nowrap; }
    .bi-sack-ratio {
      display: flex;
      align-items: center;
      justify-content: space-between;
      font-size: 9.5px;
      color: #94A3B8;
      margin-bottom: 3px;
    }
    .bi-sack-bar {
      height: 4px;
      background: #0D0F14;
      border-radius: 2px;
      overflow: hidden;
      margin-bottom: 3px;
    }
    .bi-sack-fill { height: 100%; background: #22C55E; transition: width 0.2s ease; }
    .bi-sack-fill.warn { background: #F59E0B; }
    .bi-sack-fill.full { background: #EF4444; }
    .bi-sack-free { font-size: 9.5px; color: #64748B; }
    .bi-sack-ench { font-size: 9.5px; color: #38BDF8; margin-top: 2px; font-weight: 600; }
    .bi-period-bar {
      display: flex;
      flex-wrap: wrap;
      gap: 4px;
      margin-bottom: 7px;
    }
    .bi-period-btn {
      background: #191D2A;
      border: 1px solid #262D42;
      color: #94A3B8;
      border-radius: 4px;
      padding: 3px 7px;
      font-size: 10.5px;
      font-weight: 600;
      cursor: pointer;
    }
    .bi-period-btn:hover { border-color: #6366F1; color: #F8FAFC; }
    .bi-period-btn.active { background: #6366F1; border-color: #6366F1; color: #FFFFFF; }
    .bi-alert-banner {
      background: rgba(239, 68, 68, 0.14);
      border: 1px solid rgba(239, 68, 68, 0.55);
      color: #FCA5A5;
      border-radius: 6px;
      padding: 6px 8px;
      margin-bottom: 7px;
      font-size: 10.5px;
      font-weight: 600;
    }
    .bi-tut-banner {
      display: flex;
      align-items: center;
      justify-content: space-between;
      gap: 6px;
      padding: 5px 8px;
      background: rgba(99, 102, 241, 0.16);
      border-bottom: 1px solid #3730A3;
      font-size: 10.5px;
      color: #E0E7FF;
      flex-shrink: 0;
    }
    .bi-tut-banner.bi-hidden { display: none; }
    #bi-tutorial-overlay {
      position: absolute;
      inset: 0;
      background: rgba(11, 16, 32, 0.94);
      z-index: 20;
      display: flex;
      align-items: center;
      justify-content: center;
      padding: 14px;
    }
    #bi-tutorial-overlay.bi-hidden { display: none; }
    .bi-tut-modal {
      width: 100%;
      max-height: 100%;
      overflow-y: auto;
      background: #161B2B;
      border: 1px solid #4F46E5;
      border-radius: 10px;
      padding: 12px;
      box-shadow: 0 10px 28px rgba(0,0,0,0.65);
    }
    .bi-tut-head {
      display: flex;
      align-items: center;
      justify-content: space-between;
      margin-bottom: 8px;
    }
    .bi-tut-step-pill {
      font-size: 10px;
      font-weight: 700;
      color: #22D3EE;
      background: rgba(34, 211, 238, 0.12);
      border: 1px solid rgba(34, 211, 238, 0.35);
      border-radius: 999px;
      padding: 2px 8px;
    }
    .bi-tut-title {
      font-size: 13px;
      font-weight: 700;
      color: #F8FAFC;
      margin-bottom: 6px;
    }
    .bi-tut-body {
      font-size: 11.5px;
      color: #CBD5E1;
      line-height: 1.45;
      margin-bottom: 8px;
    }
    .bi-tut-list {
      margin: 0 0 12px 0;
      padding-left: 16px;
      color: #94A3B8;
      font-size: 11px;
      line-height: 1.45;
    }
    .bi-tut-list li { margin-bottom: 4px; }
    .bi-tut-actions {
      display: flex;
      align-items: center;
      justify-content: space-between;
      gap: 6px;
    }
  `;

  function atualizarBadgeSobDemanda() {
    if (!rootEl) return;
    const dot = rootEl.querySelector('#bi-status-dot');
    if (dot) {
      dot.className = 'bi-dot ' + (hasPendingStateInOnDemand ? 'pending' : (ultimoEstado ? '' : 'wait'));
    }
    const refBtn = rootEl.querySelector('#bi-btn-refresh');
    if (refBtn) {
      refBtn.style.display = uiPrefs.onDemand ? 'inline-block' : 'none';
      refBtn.className = hasPendingStateInOnDemand ? 'bi-chip warn' : 'bi-chip';
      refBtn.textContent = hasPendingStateInOnDemand ? '↻ Atualizar*' : '↻ Atualizar';
    }
    const modeBtn = rootEl.querySelector('#bi-btn-ondemand');
    if (modeBtn) {
      modeBtn.textContent = uiPrefs.onDemand ? '💤 SobDem' : '⚡ AoVivo';
      modeBtn.className = uiPrefs.onDemand ? 'bi-chip warn' : 'bi-chip active';
    }
  }

  function syncMobileLayout() {
    if (!rootEl || !panelEl) return;
    const mobile = isMobileViewport();
    rootEl.classList.toggle('bi-mobile', mobile);
    if (mobile) {
      const zoomScale = (Number(window.__idlenavZoomPct) || 100) / 100;
      const visualW = Math.max(240, (window.innerWidth || 360) * zoomScale);
      const panelW = Math.max(260, Math.min(340, Math.round(visualW * 0.86)));
      panelEl.style.width = `${panelW}px`;
    } else {
      panelEl.style.width = '';
    }
  }

  function atualizarClassesVisibilidade() {
    if (!rootEl) return;
    syncMobileLayout();
    panelEl.classList.toggle('bi-hidden', !uiPrefs.panelOpen);
    dockPillEl.classList.toggle('bi-hidden', uiPrefs.panelOpen);
    miniHudEl.classList.toggle('bi-hidden', !uiPrefs.showMiniHud);

    const secM = rootEl.querySelector('#bi-sec-metrics');
    const secC = rootEl.querySelector('#bi-sec-craft');
    const secL = rootEl.querySelector('#bi-sec-lost');
    const secS = rootEl.querySelector('#bi-sec-sacks');
    if (!uiPrefs.showMetrics && !uiPrefs.showCraft && !uiPrefs.showLost && !uiPrefs.showSacks) {
      uiPrefs.showCraft = true;
    }

    const visibleCount = (uiPrefs.showMetrics ? 1 : 0)
      + (uiPrefs.showCraft ? 1 : 0)
      + (uiPrefs.showLost ? 1 : 0)
      + (uiPrefs.showSacks ? 1 : 0);
    secM.classList.toggle('bi-hidden', !uiPrefs.showMetrics);
    secC.classList.toggle('bi-hidden', !uiPrefs.showCraft);
    if (secL) secL.classList.toggle('bi-hidden', !uiPrefs.showLost);
    if (secS) secS.classList.toggle('bi-hidden', !uiPrefs.showSacks);

    secM.classList.toggle('bi-full', uiPrefs.showMetrics && visibleCount === 1);
    secC.classList.toggle('bi-full', uiPrefs.showCraft && visibleCount === 1);
    if (secL) secL.classList.toggle('bi-full', uiPrefs.showLost && visibleCount === 1);
    if (secS) secS.classList.toggle('bi-full', uiPrefs.showSacks && visibleCount === 1);

    const bm = rootEl.querySelector('#bi-btn-tog-metrics');
    const bc = rootEl.querySelector('#bi-btn-tog-craft');
    const bl = rootEl.querySelector('#bi-btn-tog-lost');
    const bs = rootEl.querySelector('#bi-btn-tog-sacks');
    const bh = rootEl.querySelector('#bi-btn-tog-hud');
    if (bm) bm.className = uiPrefs.showMetrics ? 'bi-chip active' : 'bi-chip';
    if (bc) bc.className = uiPrefs.showCraft ? 'bi-chip active' : 'bi-chip';
    if (bl) bl.className = uiPrefs.showLost ? 'bi-chip active' : 'bi-chip';
    if (bs) bs.className = uiPrefs.showSacks ? 'bi-chip active' : 'bi-chip';
    if (bh) bh.className = uiPrefs.showMiniHud ? 'bi-chip active' : 'bi-chip';

    if (tutorialBannerEl) {
      tutorialBannerEl.classList.toggle('bi-hidden', !!uiPrefs.tutorialSeen);
    }

    const copyBtn = rootEl.querySelector('#bi-btn-json');
    const pillCopy = rootEl.querySelector('#bi-pill-json');
    const lbl = jsonBtnLabelOverride || (ultimoEstadoRaw ? '📋 JSON' : '📋 F5 1x');
    if (copyBtn) copyBtn.textContent = lbl;
    if (pillCopy) pillCopy.textContent = lbl;

    atualizarBadgeSobDemanda();
  }

  function renderMetricsSection() {
    if (!metricsBodyEl || !uiPrefs.panelOpen || !uiPrefs.showMetrics) return;
    if (!ultimoEstado) {
      metricsBodyEl.innerHTML = `<div class="bi-card"><div class="bi-card-title">Aguardando captura</div><div>Mova-se ou aguarde o próximo <code>/api/estado</code> (ou dê F5 1x).</div></div>`;
      return;
    }

    const summary = getPeriodSummary();
    if (!summary) return;

    const est = ultimoEstado;
    const accId = escapeHtml(est.id || 'conta');
    const area = escapeHtml(est.area || '-');
    const waveNum = Number(est.masmorra?.onda) || 0;
    const focusCraft = catalogRecipes.get(uiPrefs.selectedRecipeId);
    let focusBaseId = 'potato';
    if (focusCraft) {
      // Escolhe o primeiro item base da receita ou o drop de maior ganho
      const tree = solveCraftTree(focusCraft.id, 1, stockCache.totals, catalogRecipes, catalogNames);
      const firstMissing = Array.from(tree.missingBaseTotals.keys())[0];
      if (firstMissing) focusBaseId = firstMissing;
      else if (summary.dropsSorted[0]) focusBaseId = summary.dropsSorted[0].id;
    } else if (summary.dropsSorted[0]) {
      focusBaseId = summary.dropsSorted[0].id;
    }

    const focusGained = summary.dropsMap[focusBaseId] || 0;
    const focusName = escapeHtml(itemName(focusBaseId));
    const focusEnchId = 'ench_' + focusBaseId;
    const focusEnchOwned = stockCache.totals.get(focusEnchId) || 0;
    const focusRawOwned = stockCache.totals.get(focusBaseId) || 0;
    const toNextEnch = 160 - (focusRawOwned % 160);
    const focusPerWave = summary.wavesCount > 0 ? focusGained / summary.wavesCount : 0;

    // Minions + Fazenda separados
    const minionCount = Array.isArray(est.minions) ? est.minions.length : 0;
    let farmPendingTotal = 0;
    if (est.fazenda?.estoque?.colheita) {
      for (const v of Object.values(est.fazenda.estoque.colheita)) farmPendingTotal += Number(v) || 0;
    }
    const farmBauTotal = stockCache.locations.size > 0 && est.guardado?.['fazenda:colheita']
      ? Object.values(est.guardado['fazenda:colheita']).reduce((a, b) => a + (Number(b) || 0), 0)
      : 0;

    const wavesRows = summary.waves.slice(0, 12).map((w) => {
      const topDropEntry = Object.entries(w.drops || {}).sort((a, b) => b[1] - a[1])[0];
      const dropTxt = topDropEntry ? `${fmtInt(topDropEntry[1])} ${escapeHtml(itemName(topDropEntry[0]).split(' ')[0])}` : '0';
      return `<tr>
        <td><b>${escapeHtml(w.label)}</b></td>
        <td>${w.durationSec}s</td>
        <td>${dropTxt}</td>
        <td>+${fmtCompact(w.xpGain)}</td>
      </tr>`;
    }).join('');

    const dropsRows = summary.dropsSorted.slice(0, 14).map((d) => `<tr>
      <td>${escapeHtml(d.name)}</td>
      <td><b>${fmtInt(d.total)}</b></td>
      <td>${fmtCompact(d.perHour)}/h</td>
    </tr>`).join('');

    metricsBodyEl.innerHTML = `
      <div class="bi-row" style="margin-bottom:7px; justify-content:space-between;">
        <select id="bi-period-sel" class="bi-select" style="width:auto; flex:1;">
          <option value="session" ${uiPrefs.period === 'session' ? 'selected' : ''}>Sessão Atual (${fmtEta(summary.elapsedHours)})</option>
          <option value="hour" ${uiPrefs.period === 'hour' ? 'selected' : ''}>Última Hora (60m)</option>
        </select>
        <button id="bi-btn-reset-sess" class="bi-chip" title="Zerar contadores desta conta">↻ Resetar</button>
      </div>

      <div class="bi-kpi-grid">
        <div class="bi-card">
          <div class="bi-card-title">Ondas Totais</div>
          <div class="bi-kpi-val">${fmtInt(summary.wavesCount)} <span style="font-size:10.5px; color:#94A3B8;">(Onda #${fmtInt(waveNum)})</span></div>
          <div class="bi-kpi-sub">${accId} · ${area}</div>
        </div>
        <div class="bi-card">
          <div class="bi-card-title">Tempo Médio / Ritmo</div>
          <div class="bi-kpi-val">${summary.avgWaveSec > 0 ? `${summary.avgWaveSec}s` : '—'}</div>
          <div class="bi-kpi-sub">~${fmtCompact(summary.wavesPerHour)}/h · +${fmtCompact(summary.xpPerHour)} XP/h</div>
        </div>
        <div class="bi-card">
          <div class="bi-card-title">${focusName} / Sessão</div>
          <div class="bi-kpi-val red">${fmtInt(focusGained)}</div>
          <div class="bi-kpi-sub">Méd: ${fmtCompact(focusPerWave)}/onda · ${fmtCompact(focusGained / Math.max(0.016, summary.elapsedHours))}/h</div>
          <div class="bi-kpi-sub" style="color:#F87171;">Enc.: ${fmtInt(focusEnchOwned)} · faltam ${fmtInt(toNextEnch)} p/ +1</div>
        </div>
        <div class="bi-card">
          <div class="bi-card-title">Fazenda &amp; Minions</div>
          <div class="bi-kpi-val amber">${fmtInt(farmPendingTotal + farmBauTotal)}</div>
          <div class="bi-kpi-sub">Minions: ${minionCount} · Ouro: +${fmtCompact(summary.goldPerHour)}/h</div>
          <div class="bi-kpi-sub">Colheita pend.: ${fmtInt(farmPendingTotal)}</div>
        </div>
      </div>

      <div class="bi-card">
        <div class="bi-card-title" style="font-weight:700; color:#CBD5E1; margin-bottom:4px;">Resumo por Andar / Onda</div>
        ${wavesRows ? `<table class="bi-table"><thead><tr><th>Etapa</th><th>Tempo</th><th>Principal</th><th>XP</th></tr></thead><tbody>${wavesRows}</tbody></table>`
          : `<div class="bi-kpi-sub">Aguardando conclusão da próxima onda...</div>`}
      </div>

      <div class="bi-card" style="margin-bottom:0;">
        <div class="bi-card-title" style="font-weight:700; color:#CBD5E1; margin-bottom:4px;">Drops Acumulados (Sessão)</div>
        ${dropsRows ? `<table class="bi-table"><thead><tr><th>Item</th><th>Total</th><th>Taxa/h</th></tr></thead><tbody>${dropsRows}</tbody></table>`
          : `<div class="bi-kpi-sub">Nenhum incremento de coleção/drop detectado ainda.</div>`}
      </div>
    `;

    metricsBodyEl.querySelector('#bi-period-sel')?.addEventListener('change', (ev) => {
      uiPrefs.period = ev.target.value;
      savePrefs(uiPrefs);
      renderMetricsSection();
    });
    metricsBodyEl.querySelector('#bi-btn-reset-sess')?.addEventListener('click', () => {
      if (ultimoEstado) {
        sessionState = createFreshSession(ultimoEstado);
        saveSessionState();
        renderMetricsSection();
        renderMiniHud();
      }
    });
  }

  function normText(s) {
    return String(s || '')
      .toLowerCase()
      .normalize('NFD')
      .replace(/[\u0300-\u036f]/g, '');
  }

  function getFilteredCatalogRecipes() {
    const q = normText(uiPrefs.searchQuery).trim();
    const catF = uiPrefs.categoryFilter || 'Todos';
    const favSet = new Set(uiPrefs.favorites || []);
    const all = Array.from(catalogRecipes.values());
    const nonSkyblockCats = new Set([
      'encantados',
      'mesa',
      'forja',
      'armaduras',
      'gemas',
      'fornalha',
      'minions',
      'sacos/bolsas',
    ]);

    const filtered = all.filter((r) => {
      if (catF === 'Favoritos' && !favSet.has(r.id)) return false;
      if (catF !== 'Todos' && catF !== 'Favoritos') {
        const rc = String(r.categoria || '').toLowerCase();
        if (catF === 'SkyBlock') {
          if (nonSkyblockCats.has(rc)) return false;
        } else if (catF === 'Forja') {
          if (rc !== 'forja' && r.fonte !== 'ARMADURA_FORJA') return false;
        } else if (rc !== catF.toLowerCase()) {
          return false;
        }
      }
      if (q) {
        return (
          normText(r.nome).includes(q)
          || normText(r.id).includes(q)
          || normText(r.categoria).includes(q)
        );
      }
      return true;
    });

    filtered.sort((a, b) => {
      const af = favSet.has(a.id) ? 0 : 1;
      const bf = favSet.has(b.id) ? 0 : 1;
      if (af !== bf) return af - bf;
      return a.nome.localeCompare(b.nome, 'pt-BR');
    });
    return filtered;
  }

  function renderTreeNodeHtml(node, locationsMap) {
    const locs = locationsMap.get(node.id) || [];
    const locTitle = locs.length > 0
      ? locs.slice(0, 8).map((l) => `${l.label}: ${fmtInt(l.qty)}`).join(' | ')
      : 'Nenhum em estoque';

    const statusBadge = node.missing === 0
      ? `<span class="bi-ok">✅ Pronto</span>`
      : (node.canCraftMissing
        ? `<span class="bi-craftable" title="Todos os materiais necessários estão prontos — basta aplicar o craft">⚒️ Craftar ${fmtInt(node.missing)}</span>`
        : `<span class="bi-miss">Falta ${fmtInt(node.missing)}</span>`);

    const craftNote = node.craftsNeeded > 0 && node.outQty > 1
      ? ` <span style="color:#64748B;">(${fmtInt(node.craftsNeeded)}× craft de ${node.outQty})</span>`
      : '';

    const childrenHtml = (node.children || []).map((c) => renderTreeNodeHtml(c, locationsMap)).join('');

    return `
      <div class="bi-tree-node depth-${Math.min(node.depth, 6)}">
        <div class="bi-tree-head">
          <div class="bi-tree-name" title="${escapeHtml(node.id)}">${escapeHtml(node.name)}${craftNote}</div>
          <div class="bi-tree-nums" title="${escapeHtml(locTitle)}">
            Precisa <b>${fmtInt(node.needed)}</b> · Tem <b style="color:#38BDF8;">${fmtInt(node.readyOwned)}</b> · ${statusBadge}
          </div>
        </div>
        ${childrenHtml}
      </div>
    `;
  }

  function populateCraftSelect() {
    if (!craftListEl) return;
    const filtered = getFilteredCatalogRecipes();
    const cntEl = rootEl?.querySelector('#bi-cat-count');
    if (cntEl) {
      const srcTag = catalogSource === 'live'
        ? 'ao vivo'
        : (catalogSource === 'embedded' ? 'completo' : 'base');
      const countTxt = filtered.length === catalogRecipes.size
        ? `${catalogRecipes.size}`
        : `${filtered.length}/${catalogRecipes.size}`;
      cntEl.textContent = `${countTxt} crafts · ${srcTag}`;
    }
    if (filtered.length === 0) {
      craftListEl.innerHTML = '<option value="">Nenhum item encontrado</option>';
      return;
    }
    if (!filtered.some((r) => r.id === uiPrefs.selectedRecipeId) && filtered[0]) {
      uiPrefs.selectedRecipeId = filtered[0].id;
    }
    const favSet = new Set(uiPrefs.favorites || []);
    craftListEl.innerHTML = filtered.map((r) => {
      const star = favSet.has(r.id) ? '★ ' : '';
      return `<option value="${escapeHtml(r.id)}" ${r.id === uiPrefs.selectedRecipeId ? 'selected' : ''}>${star}${escapeHtml(r.nome)} [${escapeHtml(r.categoria)}]</option>`;
    }).join('');
  }

  function renderCraftResultOnly() {
    if (!craftResultEl || !uiPrefs.panelOpen || !uiPrefs.showCraft) return;
    if (!ultimoEstado) {
      craftResultEl.innerHTML = `<div class="bi-card">Aguardando captura de <code>/api/estado</code>...</div>`;
      return;
    }

    const recipe = catalogRecipes.get(uiPrefs.selectedRecipeId);
    if (!recipe) {
      craftResultEl.innerHTML = `<div class="bi-card">Selecione um item acima (${catalogRecipes.size} receitas carregadas).</div>`;
      return;
    }

    stockCache = collectStock(ultimoEstado, uiPrefs.sources);
    const qty = Math.max(1, Math.floor(Number(uiPrefs.targetQty) || 1));
    const maxNow = computeMaxCraftable(recipe.id, stockCache.totals, catalogRecipes, catalogNames);
    const solve = solveCraftTree(recipe.id, qty, stockCache.totals, catalogRecipes, catalogNames);

    const summary = getPeriodSummary();
    const missingRows = Array.from(solve.missingBaseTotals.entries()).map(([baseId, miss]) => {
      const rateHr = summary && summary.dropsMap[baseId] ? summary.dropsMap[baseId] / summary.elapsedHours : 0;
      const etaTxt = rateHr > 0 ? fmtEta(miss / rateHr) : '—';
      const totalStockBase = stockCache.totals.get(baseId) || 0;
      return `<tr>
        <td>${escapeHtml(itemName(baseId))}</td>
        <td><b style="color:#38BDF8;">${fmtInt(totalStockBase)}</b></td>
        <td><b style="color:#F87171;">${fmtInt(miss)}</b></td>
        <td>${etaTxt}</td>
      </tr>`;
    }).join('');

    let overallEta = '—';
    if (summary && solve.missingBaseTotals.size > 0) {
      let worstHours = 0;
      let hasRate = false;
      for (const [baseId, miss] of solve.missingBaseTotals.entries()) {
        const rateHr = summary.dropsMap[baseId] ? summary.dropsMap[baseId] / summary.elapsedHours : 0;
        if (rateHr > 0) {
          hasRate = true;
          worstHours = Math.max(worstHours, miss / rateHr);
        }
      }
      if (hasRate) overallEta = fmtEta(worstHours);
    }

    const maxBadgeClass = maxNow >= qty ? 'bi-ok' : (maxNow > 0 ? 'bi-warn' : 'bi-miss');
    const catalogTag = catalogSource === 'live'
      ? '(ao vivo do jogo)'
      : (catalogSource === 'embedded' ? '(catálogo completo)' : '(base)');

    craftResultEl.innerHTML = `
      <div class="bi-banner">
        <div class="bi-row" style="justify-content:space-between;">
          <span>Você pode craftar agora: <b class="${maxBadgeClass}" style="font-size:13px;">${fmtInt(maxNow)}×</b></span>
          <span style="color:#94A3B8;">Progresso: <b>${solve.readyPct.toFixed(1).replace('.', ',')}%</b> · ETA: <b>${overallEta}</b></span>
        </div>
        <div style="font-size:10px; color:#64748B; margin-top:2px;">
          Catálogo: ${catalogRecipes.size} receitas ${catalogTag} ${recipe.meta ? `· ${escapeHtml(recipe.meta)}` : ''}
        </div>
        <div class="bi-progress-bg"><div class="bi-progress-fill" style="width:${solve.readyPct.toFixed(1)}%;"></div></div>
      </div>

      <div class="bi-card">
        <div class="bi-card-title" style="font-weight:700; color:#CBD5E1; margin-bottom:4px;">Árvore até o Item Base (Tem pronto vs Falta)</div>
        ${renderTreeNodeHtml(solve.root, stockCache.locations)}
      </div>

      <div class="bi-card" style="margin-bottom:0;">
        <div class="bi-card-title" style="font-weight:700; color:#CBD5E1; margin-bottom:4px;">Resumo Total de Itens Base Faltantes</div>
        ${missingRows
          ? `<table class="bi-table"><thead><tr><th>Item Base</th><th>Estoque</th><th>Falta</th><th>ETA</th></tr></thead><tbody>${missingRows}</tbody></table>`
          : `<div class="bi-ok" style="padding:3px 0;">✅ Todos os materiais para ${fmtInt(qty)}× ${escapeHtml(recipe.nome)} estão prontos!</div>`}
      </div>
    `;
  }

  function renderMiniHud() {
    if (!miniHudEl || !uiPrefs.showMiniHud) return;
    if (!ultimoEstado) {
      miniHudEl.innerHTML = `<span style="color:#64748B; font-weight:700;">⋮⋮</span><span>🎯 <b>BlockIdle</b> · Aguardando /api/estado...</span>`;
      return;
    }
    const recipe = catalogRecipes.get(uiPrefs.selectedRecipeId);
    const summary = getPeriodSummary();
    if (!recipe) {
      miniHudEl.innerHTML = `<span style="color:#64748B; font-weight:700;">⋮⋮</span><span>📊 Ondas: <b>${summary ? summary.wavesCount : 0}</b> · Ouro: +${summary ? fmtCompact(summary.goldPerHour) : '0'}/h</span>`;
      return;
    }
    stockCache = collectStock(ultimoEstado, uiPrefs.sources);
    const qty = Math.max(1, Math.floor(Number(uiPrefs.targetQty) || 1));
    const maxNow = computeMaxCraftable(recipe.id, stockCache.totals, catalogRecipes, catalogNames);
    const solve = solveCraftTree(recipe.id, qty, stockCache.totals, catalogRecipes, catalogNames);
    const topMiss = Array.from(solve.missingBaseTotals.entries())[0];
    const missTxt = topMiss ? ` · Falta ${fmtInt(topMiss[1])} ${escapeHtml(itemName(topMiss[0]))}` : ' · ✅ Pronto!';
    miniHudEl.innerHTML = `<span style="color:#64748B; font-weight:700;">⋮⋮</span><span>🎯 <b>${escapeHtml(recipe.nome)}</b>: <b>${fmtInt(maxNow)}/${fmtInt(qty)}</b> (${solve.readyPct.toFixed(0)}%)${missTxt}</span>`;
  }

  function renderSacksSection() {
    if (!sacksBodyEl || !uiPrefs.panelOpen || !uiPrefs.showSacks) return;
    if (!ultimoEstado) {
      sacksBodyEl.innerHTML = `<div class="bi-card"><div class="bi-card-title">Aguardando captura</div><div>Mova-se ou aguarde o próximo <code>/api/estado</code> para visualizar seus sacos.</div></div>`;
      return;
    }

    const activeElId = document.activeElement ? document.activeElement.id : '';
    const prevSelStart = activeElId === 'bi-sacks-search' ? document.activeElement.selectionStart : null;
    const prevSelEnd = activeElId === 'bi-sacks-search' ? document.activeElement.selectionEnd : null;

    const report = computeSacksReport(ultimoEstado);
    if (!report || report.sacks.length === 0) {
      sacksBodyEl.innerHTML = `<div class="bi-card"><div class="bi-card-title">Nenhum saco detectado</div><div class="bi-kpi-sub">Sua conta ainda não possui sacos equipados em <code>estado.sacos</code>.</div></div>`;
      return;
    }

    const validKeys = new Set(report.sacks.map((s) => s.key));
    const selectedSet = new Set((uiPrefs.selectedSacks || []).filter((k) => validKeys.has(k)));
    const showingAll = selectedSet.size === 0;

    const chipsHtml = [
      `<button type="button" class="bi-cat-pill ${showingAll ? 'active' : ''}" data-sack-key="__all__">Todos (${report.sacks.length})</button>`,
      ...report.sacks.map((s) => {
        const active = selectedSet.has(s.key);
        const shortName = s.name.replace(/^Saco d[oa]s?\s+/i, '').replace(/^Saco de\s+/i, '');
        return `<button type="button" class="bi-cat-pill ${active ? 'active' : ''}" data-sack-key="${escapeHtml(s.key)}">${escapeHtml(shortName)}</button>`;
      }),
    ].join('');

    const q = normText(uiPrefs.sacksSearch || '').trim();
    const visibleSacks = report.sacks.filter((s) => showingAll || selectedSet.has(s.key));

    const groupsHtml = visibleSacks.map((s) => {
      const itemsFiltered = s.items.filter((it) => {
        if (uiPrefs.sacksHideEmpty && it.qty <= 0) return false;
        if (q && !normText(it.name).includes(q) && !normText(it.id).includes(q)) return false;
        return true;
      });

      const itemsCards = itemsFiltered.map((it) => {
        const pctTxt = `${it.pct.toFixed(1).replace('.', ',')}%`;
        const fillClass = it.pct >= 98 ? 'full' : (it.pct >= 75 ? 'warn' : '');
        const pctColor = it.pct >= 98 ? '#F87171' : (it.pct >= 75 ? '#FBBF24' : '#4ADE80');
        const freeTxt = it.free > 0 ? `${fmtInt(it.free)} espaços livres` : '⚠️ Saco cheio!';
        const enchHtml = it.enchPossible && it.enchPossible.possible > 0
          ? `<div class="bi-sack-ench">${escapeHtml(it.enchPossible.enchName)} possível: <b>${fmtInt(it.enchPossible.possible)}</b> <span style="color:#94A3B8; font-weight:400;">(sobram ${fmtInt(it.enchPossible.leftover)})</span></div>`
          : '';
        return `
          <div class="bi-sack-item">
            <div class="bi-sack-top">
              <span class="bi-sack-name" title="${escapeHtml(it.name)}">${escapeHtml(it.name)}</span>
              <span class="bi-sack-qty">${fmtInt(it.qty)}</span>
            </div>
            <div class="bi-sack-ratio">
              <span>${fmtInt(it.qty)} / ${fmtInt(it.cap)}</span>
              <b style="color:${pctColor};">${pctTxt}</b>
            </div>
            <div class="bi-sack-bar"><div class="bi-sack-fill ${fillClass}" style="width:${it.pct.toFixed(1)}%;"></div></div>
            <div class="bi-sack-free">${freeTxt}</div>
            ${enchHtml}
          </div>
        `;
      }).join('');

      const multTag = s.count > 1 ? `${s.count}× ` : '';
      return `
        <div class="bi-sack-group">
          <div class="bi-sack-head">
            <span class="bi-sack-title">${escapeHtml(s.name)}</span>
            <span class="bi-sack-meta">${multTag}${escapeHtml(s.tierName)} · Cap. ${fmtInt(s.cap)}</span>
          </div>
          ${itemsCards ? `<div class="bi-sack-grid">${itemsCards}</div>` : `<div class="bi-kpi-sub">Nenhum item neste filtro.</div>`}
        </div>
      `;
    }).join('');

    sacksBodyEl.innerHTML = `
      <div class="bi-row" style="justify-content:space-between; margin-bottom:4px;">
        <span style="font-size:10px; color:#94A3B8;">Vagas de saco: <b style="color:#E2E8F0;">${report.vagasUsadas}/${report.vagasMax}</b> · Clique para multi-selecionar</span>
        <label style="display:inline-flex; align-items:center; gap:3px; font-size:10px; color:#94A3B8; cursor:pointer;">
          <input type="checkbox" id="bi-sacks-hide-empty" ${uiPrefs.sacksHideEmpty ? 'checked' : ''} /> Só c/ itens
        </label>
      </div>
      <div class="bi-cat-bar" style="margin-top:2px;">${chipsHtml}</div>
      <div class="bi-row" style="margin-bottom:7px;">
        <input id="bi-sacks-search" class="bi-input" type="text" placeholder="Filtrar item nos sacos (ex: couro, batata...)" value="${escapeHtml(uiPrefs.sacksSearch || '')}" />
      </div>
      ${groupsHtml}
    `;

    if (activeElId === 'bi-sacks-search') {
      const inp = sacksBodyEl.querySelector('#bi-sacks-search');
      if (inp) {
        inp.focus();
        if (prevSelStart !== null && prevSelEnd !== null) {
          try { inp.setSelectionRange(prevSelStart, prevSelEnd); } catch (_) {}
        }
      }
    }

    sacksBodyEl.querySelectorAll('[data-sack-key]').forEach((btn) => {
      btn.addEventListener('click', () => {
        const key = btn.dataset.sackKey;
        if (key === '__all__') {
          uiPrefs.selectedSacks = [];
        } else {
          const next = new Set(uiPrefs.selectedSacks || []);
          if (next.has(key)) next.delete(key);
          else next.add(key);
          uiPrefs.selectedSacks = Array.from(next);
        }
        savePrefs(uiPrefs);
        renderSacksSection();
      });
    });

    sacksBodyEl.querySelector('#bi-sacks-hide-empty')?.addEventListener('change', (ev) => {
      uiPrefs.sacksHideEmpty = ev.target.checked;
      savePrefs(uiPrefs);
      renderSacksSection();
    });

    sacksBodyEl.querySelector('#bi-sacks-search')?.addEventListener('input', (ev) => {
      uiPrefs.sacksSearch = ev.target.value;
      savePrefs(uiPrefs);
      renderSacksSection();
    });
  }

  function renderLostSection() {
    if (!lostBodyEl || !uiPrefs.panelOpen || !uiPrefs.showLost) return;
    if (!ultimoEstado) {
      lostBodyEl.innerHTML = `<div class="bi-card"><div class="bi-card-title">Aguardando captura</div><div>Mova-se ou aguarde o próximo <code>/api/estado</code> para listar os itens perdidos.</div></div>`;
      return;
    }

    const report = computeLostReport(ultimoEstado, uiPrefs.lostPeriod || 'all');
    if (!report) return;

    const periodBtns = LOST_PERIODS.map((p) => {
      const act = (uiPrefs.lostPeriod || 'all') === p.key ? 'active' : '';
      return `<button type="button" class="bi-period-btn ${act}" data-lost-period="${p.key}">${p.label}</button>`;
    }).join('');

    const losingNow = Boolean(ultimoEstado.perdendo || ultimoEstado.mochilaCheia);
    const alertHtml = losingNow
      ? `<div class="bi-alert-banner">⚠️ Atenção: mochila cheia ou descartando itens neste momento!</div>`
      : '';

    const noteHtml = !report.isGeneral && report.partialCoverage
      ? `<div class="bi-kpi-sub" style="margin-bottom:6px; color:#FBBF24;">Registro local iniciado há ${fmtInt(report.coverageMins)}m — diferença calculada desde o início da coleta.</div>`
      : '';

    const rowsHtml = report.rows.map((r) => `<tr>
      <td>${escapeHtml(r.name)}</td>
      <td style="text-align:right; color:#F87171;"><b>${fmtInt(r.qty)}</b></td>
      ${report.isGeneral ? '' : `<td style="text-align:right; color:#94A3B8;">${fmtInt(r.totalQty)}</td>`}
    </tr>`).join('');

    lostBodyEl.innerHTML = `
      <div class="bi-period-bar">${periodBtns}</div>
      ${alertHtml}
      <div class="bi-card" style="margin-bottom:6px;">
        <div class="bi-row" style="justify-content:space-between;">
          <div>
            <div class="bi-card-title">${report.isGeneral ? 'Total Geral Perdido' : `Perdidos (${escapeHtml(report.label)})`}</div>
            <div class="bi-kpi-val red">${fmtInt(report.totalQty)} <span style="font-size:10px; color:#94A3B8;">(${report.rows.length} tipos)</span></div>
          </div>
          ${report.isGeneral ? '' : `<div style="text-align:right;"><div class="bi-card-title">Acumulado Geral</div><div style="font-size:12px; font-weight:700; color:#CBD5E1;">${fmtInt(report.totalOverall)}</div></div>`}
        </div>
        ${noteHtml}
      </div>
      <div class="bi-card" style="margin-bottom:0;">
        ${rowsHtml
          ? `<table class="bi-table"><thead><tr><th>Item Perdido</th><th style="text-align:right;">${report.isGeneral ? 'Total' : 'Período'}</th>${report.isGeneral ? '' : '<th style="text-align:right;">Geral</th>'}</tr></thead><tbody>${rowsHtml}</tbody></table>`
          : `<div class="bi-ok" style="padding:4px 0;">✅ Nenhum item perdido ${report.isGeneral ? 'registrado no save' : `nos últimos ${escapeHtml(report.label)}`}.</div>`}
      </div>
    `;

    lostBodyEl.querySelectorAll('[data-lost-period]').forEach((btn) => {
      btn.addEventListener('click', () => {
        uiPrefs.lostPeriod = btn.dataset.lostPeriod;
        savePrefs(uiPrefs);
        renderLostSection();
      });
    });
  }

  function renderTutorialStep() {
    if (!tutorialOverlayEl) return;
    const step = TUTORIAL_STEPS[tutorialStepIndex] || TUTORIAL_STEPS[0];
    const total = TUTORIAL_STEPS.length;
    const bulletsHtml = (step.bullets || []).map((b) => `<li>${escapeHtml(b)}</li>`).join('');
    tutorialOverlayEl.innerHTML = `
      <div class="bi-tut-modal">
        <div class="bi-tut-head">
          <span class="bi-tut-step-pill">Tutorial ${tutorialStepIndex + 1}/${total}</span>
          <button type="button" id="bi-tut-close" class="bi-chip">✕ Fechar</button>
        </div>
        <div class="bi-tut-title">${escapeHtml(step.title)}</div>
        <div class="bi-tut-body">${escapeHtml(step.body)}</div>
        <ul class="bi-tut-list">${bulletsHtml}</ul>
        <div class="bi-tut-actions">
          <button type="button" id="bi-tut-prev" class="bi-chip" ${tutorialStepIndex === 0 ? 'disabled style="opacity:0.4; cursor:default;"' : ''}>← Anterior</button>
          <button type="button" id="bi-tut-next" class="bi-chip primary">${tutorialStepIndex >= total - 1 ? '✓ Concluir' : 'Próximo →'}</button>
        </div>
      </div>
    `;

    const closeTut = () => {
      uiPrefs.tutorialSeen = true;
      savePrefs(uiPrefs);
      tutorialOverlayEl.classList.add('bi-hidden');
      if (tutorialBannerEl) tutorialBannerEl.classList.add('bi-hidden');
    };
    tutorialOverlayEl.querySelector('#bi-tut-close')?.addEventListener('click', closeTut);
    tutorialOverlayEl.querySelector('#bi-tut-prev')?.addEventListener('click', () => {
      if (tutorialStepIndex > 0) {
        tutorialStepIndex--;
        renderTutorialStep();
      }
    });
    tutorialOverlayEl.querySelector('#bi-tut-next')?.addEventListener('click', () => {
      if (tutorialStepIndex < total - 1) {
        tutorialStepIndex++;
        renderTutorialStep();
      } else {
        closeTut();
      }
    });
  }

  function openTutorialModal(startStep = 0) {
    if (!tutorialOverlayEl) return;
    tutorialStepIndex = Math.max(0, Math.min(TUTORIAL_STEPS.length - 1, startStep));
    tutorialOverlayEl.classList.remove('bi-hidden');
    renderTutorialStep();
  }

  function renderVisibleUi() {
    if (!rootEl) return;
    atualizarClassesVisibilidade();
    if (uiPrefs.panelOpen && uiPrefs.showMetrics) renderMetricsSection();
    if (uiPrefs.panelOpen && uiPrefs.showCraft) {
      populateCraftSelect();
      renderCraftResultOnly();
    }
    if (uiPrefs.panelOpen && uiPrefs.showLost) renderLostSection();
    if (uiPrefs.panelOpen && uiPrefs.showSacks) renderSacksSection();
    if (uiPrefs.showMiniHud) renderMiniHud();
  }

  function mountUi() {
    if (isIdleNavHost) {
      pushLiveCatalogToHost();
      return;
    }
    if (rootEl || !hasDoc || !document.body) return;

    const styleEl = document.createElement('style');
    styleEl.textContent = PANEL_CSS;
    document.head.appendChild(styleEl);

    rootEl = document.createElement('div');
    rootEl.id = 'bi-hud-root';

    const cats = ['Todos', 'Favoritos', 'SkyBlock', 'Encantados', 'Forja', 'Armaduras', 'Minions', 'Sacos/Bolsas', 'Mesa', 'Fornalha', 'Gemas'];
    const catPillsHtml = cats.map((c) =>
      `<button type="button" class="bi-cat-pill ${uiPrefs.categoryFilter === c ? 'active' : ''}" data-cat="${c}">${c}</button>`
    ).join('');

    const favSet = new Set(uiPrefs.favorites || []);
    const isFav = favSet.has(uiPrefs.selectedRecipeId);

    rootEl.innerHTML = `
      <aside id="bi-hud-panel">
        <div class="bi-top-bar">
          <div class="bi-brand"><span id="bi-status-dot" class="bi-dot wait"></span>BlockIdle</div>
          <button type="button" id="bi-btn-tog-metrics" class="bi-chip" title="Mostrar/ocultar Métricas">📊 Métricas</button>
          <button type="button" id="bi-btn-tog-craft" class="bi-chip" title="Mostrar/ocultar Craft">⚒️ Craft</button>
          <button type="button" id="bi-btn-tog-lost" class="bi-chip" title="Mostrar/ocultar Itens Perdidos">💀 Perdidos</button>
          <button type="button" id="bi-btn-tog-sacks" class="bi-chip" title="Mostrar/ocultar Monitor de Sacos">🎒 Sacos</button>
          <button type="button" id="bi-btn-tog-hud" class="bi-chip" title="Mini-HUD flutuante">🎯 HUD</button>
          <button type="button" id="bi-btn-ondemand" class="bi-chip" title="Alternar atualização Ao Vivo vs Sob Demanda">⚡ AoVivo</button>
          <button type="button" id="bi-btn-refresh" class="bi-chip" style="display:none;" title="Ler último /api/estado capturado">↻ Atualizar</button>
          <button type="button" id="bi-btn-json" class="bi-chip" title="Clique: JSON útil | Shift+Clique: JSON completo">📋 F5 1x</button>
          <button type="button" id="bi-btn-tutorial" class="bi-chip" title="Abrir tutorial da extensão">❓ Ajuda</button>
          <button type="button" id="bi-btn-collapse" class="bi-chip" title="Recolher painel">»</button>
        </div>

        <div id="bi-tut-banner" class="bi-tut-banner ${uiPrefs.tutorialSeen ? 'bi-hidden' : ''}">
          <span>👋 Primeira vez? Aprenda tudo rápido no tutorial.</span>
          <div class="bi-row">
            <button type="button" id="bi-btn-tut-start" class="bi-chip primary">Ver Tutorial</button>
            <button type="button" id="bi-btn-tut-skip" class="bi-chip">✕</button>
          </div>
        </div>

        <div class="bi-split-body">
          <section id="bi-sec-metrics" class="bi-section">
            <div class="bi-sec-head">
              <span>Métricas &amp; Produtividade</span>
              <span style="font-size:10px; color:#64748B;">100% leitura</span>
            </div>
            <div id="bi-metrics-body" class="bi-scroll"></div>
          </section>

          <section id="bi-sec-craft" class="bi-section">
            <div class="bi-sec-head">
              <span>Objetivo / Craft Automático</span>
              <span id="bi-cat-count" style="font-size:10px; color:#64748B;"></span>
            </div>
            <div class="bi-scroll">
              <div class="bi-row">
                <input id="bi-craft-search" class="bi-input" type="text" placeholder="Buscar craft (ex: batata, livro, mithril...)" value="${escapeHtml(uiPrefs.searchQuery)}" />
                <button type="button" id="bi-btn-fav" class="bi-chip ${isFav ? 'active' : ''}" title="Favoritar item selecionado">★</button>
              </div>
              <div class="bi-cat-bar">${catPillsHtml}</div>
              <div class="bi-row" style="margin-bottom:6px;">
                <select id="bi-craft-select" class="bi-select"></select>
              </div>
              <div class="bi-row">
                <span style="color:#94A3B8; white-space:nowrap;">Qtd:</span>
                <button type="button" id="bi-qty-dec" class="bi-chip">-</button>
                <input id="bi-qty-input" class="bi-input" type="number" min="1" max="100000" value="${Number(uiPrefs.targetQty) || 1}" style="width:68px; text-align:center;" />
                <button type="button" id="bi-qty-inc" class="bi-chip">+</button>
                <button type="button" class="bi-chip bi-qty-preset" data-q="1">1</button>
                <button type="button" class="bi-chip bi-qty-preset" data-q="5">5</button>
                <button type="button" class="bi-chip bi-qty-preset" data-q="10">10</button>
                <button type="button" class="bi-chip bi-qty-preset" data-q="64">64</button>
                <button type="button" id="bi-qty-max" class="bi-chip primary" title="Calcular e selecionar o máximo craftável agora">Máx</button>
              </div>
              <div class="bi-sources-bar">
                <label><input type="checkbox" data-src="inventario" ${uiPrefs.sources.inventario ? 'checked' : ''} /> Mochila</label>
                <label><input type="checkbox" data-src="baus" ${uiPrefs.sources.baus ? 'checked' : ''} /> Baús</label>
                <label><input type="checkbox" data-src="sacos" ${uiPrefs.sources.sacos ? 'checked' : ''} /> Saco/Bolsas</label>
                <label><input type="checkbox" data-src="fazenda" ${uiPrefs.sources.fazenda ? 'checked' : ''} /> Fazenda</label>
                <label><input type="checkbox" data-src="minions" ${uiPrefs.sources.minions ? 'checked' : ''} /> Minions</label>
              </div>
              <div id="bi-craft-result"></div>
            </div>
          </section>

          <section id="bi-sec-lost" class="bi-section">
            <div class="bi-sec-head">
              <span>💀 Itens Perdidos</span>
              <span style="font-size:10px; color:#64748B;">Geral &amp; por período</span>
            </div>
            <div id="bi-lost-body" class="bi-scroll"></div>
          </section>

          <section id="bi-sec-sacks" class="bi-section">
            <div class="bi-sec-head">
              <span>🎒 Monitor de Sacos</span>
              <span style="font-size:10px; color:#64748B;">Multi-seleção &amp; capacidade</span>
            </div>
            <div id="bi-sacks-body" class="bi-scroll"></div>
          </section>
        </div>

        <div id="bi-tutorial-overlay" class="bi-hidden"></div>
      </aside>

      <div id="bi-dock-pill">
        <button type="button" id="bi-pill-open" class="bi-float-btn">📊 Painel BlockIdle</button>
        <button type="button" id="bi-pill-json" class="bi-float-btn" title="Clique: JSON útil | Shift+Clique: completo">📋 F5 1x</button>
      </div>

      <div id="bi-mini-hud"></div>
    `;

    document.body.appendChild(rootEl);

    panelEl = rootEl.querySelector('#bi-hud-panel');
    dockPillEl = rootEl.querySelector('#bi-dock-pill');
    miniHudEl = rootEl.querySelector('#bi-mini-hud');
    metricsBodyEl = rootEl.querySelector('#bi-metrics-body');
    craftListEl = rootEl.querySelector('#bi-craft-select');
    craftResultEl = rootEl.querySelector('#bi-craft-result');
    lostBodyEl = rootEl.querySelector('#bi-lost-body');
    sacksBodyEl = rootEl.querySelector('#bi-sacks-body');
    tutorialOverlayEl = rootEl.querySelector('#bi-tutorial-overlay');
    tutorialBannerEl = rootEl.querySelector('#bi-tut-banner');

    // Evita vazar teclas digitadas no painel para os atalhos 3D do BlockIdle
    rootEl.querySelectorAll('input, select').forEach((el) => {
      el.addEventListener('keydown', (e) => e.stopPropagation());
      el.addEventListener('keyup', (e) => e.stopPropagation());
    });

    const handleCopy = async (ev) => {
      if (!ultimoEstadoRaw) {
        jsonBtnLabelOverride = '⚠️ Dê F5 1x';
        atualizarClassesVisibilidade();
        clearTimeout(jsonFeedbackTimer);
        jsonFeedbackTimer = setTimeout(() => {
          jsonBtnLabelOverride = null;
          atualizarClassesVisibilidade();
        }, 1800);
        return;
      }
      const txt = ev.shiftKey ? ultimoEstadoRaw : filtrarEstadoUtil(ultimoEstadoRaw);
      await copiarTexto(txt);
      jsonBtnLabelOverride = ev.shiftKey ? '✅ Completo!' : '✅ Copiado!';
      atualizarClassesVisibilidade();
      clearTimeout(jsonFeedbackTimer);
      jsonFeedbackTimer = setTimeout(() => {
        jsonBtnLabelOverride = null;
        atualizarClassesVisibilidade();
      }, 1600);
    };

    rootEl.querySelector('#bi-btn-json').addEventListener('click', handleCopy);
    rootEl.querySelector('#bi-pill-json').addEventListener('click', handleCopy);

    rootEl.querySelector('#bi-btn-collapse').addEventListener('click', () => {
      uiPrefs.panelOpen = false;
      savePrefs(uiPrefs);
      renderVisibleUi();
    });
    rootEl.querySelector('#bi-pill-open').addEventListener('click', () => {
      uiPrefs.panelOpen = true;
      if (hasPendingStateInOnDemand && ultimoEstadoRaw) {
        aplicarNovoEstado(ultimoEstadoRaw);
      }
      savePrefs(uiPrefs);
      ensureCatalogLoaded().then((ok) => {
        if (ok) renderVisibleUi();
      });
      renderVisibleUi();
    });

    const selectSection = (targetKey) => {
      if (isMobileViewport()) {
        uiPrefs.showMetrics = targetKey === 'metrics';
        uiPrefs.showCraft = targetKey === 'craft';
        uiPrefs.showLost = targetKey === 'lost';
        uiPrefs.showSacks = targetKey === 'sacks';
      } else {
        const curMap = {
          metrics: uiPrefs.showMetrics,
          craft: uiPrefs.showCraft,
          lost: uiPrefs.showLost,
          sacks: uiPrefs.showSacks,
        };
        const othersActive = Object.entries(curMap).some(([k, v]) => k !== targetKey && v);
        if (curMap[targetKey] && !othersActive) return;
        if (targetKey === 'metrics') uiPrefs.showMetrics = !uiPrefs.showMetrics;
        if (targetKey === 'craft') uiPrefs.showCraft = !uiPrefs.showCraft;
        if (targetKey === 'lost') uiPrefs.showLost = !uiPrefs.showLost;
        if (targetKey === 'sacks') uiPrefs.showSacks = !uiPrefs.showSacks;
      }
      savePrefs(uiPrefs);
      renderVisibleUi();
    };

    rootEl.querySelector('#bi-btn-tog-metrics').addEventListener('click', () => selectSection('metrics'));
    rootEl.querySelector('#bi-btn-tog-craft').addEventListener('click', () => selectSection('craft'));
    rootEl.querySelector('#bi-btn-tog-lost')?.addEventListener('click', () => selectSection('lost'));
    rootEl.querySelector('#bi-btn-tog-sacks')?.addEventListener('click', () => selectSection('sacks'));
    rootEl.querySelector('#bi-btn-tutorial')?.addEventListener('click', () => openTutorialModal(0));
    rootEl.querySelector('#bi-btn-tut-start')?.addEventListener('click', () => openTutorialModal(0));
    rootEl.querySelector('#bi-btn-tut-skip')?.addEventListener('click', () => {
      uiPrefs.tutorialSeen = true;
      savePrefs(uiPrefs);
      if (tutorialBannerEl) tutorialBannerEl.classList.add('bi-hidden');
    });
    rootEl.querySelector('#bi-btn-tog-hud').addEventListener('click', () => {
      uiPrefs.showMiniHud = !uiPrefs.showMiniHud;
      savePrefs(uiPrefs);
      renderVisibleUi();
    });
    rootEl.querySelector('#bi-btn-ondemand').addEventListener('click', () => {
      uiPrefs.onDemand = !uiPrefs.onDemand;
      savePrefs(uiPrefs);
      if (!uiPrefs.onDemand && hasPendingStateInOnDemand && ultimoEstadoRaw) {
        aplicarNovoEstado(ultimoEstadoRaw);
      } else {
        atualizarClassesVisibilidade();
      }
    });
    rootEl.querySelector('#bi-btn-refresh').addEventListener('click', () => {
      if (ultimoEstadoRaw) aplicarNovoEstado(ultimoEstadoRaw);
    });

    // Craft Controls
    const searchInput = rootEl.querySelector('#bi-craft-search');
    searchInput.addEventListener('input', () => {
      uiPrefs.searchQuery = searchInput.value;
      savePrefs(uiPrefs);
      populateCraftSelect();
      renderCraftResultOnly();
    });

    rootEl.querySelectorAll('.bi-cat-pill').forEach((btn) => {
      btn.addEventListener('click', () => {
        uiPrefs.categoryFilter = btn.dataset.cat;
        savePrefs(uiPrefs);
        rootEl.querySelectorAll('.bi-cat-pill').forEach((b) => b.classList.toggle('active', b === btn));
        populateCraftSelect();
        renderCraftResultOnly();
      });
    });

    craftListEl.addEventListener('change', () => {
      uiPrefs.selectedRecipeId = craftListEl.value;
      const favBtn = rootEl.querySelector('#bi-btn-fav');
      if (favBtn) favBtn.classList.toggle('active', (uiPrefs.favorites || []).includes(uiPrefs.selectedRecipeId));
      savePrefs(uiPrefs);
      renderCraftResultOnly();
      renderMetricsSection();
      renderMiniHud();
    });

    rootEl.querySelector('#bi-btn-fav').addEventListener('click', (ev) => {
      const id = uiPrefs.selectedRecipeId;
      if (!id) return;
      const set = new Set(uiPrefs.favorites || []);
      if (set.has(id)) set.delete(id);
      else set.add(id);
      uiPrefs.favorites = Array.from(set);
      ev.currentTarget.classList.toggle('active', set.has(id));
      savePrefs(uiPrefs);
      populateCraftSelect();
    });

    const qtyInput = rootEl.querySelector('#bi-qty-input');
    const applyQty = (q) => {
      uiPrefs.targetQty = Math.max(1, Math.min(100000, Math.floor(Number(q) || 1)));
      qtyInput.value = uiPrefs.targetQty;
      savePrefs(uiPrefs);
      renderCraftResultOnly();
      renderMiniHud();
    };
    qtyInput.addEventListener('change', () => applyQty(qtyInput.value));
    rootEl.querySelector('#bi-qty-dec').addEventListener('click', () => applyQty((uiPrefs.targetQty || 1) - 1));
    rootEl.querySelector('#bi-qty-inc').addEventListener('click', () => applyQty((uiPrefs.targetQty || 1) + 1));
    rootEl.querySelectorAll('.bi-qty-preset').forEach((b) => {
      b.addEventListener('click', () => applyQty(b.dataset.q));
    });
    rootEl.querySelector('#bi-qty-max').addEventListener('click', () => {
      if (!ultimoEstado) return;
      const st = collectStock(ultimoEstado, uiPrefs.sources).totals;
      const m = computeMaxCraftable(uiPrefs.selectedRecipeId, st, catalogRecipes, catalogNames);
      applyQty(Math.max(1, m));
    });

    rootEl.querySelectorAll('[data-src]').forEach((chk) => {
      chk.addEventListener('change', () => {
        uiPrefs.sources[chk.dataset.src] = chk.checked;
        savePrefs(uiPrefs);
        renderCraftResultOnly();
        renderMiniHud();
      });
    });

    // Arrastar Mini-HUD (Mouse + Toque com limite na viewport)
    if (uiPrefs.miniHudPos) {
      miniHudEl.style.left = uiPrefs.miniHudPos.left;
      miniHudEl.style.top = uiPrefs.miniHudPos.top;
      miniHudEl.style.transform = 'none';
    }
    let dragging = null;
    const startDragHud = (clientX, clientY) => {
      const r = miniHudEl.getBoundingClientRect();
      dragging = { dx: clientX - r.left, dy: clientY - r.top, w: r.width, h: r.height };
      miniHudEl.style.transform = 'none';
    };
    const moveDragHud = (clientX, clientY) => {
      if (!dragging) return;
      const z = Math.max(0.25, parseFloat(rootEl && rootEl.style ? rootEl.style.zoom : '') || 1);
      const maxX = Math.max(0, (window.innerWidth || 360) - dragging.w);
      const maxY = Math.max(0, (window.innerHeight || 640) - dragging.h);
      const nx = Math.max(0, Math.min(maxX, clientX - dragging.dx)) / z;
      const ny = Math.max(0, Math.min(maxY, clientY - dragging.dy)) / z;
      miniHudEl.style.left = `${Math.round(nx)}px`;
      miniHudEl.style.top = `${Math.round(ny)}px`;
    };
    const endDragHud = () => {
      if (!dragging) return;
      dragging = null;
      uiPrefs.miniHudPos = { left: miniHudEl.style.left, top: miniHudEl.style.top };
      savePrefs(uiPrefs);
    };

    miniHudEl.addEventListener('mousedown', (ev) => {
      startDragHud(ev.clientX, ev.clientY);
    });
    window.addEventListener('mousemove', (ev) => {
      if (dragging) moveDragHud(ev.clientX, ev.clientY);
    });
    window.addEventListener('mouseup', endDragHud);

    miniHudEl.addEventListener('touchstart', (ev) => {
      const t = ev.touches && ev.touches[0];
      if (!t) return;
      ev.preventDefault();
      startDragHud(t.clientX, t.clientY);
    }, { passive: false });
    window.addEventListener('touchmove', (ev) => {
      if (!dragging) return;
      const t = ev.touches && ev.touches[0];
      if (!t) return;
      ev.preventDefault();
      moveDragHud(t.clientX, t.clientY);
    }, { passive: false });
    window.addEventListener('touchend', endDragHud);
    window.addEventListener('touchcancel', endDragHud);
    window.addEventListener('resize', syncMobileLayout);

    // Carrega o catalogo ao vivo da pagina (atualiza o catalogo embutido se houver novidade)
    ensureCatalogLoaded().then((ok) => {
      if (ok) renderVisibleUi();
    });
    renderVisibleUi();
  }

  if (hasDoc) {
    if (document.readyState === 'loading') {
      document.addEventListener('DOMContentLoaded', mountUi, { once: true });
    } else {
      mountUi();
    }
  }

  if (typeof module !== 'undefined' && module.exports) {
    module.exports = {
      buildCatalogFromModules,
      hydrateFromStaticCatalog,
      collectStock,
      solveCraftTree,
      computeMaxCraftable,
      defaultSources,
      createFallbackRecipes,
    };
  }
})();
