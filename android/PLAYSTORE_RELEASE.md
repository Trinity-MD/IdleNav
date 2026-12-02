# Guia de Publicação na Google Play Store (Teste Aberto) — IdleNav

Este guia reúne tudo o que você precisa para assinar com o **seu chaveiro mestre existente** (`Projects_Publishment.jks`), guardar no KeePass e publicar o `.aab` na faixa de **Teste Aberto (Open Testing)** do Google Play Console.

---

## 1. Arquivos prontos para upload na Google Play Console

- **App Bundle assinado (`.aab`):** `D:\Build Apps\IdleNavAndroid\app\outputs\bundle\release\app-release.aab` *(Application ID: `br.com.trinityds.idlenav` • `versionName: 1.0.0` • alias `idlenav_key`)*
- **Ícone do app (`512x512` PNG):** `assets/playstore/icon_512x512.png`
- **Feature Graphic (`1024x500` PNG):** `assets/playstore/feature_graphic_1024x500.png`
- **Política de Privacidade:** `https://www.trinityds.com.br/projetos/idlenav/privacidade` *(ou fallback `https://github.com/Trinity-MD/IdleNav/blob/main/PRIVACY_POLICY.md`)*

---

## 2. Textos Prontos para Copiar e Colar na Ficha da Loja (PT-BR)

> **Nota de conformidade:** os textos abaixo seguem as diretrizes do Google Play para navegadores e ferramentas de economia de energia/WebGL.

### Nome do app (máx. 30 caracteres)
```text
IdleNav: Multi-Account Browser
```
*(exatamente 30 caracteres)*

### Descrição curta (máx. 80 caracteres)
```text
Navegador multi-conta leve com Idle Total, tela esmaecida e proteção de toque.
```
*(78 caracteres)*

### Descrição completa (máx. 4000 caracteres)
```text
O IdleNav é um navegador multi-conta projetado para jogos web, aplicações WebGL e sessões paralelas no Android com foco em economia de bateria, proteção de tela e isolamento completo entre perfis.

RECURSOS PRINCIPAIS

• Perfis Ilimitados e 100% Isolados
Crie quantos perfis quiser (Perfil 1, Perfil 2, etc.) com cookies, armazenamento local e cache totalmente separados para manter múltiplas contas autenticadas sem conflitos.

• Renderização Inteligente (1 ou 2 Telas no Máximo)
Mantenha múltiplas abas autenticadas enquanto exibe apenas 1 janela (modo Foco) ou até 2 janelas simultâneas (modo Split). Abas que vão para segundo plano têm o vídeo pausado automaticamente para evitar aquecimento e consumo excessivo de GPU.

• Modo Idle Total (0 FPS de Vídeo)
Acione o modo Idle Total com um toque (ou automaticamente ao minimizar) para interromper a renderização gráfica WebGL e aplicar tela preta AMOLED de economia, mantendo o funcionamento lógico da página ativa via serviço em primeiro plano.

• Proteção de Toque com Controle de Esmaecimento (1% a 100%)
Ative o botão flutuante para travar toques acidentais, evitar o apagamento indesejado durante sessões longas e ajustar o escurecimento da tela de 1% até 100%, com desbloqueio prático por barra deslizante.

• Escala 3D / WebGL e Otimizações
Ajuste a resolução interna de jogos 3D (Nativo, 720p, 480p, 360p ou 240p), silencie o áudio das abas quando precisar e controle livremente suas preferências de bateria nas configurações do Android.

• Gerenciador de Extensões Integrado
Ative, desative ou importe extensões compatíveis (.xpi / .zip) diretamente pelo aplicativo.

PRIVACIDADE E SEGURANÇA
O IdleNav opera 100% localmente no seu dispositivo. Não coletamos, vendemos nem transmitimos histórico de navegação, credenciais ou dados pessoais para servidores externos.

Desenvolvido por Trinity Mídia Digital e Tecnologia LTDA - ME (CNPJ 62.720.421/0001-44).
```

### Notas da versão (Teste Aberto — `1.0.0`)
```text
Versão inicial de Teste Aberto do IdleNav para Android:
- Múltiplos perfis isolados por sessão (contextId independente)
- Visualização em 1 ou 2 telas simultâneas com corte automático de vídeo das abas ocultas
- Modo Idle Total (0 FPS GPU) e execução contínua com notificação persistente
- Proteção de Toque com controle de esmaecimento (1%–100%) e trava deslizante
- Escala de renderização 3D (Nativo até 240p), mudo global e Gerenciador de Extensões
```

---

## 3. Segurança dos Dados (Data Safety), Classificação e Permissões

- **Data Safety (Segurança dos dados):**
  - Coleta ou compartilha dados do usuário? **Não** (dados de sessão/cookies ficam armazenados apenas localmente no aparelho).
  - Criptografia em trânsito: **Sim** (`usesCleartextTraffic="false"`, conexões HTTPS).
- **Classificação Indicativa / Público-Alvo:** App utilitário/navegador (`Livre / 13+` conforme questionário padrão de navegadores web na Play Console; marque que **não** é um app voltado especificamente para crianças).
- **Anúncios:** Não contém anúncios.
- **Declaração de `FOREGROUND_SERVICE_SPECIAL_USE` (Conteúdo do app → Permissões):**
  > O IdleNav é um navegador multi-conta projetado para manter aplicações web e jogos em execução contínua em segundo plano enquanto a renderização de vídeo é pausada para economia de bateria e proteção da tela. O serviço em primeiro plano (`specialUse`) mantém os scripts e conexões iniciados pelo usuário ativos com notificação persistente visível contendo botão de encerramento imediato.
  *(Anexe um vídeo curto de ~15s gravado no celular abrindo uma conta no navegador e mostrando a notificação persistente na barra do Android.)*
- **Bateria em segundo plano:** o app **não** solicita a permissão restrita `REQUEST_IGNORE_BATTERY_OPTIMIZATIONS`. Ao tocar no ícone de bateria em Configurações, o app apenas abre a tela oficial de Configurações do aplicativo no Android para que o usuário decida livremente se deseja ativar ou desativar o modo sem restrições.

---

## 4. Referência para futuras atualizações (v1.0.1+)

1. Incrementar `versionCode` e `versionName` em `android/app/build.gradle.kts`.
2. Usar `android/keystore.properties` (fora do Git, apontando para `Projects_Publishment.jks` e `keyAlias=idlenav_key`).
3. Compilar com:
```powershell
$env:ANDROID_HOME = "D:\Android\SDK"
$env:JAVA_HOME = "C:\Program Files\Android\Android Studio\jbr"
cd D:\DEV\Pessoais\IdleNav\android
.\gradlew.bat bundleRelease --no-daemon
```
