# Histórico de versões

Todas as mudanças relevantes do Mirax são registradas aqui.
O formato segue o [Keep a Changelog](https://keepachangelog.com/pt-BR/1.1.0/)
e o projeto usa [Versionamento Semântico](https://semver.org/lang/pt-BR/).

## [Não lançado]

### Adicionado

- README ganhou capturas de tela do editor (temas escuro e claro).

## [0.2.1] - 2026-12-13

Destaques: a mira dinâmica agora também aumenta o círculo e as demais formas
redondas ao atirar ou andar, e o README passou a explicar para quem o Mirax foi
feito.

### Adicionado

- **Mira dinâmica nas formas redondas**: além do espaço central das cruzes, a
  mira dinâmica agora aumenta o **raio** do círculo, do círculo segmentado, dos
  pontos de dispersão, do triângulo, do quadrado, do losango e dos colchetes ao
  atirar ou andar, e ele volta suavemente. A intensidade em pixels vale igual
  para o gap e para o raio, e soma-se ao pulso. Só Ponto e Imagem não reagem;
  o aviso da seção foi atualizado. Sem suavização, a expansão cai em pixels
  inteiros para a mira continuar simétrica.

## [0.2.0] - 2026-12-13

Destaques: agora dá para importar o código de mira do CS2 direto no Mirax,
ter uma mira diferente para cada jogo (perfis por jogo) e usar atalhos globais
próprios para mostrar/esconder a mira e trocar de preset. A mira dinâmica
(opcional) reage ao tiro e ao movimento só quando você está no jogo. Há novos
estilos (círculo segmentado, pontos de dispersão) e o efeito de pulso, além de
um visual novo, claro ou escuro. Também há várias correções e o preparo para o
Windows, que continua em fase de teste.

### Adicionado

- **Mira dinâmica só no jogo**: nova opção "Só reagir quando eu estiver no
  jogo" (ligada por padrão). A entrada global só move a mira quando a janela em
  foco não é do Mirax (nem o editor) e, havendo perfis por jogo com regras,
  casa com uma delas; em outra janela a mira decai até parar e o agendamento
  volta ao ritmo ocioso. Sem detecção da janela em foco a mira reage sempre, e
  o editor avisa. `state.json` antigo, sem o campo, passa a valer ligado.

- **Importar o código de mira do CS2**: o campo "Importar" da seção Compartilhar
  (e `mirax import`) agora aceita o código do jogo (`CS…`, e o formato antigo
  `CSGO-…`), além de `MRX1-…`. A mira é convertida para 1080p como na aba CS2
  Pros; estilos dinâmicos, círculo e quadrado viram cruz estática (ou T), o
  estilo "apenas ponto" vira Ponto, e recuo e divisão dinâmica são ignorados.
  Código com erro de digitação é recusado pela soma de verificação.

- Windows: assinatura de código opcional na release. Com os secrets
  `WINDOWS_SIGN_PFX_BASE64` e `WINDOWS_SIGN_PFX_PASSWORD`, o workflow assina
  os dois `.exe`, o instalador e o desinstalador (signtool, SHA-256 e carimbo
  de data/hora) e confere as assinaturas; sem eles nada muda. Veja
  `docs/WINDOWS-ASSINATURA.md`.
- Windows: modelos de manifesto do winget (`packaging/winget/`) e o script
  `scripts/winget-manifests.sh`, que preenche versão, URL, data e SHA-256 a
  partir de uma release publicada.
- Documentação: matriz de testes manuais do Windows
  (`docs/WINDOWS-TESTES.md`) e guia de assinatura/distribuição, com a
  ressalva de que a licença PolyForm Noncommercial não é de código aberto
  segundo a OSI (afeta a elegibilidade à SignPath Foundation).

- **Mira dinâmica (opcional, desligada por padrão).** Nova seção "Mira dinâmica"
  no editor: o espaçamento (gap) da mira aumenta ao atirar e ao andar e volta
  suavemente (ataque rápido, decaimento exponencial), com ajuste de intensidade
  e do tempo de retorno. Há botões para simular o efeito na prévia sem
  nenhuma permissão. No Linux, para reagir ao jogo, o overlay lê de forma
  passiva o botão esquerdo do mouse e as teclas W, A, S, D em `/dev/input`
  (exige o grupo `input`, sem root); sem permissão nada quebra, a mira só não
  se expande. Nada é gravado nem enviado (ver "Mira dinâmica e privacidade" no
  README). No Windows a leitura de entrada ainda não existe (só a simulação).
- O `state.json` ganhou a seção opcional `dynamic`; arquivos antigos continuam
  válidos.
- **Atalhos globais próprios**: mostrar/esconder a mira, próximo preset e
  preset anterior, configuráveis na nova seção **Atalhos** do editor (texto
  como `Ctrl+Alt+F9`, ou botão Capturar), com a situação do recurso (ativo ou
  indisponível e o motivo). Salvos em `state.json`; arquivos antigos recebem
  os padrões (`Super+F9`, `Super+F10`, `Super+Shift+F10`).
- Windows: os atalhos usam `RegisterHotKey` e deixam de ser fixos
  (`Win+Shift+F9`, que abre o editor, continua fixo).
- Linux/Wayland: registro pelo portal `org.freedesktop.portal.GlobalShortcuts`
  quando o compositor o oferece. Sem ele (caso do COSMIC atual) o recurso
  fica desativado, com aviso na interface e os comandos para atrelar no
  compositor. Não há leitura global de teclado (exigiria privilégios).
- Comandos `mirax next-preset` e `mirax prev-preset`.
- **Círculo segmentado**: anel dividido em 2 a 12 arcos, com espaço angular
  ajustável entre eles; a rotação da mira funciona como ângulo inicial.
- **Pontos de dispersão**: 2 a 12 pontos em círculo de raio ajustável em
  volta do centro, com tamanho do ponto e ponto central opcional. Sem
  suavização, as posições caem em pixels inteiros e a mira fica simétrica
  mesmo com escala fracionária.
- **Pulso**: efeito opcional de "respiração" (a mira expande e contrai
  suavemente) com período e amplitude ajustáveis, em todos os estilos exceto
  ponto e imagem. A prévia do editor mostra o movimento ao vivo. O pulso é
  periódico e autônomo; a **mira dinâmica** reage a tiro e movimento. As duas
  podem estar ligadas juntas: as expansões se somam e o tamanho da superfície
  do overlay não muda a cada quadro. O overlay só redesenha em intervalos
  curtos enquanto alguma das duas está ativa e a mira visível; sem elas,
  nada muda no consumo.
- Quatro presets embutidos com as formas novas: Anel segmentado, Anel
  pulsante, Quatro pontos e Dispersão hexagonal.
- **Perfis por jogo.** Nova seção em Sistema: regras "programa em foco →
  preset" (nome do processo no Windows, ex.: `cs2.exe`; `app_id` da janela no
  Linux, ex.: `steam_app_*`; maiúsculas não importam e `*` vale por qualquer
  trecho). A primeira regra que combina vale; sem regra (ou fora do jogo)
  volta a mira atual do editor. Há botão para capturar a janela em foco e o
  comando `mirax profiles` lista as regras.
  - Quem troca a mira é o overlay, que já fica sempre aberto: ele observa a
    janela em foco e só muda o que desenha, sem gravar nada em `state.json`
    (a mira salva do usuário nunca é sobrescrita).
  - Windows: `GetForegroundWindow` + nome do executável.
  - Linux/Wayland: lista de janelas do compositor, por eventos
    (`wlr-foreign-toplevel-management` no Sway/Hyprland e
    `ext-foreign-toplevel-list` + `cosmic-toplevel-info` no COSMIC). No GNOME
    e no KDE o compositor não informa a janela em foco: a seção avisa e o
    restante do Mirax funciona normalmente.
  - O `state.json` ganha a chave `profiles` (desligado e sem regras por
    padrão); arquivos antigos continuam válidos.

- **Tema claro e escuro.** O Mirax acompanha o tema do sistema por padrão;
  em Overlay › Aparência dá para escolher Sistema, Claro ou Escuro. No
  Windows a barra de título acompanha o tema.
- **Reduzir movimento** (Overlay › Aparência): desliga as animações.
- Fonte **Inter** embutida (licença OFL em `assets/fonts/OFL.txt`); a
  interface não procura mais fontes no sistema.
- Ícones próprios desenhados no lugar de emojis e símbolos.
- Seletores de time e de cor próprios, no mesmo estilo do app.
- Dicas "?" explicando ajustes (Suavizar bordas, Mover a mira, Importar).

### Alterado

- No Windows, `Win+F9` não cai mais em `Ctrl+Alt+F9` quando está ocupado: o
  editor passa a avisar que o sistema recusou a combinação.
- **Códigos de compartilhamento**: miras com os estilos novos ou com pulso ligado
  saem com o prefixo `MRX2-`; todas as outras continuam `MRX1-`, iguais às de
  antes. A importação aceita `MRX1-`, `MRX2-`, `RET1-` e os códigos do CS2 (`CS…`, `CSGO-…`). Versões antigas do
  Mirax recusam `MRX2-` com uma mensagem clara; o `state.json` antigo segue
  válido (campos novos assumem o padrão).

- Visual redesenhado no estilo das diretrizes da Apple: cartões
  agrupados, interruptores e controle segmentado animados, botões com
  hover e pressão suaves, campos com anel de foco, cantos 8/12/14 e uma
  única cor de destaque (o ciano da marca).
- "Partilhar" virou **Compartilhar** em todo o app, na ajuda da linha de
  comando e na documentação.
- Textos mais simples: "Bordas suaves" virou "Suavizar bordas",
  "Deslocamento" virou "Mover a mira", e erros de importação ficaram em
  português claro.
- Presets: se o nome já existe o botão vira "Substituir" (com aviso) e o
  cartão "Salvar mira atual" vai para o fim da página.
- "Mostrar mira" fica na barra, junto do status, com o atalho na dica.
- As preferências do app (`updates.json`) guardam também o tema e o
  "reduzir movimento".
- Mira dinâmica, Atalhos e Perfis por jogo (e o pulso e os estilos novos em
  Mira) ganharam o visual novo: ícone próprio na barra lateral, teclas sem
  corte (`Super+F10`, `Ctrl+Alt+Shift+F11`), seletor de preset próprio e
  avisos com ícone. Erros ao importar código mostram o motivo real.

### Corrigido

- **BOM UTF-8 em arquivos de configuração**: `state.json`, `presets.json`,
  `updates.json` e o relatório de atalhos com BOM (gravado pelo PowerShell 5.1
  e por editores do Windows) eram rejeitados com "expected value at line 1
  column 1" e o overlay ignorava a edição. O BOM agora é removido antes de ler.
- **Perfis por jogo com apps UWP no Windows** (Calculadora, Configurações…): a
  janela em foco aparecia como `ApplicationFrameHost.exe`. Agora, nesse caso, o
  Mirax usa o processo real do app (dono da janela filha `CoreWindow`); se não
  o encontrar, mantém o comportamento anterior.
- **Código MRX com estilo desconhecido** (ex.: `segmented_circle`) virava cruz
  em silêncio e "importava com sucesso". Códigos externos agora são recusados
  com "estilo desconhecido: …; este código pode ser de uma versão mais nova do
  Mirax". O `state.json` do próprio usuário continua tolerante.
- Capturar a janela em foco ignora também `mirax-overlay.exe`.
- Importação: códigos cujo conteúdo não é um objeto (`[]`, `null`, números,
  texto) e códigos com cor ilegível (`"color":"zzz"`) agora são recusados com
  "código inválido" / "cor inválida", em vez de virarem a mira padrão sem
  aviso. O `state.json` continua tolerante.
- CLI: `import` com código truncado diz "código corrompido: confira se copiou
  tudo" (antes, o erro cru do JSON). `state.json` corrompido informa o caminho
  do arquivo e como recomeçar (renomear ou apagar; ele não é alterado).
  `mirax stop` sem overlay avisa "Nenhum overlay em execução" e limpa o PID e
  o `mirax-hotkeys.json` velhos. `mirax -V x` (e `--help x`) é erro de uso.

- Ctrl+Z voltava a não fazer nada com o foco num campo de texto sem
  digitação.
- "Restaurar padrão": o botão principal já abre com foco e Enter confirma.
- Campo de cor hexadecimal inválido ganha borda vermelha.
- Rodapé da barra lateral sobrepunha "Overlay" em janelas baixas.
- Cartões "Salvar mira atual" e "Importar" ficavam esticados na vertical.

## [0.1.4] - 2026-12-09

### Adicionado

- Aba **CS2 Pros** (em Biblioteca): miras de 99 jogadores profissionais de
  CS2, agrupadas por time, com busca por nickname ou time e filtro por time.
  Um clique aplica a mira no editor (tamanho de referência 1080p) e o botão
  de copiar leva o código de partilha do CS2 para colar no jogo.

### Corrigido

- Cruz, T e ponto sem suavização saíam tortos com escala fracionária (ex.:
  1,125) ou com medidas de paridade incompatível: braços de tamanhos e
  distâncias diferentes de cada lado e ponto central fora do centro. As
  medidas agora caem em pixels inteiros, com a mira sempre simétrica, no
  overlay, na prévia e nas miniaturas. Miras que já eram simétricas não
  mudam.

## [0.1.3] - 2026-12-08

### Adicionado

- **Windows 10/11 (em teste).** O overlay vira uma janela transparente,
  sempre no topo e que ignora cliques (fora da barra de tarefas e do
  Alt+Tab), nítida em qualquer escala de tela, com ícone e menu na bandeja
  iguais aos do Linux. Atalhos globais: `Win+F9` mostra/esconde a mira e
  `Win+Shift+F9` abre o editor (reserva: `Ctrl+Alt+F9` /
  `Ctrl+Alt+Shift+F9`). "Iniciar com o Windows" pelo editor ou pelo
  instalador.
- Instalador por usuário (Inno Setup, sem administrador) e versão portátil
  `.zip`. Instalado pelo instalador, o Mirax se atualiza sozinho.
- As releases passam a trazer também os pacotes do Windows
  (`mirax-<versão>-x86_64-windows-setup.exe` e `.zip`), num `SHA256SUMS`
  único para todas as plataformas.
- Editor no Windows com Direct3D (funciona também em VMs sem GPU), sem
  janela de console; a CLI (`mirax toggle`…) usa o console de quem chamou.

### Alterado

- O núcleo da bandeja (menu, ícone, atualizações) passa a ser o mesmo nas
  duas plataformas; no Linux nada muda para o usuário.

### Corrigido

- Windows: o Mirax não abria num Windows limpo ("VCRUNTIME140.dll não foi
  encontrado"). Os `.exe` agora levam o runtime do Visual C++ embutido e não
  dependem mais do Visual C++ Redistributable.
- Windows: o editor não abria em máquinas sem aceleração 3D (VMs sem GPU),
  com o erro "egui_glow requires opengl 2.0+". O suporte a Direct3D 12 não
  estava incluído no editor; agora está, e sem GPU ele usa o WARP
  (renderizador em software do Windows). Se ainda assim não abrir, a
  mensagem mostra o motivo da falha do Direct3D e do OpenGL.
- Editor com o tema claro do sistema (ex.: Windows claro): botões, sliders
  e campos de valor apareciam claros sobre o app escuro, e a barra de
  título do Windows ficava branca. O editor agora usa sempre o tema escuro
  do Mirax, inclusive na barra de título.

## [0.1.2] - 2026-12-06

> A tag v0.1.1 não gerou release (falha no pipeline); estas mudanças saem na 0.1.2.

### Corrigido

- Os binários da release agora são compilados no Ubuntu 22.04 e funcionam em
  distribuições com glibc ≥ 2.35 (Ubuntu 22.04+, Debian 12+, Pop!\_OS 22.04+,
  Linux Mint 21+…). O `.deb` da 0.1.0 exigia `libc6 (>= 2.43)` e não instalava
  nessas versões; o `.tar.gz` também não rodava nelas.
- O Mirax agora abre pelo menu de aplicativos mesmo quando a sessão não
  exporta `WAYLAND_DISPLAY` (o COSMIC inicia o app como unidade do systemd):
  o editor e o overlay localizam o socket `wayland-N` em `$XDG_RUNTIME_DIR`.

## [0.1.0] - 2026-12-06

Primeira versão pública.

### Adicionado

- **Overlay Wayland** (`mirax-overlay`): mira desenhada na camada `overlay` do
  compositor via `wlr-layer-shell`, transparente e *click-through*, sem tocar
  no processo do jogo. Compatível com COSMIC, KDE Plasma, Sway, Hyprland e
  outros compositores wlroots (GNOME não é suportado).
- **Editor gráfico** (`mirax`) com pré-visualização ao vivo, desfazer/refazer
  e aplicação imediata no overlay.
- **11 estilos** de mira: cruz, T, X, ponto, círculo, chevron, triângulo,
  quadrado, losango, colchetes e imagem PNG personalizada.
- Ajustes de espessura, comprimento, espaçamento, raio, ponto central,
  contorno, cor, opacidade, rotação, escala, deslocamento, braços individuais
  e suavização.
- **Presets** embutidos e do usuário.
- **Códigos de partilha** `MRX1-…` (`mirax code` / `mirax import`).
- **Linha de comando** para atalhos de teclado: `mirax toggle`, `show`,
  `hide`, `start`, `stop`.
- **Ícone na bandeja** (StatusNotifierItem): mostrar/esconder, presets,
  abrir o editor e sair.
- **Iniciar com a sessão** (autostart XDG).
- Identidade visual **Mirax** (ícones hicolor, ícone simbólico da bandeja,
  ícone da janela e marca no editor).
- **Atualizações dentro do app** (editor e bandeja) a partir das GitHub
  Releases: verificação diária opcional, notas da versão, instalação com um
  clique (`.deb` via `pkexec`, `.tar.gz` em `~/.local`), conferência
  SHA-256 e reinício automático do overlay.
- Prévia com fundos **Cena** (imagem original gerada por IA), **Minhas
  capturas** (capturas do CS2 feitas com F12 na Steam, detectadas
  automaticamente, ou qualquer PNG/JPG), Escuro, Claro e Xadrez; o cenário
  pode ser arrastado e aproximado com a roda do mouse.
- Rotação agora fica na seção "Mira"; a antiga seção "Posição" virou
  "Posição e tamanho".
- Pacotes de release: `.deb` (recomendado) e `.tar.gz` com `install.sh`,
  com `SHA256SUMS`.

### Migração do nome antigo ("Retícula")

- O projeto se chamava **Retícula** durante o desenvolvimento. Na primeira
  execução, o Mirax importa a mira e os presets de `~/.config/reticula/`
  (o diretório antigo não é alterado).
- Códigos de partilha antigos `RET1-…` continuam aceitos na importação.
- O `install.sh` remove uma instalação anterior `reticula` em `~/.local`.
  Atalhos de teclado que chamam `reticula toggle` devem ser trocados para
  `mirax toggle`.

### Licença

- Distribuído sob a **PolyForm Noncommercial License 1.0.0**: uso,
  modificação e redistribuição gratuitos para fins não comerciais; uso
  comercial e venda não são permitidos. As dependências de terceiros mantêm
  as próprias licenças.

[Não lançado]: https://github.com/JosuelCarvalho/mirax/compare/v0.2.1...HEAD
[0.2.1]: https://github.com/JosuelCarvalho/mirax/compare/v0.2.0...v0.2.1
[0.2.0]: https://github.com/JosuelCarvalho/mirax/compare/v0.1.4...v0.2.0
[0.1.4]: https://github.com/JosuelCarvalho/mirax/releases/tag/v0.1.4
[0.1.3]: https://github.com/JosuelCarvalho/mirax/releases/tag/v0.1.3
[0.1.2]: https://github.com/JosuelCarvalho/mirax/releases/tag/v0.1.2
[0.1.0]: https://github.com/JosuelCarvalho/mirax/releases/tag/v0.1.0
