# AGENTS.md

Guidance for coding agents working on `java-analyzer`, a Java language server and
analysis engine written in Rust. Read this before changing code; it captures the
conventions and the review expectations that are easy to miss.

## Layout

The workspace is layered, lowest first:

`base-db` -> `parser` / `syntax` -> `hir-def` -> `hir-ty` -> `hir` -> `ide-db` ->
`ide` -> `ide-completion` / `ide-diagnostics` -> `java-analyzer` (the LSP binary).

`classfile`, `project-model`, `vfs`, `dap`, `decompiler`, `evals`, `test-fixture` and
`xtask` support those layers. `docs/architecture.md` describes the design,
`docs/editors.md` the wire protocol, `docs/limitations.md` the known gaps. Keep
dependencies pointing downwards; lower crates must not depend on higher ones.

## Checks

Run these before pushing; CI (`.github/workflows/ci.yml`) runs the same with
`RUSTFLAGS=-D warnings`:

```sh
cargo test --workspace
cargo test -p ide                 # focused: analysis, refactorings
cargo test -p java-analyzer       # focused: LSP protocol
RUSTFLAGS="-D warnings" cargo clippy --workspace --all-targets
cargo fmt --all --check
cargo xtask codegen --check       # after touching crates/syntax/ast.def
cargo bench --workspace --no-run  # CI compiles benchmarks
```

Scenarios/evaluations (needs a JDK; CI uses JDK 25):

```sh
cargo run -q -p evals -- scenarios --filter <substring>
cargo run -q -p evals -- javac
```

Local JDKs older than CI's can fail language-level and preview-pattern scenarios.
Before blaming your change, run the same filter on the parent commit; if it fails
there too, it is environmental.

### JDK source false-positive check (before every PR)

Unit tests and scenarios do not catch most false positives from analysis or
diagnostics changes. Before opening a PR, run the error-level diagnostics over
the JDK 25 sources and compare the count with `main` (currently 0 errors):

```sh
unzip -q "$JAVA_HOME/lib/src.zip" -d /tmp/jdk-src
cargo run -q -p evals -- project /tmp/jdk-src --max-errors 0
```

Use a clean `main` checkout for the baseline. If the count differs, investigate
the new errors rather than only adjusting `--max-errors`. Include the before/after
counts in the PR body. A docs-only change that cannot affect analysis may state
in the PR body that this check was skipped.

## Conventions

- Comments and most code documentation are in Chinese; keep that style. Public
  docs under `docs/` and `evals/README.md` are in English.
- Every user-facing message must exist in both languages through
  `base_db::trs!("中文", "English")` (no arguments) or `base_db::tr!` (with `{}`
  arguments). Never hard-code a single-language message. Tests often accept either
  language, e.g. `m.contains("覆写") || m.contains("dispatch")`.
- Run `cargo fmt --all` after editing; do not reformat unrelated code.
- Do not chase pre-existing warnings (the workspace manifest warns about
  `la-arena`, `text-size` and `rust-version`; `project-model` has an unused
  `anyhow` dependency).
- Remotes: `origin` is read-only upstream (`l0ng-ai/java-analyzer`); push to `fork`
  (`akbar1214/java-analyzer`). PRs target `main` upstream.
- Use one worktree per task. Do not remove or repurpose worktrees you did not
  create; several sessions work in parallel.

## Tests

Three levels, all expected for non-trivial changes:

1. **Unit/fixture tests** in `crates/ide/src/*_tests.rs` (and crate-local tests).
   `test_fixture::fixture` builds a virtual project from `//- /path` sections and
   bundles a minimal `minicore` (no real JDK). Put `$0` at the cursor or use
   `at(&fx, "needle")`. Assert on the *applied* edit text, not just that an edit
   exists.
2. **Protocol tests** in `crates/java-analyzer/src/tests.rs`. They start the server
   in-process (`TempProject`, `Client`), speak real LSP JSON, and use
   `position_of(text, needle, nth, delta)`. Assert exact result shapes (for
   `Location`, exactly `uri` and `range`). Call `client.shutdown()`. These tests do
   not use the JDK, so declare any helper interface in the project sources.
3. **Eval scenarios** in `evals/scenarios/<category>/*.java`. Use them for semantic
   coverage that benefits from real javac (Lombok, libraries, language levels).
   Markers are `/*@name*/`; expectations are `//? ...` lines. `lib:` puts a file in
   a dependency jar, `open` attaches it as dependency source. Document a new
   directive in `evals/README.md` and the module docs in
   `crates/evals/src/scenario.rs`.

For refactorings, substring assertions are not enough. Apply the edit, then check
that the resulting code compiles with `javac` and behaves the same before and after
(run a small `main`). The review of #135 found silent miscompiles this way:
shadowed names, anonymous/local classes, access rules, inherited clashes and
generic overrides. Add a test that pins the full rewritten output for every fix.

When a test is meant to prove behavior is unchanged, run it against the parent
commit as well (in a scratch worktree) before claiming it is a regression test.

## Adding a custom LSP request

Follow the existing pattern (`move`, `extractInterface`, `findUsages`):

1. Types and the `lsp_types::request::Request` impl in
   `crates/java-analyzer/src/lsp_ext.rs` (`serde(rename_all = "camelCase")`; use
   `Option<T>` as the result when "no symbol here" should serialize to `null`).
2. Handler in `crates/java-analyzer/src/handlers.rs`; use the `position(...)`
   helper and cache the `Doc` per file when mapping many ranges.
3. Dispatch in `crates/java-analyzer/src/global_state.rs`
   (`.on::<lsp_ext::X>(Tier::Normal, handlers::x)`).
4. Advertise the method in `capabilities.experimental` in
   `crates/java-analyzer/src/main.rs`.
5. Add it to the expected capability list in `Client::start` in
   `crates/java-analyzer/src/tests.rs`.
6. Document the request in `docs/editors.md`.

Never change the behavior of standard requests (`textDocument/references`,
`rename`, diagnostics) to support an extension. Add a custom request instead, and
pin the standard request's output with a protocol test if internals it uses change.

## Refactoring and analysis rules

- Requests are stateless: recompute edits from the current text; never rely on an
  earlier Info request. `move`/`extractInterface` recompute from the position.
- Localize refusal reasons. A refusal is better than an edit that compiles but
  changes behavior; a call site that cannot be rewritten safely becomes a warning
  with a location, not a wrong rewrite.
- Access rules matter (JLS 6.6.2.1): from outside the declaring package, a
  protected instance member may only be reached through the accessing class or a
  subtype (`hir::is_accessible_via` models this). Private members are not
  inherited; package-private members are inherited only within the package;
  interface members are implicitly public and cannot be `protected`/`final`, and a
  non-private interface method with a body is `default`.
- When a rewrite drops a receiver (`b.field` -> `field`), check for parameters,
  locals, lambda/catch parameters and the new origin parameter with the same name;
  qualify with `this.` when needed. Name a new parameter around inherited fields of
  the target too.
- `this` inside an anonymous class is that class's instance; the enclosing
  instance is `Outer.this`. Local classes do not see enclosing instance members by
  simple name. Call sites inside such types need the right `this`.
- Compare overrides through supertype type arguments
  (`ide_db::overrides::overridden_methods`), not erased names: implementing
  `Visitor<B>` overrides `visit(B)`. Clash checks must include inherited methods
  (`hir::lookup_methods`) and compare `Ty` erasures with
  `ide_db::overrides::same_ty`, not rendered strings (qualified vs simple names
  differ across packages).
- Do not refuse shapes that worked before. If you add a refusal, add a test for it
  and note it in `docs/limitations.md`.
- Fields and Lombok accessors are one group (`accessor_group`); keep the field last
  so a record accessor call keeps the more specific accessor on dedup.
  `find_all_refs` sorts and dedups by `(file, range)`; the `references` handler
  only reads `file_id` and `range`, so metadata changes stay off the wire.

## Reviews and PRs

Review feedback on this repo is concrete and test-driven. Expect to be asked for:

- A test per fix, asserting the moved/edited output, plus a javac check.
- Proof that standard LSP output did not change when internals did.
- Restored tests if a rebase dropped any (`git diff main -- '*tests.rs'` should not
  delete tests).
- Precise access, override, shadowing and clash handling, including `Object`
  methods, generic supertypes and cross-package cases.
- Scoped PRs: keep internal classification separate from wire changes; stack a
  follow-up on top when the base branch exists only in the fork (open it against
  `main` and say "stacked on #X, review commit Y until it merges").
- A PR body listing the protocol shape, eval cases and the checks you ran.
- The JDK source false-positive check above, with the before/after error counts in
  the PR body (or a note that the PR is docs-only and cannot affect analysis).

Keep commit SHAs that are referenced in issues stable unless asked to rebase;
rebase onto latest `main` before marking a PR ready when asked.
