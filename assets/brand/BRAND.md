# Mirax — identidade visual

## Conceito

**Mirax** = *mira* (crosshair, em português) + **X**. O símbolo é um **X formado por
quatro lâminas de mira**: cada braço do X é um "tick" de crosshair, fino na ponta
interna e largo na externa, todos apontando para o **ponto central** — o ponto de
mira. Um **anel de retícula** partido em quatro arcos (nas posições N/L/S/O) fecha o
alvo. Estilo **neon gamer**: gradiente ciano → violeta → magenta com brilho (glow)
sobre fundo azul-marinho quase preto.

O wordmark **MIRAX** usa letras geométricas desenhadas como *paths* (sem fonte),
cantos chanfrados e inclinação de 12° (itálico "esportivo"). O "X" final repete o
símbolo: quatro lâminas + ponto central branco.

## Paleta

| Nome            | Hex       | Uso                                         |
|-----------------|-----------|---------------------------------------------|
| Neon Ciano      | `#00F0FF` | Cor primária, início do gradiente            |
| Ciano Suave     | `#7DF9FF` | Início do gradiente do wordmark              |
| Violeta         | `#8A5CFF` | Meio do gradiente, halo do fundo             |
| Neon Magenta    | `#FF2BD6` | Cor secundária, fim do gradiente             |
| Núcleo          | `#F2FEFF` | Ponto central (o "ponto de mira")            |
| Noite (topo)    | `#121735` | Fundo — topo do gradiente                    |
| Noite (base)    | `#05060F` | Fundo — base do gradiente                    |

Gradiente do símbolo: diagonal, de cima/esquerda (ciano) para baixo/direita (magenta).

## Arquivos

| Arquivo | Descrição |
|---|---|
| `mirax-icon.svg` | Ícone do app (512×512), squircle escuro + símbolo completo com anel. Use para 48 px ou mais. |
| `mirax-icon-small.svg` | Variante simplificada (sem anel, braços e ponto mais grossos) para 16–32 px. |
| `mirax-icon-symbolic.svg` | Glifo monocromático (64×64, `currentColor`, padrão branco), sem filtros — bandeja/área de status. |
| `mirax-logo.svg` | Lockup horizontal símbolo + "MIRAX", fundo transparente (1200×360). |
| `mirax-logo-dark-bg.svg` | Mesmo lockup sobre fundo escuro com grade sutil (1280×400) — banner do README. |
| `png/mirax-icon-{16,24,32}.png` | Exportados da variante *small*. |
| `png/mirax-icon-{48,64,128,256,512}.png` | Exportados do ícone completo. |
| `png/mirax-icon-symbolic-{16,32,64}.png` | Glifo simbólico em branco. |
| `png/mirax-banner-1280.png` | Banner (logo sobre fundo escuro), 1280×400. |
| `png/mirax-logo-1200.png` | Logo transparente, 1200×360. |

Onde cada arquivo é usado no projeto:

| Uso | Arquivo(s) |
|---|---|
| Ícone do app instalado (`hicolor/scalable/apps/mirax.svg`) | `mirax-icon.svg` |
| Ícones rasterizados (`hicolor/{16..256}/apps/mirax.png`) | `png/mirax-icon-{16,24,32,48,64,128,256}.png` |
| Fallback da bandeja (`hicolor/symbolic/apps/mirax-symbolic.svg`) | `mirax-icon-symbolic.svg` |
| Ícone da janela do editor (embutido) | `png/mirax-icon-256.png` |
| Marca na barra superior do editor (embutida) | `png/mirax-icon-64.png` |
| Banner do README | `png/mirax-banner-1280.png` |
| Fundo "Cena" da prévia do editor (embutido) | `../scene/cena.jpg` |

### Fundo "Cena"

`assets/scene/cena.jpg` (1672×941, JPEG qualidade 88) é uma **imagem original
gerada por IA para o projeto**, a pedido do autor — um cenário genérico de
jogo de tiro tático, sem capturas nem arte de jogos existentes. Para trocá-la,
substitua o arquivo (mesmo nome; JPG, ou PNG mudando a constante
`SCENE_IMAGE` em `crates/mirax-editor/src/gui/preview.rs`): ela é exibida
cobrindo a prévia, recortada no centro.

PNGs gerados com `resvg` (ex.: `resvg -w 256 -h 256 mirax-icon.svg mirax-icon-256.png`).

## Uso — faça

- Use o ícone completo a partir de 48 px; abaixo disso use `mirax-icon-small.svg`.
- Na bandeja do sistema use `mirax-icon-symbolic.svg` (recolorível via `currentColor`).
- Prefira fundos escuros para o logo; o neon depende do contraste.
- Mantenha uma margem livre ao redor do logo de pelo menos metade da altura do símbolo.
- Mantenha o ponto central sempre claro (`#F2FEFF`) — ele é o "alvo" da marca.

## Uso — não faça

- Não redesenhe o wordmark com uma fonte qualquer; use os SVGs (letras em *path*).
- Não troque a ordem do gradiente (ciano sempre em cima/esquerda, magenta embaixo/direita).
- Não aplique o logo neon sobre fundos claros e saturados (o glow some); use o simbólico em cor sólida.
- Não distorça, rotacione, nem remova a inclinação do wordmark.
- Não adicione contornos, sombras projetadas ou efeitos 3D extras.
- Não use o ícone completo (com anel) em 16–32 px: vira ruído.
