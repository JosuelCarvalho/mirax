<p align="center">
  <img src="assets/brand/png/mirax-banner-1280.png" alt="Mirax" width="640">
</p>

<p align="center">
  <a href="https://github.com/JosuelCarvalho/mirax/actions/workflows/ci.yml"><img src="https://github.com/JosuelCarvalho/mirax/actions/workflows/ci.yml/badge.svg" alt="CI"></a>
  <a href="https://github.com/JosuelCarvalho/mirax/releases/latest"><img src="https://img.shields.io/github/v/release/JosuelCarvalho/mirax?sort=semver" alt="Release"></a>
  <a href="LICENSE"><img src="https://img.shields.io/badge/licen%C3%A7a-PolyForm%20Noncommercial%201.0.0-blue" alt="Licença: PolyForm Noncommercial 1.0.0"></a>
</p>

**Mirax** é uma mira (crosshair) em overlay, feita principalmente para
Linux/Wayland e, em teste, para [Windows](#windows-em-teste). Ele desenha uma
mira configurável no centro da tela, acima de qualquer janela — inclusive
jogos em tela cheia — sem tocar no processo do jogo.

<p align="center">
  <img src="docs/screenshots/mira-escuro.png" alt="Editor do Mirax: formatos de mira à esquerda e a prévia da mira sobre uma cena de jogo à direita" width="720">
</p>

## Para quem é

O Mirax foi feito para duas situações:

1. **Você usa (ou usava) uma ferramenta de mira em overlay no Windows, como o
   CrosshairX, está migrando para o Linux e quer a mesma coisa lá**: uma mira
   por cima de qualquer janela, inclusive jogos em tela cheia e no gamescope,
   sem mexer no processo do jogo.
2. **Você não quer pagar por uma ferramenta de mira no Windows e procura uma
   alternativa gratuita.** A licença
   [PolyForm Noncommercial 1.0.0](LICENSE) permite uso pessoal e não comercial
   sem custo. Ela **não** é uma licença de código aberto da OSI, e o uso
   comercial exige permissão do autor.

Sobre as plataformas: **Linux/Wayland é o alvo principal**. O Windows
continua marcado como **em teste** e pode ter arestas; veja a seção
[Windows (em teste)](#windows-em-teste).

O que você encontra aqui (a lista completa está em [Funcionalidades](#funcionalidades)):

- presets para salvar e trocar de mira;
- importação do código de mira do CS2 e de miras de pros;
- perfis por jogo, com uma mira diferente para cada programa;
- mira dinâmica opcional, que reage ao tiro e ao movimento;
- tema claro ou escuro no editor.

> O CrosshairX é citado só como exemplo do tipo de ferramenta. O Mirax não tem
> relação com o CrosshairX nem com seus autores; marcas pertencem a seus donos.
> Como em qualquer overlay, leia [Sobre anti-cheat](#sobre-anti-cheat) antes de
> usar em jogos com proteção: não há promessa de compatibilidade com nenhum
> sistema anti-cheat.

O projeto tem dois programas:

- **`mirax`** — editor gráfico (egui) + linha de comando para controlar o overlay;
- **`mirax-overlay`** — o overlay em si: uma superfície Wayland transparente,
  que ignora cliques, centralizada na camada `overlay` do compositor.

Os dois conversam apenas por um arquivo: `~/.config/mirax/state.json`.

> **Antes chamado "Retícula".** Na primeira execução o Mirax importa a mira e
> os presets de `~/.config/reticula/` (o diretório antigo não é alterado).

## Funcionalidades

- **13 estilos**: cruz clássica, T, X, ponto, círculo, chevron (^), triângulo,
  quadrado, losango, colchetes, **círculo segmentado** (2 a 12 arcos com
  espaço angular), **pontos de dispersão** (2 a 12 pontos em círculo) e imagem
  PNG personalizada.
- **Pulso** opcional: a mira "respira" (expande e contrai suavemente) com
  período e amplitude ajustáveis; sem ele, o overlay não redesenha nada.
- Ajuste fino de **espessura, comprimento, espaçamento (gap), raio, tamanho do ponto**.
- **Ponto central** opcional, **contorno** (outline) com cor e espessura próprias.
- **Cor** livre e **opacidade**.
- **Rotação** (seção "Mira", junto do estilo), **escala** e **deslocamento**
  (offset X/Y) em relação ao centro (seção "Posição e tamanho").
- Ligar/desligar cada **braço** da cruz individualmente.
- **Suavização** (antialias) opcional; sem ela as linhas ficam nítidas no pixel.
- **Mira dinâmica** opcional (desligada por padrão): o gap (cruz, T, X, chevron) ou o
  raio (círculo, segmentado, dispersão, triângulo, quadrado, losango, colchetes)
  cresce ao atirar/andar e volta suavemente. Veja "Mira dinâmica e privacidade" abaixo.
- **Presets** embutidos + presets do usuário.
- **Códigos de compartilhamento** (`MRX1-…`, ou `MRX2-…` para miras com os estilos novos ou pulso; códigos antigos `RET1-…` continuam aceitos) para trocar miras com amigos.
- **Importar o código de mira do CS2** (`CS…`, o mesmo que se cola no jogo; o formato
  antigo `CSGO-…` também): cole no campo "Importar" da seção Compartilhar ou use
  `mirax import`. Estilos dinâmicos viram cruz estática.
- **Atalhos globais** próprios (mostrar/ocultar a mira, próximo e anterior preset), configuráveis na seção *Atalhos* do editor; na ausência deles, `mirax toggle` / `next-preset` / `prev-preset` para atrelar no compositor.
- **Prévia ao vivo** sobre fundos de teste: **Cena** (cenário de jogo tático),
  **Minhas capturas** (suas capturas do CS2 feitas com F12 na Steam, ou
  qualquer PNG/JPG), escuro, claro e xadrez. Arraste o cenário para testar a
  mira sobre pontos diferentes e role para aproximar; a mira fica no centro,
  como no jogo.
- **Perfis por jogo**: associe um programa (processo no Windows, `app_id` no
  Linux; aceita `*`) a um preset e a mira troca sozinha quando a janela vira
  o foco, voltando à mira atual ao sair. No Linux exige compositor que
  informe a lista de janelas (COSMIC, Sway, Hyprland); no GNOME e no KDE o
  editor avisa que o recurso não está disponível. No Windows, apps UWP
  (Calculadora etc.) são identificados pelo processo real, não pelo
  `ApplicationFrameHost.exe`.
- **Iniciar com a sessão** (autostart XDG).
- Overlay **click-through**: o mouse atravessa a mira.
- **Ícone na bandeja** (área de status do COSMIC): feche o editor e a mira
  continua; pelo ícone dá para mostrar/esconder, trocar de preset, reabrir o
  editor ou sair.

## Capturas de tela

<p align="center">
  <img src="docs/screenshots/mira-escuro.png" alt="Editor do Mirax no tema escuro: seção Mira com os formatos de mira à esquerda e, à direita, a prévia com uma cruz verde sobre a cena do jogo" width="900">
  <br><sub>Seção Mira: escolha o formato e veja a mira sobre a cena na hora (tema escuro).</sub>
</p>

<table>
  <tr>
    <td width="50%"><img src="docs/screenshots/mira-claro.png" alt="Seção Mira no tema claro do editor, com a cruz verde sobre a cena"><br><sub>A mesma tela no tema claro.</sub></td>
    <td width="50%"><img src="docs/screenshots/presets.png" alt="Lista de presets incluídos, como Clássica ciano, Anel segmentado e Quatro pontos"><br><sub>Presets incluídos, de cruzes a anéis e pontos.</sub></td>
  </tr>
  <tr>
    <td width="50%"><img src="docs/screenshots/cs2-pros.png" alt="Grade de miras de jogadores profissionais de CS2, com campo de busca e filtro por time"><br><sub>CS2 Pros: miras de jogadores, com busca e filtro por time.</sub></td>
    <td width="50%"><img src="docs/screenshots/dinamica.png" alt="Seção Mira dinâmica com intensidade, tempo de retorno e botões para simular andar e atirar na prévia"><br><sub>Mira dinâmica: abre ao atirar ou andar, com teste na prévia.</sub></td>
  </tr>
</table>

## Compatibilidade

O overlay precisa de um **compositor Wayland com `wlr-layer-shell`**:

- **COSMIC** (Pop!\_OS 24.04+/26.04) — alvo principal;
- **KDE Plasma** (KWin);
- **Sway**;
- **Hyprland**;
- outros baseados em wlroots (river, labwc, Wayfire…).

> **GNOME não é suportado.** O Mutter (compositor do GNOME) não implementa o
> protocolo `wlr-layer-shell`, então o overlay não consegue se posicionar acima
> das outras janelas. O editor abre normalmente, mas a mira não aparece.

Binários publicados: **Linux x86_64** com **glibc ≥ 2.35** (Ubuntu 22.04+,
Debian 12+, Pop!\_OS 22.04+, Mint 21+…). Em outras arquiteturas, compile a
partir do código-fonte.

## Instalação

### Opção 1 — pacote `.deb` (recomendado)

Para Debian, Ubuntu, Pop!\_OS e derivados. Baixe o
`mirax_<versão>-1_amd64.deb` na página de
[**Releases**](https://github.com/JosuelCarvalho/mirax/releases/latest) e instale:

```sh
sudo apt install ./mirax_*_amd64.deb
```

Instala `mirax` e `mirax-overlay` em `/usr/bin`, o atalho no menu e os ícones.
Para remover: `sudo apt remove mirax` (suas configurações em `~/.config/mirax/`
ficam).

### Opção 2 — `.tar.gz` + `install.sh` (qualquer distribuição, sem sudo)

Baixe `mirax-<versão>-x86_64-linux.tar.gz` (e o `SHA256SUMS`) em
[Releases](https://github.com/JosuelCarvalho/mirax/releases/latest):

```sh
sha256sum -c --ignore-missing SHA256SUMS
tar xzf mirax-*-x86_64-linux.tar.gz
cd mirax-*-x86_64-linux
./install.sh
```

O script instala apenas para o seu usuário:

| O quê              | Para onde                                                       |
|--------------------|-----------------------------------------------------------------|
| `mirax`            | `~/.local/bin/mirax`                                            |
| `mirax-overlay`    | `~/.local/bin/mirax-overlay`                                    |
| Ícones             | `~/.local/share/icons/hicolor/{scalable,16x16,…,256x256}/apps/` |
| Atalho do menu     | `~/.local/share/applications/mirax.desktop`                     |

Se `~/.local/bin` não estiver no seu `PATH`, o script avisa. Uma instalação
anterior com o nome antigo (`reticula` em `~/.local`) é removida
automaticamente — exceto as configurações, que o Mirax importa. Para remover:
`./uninstall.sh` (pergunta antes de apagar suas configurações).

### Opção 3 — compilar do código-fonte

Requisitos:

- **Rust** (stable, 1.80+), via rustup:

  ```sh
  curl --proto '=https' --tlsv1.2 -sSf https://sh.rustup.rs | sh
  ```

  Depois abra um novo terminal (ou rode `source "$HOME/.cargo/env"`).

- Um compilador C/linker (Debian/Ubuntu/Pop!\_OS: `sudo apt install build-essential`).
  Não são necessários pacotes `-dev` de Wayland: o overlay usa a implementação
  Wayland em Rust puro do `smithay-client-toolkit`, e o editor (eframe/winit)
  carrega `libwayland-client` e `libxkbcommon` em tempo de execução (dlopen),
  bibliotecas que já vêm em qualquer desktop Wayland.

```sh
git clone https://github.com/JosuelCarvalho/mirax.git
cd mirax
./scripts/install.sh        # compila em release e instala em ~/.local
```

Ou só compile: `cargo build --release` (binários em `target/release/mirax` e
`target/release/mirax-overlay`).

## Windows (em teste)

A versão para Windows 10/11 (x86_64) está em fase de testes. Os pacotes saem
nas [Releases](https://github.com/JosuelCarvalho/mirax/releases/latest),
junto com os do Linux (e, a cada commit, no artefato `mirax-windows` do
workflow [Windows](.github/workflows/windows.yml)).

### Instalação

- **Instalador (recomendado):** rode `mirax-<versão>-x86_64-windows-setup.exe`.
  Ele instala só para o seu usuário, sem pedir permissão de administrador, em
  `%LOCALAPPDATA%\Programs\Mirax`, cria o atalho no menu Iniciar e oferece
  "Iniciar o Mirax com o Windows". Desinstale por Configurações › Aplicativos.
  Instalado assim, o Mirax se atualiza sozinho (ele fecha, instala e a mira
  volta em alguns segundos).
- **Portátil:** extraia `mirax-<versão>-x86_64-windows.zip` em qualquer pasta
  e abra `mirax.exe`. Essa cópia não se atualiza sozinha.

Confira os arquivos com o `SHA256SUMS` (PowerShell:
`Get-FileHash .\mirax-<versão>-x86_64-windows-setup.exe`). Os executáveis
ainda não são assinados, então o SmartScreen pode avisar na primeira vez
("Mais informações › Executar assim mesmo").

### O que muda quando o Windows sair de "em teste"

O rótulo continua até alguém testar numa máquina Windows real. O trabalho de
preparação já está no repositório; falta a parte que depende de você:

- rodar a [matriz de testes manuais](docs/WINDOWS-TESTES.md) (tela cheia
  exclusiva vs. sem bordas, vários monitores, escala/DPI, HDR);
- opcionalmente, obter um certificado de assinatura e cadastrar os secrets
  da CI ([como](docs/WINDOWS-ASSINATURA.md)) — sem ele os pacotes saem sem
  assinatura e o SmartScreen avisa;
- publicar no winget com `scripts/winget-manifests.sh <versão>` (modelos em
  `packaging/winget/`);
- então remover "em teste" do README, do CHANGELOG e das notas da release.

### Use o jogo em "Tela cheia em janela" (ou "Sem bordas")

O overlay é uma janela "sempre no topo". Em **tela cheia exclusiva** o jogo
assume a tela e nenhuma janela aparece por cima — a mira some. No CS2:
Configurações › Vídeo › Modo de exibição › **Tela cheia em janela**.

### Atalhos

Com o overlay rodando (ícone na bandeja, perto do relógio):

| Atalho                      | Ação                                   |
|-----------------------------|----------------------------------------|
| `Win+F9`                    | Mostrar/esconder a mira (configurável) |
| `Win+F10`                   | Próximo preset (configurável)          |
| `Win+Shift+F10`             | Preset anterior (configurável)         |
| `Win+Shift+F9`              | Abrir o editor (fixo)                  |

Os três primeiros mudam na seção **Atalhos** do editor (usam `RegisterHotKey`;
se a combinação já for de outro programa, o editor avisa). O de abrir o
editor, se estiver ocupado, vira `Ctrl+Alt+Shift+F9` (o que foi registrado
fica em `%LOCALAPPDATA%\mirax\mirax-overlay.log`). No ícone da bandeja: clique
esquerdo abre o editor, clique do meio mostra/esconde a mira e o direito abre
o menu.

A linha de comando também existe (`mirax toggle`, `mirax code`…), mas o
`mirax.exe` é um programa gráfico: no `cmd` o prompt volta antes da resposta.
No PowerShell, use `mirax toggle | Out-Host` para esperar.

Arquivos: configuração em `%APPDATA%\mirax\` (mira e presets) e dados
temporários em `%LOCALAPPDATA%\mirax\`.

### Anti-cheat no Windows

Assim como no Linux, o Mirax é **uma janela externa** por cima do jogo: não lê
nem escreve na memória do jogo e não injeta nada no processo. Ainda assim,
plataformas competitivas (como FACEIT e ligas/campeonatos) têm regras
próprias e podem proibir miras de overlay — confira antes de usar.

## Uso

1. Abra **Mirax** pelo menu de aplicativos (ou rode `mirax` no terminal).
   O editor inicia o overlay automaticamente, se ele ainda não estiver rodando.
2. Escolha um estilo ou preset e ajuste os parâmetros — a mira na tela muda ao vivo.
3. A mira aparece no centro da tela; use o deslocamento (offset) para ajustes finos.
4. Qualquer alteração no editor é gravada em `state.json` e o overlay a aplica
   em até ~150 ms. O editor pode ser fechado; o overlay continua rodando.

### Ícone na bandeja

Enquanto o overlay roda, o Mirax aparece na área de status do painel — no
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

| Comando                 | Descrição                                                   |
|-------------------------|-------------------------------------------------------------|
| `mirax`                 | Abre o editor gráfico (e inicia o overlay, se necessário).  |
| `mirax toggle`          | Alterna entre mostrar e ocultar a mira.                     |
| `mirax show`            | Mostra a mira.                                              |
| `mirax hide`            | Oculta a mira (o overlay continua rodando).                 |
| `mirax next-preset`     | Troca a mira pelo próximo preset (dá a volta no fim da lista). |
| `mirax prev-preset`     | Troca a mira pelo preset anterior.                          |
| `mirax start`           | Inicia o processo do overlay em segundo plano.              |
| `mirax stop`            | Encerra o overlay (de forma limpa; SIGTERM só se não sair em ~1 s). |
| `mirax code`            | Imprime o código de compartilhamento (`MRX1-…`) da mira atual.      |
| `mirax import <código>` | Aplica a mira de um código de compartilhamento.                     |
| `mirax profiles`        | Lista as regras de perfis por jogo.                         |
| `mirax -h`, `--help`    | Mostra a ajuda.                                             |
| `mirax -V`, `--version` | Mostra a versão.                                            |

### Atalhos de teclado

O overlay tenta registrar atalhos globais pelo portal do sistema
(`org.freedesktop.portal.GlobalShortcuts`, via xdg-desktop-portal). Eles ficam
na seção **Atalhos** do editor (padrões: `Super+F9` mostra/esconde,
`Super+F10` próximo preset, `Super+Shift+F10` preset anterior), onde também
aparece se o recurso está ativo. O compositor pode pedir confirmação ao
registrar e tem a palavra final sobre a tecla usada.

**COSMIC / Pop!_OS (testado): o portal de atalhos globais ainda não existe**
(o `xdg-desktop-portal-cosmic` não implementa `GlobalShortcuts`). Nesse caso o
recurso fica desativado, o editor explica e mostra os comandos para atrelar
você mesmo no compositor:

1. Abra **Configurações → Teclado → Atalhos personalizados**.
2. Clique em **Adicionar atalho**.
3. Nome: `Mirax: mostrar/ocultar`; comando: `mirax toggle` (se `~/.local/bin`
   não estiver no `PATH` da sessão, use o caminho completo, ex.:
   `/home/SEU_USUARIO/.local/bin/mirax toggle`).
4. Defina a combinação de teclas (ex.: `Super+F9`).
5. Repita com `mirax next-preset` e `mirax prev-preset` para trocar de preset.

Em outros ambientes sem o portal (Sway, Hyprland…) o processo é análogo.

## Atualizações

O Mirax avisa quando sai uma versão nova e se atualiza com um clique:

- **No editor**: *Overlay › Atualizações* mostra a versão instalada, o botão
  **Verificar agora**, as novidades da versão nova e **Atualizar agora**.
- **Na bandeja**: quando há versão nova, o menu ganha o item
  **⬆ Atualizar para vX.Y.Z**.

Como funciona:

- A verificação automática acontece **no máximo uma vez por dia** e pode ser
  desligada (*Verificar automaticamente*). "Verificar agora" sempre consulta.
- O pacote certo é escolhido pelo jeito que você instalou:
  - **`.deb`** (`/usr/bin`): baixa o `.deb` novo e instala com
    `pkexec apt-get` — o sistema pede sua senha numa janela;
  - **`install.sh`** (`~/.local/bin`): baixa o `.tar.gz` e troca os
    programas no lugar, sem senha;
  - **compilado do código-fonte** (ou outro lugar): não se atualiza sozinho;
    o Mirax abre a página da versão para você baixar.
- Todo download é conferido com o `SHA256SUMS` publicado na mesma versão;
  se não bater, o arquivo é descartado e nada é instalado.
- Depois de instalar, a mira reinicia sozinha já na versão nova.

**Privacidade**: o Mirax só faz consultas à API pública do GitHub
(`api.github.com/repos/JosuelCarvalho/mirax/releases/latest`) e baixa os
arquivos da release, com um identificador genérico (`mirax-updater/<versão>`).
Nenhum dado seu é enviado. Desligue *Verificar automaticamente* para que ele
só consulte quando você pedir.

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

## Mira dinâmica e privacidade

A seção **Mira dinâmica** do editor (desligada por padrão) faz o espaçamento da
mira crescer ao atirar e ao andar e voltar suavemente. Você ajusta a
intensidade (px) e o tempo de retorno, e pode **simular o efeito na prévia**
com os botões "Tiro" e "Andar", sem permissão nenhuma.

Por padrão a mira só reage **quando você está no jogo** ("Só reagir quando eu
estiver no jogo"): se a janela em foco for o próprio Mirax (inclusive o editor)
ou, com os perfis por jogo ligados e com regras, uma janela que não case com
nenhuma regra, cliques e teclas são ignorados e a mira decai até parar. Sem
perfis, qualquer janela que não seja do Mirax conta. Onde o sistema não informa
a janela em foco (ex.: GNOME e KDE no Wayland) a mira reage sempre, e o editor
avisa. Desligando a opção, a leitura volta a valer para qualquer janela. A
simulação da prévia não depende disso.

Para o overlay reagir ao jogo de verdade, no Linux ele precisa saber só duas
coisas: "botão esquerdo do mouse pressionado?" e "alguma tecla W/A/S/D
pressionada?". No Wayland isso só é possível lendo os dispositivos de entrada
(`/dev/input/event*`, via evdev):

- **Só ocorre se você ligar a opção.** Desligada, nenhum dispositivo é aberto.
- **Exige o grupo `input`** (sem root): `sudo usermod -aG input $USER` e sair e
  entrar na sessão. Atenção: esse grupo dá a qualquer programa do seu usuário
  acesso de leitura ao teclado e ao mouse; conceda só se concordar. O botão
  "Verificar permissão" do editor apenas testa se é possível abrir os
  dispositivos, sem ler eventos.
- **Leitura passiva**: nenhum dispositivo é "agarrado" (o jogo recebe tudo
  normalmente) e o jogo não é tocado de nenhuma forma (sem memória, sem injeção).
- **Nada do que é digitado é capturado**: de todos os eventos, só são
  considerados cinco códigos (botão esquerdo, W, A, S, D); o resto é descartado
  na hora. O que existe em memória são dois booleanos ("atirando", "andando"),
  que **não são registrados, gravados em disco nem enviados**.
- Sem permissão, ou sem dispositivos, o overlay segue normal e a mira só não se
  expande (uma linha de diagnóstico vai para o terminal).
- **Windows:** a leitura de entrada **não está implementada** (a porta existe, a
  implementação é um stub "indisponível"). Lá só a simulação na prévia funciona.
- Custo: com a opção desligada o overlay não faz nada a mais. Ligada, consulta a
  entrada ~30 vezes por segundo e só redesenha enquanto há expansão a decair.
- O efeito aplica-se ao gap dos estilos que têm gap (cruz, T, X, chevron) e ao
  raio dos demais (círculo, círculo segmentado, pontos de dispersão, triângulo,
  quadrado, losango, colchetes); o comprimento não muda. A intensidade, em
  pixels, vale igual para os dois. Só Ponto e Imagem não reagem, e o editor
  avisa na seção.
- **A leitura é global**: qualquer clique do botão esquerdo (em qualquer janela,
  não só no jogo) conta como tiro, e W, A, S, D digitados em qualquer programa
  contam como movimento. Por isso a mira também se mexe enquanto você clica ou
  digita fora do jogo. Ao parar, ela volta ao repouso e não redesenha mais.
- Se o buffer do dispositivo estourar (mouses de taxa alta) e um evento de
  "soltou" se perder, o overlay consulta ao kernel o estado real das teclas
  (na hora e a cada 5 s), então a mira não fica presa aberta.

## Sobre anti-cheat

O Mirax é **uma janela separada** desenhada pelo compositor. Ele **não lê
nem escreve na memória do jogo**, não injeta bibliotecas e não interage com o
processo do jogo de forma alguma — é equivalente a colar um adesivo no monitor.
A **mira dinâmica** opcional lê a entrada de forma passiva (ver acima), também
sem tocar o jogo; ainda assim, é um recurso a mais que reage à sua atividade, e
cabe a você avaliar as regras de cada plataforma antes de ligá-lo.

Mesmo assim, **as regras são de cada plataforma**. Plataformas de terceiros
(como FACEIT, ESEA e ligas/campeonatos) podem proibir miras de overlay.
Verifique os termos antes de usar. O uso é de sua responsabilidade.

## Desenvolvimento

```sh
cargo test --workspace                                  # todos os testes
cargo clippy --workspace --all-targets -- -D warnings   # lint sem avisos
cargo fmt --all                                         # formatação (rustfmt.toml)
./scripts/package.sh                                    # gera dist/*.tar.gz + SHA256SUMS
cargo deb -p mirax-editor                               # gera o .deb (requer cargo-deb)
```

Windows: `pwsh packaging/windows/package.ps1` (no Windows, com Rust e
[Inno Setup 6](https://jrsoftware.org/isinfo.php)) gera o `.zip`, o
instalador e o `SHA256SUMS` em `dist/`. No Linux dá para conferir a
compilação para Windows com
`cargo clippy --target x86_64-pc-windows-gnu --workspace --all-targets -- -D warnings`
(precisa do `gcc-mingw-w64-x86-64`, ou do `cargo-zigbuild` com o Zig).

Arquitetura e decisões de projeto: [`docs/ARCHITECTURE.md`](docs/ARCHITECTURE.md).
Como contribuir: [`docs/CONTRIBUTING.md`](docs/CONTRIBUTING.md).
Identidade visual: [`assets/brand/BRAND.md`](assets/brand/BRAND.md).
Histórico de versões: [`CHANGELOG.md`](CHANGELOG.md).

## Créditos das imagens

- Identidade visual (ícones, logo, banner): criada para o projeto — veja
  [`assets/brand/BRAND.md`](assets/brand/BRAND.md).
- Fundo "Cena" da prévia (`assets/scene/cena.jpg`): imagem original gerada
  por IA para o Mirax; não usa capturas nem arte de nenhum jogo.

## Créditos das fontes

- A interface usa a fonte **Inter** (Regular, Medium e Semibold), embutida no
  programa. © 2016 The Inter Project Authors
  ([github.com/rsms/inter](https://github.com/rsms/inter)), distribuída sob a
  **SIL Open Font License 1.1**; o texto da licença está em
  [`assets/fonts/OFL.txt`](assets/fonts/OFL.txt).

## Licença

O Mirax é distribuído sob a **[PolyForm Noncommercial License 1.0.0](LICENSE)**
(`Required Notice: Copyright (c) 2026 JosuelCarvalho`).

Em resumo (o texto do [LICENSE](LICENSE) é o que vale):

- **Permitido, de graça, para fins não comerciais**: usar, estudar, modificar
  e redistribuir (com ou sem modificações) — uso pessoal, hobby, jogos,
  pesquisa, ensino, organizações sem fins lucrativos etc. Ao redistribuir,
  inclua o texto da licença (ou o link dela) e a linha `Required Notice:`.
- **Proibido**: vender o Mirax ou obras derivadas, ou usá-lo para qualquer
  finalidade comercial, sem autorização por escrito do autor.

O Mirax é *source-available* (código aberto para leitura), mas **não é
"open source" pela definição da OSI**, justamente por restringir o uso
comercial. Para licenciamento comercial, fale com o autor.

As dependências de terceiros (crates Rust) mantêm as suas próprias licenças
(em geral MIT e/ou Apache-2.0).
