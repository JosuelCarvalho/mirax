# Contribuindo com o Mirax

Obrigado pelo interesse! Leia antes a [arquitetura](ARCHITECTURE.md).

## Antes de abrir um PR

```sh
cargo fmt --all
cargo clippy --workspace --all-targets -- -D warnings
cargo test --workspace
```

A CI roda exatamente esses três passos.

## Convenções

- **Idioma**: comentários, documentação, mensagens de erro e textos da
  interface em **português do Brasil**. Identificadores de código em inglês.
- **Regra de dependência**: `domain` ← `application` ← `infrastructure` ←
  binários. O domínio não ganha dependências externas; a aplicação só conhece
  o domínio e as próprias portas.
- **Tipos de infraestrutura só nas raízes de composição** (`main.rs` de
  `mirax-editor` e `mirax-overlay`). O restante do código recebe
  `Arc<dyn Porta>`.
- **Um caso de uso por `struct`**; portas pequenas (poucos métodos).
- **Novo estilo de mira**: siga os 3 passos em
  [ARCHITECTURE.md](ARCHITECTURE.md#o--abertofechado).
- **Formato em disco**: mudanças nos DTOs devem ser compatíveis com arquivos
  antigos (`#[serde(default)]`). Mudanças incompatíveis incrementam
  `FORMAT_VERSION`.
- **Testes por camada**:
  - domínio — testes unitários puros (geometria, limites, estilos);
  - aplicação — casos de uso com os fakes em memória (`use_cases/fakes.rs`);
  - infraestrutura — ida e volta (roundtrip) de JSON/códigos em diretórios
    temporários;
  - binários — mantenha a lógica fina; o que for testável deve morar nas
    camadas internas.

## Commits

Use [Conventional Commits](https://www.conventionalcommits.org/pt-br/),
com a descrição em português e no imperativo:

```
feat(domain): adiciona estilo hexágono
fix(overlay): corrige centralização com escala fracionária
docs: explica atalho no KDE
refactor(app): extrai validação de nome de preset
test(infra): cobre arquivo de estado corrompido
chore(ci): atualiza toolchain
```

Commits pequenos e focados; um assunto por commit.

## Licença das contribuições

O Mirax é distribuído sob a [PolyForm Noncommercial License 1.0.0](../LICENSE).
Ao enviar uma contribuição (pull request, patch, issue com código etc.), você
declara que tem o direito de enviá-la e concorda que ela seja licenciada sob
esses mesmos termos. Você também concede ao autor do projeto (JosuelCarvalho)
uma licença perpétua, mundial, gratuita e irrevogável para usar, modificar,
sublicenciar e relicenciar a sua contribuição sob quaisquer outros termos —
inclusive comerciais —, para que o projeto possa ser licenciado de outra forma
no futuro.
