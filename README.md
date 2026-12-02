<p align="center">
  <img src="./assets/idlenav_logo.png" alt="IdleNav Logo" width="128" height="128" />
</p>

# IdleNav

[![Release](https://img.shields.io/github/v/release/Trinity-MD/IdleNav?color=6d5efc&label=Release)](https://github.com/Trinity-MD/IdleNav/releases/latest)
[![License: MIT](https://img.shields.io/badge/License-MIT-green.svg)](./LICENSE)
[![Windows 10/11 x64](https://img.shields.io/badge/Windows-10%20%2F%2011%20x64-0078D6)](#download)
[![Android 8.0+](https://img.shields.io/badge/Android-8.0%2B%20(Kotlin%20%2B%20GeckoView)-3DDC84)](#idlenav-android-mobile)
[![Built with Rust + WebView2](https://img.shields.io/badge/Rust-Win32%20%2B%20Direct2D%20%2B%20WebView2-orange)](#arquitetura)
[![Portfólio](https://img.shields.io/badge/Portf%C3%B3lio-Trinity%20M%C3%ADdias%20e%20Tecnologia-1f6feb)](https://www.trinityds.com.br/projetos)

Navegador multi-conta **nativo e ultraleve para Windows (Rust) e Android (Kotlin)**, projetado para rodar múltiplas contas e jogos browser/WebGL em paralelo com sessões isoladas, execução contínua em segundo plano, controle fino de FPS/GPU/RAM e **extensão companion BlockIdle (`v2.1.3`) unificada**.

---

## Download

Acesse a página oficial de [**GitHub Releases**](https://github.com/Trinity-MD/IdleNav/releases/latest) e escolha uma das opções prontas para usar (já incluem o executável + `WebView2Loader.dll` + extensão **BlockIdle v2.1.3** pré-configurada automaticamente):

| Pacote | Arquivo | Indicação |
|---|---|---|
| **Windows — Instalador (.exe)** *(Recomendado)* | [`IdleNav-Setup-v1.0.0.exe`](https://github.com/Trinity-MD/IdleNav/releases/download/v1.0.0/IdleNav-Setup-v1.0.0.exe) | Instala em um clique com atalhos no Menu Iniciar / Área de Trabalho e desinstalador integrado. |
| **Windows — Versão Portátil (.zip)** | [`IdleNav-Portable-v1.0.0.zip`](https://github.com/Trinity-MD/IdleNav/releases/download/v1.0.0/IdleNav-Portable-v1.0.0.zip) | Basta extrair em qualquer pasta e abrir o `idlenav.exe` (sem precisar instalar). |
| **Android — APK Direto (`arm64-v8a`)** | [`IdleNav-Android-v1.0.0-arm64.apk`](https://github.com/Trinity-MD/IdleNav/releases/download/v1.0.0/IdleNav-Android-v1.0.0-arm64.apk) | Para Android 8.0+ (99% dos celulares modernos). Baixe e instale direto enquanto a versão da Play Store aguarda revisão. |

> **Windows:** requer Windows 10/11 (x64) com **Microsoft Edge WebView2 Runtime** (já vem instalado por padrão no Windows 10/11). Contas e sessões ficam salvas em `%LOCALAPPDATA%\IdleNav\`.
> **Android:** antes de instalar pela Google Play Store no futuro, desinstale o APK direto do GitHub (a Play Store utiliza assinatura gerenciada pelo Play App Signing).

---

## Principais Recursos

### 1. Shell Nativo Ultraleve (~15–25 MB de RAM)
- Interface desenhada diretamente com **Win32 + Direct2D + DirectWrite** (sem Electron, sem Tauri e sem browser extra para a UI).
- **1 único `ICoreWebView2Environment`** com **`ProfileName` isolado por conta**: cookies, `localStorage`, `IndexedDB` e cache totalmente independentes sem multiplicar processos de GPU/rede.
- **Instância única com Mutex** + **Job Object** nativo no Windows para gerenciar e encerrar subprocessos com segurança.

### 2. Execução Contínua 100% Ativa (Sem Throttling)
Quatro camadas atuam em conjunto para que abas em segundo plano, empilhadas ou na Bandeja continuem farmando sem congelar:
1. Flags anti-throttling no Chromium (`--disable-background-timer-throttling`, `--disable-renderer-backgrounding`, `--disable-backgrounding-occluded-windows`, `CalculateNativeWinOcclusion` desabilitado).
2. **Nunca** usa `SetIsVisible(false)` em contas ligadas — alternância no modo **Foco** via Z-order mantendo bounds válidos.
3. Minimização para a **Bandeja do Sistema (System Tray)** mantendo `WS_VISIBLE` ativo sem suspender o DWM.
4. Keep-alive injetado em `document_start` (`src/keep_alive.js`) garantindo `document.hidden = false`, `visibilityState = 'visible'` e `hasFocus() = true`, com pacing de `requestAnimationFrame` sincronizado ao VSync (sem vazamento de GPU/RAM) e fallback automático na bandeja.

### 3. Perfis de Desempenho, Economia de GPU/RAM e `★ Meu Perfil`
- Perfis prontos no Inspetor (`Ultra Eco`, `Idle Farm`, `Equilibrado`, `Fluido 60 FPS`) + perfil personalizável **`★ Meu Perfil`** com botão **Salvar Atual** (salva tanto os ajustes globais quanto os overrides individuais de cada conta).
- **Controle ao vivo Global `[G]` ou Individual `[Ind]`** por conta:
  - **FPS independente** para janela focada, abas em fundo e bandeja (`1..60 FPS`).
  - **Qualidade 3D WebGL (`144p` .. `1080p` / `Nativo`)** com interceptação direta de `window.__renderizador` e `devicePixelRatio`.
  - **Static Frame WebGL** (congela draw calls com atualização periódica opcional ou ao interagir) e **`preserveDrawingBuffer` condicional** (desligado quando Static Frame está OFF para economizar VRAM).
  - **Sem MSAA GPU** (`--gpu-rasterization-msaa-sample-count=0 --disable-canvas-aa`), **WebGL Eco**, **V8 Compacto**, **Cache reduzido**, **Mute global/individual** e **Trim de RAM** (`K32EmptyWorkingSet`) / **GC Leve** (`HeapProfiler.collectGarbage`).
- **Layouts flexíveis:** `Grade`, `Foco` (click-to-focus com retorno automático ao modo econômico ao desfocar), `Colunas` e janelas **Destacadas (Popout)** compartilhando a mesma sessão.
- **Telemetria em tempo real** por conta e total do processo (RAM + % de CPU via Win32).

### 4. Extensão Companion BlockIdle Unificada (`v2.1.3`) + Painel Lateral Nativo
O IdleNav já detecta e carrega automaticamente a pasta `extensions/blockidle-estado-extensao/` ao lado do executável — **zero configuração manual**.

- **100% passiva / somente leitura:** apenas observa `/api/estado` e `EventSource('/api/eventos')` (não automatiza cliques nem ações no servidor).
- **Zero overlay em cima do jogo:** no IdleNav, a extensão envia os dados para o **painel lateral direito nativo** (`Ctrl + M` / botão `BlockIdle`), sem cobrir a tela do jogo; em navegadores comuns fora do IdleNav, continua funcionando com painel retrátil próprio.
- **Aba Métricas ao Vivo:**
  - **Barra fixa de DPS em tempo real** no topo (`1s`, `5s`, `15s`, `30s`, `60s`, `Pico 1s`, `Maior Hit` e `% Crítico`).
  - **Seletor explícito de Item Rastreado** + **Filtro por Área** + busca e fixação (`📌 Só Fixados`) na tabela de **Taxa de Farm & Drops** com projeções `1h`, `8h`, equivalentes encantados (`Enc./h`) e estimativa de **Ouro/h**.
  - **Resumo por Andar/Onda completo** (tempo mín–máx, média de XP/kills e lista de drops da onda).
  - Seletor `Sessão Atual` vs `Última Hora` + cópia rápida de JSON (`📋 JSON`, ou `Shift+Clique` para bruto).
- **Calculadora Recursiva de Craft (`971 receitas` / `1.705 itens`):**
  - Agregação de estoque em tempo real por origem (`Mochila`, `Baús`, `Saco/Bolsas`, `Fazenda`, `Minions`, `Ouro`).
  - Árvore completa até os itens-base, resumo de materiais faltantes, quantidade máxima craftável (`Máx`) e ETA baseado na taxa de farm da sessão.

---

## Atalhos de Teclado

| Atalho | Ação |
|---|---|
| `Ctrl + N` | Adicionar nova conta |
| `Ctrl + G` | Alternar layout entre **Grade** e **Foco** |
| `Ctrl + B` | Mostrar / ocultar barra lateral esquerda |
| `Ctrl + I` | Mostrar / ocultar inspetor direito |
| `Ctrl + M` | Mostrar / ocultar painel **BlockIdle (Métricas & Craft)** |
| `Alt + 1..9` | Focar rapidamente a conta `1..9` |
| `Ctrl + Q` | Sair do IdleNav |

---

## IdleNav Android (Mobile)

Versão mobile nativa em **Kotlin + Jetpack Compose + Mozilla GeckoView** (`android/`), preparada para Google Play Store (`br.com.trinityds.idlenav`):

- **Perfis Ilimitados & 100% Isolados:** cada perfil utiliza seu próprio `contextId` persistente.
- **Renderização Inteligente (máximo 1 ou 2 telas):** alterna entre **1T (Foco)** e **2T (Split)** enquanto contas ocultas em 2º plano têm a renderização WebGL pausada automaticamente.
- **Modo Idle Total (`0 FPS` vídeo):** corte completo de draw calls WebGL e cortina preta AMOLED com 1 toque (ou ao minimizar), mantendo JS/sessões ativas em segundo plano via *Foreground Service* com notificação persistente.
- **Proteção de Toque (estilo Gaming Hub):** botão flutuante arrastável que trava toques acidentais, evita bloqueio automático da tela e oferece controle de esmaecimento de **`1%` a `100%`**, com desbloqueio por barra deslizante.
- **Configurações, Qualidade 3D & Extensões:** escala WebGL (`Nativo` até `240p`), mudo global, tela Home com acessos rápidos e Gerenciador de Extensões integrado (com BlockIdle v2 opcional + importação de `.xpi` / `.zip`).

---

## Compilando do Código-Fonte

Pré-requisitos no Windows:
- **Microsoft Edge WebView2 Runtime** (nativo no Windows 10/11).
- **Rust** (`rustup`) com toolchain `stable-x86_64-pc-windows-gnu`, componente `llvm-tools` e target `x86_64-pc-windows-gnullvm` (configurado em `.cargo/config.toml` usando `rust-lld`, sem exigir Visual Studio Build Tools).
- *(Opcional para gerar o instalador `.exe`)* **Inno Setup 6** (`ISCC.exe`).

```powershell
# Garantir rust-lld no PATH da sessão (se necessário)
$env:PATH = "$env:USERPROFILE\.cargo\bin;$env:USERPROFILE\.rustup\toolchains\stable-x86_64-pc-windows-gnu\lib\rustlib\x86_64-pc-windows-gnu\bin;$env:PATH"

# Rodar testes unitários
cargo test

# Compilar binário release
cargo build --release

# Ou gerar o pacote completo unificado em dist\ (ZIP portátil + Instalador .exe + SHA256SUMS.txt)
powershell -ExecutionPolicy Bypass -File .\scripts\package_release.ps1
```

---

## Estrutura do Repositório

```text
IdleNav/
├── src/
│   ├── main.rs                # Loop Win32, gerenciamento de foco, timers e ações da UI
│   ├── config.rs              # Persistência, perfis de desempenho e autodetecção de extensões
│   ├── webview.rs             # Ambiente WebView2 único, perfis isolados, ponte IPC e extensões
│   ├── monitor.rs             # Telemetria de RAM/CPU por processo WebView2
│   ├── keep_alive.js          # Keep-alive WebGL/rAF, qualidade 3D, Static Frame e mute
│   ├── blockidle_panel.html   # Painel nativo acoplado BlockIdle (Métricas, DPS e Craft)
│   ├── state.rs               # Estado de runtime e ações da interface
│   ├── tray.rs                # Ícone e minimização ativa para a Bandeja
│   └── ui/                    # Renderização Direct2D + DirectWrite e diálogos Win32
├── extensions/
│   └── blockidle-estado-extensao/
│       ├── v2/                # Extensão BlockIdle v2.1.3 (empacotada PC + Android)
│       └── old/v1/            # Versão histórica v1 preservada
├── android/                   # Cliente Mobile (Kotlin + Jetpack Compose + GeckoView)
│   ├── app/src/main/
│   └── PLAYSTORE_RELEASE.md   # Guia de publicação e textos prontos da Play Console
├── assets/
│   ├── idlenav_logo.png       # Logo oficial (1024x1024)
│   └── playstore/             # Ícone 512x512 e Feature Graphic 1024x500
├── installer/
│   └── idlenav.iss            # Script do instalador Windows (Inno Setup 6)
├── scripts/
│   └── package_release.ps1    # Build + staging unificado + ZIP + Setup EXE + SHA-256
├── PRIVACY_POLICY.md          # Política de Privacidade oficial (PT-BR + EN)
├── PROJECT_CONTEXT.md         # Documentação técnica detalhada de arquitetura
├── Cargo.toml
└── LICENSE
```

---

## Desenvolvimento & Propriedade

Projeto open source desenvolvido e mantido por:

- **Empresa:** **Trinity Mídia Digital e Tecnologia LTDA - ME** *(Trinity Mídias e Tecnologia)*
- **CNPJ:** `62.720.421/0001-44`
- **Sede:** São Paulo — SP, Brasil *(ativa desde 15/09/2025)*
- **Portfólio & Projetos:** https://www.trinityds.com.br/projetos
- **Política de Privacidade:** [PRIVACY_POLICY.md](./PRIVACY_POLICY.md)
- **Contato:** `dev@trinityds.com.br` (técnico) · `contato@trinityds.com.br` (comercial)

---

## Licença

Distribuído sob a licença **MIT** — Copyright © 2026 **Trinity Mídia Digital e Tecnologia LTDA - ME**. Veja [LICENSE](./LICENSE) para mais detalhes.
