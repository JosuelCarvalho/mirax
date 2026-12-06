# Retícula

<p align="center">
  <img src="assets/reticula.svg" width="96" alt="Ícone da Retícula">
</p>

**Retícula** é uma mira (crosshair) em overlay para Linux/Wayland. Ela desenha
uma retícula configurável no centro da tela, acima de qualquer janela — inclusive
jogos em tela cheia — sem tocar no processo do jogo.

O projeto tem dois programas:

- **`reticula`** — editor gráfico (egui) + linha de comando para controlar o overlay;
- **`reticula-overlay`** — o overlay em si: uma superfície Wayland transparente,
  que ignora cliques, centralizada na camada `overlay` do compositor.

Os dois conversam apenas por um arquivo: `~/.config/reticula/state.json`.

## Funcionalidades

- **11 estilos**: cruz clássica, T, X, ponto, círculo, chevron (^), triângulo,
  quadrado, losango, colchetes e imagem PNG personalizada.
- Ajuste fino de **espessura, comprimento, espaçamento (gap), raio, tamanho do ponto**.
- **Ponto central** opcional, **contorno** (outline) com cor e espessura próprias.
- **Cor** livre e **opacidade**.
- **Rotação**, **escala** e **deslocamento** (offset X/Y) em relação ao centro.
- Ligar/desligar cada **braço** da cruz individualmente.
- **Suavização** (antialias) opcional; sem ela as linhas ficam nítidas no pixel.
- **Presets** embutidos + presets do usuário.
- **Códigos de partilha** (`RET1-…`) para trocar miras com amigos.
- Mostrar/ocultar por **atalho de teclado** (`reticula toggle`).
- **Iniciar com a sessão** (autostart XDG).
- Overlay **click-through**: o mouse atravessa a mira.
- **Ícone na bandeja** (área de status do COSMIC): feche o editor e a mira
  continua; pelo ícone dá para mostrar/esconder, trocar de preset, reabrir o
  editor ou sair.

## Capturas de tela

> _Em breve._
>
> `docs/screenshots/editor.png` — editor
> `docs/screenshots/overlay.png` — overlay em jogo

## Requisitos

- **Rust** (stable, 1.80+). Instale com o rustup:

  ```sh
  curl --proto '=https' --tlsv1.2 -sSf https://sh.rustup.rs | sh
  ```

  Depois abra um novo terminal (ou rode `source "$HOME/.cargo/env"`).

- **Um compositor Wayland com suporte a `wlr-layer-shell`**, por exemplo:
  - **COSMIC** (Pop!\_OS 24.04+/26.04) — alvo principal;
  - **KDE Plasma** (KWin);
  - **Sway**;
  - **Hyprland**;
  - outros baseados em wlroots (river, labwc, Wayfire…).

> **GNOME não é suportado.** O Mutter (compositor do GNOME) não implementa o
> protocolo `wlr-layer-shell`, então o overlay não consegue se posicionar acima
> das outras janelas. O editor abre normalmente, mas a mira não aparece.

- Um compilador C/linker (Debian/Ubuntu/Pop!\_OS: `sudo apt install build-essential`).
  Não são necessários pacotes `-dev` de Wayland: o overlay usa a implementação
  Wayland em Rust puro do `smithay-client-toolkit`, e o editor (eframe/winit)
  carrega `libwayland-client` e `libxkbcommon` em tempo de execução (dlopen),
  bibliotecas que já vêm em qualquer desktop Wayland.

## Compilação

```sh
cargo build --release
```

Os binários ficam em `target/release/reticula` e `target/release/reticula-overlay`.

## Instalação

```sh
./scripts/install.sh
```

O script compila em modo release e instala, apenas para o seu usuário:

| O quê                | Para onde                                                     |
|----------------------|---------------------------------------------------------------|
| `reticula`           | `~/.local/bin/reticula`                                       |
| `reticula-overlay`   | `~/.local/bin/reticula-overlay`                               |
| Ícone                | `~/.local/share/icons/hicolor/scalable/apps/reticula.svg`     |
| Atalho do menu       | `~/.local/share/applications/reticula.desktop`                |

Se `~/.local/bin` não estiver no seu `PATH`, o script avisa.

Para remover: `./scripts/uninstall.sh` (pergunta antes de apagar suas configurações).

## Uso

1. Abra **Retícula** pelo menu de aplicativos (ou rode `reticula` no terminal).
   O editor inicia o overlay automaticamente, se ele ainda não estiver rodando.
2. Escolha um estilo ou preset e ajuste os parâmetros — a mira na tela muda ao vivo.
3. A mira aparece no centro da tela; use o deslocamento (offset) para ajustes finos.
4. Qualquer alteração no editor é gravada em `state.json` e o overlay a aplica
   em até ~150 ms. O editor pode ser fechado; o overlay continua rodando.

### Ícone na bandeja

Enquanto o overlay roda, a Retícula aparece na área de status do painel — no
COSMIC, no canto superior direito, por padrão (o ícone é a própria mira atual,
esmaecida quando oculta).

- **Clique esquerdo**: abre o editor (se já estiver aberto, não abre outro).
- **Clique do meio**: mostra/esconde a mira.
- **Clique direito**: menu com **Esconder/Mostrar mira**, **Abrir editor**,
  **Presets** (aplica o preset mantendo a mira visível/oculta) e **Sair**
  (encerra o overlay).

Se o ambiente não tiver bandeja (StatusNotifierItem), o overlay funciona
normalmente, só sem o ícone.

### Linha de comando

| Comando                     | Descrição                                                   |
|-----------------------------|-------------------------------------------------------------|
| `reticula`                  | Abre o editor gráfico (e inicia o overlay, se necessário).  |
| `reticula toggle`           | Alterna entre mostrar e ocultar a mira.                     |
| `reticula show`             | Mostra a mira.                                              |
| `reticula hide`             | Oculta a mira (o overlay continua rodando).                 |
| `reticula start`            | Inicia o processo do overlay em segundo plano.              |
| `reticula stop`             | Encerra o overlay (de forma limpa; SIGTERM só se não sair em ~1 s). |
| `reticula code`             | Imprime o código de partilha (`RET1-…`) da mira atual.      |
| `reticula import <código>`  | Aplica a mira de um código de partilha.                     |
| `reticula -h`, `--help`     | Mostra a ajuda.                                             |
| `reticula -V`, `--version`  | Mostra a versão.                                            |

### Atalho de teclado no COSMIC

Para mostrar/ocultar a mira com uma tecla (útil durante o jogo):

1. Abra **Configurações → Teclado → Atalhos personalizados**.
2. Clique em **Adicionar atalho**.
3. Nome: `Retícula: mostrar/ocultar`.
4. Comando: `reticula toggle` (se `~/.local/bin` não estiver no `PATH` da sessão,
   use o caminho completo, ex.: `/home/SEU_USUARIO/.local/bin/reticula toggle`).
5. Defina a combinação de teclas (ex.: `Super+F9`).

Em outros ambientes (KDE, Sway, Hyprland) o processo é análogo: associe o
comando `reticula toggle` a uma tecla.

## Jogando com gamescope (ex.: CS2)

O overlay é uma superfície do **compositor** (camada `overlay`), desenhada acima
da janela do gamescope — ele não é injetado dentro do gamescope.

- Funciona com o jogo em janela ou em janela sem borda, desde que o compositor
  continue compondo a janela do gamescope.
- **Se a mira não aparecer**, provavelmente o gamescope está em tela cheia
  exclusiva (`-f`), e o compositor entrega a tela diretamente ao jogo
  (direct scanout), sem compor outras camadas. Tente:
  - rodar o gamescope **sem `-f`**; ou
  - usar **`-b`** (janela sem borda) com a resolução da tela, por exemplo:

    ```sh
    gamescope -W 1920 -H 1080 -b -- %command%
    ```

- Em monitores com escala fracionária, confira o centro com o deslocamento
  (offset) se necessário.

## Sobre anti-cheat

A Retícula é **uma janela separada** desenhada pelo compositor. Ela **não lê
nem escreve na memória do jogo**, não injeta bibliotecas e não interage com o
processo do jogo de forma alguma — é equivalente a colar um adesivo no monitor.

Mesmo assim, **as regras são de cada plataforma**. Plataformas de terceiros
(como FACEIT, ESEA e ligas/campeonatos) podem proibir miras de overlay.
Verifique os termos antes de usar. O uso é de sua responsabilidade.

## Desenvolvimento

```sh
cargo test                                   # todos os testes
cargo clippy --all-targets -- -D warnings    # lint sem avisos
cargo fmt                                    # formatação (rustfmt.toml)
```

Arquitetura e decisões de projeto: [`docs/ARCHITECTURE.md`](docs/ARCHITECTURE.md).
Como contribuir: [`docs/CONTRIBUTING.md`](docs/CONTRIBUTING.md).

## Licença

[MIT](LICENSE) © 2026 Os autores da Retícula.
