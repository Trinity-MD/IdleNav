# BlockIdle - Métricas & Craft (v2.0.1)

Extensão de leitura passiva (`/api/estado`) para BlockIdle, mantendo a `v1` preservada em `../old/v1/`.

## Recursos
- **Painel lateral retrátil (estilo Inspetor IdleNav):** exibe **Métricas** e **Craft** divididos verticalmente (`50/50`) ou em tela cheia quando um dos dois é ocultado.
- **Métricas de sessão por conta (`estado.id`):** ondas concluídas, tempo médio/ritmo/h, XP/h, Ouro/h, resumo por onda, drops acumulados e Fazenda/Minions separados, com filtro `Sessão Atual` / `Última Hora` e `Resetar`.
- **Árvore Recursiva de Craft (catálogo completo com 970+ receitas):**
  - Carregamento duplo compatível com a CSP do jogo: inicia instantaneamente com `catalog_fallback.js` (embutido no manifesto) e sincroniza ao vivo via URL absoluta da origem (`https://blockidle.io/js/...`) quando disponível.
  - Inclui `CRAFTS_SB`, `ENCANTADOS`, `FORJA_ITENS`, `FONTES_ARMADURA` (craft e forja), `ARMADURAS` vanilla, `RECEITAS`, `LAPIDAR`, `FUNDICAO`, `COMPACTA_VANILLA`, `MINIONS` (Tiers I–XI), `BOLSAS` e `SACOS`.
  - Calcula quantos você pode craftar agora e detalha em cada nível o que **tem pronto** vs **falta** até o item base (somando Mochila, Baús, Saco/Bolsas, Fazenda, Minions e Ouro de Carteira + Banco).
- **Mini-HUD flutuante arrastável** e modo **Sob Demanda** (`💤 SobDem` / `⚡ AoVivo`) + botão `📋 JSON` (clique = útil, `Shift+Clique` = completo).
