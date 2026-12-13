# Windows: matriz de testes manuais

Roteiro para executar numa máquina Windows 10/11 antes de tirar o rótulo
"em teste" do README. Nenhum item abaixo foi executado pelos mantenedores
ainda: a coluna **Resultado** é para você preencher (OK / falhou + nota).
Anote versão do Mirax, versão/build do Windows e GPU.

## 0. Instalação e ciclo de vida

| # | Passo | Esperado | Resultado |
|---|-------|----------|-----------|
| 0.1 | Rodar `mirax-<v>-x86_64-windows-setup.exe` num Windows limpo (sem VC++ Redistributable) | Instala sem pedir administrador, sem erro de DLL ausente; atalho no menu Iniciar | |
| 0.2 | Marcar "Iniciar o Mirax com o Windows", finalizar, reiniciar o PC | Ícone na bandeja e mira aparecem após o login | |
| 0.3 | `Win+F9`, `Win+Shift+F9` | Mostra/esconde a mira; abre o editor | |
| 0.4 | Desmarcar a opção em Iniciar com o Windows no editor, reiniciar | Mirax não abre sozinho | |
| 0.5 | Instalar uma versão mais nova por cima (instalador manual, depois atualização automática pela bandeja) | Fecha, instala e a mira volta sozinha; Run do autostart respeitado | |
| 0.6 | Desinstalar por Configurações › Aplicativos | Sem processos `mirax*`; `%LOCALAPPDATA%\mirax` e a pasta do programa removidos; valor `Mirax` em `HKCU\...\Run` removido; `%APPDATA%\mirax` (mira/presets) mantido | |
| 0.7 | SmartScreen na 1ª execução (sem assinatura) | Aviso aparece; "Executar assim mesmo" funciona. Com assinatura: o editor (JosuelCarvalho) aparece no aviso | |
| 0.8 | `.zip` portátil em pasta com espaço no caminho | Abre; bandeja aberta; "Iniciar com o Windows" grava o caminho entre aspas | |
| 0.9 | `winget install` com o manifesto gerado (depois de `docs/WINDOWS-ASSINATURA.md`) | Instala em silêncio; `winget upgrade` não duplica | |

## 1. Modo de exibição do jogo (CS2 e outro jogo)

| # | Modo | Esperado | Resultado |
|---|------|----------|-----------|
| 1.1 | Janela | Mira centrada na tela; clique passa para o jogo; Alt+Tab não lista o overlay | |
| 1.2 | **Tela cheia em janela / sem bordas** | Mira visível e nítida por cima; foco do jogo não é roubado; mouse e teclado continuam no jogo | |
| 1.3 | **Tela cheia exclusiva** | Esperado (limitação conhecida): a mira **some** ou pisca. Registre o comportamento exato | |
| 1.4 | Alternar 1.2 ↔ 1.3 com o jogo aberto | Overlay volta a aparecer ao voltar para "em janela" (a cada ~1 s ele reafirma "sempre no topo") | |
| 1.5 | Alt+Tab para fora e de volta ao jogo | Mira continua visível | |
| 1.6 | Jogo com anti-cheat (somente se você aceitar o risco; veja o README) | Sem detecção/bloqueio do overlay | |
| 1.7 | Latência: movimentar a mira no editor com o jogo aberto | Mira muda em até ~150 ms | |

## 2. Múltiplos monitores

O overlay hoje é desenhado **sempre no centro do monitor principal** (conta
em `win32/window.rs`). Teste e anote se isso é aceitável.

| # | Cenário | Esperado | Resultado |
|---|---------|----------|-----------|
| 2.1 | Jogo no monitor principal | Mira no centro do jogo | |
| 2.2 | Jogo no monitor **secundário** | Limitação esperada: a mira fica no principal. Se for um problema real, abra uma issue (seguir o monitor do jogo) | |
| 2.3 | Trocar qual monitor é o principal (Configurações › Tela) com o overlay aberto | Mira recentraliza no novo principal sem reiniciar | |
| 2.4 | Monitor com origem negativa (à esquerda do principal) | Sem deslocamento estranho | |
| 2.5 | Desligar/religar um monitor, ou suspender e retomar o PC | Overlay continua visível e centralizado | |
| 2.6 | Reiniciar o Explorer (Gerenciador de Tarefas › Reiniciar) | Ícone da bandeja volta ("TaskbarCreated") | |

## 3. DPI e escala

Para cada escala, no monitor onde o jogo roda: 100%, 125%, 150%, 175%, 200%.

| # | Verificação | Esperado | Resultado |
|---|-------------|----------|-----------|
| 3.1 | Cruz/ponto com suavização desligada | Linhas nítidas, no pixel, sem borrão do Windows | |
| 3.2 | Mira simétrica e centrada (régua/captura) | Braços iguais; ponto exatamente no centro | |
| 3.3 | Mudar a escala com o Mirax aberto, sem sair da sessão | Mira recentraliza e continua nítida (pode exigir reabrir; anote) | |
| 3.4 | Dois monitores com escalas diferentes (ex.: 100% e 150%) | O overlay segue o principal; editor legível em ambos | |
| 3.5 | Editor e menu da bandeja em escala alta | Texto legível, sem cortes | |

## 4. HDR e cor

| # | Cenário | Esperado | Resultado |
|---|---------|----------|-----------|
| 4.1 | "Usar HDR" ligado no Windows, jogo em SDR | Cor da mira fiel (sem lavada/escurecida) | |
| 4.2 | HDR ligado e jogo em HDR | Brilho da mira aceitável; anote se aparece mais escura/lavada | |
| 4.3 | Cores saturadas e opacidade < 100% sobre cena clara e escura | Mistura correta (alfa pré-multiplicado) | |
| 4.4 | Filtros de cor / "luz noturna" do Windows ligados | Mira acompanha o filtro (esperado: sim) | |
| 4.5 | Captura de tela/gravação (Xbox Game Bar, OBS) | Registre se a mira aparece na captura | |

## 5. Editor sem GPU / máquina virtual

| # | Passo | Esperado | Resultado |
|---|-------|----------|-----------|
| 5.1 | Abrir o editor numa VM sem GPU | Abre (WARP/Direct3D 12); lento é aceitável, tela preta não | |
| 5.2 | Aba CS2 Pros e "Minhas capturas" (Steam instalada em outro disco) | Miniaturas carregam; capturas da Steam encontradas | |

## Como reportar

Para cada falha, anexe `%LOCALAPPDATA%\mirax\mirax-overlay.log` (atalhos
registrados, erros) e, se for do atualizador, `instalacao.log` na pasta
`%LOCALAPPDATA%\mirax\updates\` (subpasta da versão). Só depois de os itens 0.x, 1.2,
2.1, 3.x e 4.1 passarem vale remover o "em teste" (README, CHANGELOG e o
texto das notas da release).
