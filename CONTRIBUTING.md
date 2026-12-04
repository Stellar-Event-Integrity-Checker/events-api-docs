# Contributing

Thank you for helping! In this repository, **contributors only change files
in `docs/`**. The `api/` folder (and the Dockerfile and CI) are maintained by
the core team: pull requests that touch them will be closed, and there are no
contributor issues for the API. Found an API bug? Open an issue describing
it, without a patch.

## What to work on

- Fix anything wrong or unclear in the docs.
- Add a worked example to [finding-types.md](docs/finding-types.md) or
  [verify-your-indexer.md](docs/verify-your-indexer.md).
- **Add or update a row in [rpc-providers.md](docs/rpc-providers.md)** after
  running a check against a provider. This is the easiest first
  contribution, and the steps are in that file.
- Answer a question you had in [faq.md](docs/faq.md).

## Rules for docs

1. **Real content only.** Every command must run as written, every number
   must come from a real run or a cited source. No placeholders, no "TBD".
2. **Cite sources** for facts about Stellar (protocol, RPC behaviour,
   incidents) with a link, preferably to
   [developers.stellar.org](https://developers.stellar.org),
   [stellar.org/blog](https://stellar.org/blog) or the
   [stellar-protocol](https://github.com/stellar/stellar-protocol) repository.
3. **Plain Markdown.** Standard GitHub-flavoured Markdown, relative links
   between pages (`[FAQ](faq.md)`), one sentence per idea.
4. **Write for beginners.** Explain a term the first time you use it.
5. **Keep examples consistent** with the API: error codes and field names
   must match [api-reference.md](docs/api-reference.md).

CI checks that links between docs pages are not broken.

## Pull requests

- One topic per pull request, with a
  [conventional commit](https://www.conventionalcommits.org/) title such as
  `docs: add Gateway mainnet verification`.
- Say how you verified what you wrote (the command you ran, the source you
  read).
- Keep changes inside `docs/`.

## Code of conduct

Be kind and assume good intent. Review comments are about the text, not the
person.
