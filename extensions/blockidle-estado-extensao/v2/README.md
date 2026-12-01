# BlockIdle - Métricas & Craft (v2.0.0)

Extensão de leitura passiva (`/api/estado`) para BlockIdle, mantendo a `v1` preservada em `../old/v1/`.

## Recursos
- **Painel lateral retrátil (estilo Inspetor IdleNav):** exibe **Métricas** e **Craft** divididos verticalmente (`50/50`) ou em tela cheia quando um dos dois é ocultado.
- **Métricas de sessão por conta (`estado.id`):** ondas concluídas, tempo médio/ritmo/h, XP/h, Ouro/h, resumo por onda, drops acumulados e Fazenda/Minions separados, com filtro `Sessão Atual` / `Última Hora` e `Resetar`.
- **Árvore Recursiva de Craft (catálogo completo ao vivo do jogo):** lê automaticamente `CRAFTS_SB`, `ENCANTADOS`, `FORJA_ITENS`, `FONTES_ARMADURA`, `RECEITAS`, `LAPIDAR`, `FUNDICAO` e `COMPACTA_VANILLA`, calcula quantos você pode craftar agora e detalha em cada nível o que **tem pronto** vs **falta** até o item base (somando Mochila, Baús, Saco/Bolsas, Fazenda e Minions).
- **Mini-HUD flutuante arrastável** e modo **Sob Demanda** (`💤 SobDem` / `⚡ AoVivo`) + botão `📋 JSON` (clique = útil, `Shift+Clique` = completo).
