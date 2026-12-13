# Windows: assinatura de código e distribuição

Este documento explica como assinar os pacotes do Windows e como publicar o
Mirax no winget. A assinatura é **opcional**: sem certificado a CI continua
gerando os mesmos pacotes, só que sem assinatura (o SmartScreen avisa na
primeira execução).

## O que já está pronto no repositório

- `packaging/windows/package.ps1` assina, se a variável de ambiente
  `MIRAX_SIGN_THUMBPRINT` existir: `mirax.exe`, `mirax-overlay.exe` (antes de
  entrarem no `.zip` e no instalador), o instalador `setup.exe` e o
  desinstalador `unins000.exe` (o Inno Setup assina os dois). Usa o
  `signtool` do Windows SDK, SHA-256 e carimbo de data/hora (padrão
  `http://timestamp.digicert.com`; troque com `MIRAX_SIGN_TIMESTAMP_URL`).
- `.github/workflows/release.yml` (job `windows`) liga isso sozinho **se** os
  dois secrets abaixo existirem; confere `Get-AuthenticodeSignature` (status
  `Valid`) nos três arquivos e falha se a assinatura estiver inválida. Sem os
  secrets, o passo vira um aviso e nada quebra.
- O `SHA256SUMS` é calculado **depois** da assinatura (o hash vale para o
  arquivo assinado).

Secrets do repositório (Settings › Secrets and variables › Actions):

| Secret                        | Conteúdo                                         |
|-------------------------------|--------------------------------------------------|
| `WINDOWS_SIGN_PFX_BASE64`     | o certificado `.pfx` codificado em base64        |
| `WINDOWS_SIGN_PFX_PASSWORD`   | a senha do `.pfx`                                |

Gerar o base64 (PowerShell):
`[Convert]::ToBase64String([IO.File]::ReadAllBytes('mirax.pfx')) | Set-Clipboard`
(Linux: `base64 -w0 mirax.pfx`).

## Como obter um certificado (decisão sua)

Nada aqui foi comprado nem testado: a CI só está preparada.

1. **Certificado de assinatura de código de uma CA comercial (OV ou EV).**
   Desde 2023 as CAs são obrigadas a emitir a chave privada em hardware
   (token USB ou HSM em nuvem): **não é mais comum receber um `.pfx`
   exportável**. O fluxo por `.pfx` acima só serve se a CA (ou revendedor)
   entregar um `.pfx`; com token físico a assinatura teria de rodar na sua
   máquina, não no GitHub Actions. Confirme com a CA antes de comprar.
2. **Serviço de assinatura em nuvem da Microsoft (Azure Trusted Signing /
   "Artifact Signing", nome sujeito a mudança).** A chave fica na Microsoft e
   a CI assina por uma action oficial, sem `.pfx`. Exige conta Azure, validação
   de identidade e que o seu país/tipo de conta seja elegível — verifique a
   disponibilidade atual. Usar isto exige trocar o passo "Certificado de
   assinatura" do `release.yml` e o `Invoke-Sign` do `package.ps1`.
3. **SignPath Foundation** (assinatura gratuita para projetos de código
   aberto). **Ressalva honesta:** o Mirax usa a *PolyForm Noncommercial
   1.0.0*, que **não é uma licença de código aberto aprovada pela OSI**
   (restringe o uso comercial). O programa da SignPath Foundation exige uma
   licença OSI; portanto o Mirax, como está, provavelmente **não é
   elegível**. Só mudando a licença (decisão de projeto, com implicações para
   quem já usa) ou obtendo uma exceção por escrito da SignPath. Não conte com
   esta opção sem confirmar com eles.
4. **Certificado autoassinado** — só serve para testar o fluxo (`New-SelfSignedCertificate
   -Type CodeSigningCert`); o Windows não confia nele e o SmartScreen continua
   avisando. Com ele a verificação `Valid` da CI falharia (raiz não confiável).

Sobre o SmartScreen: assinar identifica o editor, mas a reputação ("sem
aviso") se constrói com o tempo e downloads, mesmo com certificado EV; não
espere que o aviso desapareça na primeira release assinada.

### Testar a assinatura localmente (no Windows)

```powershell
# com um certificado já importado em Cert:\CurrentUser\My
$env:MIRAX_SIGN_THUMBPRINT = '<SHA-1 do certificado>'
pwsh packaging/windows/package.ps1
Get-AuthenticodeSignature dist\mirax-*-setup.exe, target\release\mirax.exe
```

## Atualização automática e assinatura

O atualizador do app confere o SHA-256 do `setup.exe` contra o `SHA256SUMS`
**da mesma release**. Isso detecta download corrompido, mas não autenticidade
(quem controlasse a release trocaria os dois). Depois que houver certificado,
vale o atualizador também exigir assinatura Authenticode válida do mesmo
editor (`WinVerifyTrust`) antes de executar o instalador — não implementado
aqui por não ser verificável sem uma máquina Windows e um certificado.

## winget

O instalador é Inno Setup por usuário, que o winget suporta direto
(`InstallerType: inno`, instalação silenciosa sem administrador). Foi mantido
o Inno Setup, em vez de criar um MSI, porque o atualizador do app depende dele
(reconhece `unins000.exe`, usa `/VERYSILENT`) e um segundo instalador
duplicaria a manutenção sem ganho para o winget.

Modelos: `packaging/winget/`. Para uma release já publicada:

```sh
scripts/winget-manifests.sh 0.1.5          # baixa o SHA256SUMS da release v0.1.5
# ou, sem rede:  scripts/winget-manifests.sh 0.1.5 --sums ./SHA256SUMS --date 2026-12-20
```

Gera `dist/winget/<versão>/` com os três YAMLs (versão, URL, data e SHA-256
preenchidos). Depois, no Windows:

```powershell
winget validate --manifest dist\winget\0.1.5
winget settings --enable LocalManifestFiles
winget install --manifest dist\winget\0.1.5      # teste de instalação real
```

e envie para o repositório `microsoft/winget-pkgs` (fork + PR com os arquivos
em `manifests/j/JosuelCarvalho/Mirax/<versão>/`; ou `wingetcreate submit`). O
processo de moderação deles pode questionar a licença: a PolyForm
Noncommercial é aceita como texto de licença, mas não é OSI. A lista de
checagem para cada release está acima; o preenchimento do hash é o único passo
que muda.
