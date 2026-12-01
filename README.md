# IdleNav

Navegador multi-conta ultraleve para **Windows**, escrito em **Rust nativo** (Win32 + Direct2D + DirectWrite) com motor **Microsoft Edge WebView2**, inspirado no IdleDeck para rodar jogos browser idle/3D WebGL (como `blockidle.io`) em paralelo com sessões isoladas e execução contínua em segundo plano.

> **Documentação Técnica & Contexto Completo:** consulte [PROJECT_CONTEXT.md](./PROJECT_CONTEXT.md) para o histórico detalhado de evoluções, arquitetura dos perfis de desempenho/3D/Static Frame, mapa completo de arquivos e documentação da extensão **BlockIdle v2.0.1**.

---

## Arquitetura

- **Shell nativo (~15–25 MB de RAM):** UI desenhada diretamente com **Win32 + Direct2D + DirectWrite** (sem Electron, sem Tauri e sem WebView extra para a interface).
- **Motor Web compartilhado:** **1 único `ICoreWebView2Environment`** com **`ProfileName` isolado por conta** (`SetProfileName`), isolando cookies, `localStorage`, `IndexedDB` e cache sem multiplicar processos de browser/GPU/rede.
- **Sempre ativo 100% do tempo (4 camadas):**
  1. Flags anti-throttling no Chromium (`--disable-background-timer-throttling`, `--disable-renderer-backgrounding`, `--disable-backgrounding-occluded-windows`, `--disable-features=CalculateNativeWinOcclusion,BackForwardCache,Translate,MediaRouter`, `--js-flags="--optimize-for-size"`, `--autoplay-policy=no-user-gesture-required`).
  2. **Nunca** usa `SetIsVisible(false)` em contas ligadas; alternância no modo **Foco** via Z-order (`HWND_TOP` / `HWND_BOTTOM`) mantendo bounds válidos.
  3. Minimização para a **Bandeja (System Tray)** move a janela para fora da área visível mantendo `WS_VISIBLE` ativo (sem `SW_MINIMIZE` / `SW_HIDE`).
  4. Script injetado (`AddScriptToExecuteOnDocumentCreated` em `src/keep_alive.js`) forçando `document.hidden = false`, `visibilityState = 'visible'`, `hasFocus() = true`, bloqueando `visibilitychange`/`pagehide`/`freeze`/`blur` de janela e mantendo fallback de `requestAnimationFrame` quando o DWM pausa o VSync.
- **Otimização sob controle:**
  - **Otimizar (recriar processo da aba):** botão manual na barra do tile e no inspetor. O modo automático (`Sozinho`) vem **desligado por padrão** para não derrubar login/farm de jogos que voltam à tela inicial ao recarregar.
  - **GC Leve:** dispara `HeapProfiler.collectGarbage` via DevTools Protocol sem recarregar a página.
- **Extensões (unpacked):** habilitadas no ambiente via `AreBrowserExtensionsEnabled = true` e carregadas por perfil via `AddBrowserExtension`, com abertura de popup e página de opções em janelinha própria compartilhando o mesmo perfil da conta.
- **Telemetria real:** leitura por PID via Win32 (`K32GetProcessMemoryInfo` + `GetProcessTimes` + `CreateToolhelp32Snapshot` + `GetProcessExtendedInfos`) exibindo RAM/CPU por conta, GPU, App shell e total.

---

## Atalhos

- `Ctrl + N` — Adicionar nova conta
- `Ctrl + G` — Alternar entre **Grade** e **Foco**
- `Ctrl + B` — Mostrar/ocultar barra lateral esquerda
- `Ctrl + I` — Mostrar/ocultar inspetor direito
- `Alt + 1..9` — Focar conta 1..9
- `Ctrl + Q` — Sair do IdleNav

---

## Como compilar e executar

Pré-requisitos no Windows:
- **Microsoft Edge WebView2 Runtime** (já presente no Windows 10/11).
- **Rust** (`rustup`) com toolchain `stable-x86_64-pc-windows-gnu`, componente `llvm-tools` e target `x86_64-pc-windows-gnullvm` (já configurado em `.cargo/config.toml` usando `rust-lld`, sem exigir Visual Studio Build Tools).

```powershell
# Garantir rust-lld no PATH da sessão (se necessário)
$env:PATH = "$env:USERPROFILE\.cargo\bin;$env:USERPROFILE\.rustup\toolchains\stable-x86_64-pc-windows-gnu\lib\rustlib\x86_64-pc-windows-gnu\bin;$env:PATH"

# Rodar testes unitários
cargo test

# Compilar versão otimizada de release
cargo build --release

# Executar (mantendo WebView2Loader.dll na mesma pasta do .exe)
.\target\x86_64-pc-windows-gnullvm\release\idlenav.exe
```

Configurações, perfis e logs são armazenados em `%LOCALAPPDATA%\IdleNav\` (`config.json`, `webview_data\`, `idlenav.log`).
