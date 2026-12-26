# Release day

Everything here is done by the owner. A version on crates.io can be hidden (`cargo yank`) but never
deleted or replaced, and a published name stays taken.

## Names

`weft`, `weft-cli` and `weft-runtime` on crates.io and `weft` on npm belong to other projects, so
every package starts with `weft-ui`. Only the package names differ: the command is `weft`, files are
`.weft`, code says `use weft::...`.

| Package | Folder | What it is |
|---|---|---|
| `weft-ui` | `crates/weft` | what a program depends on; the library is `weft` |
| `weft-ui-cli` | `crates/weft-cli` | the `weft` command |
| `weft-ui-schema`, `-syntax`, `-compiler`, `-codegen`, `-macros`, `-runtime`, `-interp` | `crates/weft-*` | the parts of both |

## Needs the owner

- [x] The repository: https://github.com/adxamjon97/weft, `repository` is set in every package.
- [ ] A look at what the git history shows: publishing the repository publishes it too.
- [ ] An account on crates.io (sign in with GitHub, confirm the e-mail) and an API token with the
      scopes `publish-new` and `publish-update`. The account name is shown as the owner of the packages.
- [ ] For the VS Code extension: a publisher on the Visual Studio Marketplace. The `publisher` in
      `editors/vscode/package.json` has to be its name.
- [ ] The website: where `site/` goes (`.github/workflows/docs.yml` uses GitHub Pages).

## Steps

Do them on Linux or macOS, in a clean checkout: the packages follow symbolic links (licences, `kit`,
`guide`), which a Windows checkout may not have.

1. Choose the version, for example 1.0.0, and set it in `Cargo.toml` twice: `version` in
   `[workspace.package]`, and `version = "=1.0.0"` for each crate in `[workspace.dependencies]`.
   The VS Code extension has its own `version`, in `editors/vscode/package.json`. The `=` matters: the parts call each other's internals and work only together.
2. In `docs/guide/{en,ru,uz}`, remove what is said about the time before the release: search for
   `WEFT_PATH` and `--path crates/weft-cli`. Write the release into `CHANGELOG.md`.
3. `scripts/test.sh` and `cargo deny check` pass; the CI is green on Linux, macOS and Windows.
4. Try the packages without uploading (this also builds each one from its package; a warning means that a
   file is missing in it):

   ```sh
   RUSTFLAGS="-D warnings" cargo publish --workspace --dry-run
   ```

5. Commit, tag `v1.0.0`, push the repository.
6. Upload. Cargo finds the order itself and waits for each package to appear:

   ```sh
   cargo login
   cargo publish --workspace
   ```

   crates.io lets a new account publish about 5 new names at once and then one every 10 minutes.
   When it stops there, wait and go on with the rest, in this order, `cargo publish -p <name>`:
   `weft-ui-schema`, `weft-ui-syntax`, `weft-ui-compiler`, `weft-ui-runtime`, `weft-ui-codegen`,
   `weft-ui-interp`, `weft-ui-macros`, `weft-ui`, `weft-ui-cli`.
7. Check as a stranger would, in an empty folder and without `WEFT_PATH`:

   ```sh
   cargo install weft-ui-cli
   weft new hello && cd hello && cargo run
   ```

8. The tag makes the GitHub release by itself (`.github/workflows/release.yml`): programs for every system, the `.vsix`,
   the text from `CHANGELOG.md`. Upload the `.vsix` to the Marketplace; the website (`weft docs site`).

npm is not needed: nothing of Weft is a JavaScript package. The name `weft-ui` is free there too.
