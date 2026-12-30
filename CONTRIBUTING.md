# Contributing

Bug reports, ideas and pull requests are welcome.

## Before you open a pull request

```sh
npm run lint
npm run check
npm test
cd src-tauri
cargo fmt --check
cargo clippy --all-targets -- -D warnings
cargo test
```

`npm run format` and `cargo fmt` fix the formatting.

## Where things are

| Folder                        | Content                                                 |
| ----------------------------- | ------------------------------------------------------- |
| `src/pages`, `src/components` | the interface (Svelte)                                  |
| `src/lib`                     | state, calls to Rust, translation                       |
| `src/locales`                 | one file per language                                   |
| `src-tauri/src/sources`       | one module per game source, all with the same interface |
| `src-tauri/src/platform`      | one file per operating system                           |
| `src-tauri/src/library`       | games, collections, pictures                            |
| `src-tauri/src/mods`          | themes, language packs and scripts from users           |
| `src-tauri/migrations`        | database schema                                         |

## Publishing a version

Only for maintainers. The repository needs the secrets `TAURI_SIGNING_PRIVATE_KEY` and `TAURI_SIGNING_PRIVATE_KEY_PASSWORD`.

1. Set the version in `package.json` (with `npm version --no-git-tag-version`) and `src-tauri/Cargo.toml`.
2. Describe it in `CHANGELOG.md`, in English and German. If packages have changed, run `node scripts/licenses.mjs`.
3. Commit, wait until all tests have passed, then push the tag, for example `v1.2.3`.

GitHub Actions then builds and signs everything, checks the signatures and publishes the release. Installed launchers find it from then on.

## Rules

- No fixed text in the code. Every text goes into all files in `src/locales`.
- To add a language, copy `en.json`, name it after the language code and translate it.
- Everything that depends on the operating system belongs in `platform`.
- Never edit a migration that was released. Add a new one.
- Game files, and the files of other launchers, are only ever read.
- No keys, user names, private paths or Steam IDs, not even in test data.
