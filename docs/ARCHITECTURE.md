# Arquitetura do Mirax

O Mirax segue **Clean Architecture** em um workspace Cargo. Cada camada é
um crate; o compilador garante a regra de dependência, porque um crate só
enxerga aquilo que declara no seu `Cargo.toml`.

## Camadas

```mermaid
flowchart TB
    subgraph drivers["Drivers / raízes de composição"]
        editor["mirax<br/>(crates/mirax-editor)<br/>egui/eframe + CLI"]
        overlay["mirax-overlay<br/>(crates/mirax-overlay)<br/>Wayland layer-shell + bandeja (SNI)<br/>ou janela Win32 + Shell_NotifyIcon"]
    end

    subgraph infra["Infraestrutura (crates/mirax-infrastructure)"]
        repos["JsonStateRepository<br/>JsonPresetRepository"]
        codec["Base64ShareCodec"]
        render["TinySkiaRenderer"]
        proc["PidFileOverlayProcess<br/>DesktopFileAutostart / RegistryRunAutostart<br/>FileChangeDetector<br/>ProcessEditorLauncher"]
    end

    subgraph app["Aplicação (crates/mirax-application)"]
        uc["Casos de uso<br/>EditCrosshair · ToggleVisibility · ManagePresets<br/>ShareCrosshair · ControlOverlay · OpenEditor"]
        ports["Portas (traits)<br/>StateRepository · PresetRepository · ShareCodec<br/>OverlayProcess · Autostart · CrosshairRenderer<br/>EditorLauncher"]
    end

    subgraph domain["Domínio (crates/mirax-domain)"]
        ent["Crosshair · AppState · Preset<br/>Rgb · Shape · Geometry<br/>ShapeStrategy por estilo"]
    end

    editor --> infra
    editor --> app
    overlay --> infra
    overlay --> app
    infra -. implementa .-> ports
    infra --> domain
    uc --> ports
    app --> domain
```

| Camada          | Crate                                | Conhece            | Dependências externas                                |
|-----------------|--------------------------------------|--------------------|------------------------------------------------------|
| Domínio         | `mirax-domain`                       | nada               | nenhuma                                              |
| Aplicação       | `mirax-application`                  | domínio            | `thiserror`                                          |
| Infraestrutura  | `mirax-infrastructure`               | domínio, aplicação | `serde`, `serde_json`, `base64`, `dirs`, `tiny-skia`, `ureq`, `sha2`, `image`; Unix: `flate2`, `tar`; Windows: `windows-sys` |
| Overlay         | `mirax-overlay` (bin `mirax-overlay`)| todas              | Linux: `smithay-client-toolkit`, `ksni`; Windows: `windows-sys` |
| Editor + CLI    | `mirax-editor` (bin `mirax`)         | todas              | `eframe` (no Windows com a feature `wgpu`), Windows: `windows-sys` |

### Regra de dependência

> As dependências de código apontam **sempre para dentro**.

- O **domínio** não sabe que existem arquivos, Wayland, GUI ou JSON.
- A **aplicação** descreve o que precisa do mundo externo como *portas*
  (traits em `mirax-application/src/ports.rs`) e nunca importa infraestrutura.
- A **infraestrutura** implementa as portas.
- Só os **binários** (raízes de composição) conhecem as implementações
  concretas e as conectam aos casos de uso.

## SOLID no código

### S — Responsabilidade única

Cada caso de uso é uma `struct` com uma única razão para mudar
(`mirax-application/src/use_cases/`):

| Caso de uso         | Responsabilidade                                     | Portas                              |
|---------------------|------------------------------------------------------|-------------------------------------|
| `EditCrosshair`     | ler e gravar a mira ativa (`current`, `commit`, `apply`) | `StateRepository`               |
| `ToggleVisibility`  | mostrar/ocultar/alternar (`execute(Visibility)`)     | `StateRepository`                   |
| `ManagePresets`     | listar, salvar e apagar presets                      | `PresetRepository`                  |
| `ShareCrosshair`    | exportar/importar códigos `MRX1-…`/`MRX2-…`                 | `ShareCodec`                        |
| `ControlOverlay`    | iniciar/parar o overlay e o autostart                | `OverlayProcess`, `Autostart`       |
| `OpenEditor`        | abrir o editor (instância única, pela bandeja)       | `EditorLauncher`                    |

No domínio vale o mesmo: `Crosshair::sanitized` é o único lugar que impõe os
limites (`crosshair::limits`); `Geometry::build` é o único que transforma a mira
em formas; o renderizador só rasteriza `Shape`s.

### O — Aberto/Fechado

A geometria de cada estilo é uma **estratégia** (`mirax-domain/src/geometry.rs`):

```rust
pub trait ShapeStrategy {
    fn shapes(&self, d: &Dimensions) -> Vec<Shape>;
    fn base_rotation(&self) -> f32 { 0.0 }
}
```

O renderizador (`TinySkiaRenderer`) só conhece `Shape` (`Rect`, `Disc`, `Ring`,
`Polyline`), então um estilo novo não exige mudança na infraestrutura nem nas
estratégias existentes. Estilos parecidos reaproveitam estratégias
parametrizadas: `T` e `X` são `CrossStrategy` com outros parâmetros; `Triangle`
e `Diamond` são `PolygonStrategy { sides, start_deg }`.

**Como adicionar um estilo em 3 passos** (ex.: hexágono):

1. **`style.rs`** — adicione a variante `CrosshairStyle::Hexagon`, inclua-a em
   `ALL` e dê um `id()` estável (`"hexagon"`), um `label()` (`"Hexágono"`) e
   os parâmetros que ela usa em `uses()` (ex.: `Param::Radius`).
2. **`geometry.rs`** — implemente (ou reaproveite) uma estratégia e registre-a
   em `strategy_for`:
   ```rust
   S::Hexagon => Box::new(PolygonStrategy { sides: 6, start_deg: -90.0 }),
   ```
3. **Teste** — o teste `every_style_builds` já percorre `CrosshairStyle::ALL`;
   acrescente um teste específico da forma se ela tiver regras próprias.

Persistência, códigos de compartilhamento, renderizador e editor passam a suportar o
estilo automaticamente (o editor lista `CrosshairStyle::ALL` e mostra só os
controles para os quais `uses()` retorna `true`).

### L — Substituição de Liskov

Os testes dos casos de uso usam *fakes* em memória
(`mirax-application/src/use_cases/fakes.rs`): `InMemoryState` implementa
`StateRepository` e `InMemoryPresets` implementa `PresetRepository`. Os casos
de uso se comportam igual com o fake ou com `JsonStateRepository` — qualquer
implementação que respeite o contrato da porta pode substituir outra, sem
`if` especial no chamador.

### I — Segregação de Interfaces

As portas são pequenas e focadas (1 a 3 métodos). O overlay só precisa de
`StateRepository` + `CrosshairRenderer`; ele não depende de presets, códigos
de compartilhamento ou autostart. `OverlayProcess` e `Autostart` são traits separadas,
mesmo sendo usadas juntas por `ControlOverlay`, porque mudam por motivos
diferentes (pid-file vs. arquivo `.desktop`).

### D — Inversão de Dependência

Os casos de uso recebem as portas como `Arc<dyn Porta>`:

```rust
pub struct EditCrosshair {
    repo: Arc<dyn StateRepository>,
}

impl EditCrosshair {
    pub fn new(repo: Arc<dyn StateRepository>) -> Self { /* … */ }
}
```

Quem escolhe a implementação concreta é a **raiz de composição** de cada
binário — `crates/mirax-editor/src/composition.rs` (`Services::build`) e o
`main.rs` de `mirax-overlay`. Trecho do editor:

```rust
let paths = AppPaths::from_env();
let state_repo: Arc<dyn StateRepository> =
    Arc::new(JsonStateRepository::new(paths.state_file.clone()));
let process: Arc<dyn OverlayProcess> =
    Arc::new(PidFileOverlayProcess::new(paths.pid_file.clone(), overlay_bin.clone()));
let autostart: Arc<dyn Autostart> =
    Arc::new(DesktopFileAutostart::new(paths.autostart_file.clone(), overlay_bin));

Services {
    edit: Arc::new(EditCrosshair::new(state_repo.clone())),
    visibility: Arc::new(ToggleVisibility::new(state_repo)),
    overlay: Arc::new(ControlOverlay::new(process, autostart)),
    // … presets, share, renderer
}
```

A CLI e a GUI recebem apenas `Services` (casos de uso + `Arc<dyn CrosshairRenderer>`).

Nenhum tipo de infraestrutura aparece fora dessas raízes.

## Fluxo de dados

Editor e overlay são processos independentes e **só se comunicam pelo arquivo
`~/.config/mirax/state.json`**.

```mermaid
sequenceDiagram
    participant U as Usuário
    participant E as mirax (editor/CLI)
    participant F as ~/.config/mirax/state.json
    participant O as mirax-overlay

    U->>E: altera a mira / `mirax toggle`
    E->>E: EditCrosshair.commit / ToggleVisibility.execute
    E->>F: JsonStateRepository.save (escrita atômica: .tmp + rename)
    loop a cada 150 ms
        O->>F: FileChangeDetector verifica mtime/tamanho
    end
    O->>F: JsonStateRepository.load (se mudou)
    O->>O: Crosshair.sanitized → Geometry.build → TinySkiaRenderer.render
    O->>O: desenha o frame na superfície layer-shell (frame transparente do mesmo tamanho se oculta)
```

1. O editor (ou a CLI) chama um caso de uso, que grava o `AppState` pela porta
   `StateRepository`.
2. `JsonStateRepository` serializa um `StateDto` e grava de forma **atômica**
   (arquivo temporário no mesmo diretório + `rename`), então o overlay nunca lê
   um JSON pela metade.
3. O overlay verifica o arquivo a cada **150 ms** com `FileChangeDetector`;
   ao detectar mudança, recarrega, sanitiza, gera a geometria e rasteriza.
   Se `overlay.visible` for `false`, o overlay **não** remove o buffer: desenha
   um frame totalmente transparente do mesmo tamanho (`Frame::transparent`),
   mantendo a superfície mapeada e com o mesmo tamanho — mostrar de novo é
   só trocar o conteúdo.
4. A superfície do overlay é `Layer::Overlay`, centralizada, sem foco de
   teclado e com região de entrada vazia (click-through).

### Mira efetiva (perfis por jogo)

O overlay observa a janela em foco (`ActiveWindowSource`) e, com os perfis
ligados, `ResolveGameProfile` escolhe a **mira efetiva**: o preset da primeira
regra que casa, ou a mira de `state.json`. Ela vive só na memória do overlay e
alimenta todo o pipeline do `OverlayController` (expansão do pulso, tamanho
fixo da superfície, espaçamento da mira dinâmica e renderização); quando muda,
o tamanho da superfície é recalculado. Trocar de preset grava a mira salva,
mas a tela segue com a do perfil até sair do jogo.

### Ciclo de vida do overlay

O processo do overlay é controlado por um **pid-file** em
`$XDG_RUNTIME_DIR/mirax-overlay.pid` (`PidFileOverlayProcess` no editor,
`PidFile` no overlay), e o autostart é um arquivo
`~/.config/autostart/mirax-overlay.desktop` (`DesktopFileAutostart`).

- **Início** (`mirax start`, ou ao abrir o editor): se não houver overlay
  vivo, o binário `mirax-overlay` é lançado; ele adquire o pid-file e
  recusa uma segunda instância.
- **Parada** (`mirax stop`):
  1. `PidFileOverlayProcess::stop` **apaga o pid-file**;
  2. o overlay percebe a ausência do arquivo no mesmo timer de **150 ms** e
     encerra de forma limpa (destrói a superfície e sai do laço de eventos);
  3. o editor aguarda até **~1 s**; só se o processo ainda estiver vivo envia
     **SIGTERM** (`kill`).
- Ao sair por qualquer motivo, o guard do pid-file no overlay remove o arquivo.

Assim a parada normal não depende de sinais nem de IPC: o próprio sistema de
arquivos é o canal, como no resto do fluxo.

### Ícone na bandeja (overlay)

O overlay é o processo de longa duração, então é ele que "mora na bandeja":
o usuário fecha o editor e a mira continua, com um ícone StatusNotifierItem
(D-Bus, crate `ksni` com a API bloqueante e o executor `async-io`, sem tokio).
No COSMIC o ícone aparece na área de status do painel (canto superior
direito, por padrão).

- `crates/mirax-overlay/src/tray/` é um *driver* independente de Wayland e
  do controlador: conhece só casos de uso (`TrayServices`: `EditCrosshair`,
  `ToggleVisibility`, `ManagePresets`, `OpenEditor`, `CrosshairRenderer`).
  - `menu.rs` — modelo puro do menu (testado): "Esconder/Mostrar mira",
    separador, "Abrir editor", "Presets ▸" (embutidos + do usuário, com o
    atual marcado), separador, "Sair";
  - `icon.rs` — rasteriza a mira atual (recorte + ajuste a 32/64 px) e
    converte RGBA pré-multiplicado → ARGB32 em ordem de rede, sem
    pré-multiplicação; esmaecido quando a mira está oculta. Sem pixels
    visíveis, usa o ícone `mirax-symbolic` do tema.
- Cliques: esquerdo abre o editor; do meio alterna a mira; direito abre o menu.
- As ações apenas gravam o estado pelos casos de uso; o overlay aplica no
  próximo tique de 150 ms, como para o editor. Quando o `OverlayController`
  detecta uma mudança efetiva, avisa seus `StateObserver`s; o `TrayNotifier`
  (um `mpsc::Sender`) envia o estado a uma thread que atualiza a bandeja
  (marca e ícone) — o laço Wayland nunca bloqueia.
- "Abrir editor" usa a porta `EditorLauncher`; `ProcessEditorLauncher` lança
  `mirax` (ao lado do executável atual, senão no `PATH`) desacoplado
  (`process_group(0)`, stdio nulo, recolhido numa thread) e não faz nada se já
  houver um processo com `comm` exatamente `mirax` em `/proc`.
- "Sair" liga uma flag lida pelo timer do laço: o overlay sai limpo (o guard
  do pid-file remove o arquivo) e o ícone é removido do barramento.
- Sem barramento de sessão ou sem host SNI, o overlay registra um aviso e
  segue sem bandeja.

## Adaptadores por plataforma (Linux e Windows)

Domínio e aplicação não sabem em que sistema rodam. A diferença entre Linux
e Windows fica **só** em adaptadores de infraestrutura e nas camadas de
apresentação dos dois binários, escolhidos por `#[cfg]` num único lugar —
nunca dentro dos casos de uso.

| Porta / necessidade      | Linux                                         | Windows                                                  |
|--------------------------|-----------------------------------------------|----------------------------------------------------------|
| Caminhos (`AppPaths`)    | `~/.config/mirax`, `$XDG_RUNTIME_DIR`, `~/.cache` | `%APPDATA%\mirax`, `%LOCALAPPDATA%\mirax` (PID, log, downloads) |
| Processos (`os_process`) | `/proc/<pid>/comm` + `kill` + `process_group(0)` | `QueryFullProcessImageNameW`/Toolhelp32 + `TerminateProcess` + `CREATE_NO_WINDOW` |
| `Autostart`              | `DesktopFileAutostart` (`~/.config/autostart`) | `RegistryRunAutostart` (`HKCU\…\CurrentVersion\Run`, valor `Mirax`) |
| `LinkOpener`             | `XdgLinkOpener` (`xdg-open`)                  | `ShellLinkOpener` (`ShellExecuteW`)                      |
| `ScreenshotFinder`       | Steam nativa/Debian/Flatpak em `~`            | `SteamPath` do registro + `Program Files`                |
| `UpdateInstaller`        | `.tar.gz` (`~/.local`) ou `.deb` (`pkexec`)   | `setup.exe` silencioso → `InstallOutcome::Handoff`       |
| `session_env`, `legacy`  | recupera `WAYLAND_DISPLAY`; importa `reticula` | não compilado / nada a importar                          |
| Apresentação do overlay  | `wayland.rs` (layer-shell) + `tray/sni.rs`    | `win32/` (janela em camadas + `Shell_NotifyIconW` + atalhos) |
| Editor                   | eframe/glow                                   | eframe/wgpu (Direct3D 12, WARP sem GPU), glow de reserva |

Funções puras com a lógica de escolha são testadas no Linux também:
`AppPaths::for_platform`, `windows_exe_matches`, `windows_run_command`,
`SteamScreenshotFinder::windows_userdata_dirs`, `InstallKind::detect_windows`,
nomes dos arquivos da release, `hotkeys::register` (atalho preferido ou
reserva) e a conversão de pixels do ícone (`premultiplied_rgba_to_bgra`).

### Overlay no Windows (`crates/mirax-overlay/src/win32/`)

- **Uma thread, uma fila de mensagens.** Duas janelas da mesma classe: o
  overlay (`WS_EX_LAYERED | TRANSPARENT | TOPMOST | TOOLWINDOW | NOACTIVATE`
  — alfa por pixel, cliques passam, fora da barra de tarefas/Alt+Tab, nunca
  ativada) e uma janela auxiliar oculta que recebe o temporizador de 150 ms,
  os atalhos (`RegisterHotKey`), o ícone da bandeja, "TaskbarCreated" e o
  fim de sessão.
- O `wndproc` só **enfileira eventos**; o laço `GetMessageW` os trata depois
  de cada mensagem, com acesso exclusivo ao estado. Assim não há reentrância
  nem quando o menu da bandeja (`TrackPopupMenu`, que roda um laço modal)
  está aberto.
- O quadro é o mesmo do Wayland (`Frame`: B,G,R,A pré-multiplicado) e vai
  direto para um DIB de 32 bits em `UpdateLayeredWindow(ULW_ALPHA)`. A
  janela é centralizada no monitor principal; o deslocamento da mira já
  vem na imagem. O processo é *per-monitor DPI aware v2* (pixels físicos) e
  reafirma `HWND_TOPMOST` a cada ~1 s.
- A bandeja usa o mesmo núcleo do Linux (`tray::TrayCore`: menu, ícone,
  atualizações); só o backend muda. As threads de fundo entregam alterações
  por `Dispatch` (no Windows, uma fila + `PostMessageW`).
- Atalhos: `Win+F9` (mostrar/esconder) e `Win+Shift+F9` (abrir o editor);
  se estiverem em uso, `Ctrl+Alt+F9` / `Ctrl+Alt+Shift+F9`.
- Sem console (`windows_subsystem = "windows"`); o stderr vai para
  `%LOCALAPPDATA%\mirax\mirax-overlay.log`.

### Atualização no Windows

O Windows não deixa trocar um `.exe` em execução. Por isso o
`SelfUpdater` baixa `mirax-<versão>-x86_64-windows-setup.exe`, confere o
SHA-256 com o `SHA256SUMS`, inicia o instalador com
`/VERYSILENT /SUPPRESSMSGBOXES /NORESTART /SP-` e devolve
`InstallOutcome::Handoff`: a bandeja e o editor **fecham sem reiniciar**. O
instalador (`packaging/windows/mirax.iss`) encerra o que sobrar da pasta do
programa (`mirax.exe stop` e depois à força) e, no fim da instalação
silenciosa, reabre o overlay. Só instalações feitas pelo instalador (com
`unins000.exe` ao lado) se atualizam; a versão `.zip` abre a página da
release.

## Animações do overlay (pulso + mira dinâmica)

Duas animações independentes coexistem e se **somam** numa única expansão em
pixels reais:

- **Pulso** (`mirax_domain::pulse`): periódico e autônomo, parte do estilo da
  mira (`Crosshair::pulse`).
- **Mira dinâmica** (`mirax_domain::dynamic`): reage a tiro e movimento
  (`AppState::dynamic`), lidos de `InputActivitySource`.

`OverlayController` é o único lugar que as combina: `expansion()` =
`quantize(pulso(t) + dinâmica)`, entregue a `CrosshairRenderer::render_expanded`
(único caminho de desenho; o editor usa o mesmo na prévia). O relógio é a
trait `AnimationClock` (injetável nos testes), usado pelas duas. O tamanho da
superfície não muda a cada quadro: o renderizador já cobre a expansão máxima do
pulso e, com a dinâmica ligada, o controlador fixa o canvas pela soma das
expansões máximas e centraliza cada quadro nele (`Frame::centered_in`).

Agendamento (`OverlayController::next_delay`, usado pelos laços Wayland e
Win32): intervalo de verificação normal (150 ms) com nada animando ou a mira
oculta; ~33 ms com pulso ou dinâmica ligados; ~16 ms enquanto a dinâmica se
move. `animate()` só devolve quadro quando a expansão total quantizada mudou.

## Formato de persistência

Arquivos em `~/.config/mirax/`:

- `state.json` — mira ativa + estado do overlay (`StateDto`);
- `presets.json` — presets do usuário (`PresetsDto`). Os presets embutidos
  vêm de `mirax_domain::builtin_presets()` e não são gravados.

Exemplo de `state.json` (valores padrão):

```json
{
  "version": 1,
  "crosshair": {
    "style": "cross",
    "color": "#00ffff",
    "opacity": 1.0,
    "thickness": 2.0,
    "length": 6.0,
    "gap": 3.0,
    "dot_size": 3.0,
    "radius": 10.0,
    "center_dot": false,
    "outline": {
      "enabled": true,
      "thickness": 1.0,
      "color": "#000000"
    },
    "rotation": 0.0,
    "scale": 1.0,
    "offset_x": 0,
    "offset_y": 0,
    "arms": {
      "top": true,
      "bottom": true,
      "left": true,
      "right": true
    },
    "antialias": false
  },
  "overlay": {
    "visible": true
  }
}
```

Regras:

- `style` usa o identificador estável de `CrosshairStyle::id()`:
  `cross`, `t`, `x`, `dot`, `circle`, `chevron`, `triangle`, `square`,
  `diamond`, `brackets`, `segmented`, `scatter`, `image`.
- Cores em `#rrggbb`.
- `image_path` só aparece quando definido (estilo `image`).
- **Campos ausentes recebem o valor padrão** (`#[serde(default)]`), então um
  arquivo antigo continua válido quando novos campos são adicionados.
- Valores inválidos (estilo desconhecido, cor malformada, números fora da
  faixa) são corrigidos na conversão DTO → domínio por `Crosshair::sanitized`.

`presets.json`:

```json
{
  "version": 1,
  "presets": [
    { "name": "Minha mira", "crosshair": { "style": "dot", "color": "#00ff00" } }
  ]
}
```

**Código de compartilhamento**: `MRX1-` (ou `MRX2-`, ver abaixo) + `CrosshairDto` em
JSON codificado em Base64 URL-safe sem padding. O código sai como `MRX2-`
só quando a mira usa algo que a versão 1 não conhece (estilos `segmented` /
`scatter` ou pulso ligado); as demais continuam `MRX1-`, legíveis por
qualquer versão. A importação aceita `MRX1-`, `MRX2-`, o legado `RET1-` (códigos gerados
quando o projeto se chamava "Retícula"; mesmo conteúdo) e os códigos de mira
do CS2 (`CS…` / `CSGO-…`, decodificados em `mirax-domain`). O `image_path`
nunca é exportado (é um caminho local).

### Migração do nome antigo

Até a troca de nome, a configuração ficava em `~/.config/reticula/`.
`mirax_infrastructure::legacy::migrate_from_reticula` roda nas duas raízes de
composição (editor/CLI e overlay): se `~/.config/mirax/state.json` ainda não
existir, copia `state.json` e `presets.json` do diretório antigo (sem
sobrescrever nada e sem alterar nem apagar o diretório antigo).

## Registro de decisões

### Por que Rust?

- O overlay fica aberto durante horas ao lado de um jogo: precisa de baixo uso
  de CPU/memória e nenhuma pausa de GC.
- Ecossistema maduro para Wayland nativo (`smithay-client-toolkit`),
  rasterização em CPU (`tiny-skia`) e GUI imediata (`egui`).
- O sistema de crates torna a regra de dependência da Clean Architecture
  **verificada pelo compilador**.
- Um único binário estático por programa, fácil de instalar em `~/.local/bin`.

### Por que `wlr-layer-shell` em vez de um overlay X11?

- O alvo é COSMIC/Wayland. Uma janela X11 (via XWayland) "sempre no topo" não
  tem garantia de ficar acima de janelas Wayland nem de janelas em tela cheia,
  e o compositor pode dar foco a ela.
- O `layer-shell` é o protocolo feito para isso: a camada `Overlay` fica acima
  de todas as janelas, a superfície pode recusar foco de teclado e ter região
  de entrada vazia (click-through), e o posicionamento é responsabilidade do
  compositor.
- Desvantagem aceita: GNOME/Mutter não implementa o protocolo.

### Por que *polling* de arquivo em vez de IPC?

- O estado já precisa ser persistido (a mira deve voltar após reiniciar); usar
  o mesmo arquivo como canal elimina um segundo protocolo.
- Editor, CLI e overlay ficam **totalmente desacoplados**: qualquer um pode
  iniciar ou morrer sem quebrar os outros; não há socket para limpar nem
  handshake de versão.
- Um `stat` a cada 150 ms é custo desprezível, e a latência (≤150 ms) é
  imperceptível para edição de mira e para o atalho de mostrar/ocultar.
- Escritas atômicas (`.tmp` + `rename`) evitam leituras parciais sem locks.
- `inotify` foi descartado para evitar dependências extras e casos de borda
  (editores que substituem o arquivo, diretório recriado).

### Por que DTOs mantêm o `serde` fora do domínio?

- O domínio fica sem dependências externas e testável isoladamente.
- O formato em disco pode evoluir (renomear campos, `version`, valores padrão)
  sem tocar nas entidades.
- A conversão DTO → domínio é o ponto natural para **validar** dados vindos de
  fora (arquivo editado à mão, código de compartilhamento de terceiros), sempre via
  `Crosshair::sanitized`.
- O mesmo `CrosshairDto` serve à persistência e aos códigos de compartilhamento, com
  uma única fonte de verdade para o formato.

## Atualizações

```mermaid
flowchart LR
    ui["Editor (cartão Atualizações)<br/>Bandeja (item ⬆ Atualizar)"] --> check["CheckForUpdates"]
    ui --> install["InstallUpdate"]
    check --> src["ReleaseSource<br/>(GitHubReleaseSource)"]
    check --> prefs["UpdatePrefsRepository<br/>(updates.json)"]
    check --> clock["Clock<br/>(SystemClock)"]
    install --> inst["UpdateInstaller<br/>(SelfUpdater)"]
    install --> links["LinkOpener<br/>(xdg-open)"]
```

- **Domínio**: `Version` (semver `x.y.z`, aceita `v0.2.0`, ordem numérica) e
  `ReleaseInfo`/`ReleaseAsset`.
- **Aplicação**: `CheckForUpdates` consulta a fonte no máximo a cada 24 h
  (salvo `force`, usado por "Verificar agora") e só devolve releases mais
  novas que a versão do binário; dentro do intervalo responde com a release
  lembrada em `UpdatePrefs.latest`. `ConfigureUpdates` liga/desliga a
  verificação automática. `InstallUpdate` delega à porta `UpdateInstaller`.
- **Infraestrutura** (`mirax-infrastructure/src/update/`):
  - `GitHubReleaseSource` — `GET /repos/JosuelCarvalho/mirax/releases/latest`
    com `ureq` + rustls, User-Agent `mirax-updater/<versão>`, timeout curto;
    404 = sem release;
  - `InstallKind` — pelo `current_exe`: `~/.local/bin` → `.tar.gz`,
    `/usr/bin` → `.deb`, outro → só abre a página da release;
  - `SelfUpdater` — escolhe o arquivo (`assets.rs`), baixa para
    `~/.cache/mirax/updates/`, confere com o `SHA256SUMS` (`checksum.rs`,
    `sha2`) e instala: `LocalTarballInstaller` (extrai com `flate2` + `tar`
    e troca os binários por `rename` atômico; atualiza ícones e o atalho se
    existirem) ou `DebInstaller` (`pkexec apt-get install`);
  - `JsonUpdatePrefsRepository` — `~/.config/mirax/updates.json`.
- **Reinício**: no overlay, a bandeja liga a flag `restart`; o laço sai, o
  pid-file é liberado e um `sh -c 'sleep 1; exec mirax-overlay'` destacado
  inicia a versão nova. No editor, `ControlOverlay::restart` reinicia o
  overlay e o cartão oferece "Reabrir o editor".

**Contrato de nomes** dos arquivos de cada release (garantido por
`scripts/package.sh`, `cargo deb` e `release.yml`; testado em
`update/assets.rs`):

| Arquivo                                | Uso                         |
|----------------------------------------|-----------------------------|
| `mirax-<versão>-x86_64-linux.tar.gz`   | instalações em `~/.local`   |
| `mirax_<versão>-1_amd64.deb`           | instalações pelo `.deb`     |
| `mirax-<versão>-x86_64-windows-setup.exe` | instalações pelo instalador do Windows |
| `mirax-<versão>-x86_64-windows.zip`    | Windows portátil (não usado pelo atualizador) |
| `SHA256SUMS`                           | verificação dos arquivos acima |

O `.tar.gz` tem um diretório raiz `mirax-<versão>-x86_64-linux/` com
`bin/mirax` e `bin/mirax-overlay`.

## Fundos da prévia

- Porta `ImageLoader` (decodifica PNG/JPG) → `ImageCrateLoader` (crate
  `image` só com `png` e `jpeg`); porta `ScreenshotFinder` →
  `SteamScreenshotFinder`, que procura capturas do CS2 (app 730) em
  `<Steam>/userdata/*/760/remote/730/screenshots/` de todas as instalações
  comuns da Steam (nativa, Debian, Flatpak), sem fixar o ID da conta, das
  mais recentes para as mais antigas.
- Caso de uso `PreviewBackgrounds` junta as duas; o editor decodifica numa
  thread de apoio e guarda as texturas em cache.
- `gui/scene_view.rs` (puro, testado): escala *cover* da cena, escala real
  das capturas (1 px da captura = 1 px da tela × zoom da mira), arrastar,
  zoom no cursor (1×–4×, independente do zoom da mira) e limites nas bordas.

## Empacotamento e releases

- `scripts/package.sh` compila em release e gera
  `dist/mirax-<versão>-x86_64-linux.tar.gz` (binários, ícones de
  `assets/brand/`, `assets/mirax.desktop`, `install.sh`, `uninstall.sh`,
  README, LICENSE, CHANGELOG) + `dist/SHA256SUMS`. A versão vem do
  `[workspace.package]` do `Cargo.toml`.
- O `.deb` é gerado pelo `cargo-deb` a partir de `[package.metadata.deb]` em
  `crates/mirax-editor/Cargo.toml` (os dois binários, atalho, ícones hicolor
  e documentação em `/usr/share/doc/mirax`).
- `.github/workflows/release.yml` roda em tags `v*`: fmt, clippy, testes,
  `package.sh`, `cargo deb` e publica a GitHub Release com os artefatos.
- Windows: `packaging/windows/package.ps1` gera o `.zip`, o instalador
  (`mirax.iss`, Inno Setup 6) e o `SHA256SUMS`; `.github/workflows/windows.yml`
  roda isso no `windows-latest`. Os `build.rs` embutem `assets/brand/mirax.ico`
  e as informações de versão nos `.exe` (`winresource`, só compilando no
  Windows); o `.ico` é gerado por `packaging/windows/make-ico.py`.
- O editor embute o ícone (`assets/brand/png/`) com `include_bytes!` e o
  decodifica com `eframe::icon_data::from_png_bytes` (`gui/brand.rs`): ícone
  da janela e marca da barra superior, sem dependências extras.
