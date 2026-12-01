# IdleNav + Extensão BlockIdle — Documentação Completa do Projeto

> **Guia de handoff para agentes e desenvolvedores.** Este documento consolida a arquitetura, decisões técnicas, histórico completo de evolução (`db047f1` → `baa0be5`), mapa de arquivos, regras críticas, build e deploy para permitir que qualquer agente continue o trabalho sem precisar inspecionar todo o código-fonte.

---

## 1. Visão Geral do Projeto

O repositório contém dois componentes integrados voltados para rodar múltiplas contas de jogos browser idle/3D WebGL (especialmente `https://blockidle.io`) no Windows com consumo mínimo de RAM, CPU e GPU:

1. **IdleNav (`src/`, `Cargo.toml`)** — Navegador multi-conta nativo para Windows escrito em **Rust** (`Win32` + `Direct2D` + `DirectWrite` + **Microsoft Edge WebView2**), sem Electron/Tauri. Mantém múltiplas contas isoladas em um único `ICoreWebView2Environment` rodando 100% ativas em segundo plano com controle granular de FPS, escala 3D (`144p`..`1080p`/Nativo), congelamento de frame WebGL (*Static Frame*), mudo e telemetria real por processo.
2. **Extensão Companion BlockIdle (`extensions/blockidle-estado-extensao/`)** — Extensão MV3 empacotada junto ao IdleNav e autodetectada na pasta `extensions/blockidle-estado-extensao/` ao lado de `idlenav.exe` (ou diretamente em `v2/` no ambiente de desenvolvimento). Versão atual **`v2.1.3`** (`v2/`), 100% passiva/somente leitura (`/api/estado` e `EventSource('/api/eventos')`). Quando executada dentro do IdleNav (`window.chrome.webview.postMessage`), atua exclusivamente como **ponte sem overlay sobre o jogo**, alimentando o **painel nativo acoplado à coluna lateral direita do IdleNav** (`src/blockidle_panel.html`) com **Métricas em tempo real + Barra de DPS (1s/5s/15s/30s/60s)**, **Calculadora Recursiva de Craft (971 receitas)** e **cópia de JSON**. A versão original (`v1`) está preservada em `old/v1/`.

---

## 2. Histórico Cronológico de Evolução (Commits)

| Commit | Marco / Entrega |
|---|---|
| `db047f1` | **MVP do IdleNav:** shell Win32 + Direct2D + DirectWrite, 1 ambiente WebView2 compartilhado com perfis isolados (`ProfileName`), 4 camadas anti-throttling (`keep_alive.js`, sem `SetIsVisible(false)`, minimização para bandeja fora da tela com `WS_VISIBLE`), suporte a extensões unpacked e telemetria Win32. |
| `f294f8f` | **Telemetria real por conta:** rastreamento contínuo de `ICoreWebView2_20::FrameId` por tick associado a `GetProcessExtendedInfos` para medir RAM e CPU reais por conta. |
| `962ea27` | **Telemetria global + Eco FPS pacing:** contabilização do total do programa (Shell + GPU + Shared + Renderers) no Inspetor e controle de pacing de `requestAnimationFrame` no modo Eco. |
| `6691215` | **Top Bar navegável, Click-to-Focus e Job Object:** barra superior com controles globais clicáveis, foco direto por clique com retorno automático ao econômico ao desfocar, escalonamento global/individual de FPS + Zoom + WebGL e agrupamento de processos filhos no Gerenciador de Tarefas via `CreateJobObjectW`. |
| `e3dbad8` | **Single Instance Mutex:** `CreateMutexW("Local\\IdleNav_SingleInstance_Mutex")` + reativação da janela existente (`WM_APP_ACTIVATE_EXISTING`) para impedir colisão de lock em `webview_data\`, além de logging detalhado de falhas do WebView2 Controller. |
| `32d8c58` | **Perfis de Desempenho + 144p..1080p + Static Frame + Mute + Overrides `[G]/[Ind]`:** 4 presets (`UltraEco`, `IdleFarm`, `Balanced`, `Fluid`) + `Custom`, qualidade 3D por altura alvo (`144p`, `240p`, `360p`, `480p`, `720p`, `1080p`, `Nativo`), modo *Static Frame* congelando draw calls WebGL com atualização periódica (`0/2/5/10/30s`) e escopo (`Só fundo` / `Todas (AFK)`), mute global/individual (áudio do controller + suspensão de `AudioContext`) e chave independente `custom_perf_enabled` (`[G]` vs `[Ind]`). |
| `31f552d` | **Rodada de otimização pós-análise do `blockidle.exe` oficial:** desabilitação opcional de features OOUI do Edge (`msWebOOUI,msPdfOOUI,msSmartScreenProtection`), `preserveDrawingBuffer` condicional apenas quando Static Frame está ativo, `static_sleep_hud` forçando `1 FPS` na camada de HUD durante Static Frame e redução de Working Set via `K32EmptyWorkingSet` (manual e automático). |
| `37eac02` | **Extensão BlockIdle v2 (`v2.0.0`):** arquivamento da `v1` em `old/v1/`, criação do painel lateral retrátil dividido (`Métricas` + `Craft`), tracker de sessão por `estado.id`, agregador multi-origem de estoque e calculadora recursiva até o item base. |
| `baa0be5` | **Fix Extensão `v2.0.1` (100% do catálogo — 971 receitas):** corrigido bug de resolução de `import('/js/...')` em `world: "MAIN"` MV3; criado carregamento duplo compatível com CSP (`catalog_fallback.js` em 0ms + `import(new URL('/js/...', origin).href)` ao vivo); adicionadas receitas de Armaduras de Forja, Minions Tiers I–XI, Bolsas, Sacos e contagem de Ouro (Carteira + Banco). |
| Atual (`v2.1.0`) | **Painel BlockIdle dockado nativamente no IdleNav (zero overlay no jogo):** painel de Métricas & Craft movido para `src/blockidle_panel.html` via WebView2 dedicado (`https://idlenav.local/panel.html`, perfil `idlenav_panel`) compartilhando a coluna lateral direita com o Inspetor (`50/50` ou `100%`, toggle `BlockIdle` / `Ctrl+M`), alimentado via `WebMessage` (`bi_estado` / `bi_catalog`) pela extensão `v2.1.0` sem desenhar nada sobre a janela do jogo. |
| `4ec5bad` | **Correção do leak GPU/RAM + Sem MSAA + `★ Meu Perfil`:** pacing `rAF` 100% sincronizado com `nativeRAF` (`BeginMainFrame` + fallback na bandeja), interceptação de `window.__renderizador` vencendo `GRAF_LEVE` no modo Grade, `preserveDrawingBuffer` inicialmente desligado quando `Static: OFF`, flags `--gpu-rasterization-msaa-sample-count=0 --disable-canvas-aa --disable-2d-canvas-clip-aa` (`disable_gpu_msaa`) + hook WebGL sem MSAA, zero IPC/heap da extensão com painel fechado e `SavedPerfProfile` salvando/restaurando Global + overrides individuais de todas as contas. |
| `1c08901` | **Dashboard Trackeável no Painel Acoplado (`v2.1.2`):** preços NPC (`967` itens em `catalog_fallback.js` / `bi_catalog`), barra de status da conta (Área, Ouro Bolsa/Banco, MF/Vel/Nv/PM, Broca/Kills), seletor de **Área** e **Item Rastreado** explícito no card KPI, **Resumo por Andar/Onda completo** (mín–máx, média XP/kills, chips com todos os drops da onda) e tabela **Taxa de Farm & Drops** filtrável por busca e `📌 Só Fixados` com projeções `1h` / `8h` + `Enc./h` + estimativa `Ouro/h`. |
| Atual (`v2.1.3`) | **Barra Fixa de DPS em Tempo Real (`1s / 5s / 15s / 30s / 60s`):** interceptação passiva do `EventSource('/api/eventos')` na extensão (`golpe`, `golpeDragao`, `vgGolpe`, `detonou`, `golem`, `cata`) com lote `250ms` e zero IPC com painel fechado, encaminhado em O(1) por `main.rs` e exibido em barra fixa no topo da seção Métricas (`#bi-dps-bar`) junto com `Pico 1s`, `Maior Hit` e `% Crítico`. |

---

## 3. Mapa Completo de Arquivos

### Raiz e Configuração de Build
| Arquivo | Função |
|---|---|
| `Cargo.toml` | Dependências (`webview2-com 0.39`, `windows 0.62`, `windows-core 0.62`, `serde`, `serde_json`, `chrono`, `uuid`) e perfil `[profile.release]` (`lto = "thin"`, `opt-level = 3`, `strip = true`). |
| `.cargo/config.toml` | Configura o target `x86_64-pc-windows-gnullvm` com linker `rust-lld` (`link-self-contained=yes`), evitando necessidade de Visual Studio Build Tools. |
| `build.rs` | Copia/localiza `WebView2Loader.dll` para o diretório de build/target e embute metadados/manifesto Win32 de DPI e recursos. |
| `README.md` | Visão geral curta, atalhos e instruções de compilação/execução. |
| `PROJECT_CONTEXT.md` | Este documento de contexto e arquitetura completa. |

### Código Rust (`src/`)
| Arquivo | Responsabilidade e Principais Símbolos |
|---|---|
| `src/config.rs` | Persistência em `%LOCALAPPDATA%\IdleNav\config.json`, validações, helpers e enums de configuração: `PerformanceProfile`, `RenderQuality`, `StaticFrameScope`, `EngineConfig`, `LayoutMode`, `AccountConfig`, `ExtensionConfig`, `AppConfig`, `parse_extension_manifest`, `sanitize_profile_name`, `normalize_url`, `step_fps`, `step_zoom`, `cycle_static_frame_secs`. |
| `src/state.rs` | Estado em runtime desacoplado da persistência: `AccountStatus`, `TelemetrySample`, `LoadedExtensionInfo`, `AccountRuntime`, `GlobalTelemetry`, `InspectorTab` (`Account`, `Performance`, `Extensions`) e todas as ações da UI em `UiAction`. |
| `src/main.rs` | Ponto de entrada Win32 (`wWinMain`/loop de mensagens), `SingleInstanceGuard`, `JobGuard`, resolução de desempenho efetivo por conta (linhas ~345–453), coordenação de foco (`WM_ACTIVATE`), timers de telemetria (`1s`), auto-trim, GC periódico, despacho de `UiAction`, menus de contexto e log em `idlenav.log`. |
| `src/webview.rs` | Gerenciamento do `ICoreWebView2Environment` único, criação/reciclagem de controllers por `ProfileName`, injeção de `keep_alive.js`, execução dinâmica de setters JS (`__idlenavSetTargetFps`, `__idlenavSetRenderQuality`, `__idlenavSetStaticInterval`, `__idlenavSetMuted`), mute via `ICoreWebView2_8::IsMuted`, carregamento de extensões (`AddBrowserExtension`), popups/janelas separadas (`Detached`) e DevTools Protocol (`HeapProfiler.collectGarbage`). |
| `src/keep_alive.js` | Script injetado via `AddScriptToExecuteOnDocumentCreated` em todo documento antes dos scripts da página. Spoofa visibilidade/foco, intercepta `requestAnimationFrame`/`cancelAnimationFrame` para pacing de FPS + watchdog, intercepta `HTMLCanvasElement.prototype.getContext` para escala de qualidade 3D (`devicePixelRatio` + `imageRendering`) e freeze de draw calls no modo Static Frame, e intercepta `AudioContext` para suspender áudio quando mutado. |
| `src/monitor.rs` | `ProcessMonitor`: snapshot de processos filhos WebView2, mapeamento `FrameId` → Renderer PID → `AccountRuntime`, cálculo de RAM (Working Set / Private MB), % de CPU (`compute_cpu_percent`), telemetria agregada em `GlobalTelemetry` e `trim_working_sets` via `K32EmptyWorkingSet`. |
| `src/tray.rs` | `TrayManager`, `TrayCommand`, criação de ícone (`create_app_icon`) e minimização/restauração da bandeja sem `SW_MINIMIZE`/`SW_HIDE`. |
| `src/ui/layout.rs` | Cálculo geométrico puro de layout (`compute_layout`, `AppLayout`, `TileLayout`, `Rect`) com constantes `SIDEBAR_WIDTH = 228`, `INSPECTOR_WIDTH = 340`, `TOP_BAR_HEIGHT = 38`, `STATUS_BAR_HEIGHT = 26`, `TILE_HEADER_HEIGHT = 28`, `TILE_GAP = 4`, suportando `Grid`, `Focus`, `Columns` e divisão `50/50` ou `100%` da coluna direita entre `inspector_rect` e `game_panel_rect`. |
| `src/ui/mod.rs` | `UiRenderer` e `HitZone`: toda a renderização Direct2D + DirectWrite da barra superior (incluindo botão `BlockIdle`), sidebar esquerda, cabeçalhos dos tiles, inspetor direito (abas `Conta`, `Desempenho`, `Extensões`) e barra de status. |
| `src/ui/dialogs.rs` | Diálogos Win32 nativos para criar/editar conta (`show_account_dialog`), selecionar pasta de extensão (`pick_extension_folder`) e caixas de erro (`show_error_box`). |
| `src/blockidle_panel.html` | HTML/CSS/JS dedicado do painel acoplado **BlockIdle (Métricas & Craft)** servido via `https://idlenav.local/panel.html` com `/catalog_fallback.js`, persistência em `localStorage` e escuta de mensagens `select_account` / `estado` / `catalog` enviadas pelo IdleNav. |

### Extensão BlockIdle (`extensions/blockidle-estado-extensao/`)
| Arquivo | Função |
|---|---|
| `v2/manifest.json` | Manifesto MV3 (`v2.1.3`), `matches: ["https://blockidle.io/*"]`, `run_at: "document_start"`, `world: "MAIN"`, carregando `["catalog_fallback.js", "content.js"]`. |
| `v2/catalog_fallback.js` | Snapshot pré-gerado (~261 KB) com **971 receitas**, **1.705 nomes** e **967 preços NPC** em `window.__biExtStaticCatalog` para inicialização em `0ms` compatível com CSP. |
| `v2/content.js` | Script principal (~78 KB): interceptação passiva de `window.fetch` em `/api/estado`. Dentro do IdleNav (`isIdleNavHost`), envia `bi_estado` e `bi_catalog` apenas quando `__idlenavPanelOpen === true` (zero IPC e sem hidratar catálogo no heap do jogo quando painel fechado); fora do IdleNav (Chrome/Edge standalone), mantém o painel retrátil + Mini-HUD. |
| `v2/README.md` | Documentação específica da extensão `v2.0.1`. |
| `old/v1/*` | Cópia intacta da versão 1 original (botão flutuante simples de copiar estado). **Não remover.** |

---

## 4. Arquitetura Detalhada do IdleNav (Rust + WebView2)

### 4.1 Ciclo de Vida, Single Instance e Processos
- **Single Instance (`Local\IdleNav_SingleInstance_Mutex`):** ao iniciar, se outro IdleNav já estiver aberto, envia `WM_APP_ACTIVATE_EXISTING` à janela `IdleNavMainWindow` existente e encerra imediatamente para evitar conflitos no diretório único `webview_data\`.
- **Job Object (`JOB_OBJECT_LIMIT_KILL_ON_JOB_CLOSE`):** associa o processo principal e todos os subprocessos do WebView2 ao mesmo Job Object do Windows; fecha automaticamente todo processo filho caso o IdleNav seja encerrado e melhora o agrupamento visual no Gerenciador de Tarefas.
- **Ambiente WebView2 Único:** existe apenas **1** `ICoreWebView2Environment` apontando para `%LOCALAPPDATA%\IdleNav\webview_data\`. Cada conta cria seu controller com `SetProfileName` isolando cookies, storage e sessão sem duplicar processos de browser/GPU.

### 4.2 Estratégia "Sempre Ativo 100% do Tempo" (4 Camadas)
1. **Flags Chromium/Edge em `EngineConfig::build_browser_args()`:**
   - `--disable-background-timer-throttling`
   - `--disable-renderer-backgrounding`
   - `--disable-backgrounding-occluded-windows`
   - `--disable-features=CalculateNativeWinOcclusion,BackForwardCache,Translate,MediaRouter` (+ `,msWebOOUI,msPdfOOUI,msSmartScreenProtection` quando `disable_edge_ooui_features = true`)
   - `--autoplay-policy=no-user-gesture-required`
   - Opcionais de memória/áudio/MSAA: `--disk-cache-size=33554432 --media-cache-size=16777216 --gpu-program-cache-size-kb=16384` (`low_gpu_cache`), `--js-flags="--optimize-for-size"` (`optimize_v8_memory`), `--mute-audio` (`disable_engine_audio`), `--gpu-rasterization-msaa-sample-count=0 --disable-canvas-aa --disable-2d-canvas-clip-aa` (`disable_gpu_msaa`).
2. **Proibido `SetIsVisible(false)` em contas ligadas:** no layout `Focus`, abas em segundo plano são empilhadas via Z-order (`HWND_BOTTOM` atrás da conta em foco), mantendo bounds válidos para o Chromium continuar rodando loops do jogo.
3. **Minimização para Tray sem suspender DWM:** a janela principal é movida para fora da tela mantendo `WS_VISIBLE` ativo (sem `SW_MINIMIZE` / `SW_HIDE`).
4. **Keep-alive em JS (`src/keep_alive.js`):** define `document.hidden = false`, `visibilityState = "visible"`, `hasFocus() = true`, bloqueia eventos `visibilitychange`, `pagehide`, `freeze` e `blur` no nível de `window`/`document`, mantém pacing de `requestAnimationFrame` alinhado ao `nativeRAF` (`BeginMainFrame`, sem leak no `gpu-process`, com watchdog `setInterval` só na bandeja) e intercepta `window.__renderizador` (Three.js) para respeitar `144p..1080p` mesmo com `GRAF_LEVE`.

### 4.3 Perfis de Desempenho e Regras de Precedência
Valores configurados em `AppConfig::apply_profile()` (`src/config.rs`):

| Perfil | `eco_mode` | FPS Ativo / Fundo / Tray | Qualidade 3D | Static Frame | `static_sleep_hud` | Mute Global | `auto_trim_ram` |
|---|---|---|---|---|---|---|---|
| `UltraEco` | `true` | `5 / 1 / 1` | `144p` | `5s` (`BackgroundOnly`) | `true` (1 FPS) | `true` | `true` |
| `IdleFarm` *(padrão)* | `true` | `10 / 2 / 1` | `360p` | `5s` (`BackgroundOnly`) | `true` (1 FPS) | `true` | `false` |
| `Balanced` | `true` | `20 / 5 / 2` | `480p` | `OFF (0s)` | `false` | `false` | `false` |
| `Fluid` | `false` | `60 / 15 / 3` | `Native` | `OFF (0s)` | `false` | `false` | `false` |
| `Custom` | manual | manual | manual | manual | manual | manual | manual |

**Regras exatas de precedência por conta (`src/main.rs`):**
- **Global `[G]` vs Individual `[Ind]` + `★ Meu Perfil`:** uma conta só aplica seus campos `custom_*` (`Option<...>`) se **`custom_perf_enabled == true`**. O botão **Salvar Atual** em `Desempenho` grava o conjunto completo (todos os campos globais + `engine` + flags `[G]/[Ind]` e overrides individuais de cada conta) em `saved_profile`, podendo ser restaurado com **★ Meu Perfil**.
- **Click-to-Focus + Retorno Automático:** `is_live_focused` é verdadeiro apenas quando `app_window_active && !in_tray && (focused_webview_id == id || is_detached)`. Ao clicar fora da WebView ou minimizar/desativar a janela (`WM_ACTIVATE(WA_INACTIVE)`), o app recoloca automaticamente a conta no ritmo econômico de fundo/Static Frame.
- **Qualidade 3D (`RenderQuality`):** `Native` (0) ou altura fixa (`144..1080`). `keep_alive.js` ajusta `window.devicePixelRatio = clamp(height / innerHeight, 0.15, nativeDpr)` e dispara `resize` para o renderer Three.js/WebGL reduzir o framebuffer; abaixo de `480p` aplica `imageRendering = "pixelated"`.
- **Static Frame WebGL:** quando `static_secs > 0`, `keep_alive.js` bloqueia `clear`, `drawArrays`, `drawElements`, `drawArraysInstanced`, `drawElementsInstanced` e `drawRangeElements` fora da janela de atualização (`staticIntervalMs`), liberando 1 frame imediato em `pointerdown`/`keydown` ou após `N` segundos. **`preserveDrawingBuffer: true`** só é ativado quando Static Frame é usado (`desired_static > 0`), economizando VRAM quando desligado. Se `static_sleep_hud == true` e a conta não tiver `custom_fps`, força `fps = 1` durante o congelamento.
- **Mute:** combina mute nativo no controller (`ICoreWebView2_8::IsMuted`) + suspensão de `AudioContext`/`webkitAudioContext` e elementos `<audio>`/`<video>` em `keep_alive.js`.

### 4.4 Telemetria, RAM Trim e Otimização
- **`ProcessMonitor` (`src/monitor.rs`):** usa `K32GetProcessMemoryInfo`, `GetProcessTimes`, `CreateToolhelp32Snapshot` e `FrameId` ao vivo para separar RAM/CPU por conta vs Shell/GPU/Shared.
- **`EmptyWorkingSet`:** botão manual no Inspetor (`Enxugar RAM`) e opção periódica (`auto_trim_ram_enabled`) chamam `K32EmptyWorkingSet` em todo o grupo de processos IdleNav + WebView2.
- **Otimização / GC:** **GC Leve** executa `HeapProfiler.collectGarbage` via DevTools Protocol sem recarregar a aba. **Otimizar (Recriar WebView)** reinicia o controller da aba; `auto_optimize_enabled` permanece **`false` por padrão** para nunca derrubar login/farm durante idle.

### 4.5 Atalhos e UI Nativa
- `Ctrl+N`: nova conta · `Ctrl+G`: alternar Grade/Foco · `Ctrl+B`: toggle Sidebar · `Ctrl+I`: toggle Inspetor · `Ctrl+M`: toggle Painel BlockIdle · `Alt+1..9`: focar conta 1..9 · `Ctrl+Q`: sair.
- Layouts: `Grid`, `Focus` e `Columns`. Coluna lateral direita (`340px`) exibe `Inspetor` (`Conta`, `Desempenho`, `Extensões`) e `BlockIdle` empilhados `50/50` quando ambos estão ativos, ou `100%` quando apenas um está visível.

---

## 5. Arquitetura Detalhada da Extensão BlockIdle (`v2.1.0`) & Painel Acoplado

### 5.1 Princípio Fundamental
- **100% Leitura Passiva:** apenas observa respostas de `window.fetch` cujo URL contenha `/api/estado` (sem polling extra, sem automatizar cliques ou ações no servidor).

### 5.2 Painel Lateral Nativo (`src/blockidle_panel.html`) + Modo Ponte
- **Acoplamento fora do jogo:** no IdleNav, a extensão (`isIdleNavHost`) não cria nenhum elemento DOM na viewport do jogo; ela envia `{ type: "bi_estado", raw }` e `{ type: "bi_catalog", ... }` via `window.chrome.webview.postMessage` para o host Rust (`WebViewManager`), que encaminha para o WebView2 dedicado do painel lateral (`https://idlenav.local/panel.html`, perfil `idlenav_panel` via `SetVirtualHostNameToFolderMapping`).
- **Acompanhamento de conta:** ao trocar a conta selecionada/focada no IdleNav (`select_account`), o painel muda instantaneamente para os dados e sessão daquela conta. Dentro do próprio painel, as seções **Métricas** e **Craft** dividem `50/50` (ou `100%` quando ocultadas pelos botões `📊 Métricas` / `⚒️ Craft`), e `»` fecha o painel via `bi_panel_close`.
- **Modo `AoVivo` vs `SobDem`:** em `SobDem` (`💤`), guarda o último estado sem re-renderizar até clicar em `↻ Atualizar*`.
- **Cópia JSON (`📋 JSON`):** clique normal filtra apenas `CAMPOS_UTEIS`; `Shift+Clique` copia o JSON bruto completo. Em navegadores comuns fora do IdleNav, a extensão continua renderizando o painel retrátil + Mini-HUD standalone.

### 5.3 Métricas em Tempo Real (`state.id`)
- Sessão persistida em `localStorage` por `estado.id` (`bi_v2_sessao_<id>`), com seletor `Sessão Atual` vs `Última Hora` (buffer circular de até 360 amostras a cada ~10s) e botão `↻ Resetar`.
- Calcula Ondas totais/h, tempo médio por onda, XP/h, Ouro/h (`ouro + banco.saldo + autoVendido.ouro`), progresso do foco atual, drops acumulados (excluindo `ouro` da tabela de itens para não poluir drops), estoque/colheita pendente da Fazenda e contagem de Minions.

### 5.4 Catálogo Completo (971 Receitas / 1.705 Nomes) & Solver Recursivo
1. **Carregamento Duplo CSP-Safe:**
   - A página `https://blockidle.io/play` possui CSP estrita (`script-src 'self' 'sha256-...'`) — **nunca** injetar `<script>` inline.
   - Em `world: "MAIN"`, `import('/js/...')` relativo falha porque resolve para `chrome-extension://<id>/js/...`.
   - Solução atual: `catalog_fallback.js` carrega as 971 receitas imediatamente em `0ms` via `manifest.json`; em seguida, `ensureCatalogLoaded()` sincroniza ao vivo usando `new URL('/js/catalogo.js', window.location.origin).href` (e `sistemas_sb.js`, `armaduras_sb.js`), sempre compatível com `script-src 'self'`.
2. **Fontes Cobertas por `buildCatalogFromModules` (12 blocos):**
   1. `ENCANTADOS` (87) · 2. `FORJA_ITENS` (26) · 3. `CRAFTS_SB` (184 distribuídos entre SkyBlock e categorias) · 4. `FONTES_ARMADURA` (`craft` + `forja` incluindo `sb_mithril_coat`, `sb_steel_chestplate`, `sb_divan_*`) · 5. `LAPIDAR` (18 gemas) · 6. `RECEITAS` (133 não duplicadas) · 7. `ARMADURAS` vanilla · 8. `FUNDICAO` (11 fornalha) · 9. `COMPACTA_VANILLA` · 10. `MINIONS` Tiers I–XI via `custoMinion` (286) · 11. `BOLSAS` (5) · 12. `SACOS` × `TAMANHOS_SACO` (40).
3. **Agregador de Estoque (`collectStock`) e Solver (`solveCraftTree` / `computeMaxCraftable`):**
   - Soma sob demanda pelos checkboxes: `Mochila` (`inventario`), `Baús` (`guardado["bau:*"]`), `Saco/Bolsas` (`guardado[saco|ender|aljava|bolsa*]`), `Fazenda` (`guardado["fazenda:*"]` + `fazenda.estoque.colheita`), `Minions` (`minions[].armazem|estoque|itens|drops`) e `ouro` (`ouro` + `banco.saldo`).
   - `solveCraftTree()` usa pool único de estoque consumido recursivamente até os itens-folha (com guarda anti-ciclo `visited` + `depth < 14`), exibindo em cada nível **Precisa**, **Tem pronto** e **Falta**, mais resumo total de itens base faltantes e ETA baseado na taxa da sessão.
   - `computeMaxCraftable()` usa busca binária (`1..1.000.000`) reutilizando `solveCraftTree()` para garantir consistência exata com estoque compartilhado em receitas multi-ramo.

---

## 6. Build, Testes, Deploy e Caminhos Locais

### Compilação e Testes do IdleNav (Rust)
```powershell
# Garantir toolchain + rust-lld no PATH caso não estejam globais
$env:PATH = "$env:USERPROFILE\.cargo\bin;$env:USERPROFILE\.rustup\toolchains\stable-x86_64-pc-windows-gnu\lib\rustlib\x86_64-pc-windows-gnu\bin;$env:PATH"

# 20 testes unitários (config, monitor, ui/layout)
cargo test

# Build release otimizado
cargo build --release
```
- **Binário gerado:** `target\x86_64-pc-windows-gnullvm\release\idlenav.exe` (+ `WebView2Loader.dll` na mesma pasta).
- **Empacotamento unificado (Setup EXE + ZIP portátil):** `powershell -ExecutionPolicy Bypass -File scripts/package_release.ps1`
- **Dados do usuário em runtime:** `%LOCALAPPDATA%\IdleNav\` (`config.json`, `webview_data\`, `idlenav.log`).

### Validação e Empacotamento Unificado da Extensão BlockIdle (`v2.1.3`)
- Pasta versionada no repo: `extensions\blockidle-estado-extensao\v2\`
- Em builds distribuídos (`dist\stage\` / Instalador / ZIP), o script `scripts/package_release.ps1` copia automaticamente `manifest.json`, `catalog_fallback.js`, `content.js` e `README.md` de `v2\` para `extensions\blockidle-estado-extensao\` ao lado de `idlenav.exe`, onde `AppConfig::discover_bundled_extensions()` detecta e registra a extensão automaticamente sem precisar configurar caminhos manuais (preservando `old\v1\` no repositório).
- Verificação de sintaxe com Node:
  ```powershell
  node --check extensions\blockidle-estado-extensao\v2\catalog_fallback.js
  node --check extensions\blockidle-estado-extensao\v2\content.js
  ```
- Script de verificação completo: validou todas as **971 receitas** contra snapshot real `/api/estado` com 0 falhas.

---

## 7. Regras Críticas e Armadilhas para Próximos Agentes

1. **NUNCA inicie `idlenav.exe` em background pelo terminal enquanto o app já estiver aberto no desktop do usuário** (e não mate o processo do usuário sem necessidade). A instância usa Mutex + `webview_data\` compartilhado.
2. **NUNCA use `SetIsVisible(false)`, `SW_MINIMIZE` ou `SW_HIDE`** em contas ligadas/ativas — isso congela o loop do navegador/jogo no Windows.
3. **Mantenha `auto_optimize_enabled = false` por padrão** ao criar novas contas para não recarregar sessões de farm automaticamente.
4. **Respeite a CSP de `blockidle.io` (`script-src 'self' 'sha256-...'`):** não injete `<script>` inline, `eval` ou URLs `blob:` na extensão.
5. **Reinício obrigatório após certas alterações:**
   - Alterar `EngineConfig` (flags Chromium) ou `manifest.json` da extensão (ex.: adicionar/remover arquivos em `js`) exige **fechar e reabrir o IdleNav** (WebView2 não recarrega `manifest.json` nem argumentos de linha de comando só com F5).
   - Alterar apenas `content.js` / `catalog_fallback.js` pode exigir reload da aba ou reinício do IdleNav conforme cache do WebView2.
6. **Extensão estritamente passiva:** nunca automatizar cliques, crafts ou envio de requisições de gameplay no BlockIdle.
7. **Sincronia da extensão empacotada:** após editar `extensions\blockidle-estado-extensao\v2\`, rodar `scripts/package_release.ps1` para regenerar o pacote unificado (`extensions\blockidle-estado-extensao\`) no Instalador/ZIP mantendo `old\v1\` intacta no repositório.
