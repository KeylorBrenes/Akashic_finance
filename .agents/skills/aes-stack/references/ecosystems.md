# Recipes per ecosystem (starting points, not truth)

Adapt each one to the project: the folder, the scripts it really has, its versions. Each row gives the setup (for the action), validate (for `stack_validate`), audit (for `<eco>_audit`, which receives the ecosystem's files), the tools for `TOOLS`, and where inline unit tests start (`AES_INLINE_TESTS_RE`, a CI variable) when the language has them.

| Ecosystem | Setup (action) | Validate | Audit | TOOLS | Inline tests |
|---|---|---|---|---|---|
| npm | `actions/setup-node@v7` (`node-version-file: .nvmrc` if there is one) | `npm ci`, then **the scripts that exist and you require**: `npm run lint`, `typecheck`, `test`, `build` | `npm audit --prefix <dir> --audit-level=$AES_AUDIT_LEVEL` per lockfile | `node npm` | — |
| pnpm | `pnpm/action-setup@v4` + setup-node with `cache: pnpm` | `pnpm install --frozen-lockfile`, then the scripts | `pnpm audit --audit-level $AES_AUDIT_LEVEL` in the lockfile's folder | `node pnpm` | — |
| yarn | setup-node with `cache: yarn` (`corepack enable` for Yarn ≥ 2) | `yarn install --immutable`, then the scripts | `yarn npm audit --severity $AES_AUDIT_LEVEL` (Berry) or `yarn audit --level $AES_AUDIT_LEVEL` (v1) | `node yarn` | — |
| cargo | `dtolnay/rust-toolchain@stable` (`components: clippy, rustfmt`), `Swatinem/rust-cache@v2`, `taiki-e/install-action@v2` (`tool: cargo-audit`) | `cargo fmt --check`, `cargo clippy --all-targets --locked -- -D warnings`, `cargo test --locked` (with `--manifest-path` if it is in a folder) | `cargo audit --file <Cargo.lock>` per lockfile | `cargo cargo-audit` | `^[[:space:]]*#\[cfg\(test\)\]` (the default) |
| nuget (.NET) | `actions/setup-dotnet@v6` | `dotnet restore`, `dotnet build -warnaserror`, `dotnet test` | `dotnet list <sln> package --vulnerable --include-transitive`: it fails if the output says it has vulnerable packages (the command itself exits 0) | `dotnet` | — |
| pip (Python) | `actions/setup-python@v6` (+ `astral-sh/setup-uv` with uv) | `pip install -r …` or `uv sync --frozen`; `ruff check`, `mypy` if used, `pytest` | `pip-audit -r <requirements>` or `uv export … \| pip-audit -r /dev/stdin` | `python pip-audit` (+ `uv`) | — (doctests: not counted) |
| bundler (Ruby) | `ruby/setup-ruby@v1` (`bundler-cache: true`) | `bundle exec rubocop`, `bundle exec rspec` (or `rails test`) | `bundle exec bundle-audit check --update` (add the `bundler-audit` gem) | `ruby bundle` | — |
| go | `actions/setup-go@v6` | `go vet ./...`, `gofmt -l .` must print nothing, `go test ./...` | `govulncheck ./...` (`go install golang.org/x/vuln/cmd/govulncheck@latest`, or pinned) | `go govulncheck` | — (Go keeps them in `_test.go`) |
| composer (PHP) | `shivammathur/setup-php@v2` | `composer install`, `vendor/bin/phpstan`, `vendor/bin/phpunit` | `composer audit` | `php composer` | — |
| gradle (Android, Kotlin, Java) | `actions/setup-java@v5` + `gradle/actions/setup-gradle@v4` | `./gradlew lint test` (Android: `assembleDebug`) | the OWASP dependency-check plugin (`./gradlew dependencyCheckAnalyze`), with `failBuildOnCVSS` at the project's level | `java` (the wrapper is versioned) | — |
| maven | `actions/setup-java@v5` with `cache: maven` | `mvn -B verify` | `mvn -B org.owasp:dependency-check-maven:check` | `java mvn` | — |
| cocoapods (iOS) | `macos-latest` runner, `ruby/setup-ruby@v1`, `pod install` | `xcodebuild … test` | no standard auditor: the project's decision (for example a review of `Podfile.lock` with OSV, `osv-scanner --lockfile Podfile.lock`) | `pod xcodebuild` (+ `osv-scanner`) | — |
| swiftpm | `macos-latest` (Xcode included) | `swift build`, `swift test` | `osv-scanner --lockfile Package.resolved` | `swift osv-scanner` | — |
| pub (Dart, Flutter) | `subosito/flutter-action@v2` | `flutter analyze`, `flutter test` | `osv-scanner --lockfile pubspec.lock` | `flutter osv-scanner` | — |
| hex (Elixir) | `erlef/setup-beam@v1` | `mix format --check-formatted`, `mix credo`, `mix test` | `mix deps.audit` (`mix_audit`) | `mix` | — |
| conan, vcpkg (C, C++) | the compiler's setup + the package manager | `cmake --build`, `ctest` | `osv-scanner` on the lockfile, or the project's decision | `cmake` (+ `osv-scanner`) | — |

**Languages without a package manager** (assembly, plain C, SQL, shell): they are declared in `LANGUAGES`, and `stack_validate` must check them, for example:
- assembly: assemble with `nasm` and run its tests;
- shell: `shellcheck`;
- SQL: the migrations are applied by the server's tests, or with a linter such as `sqlfluff`.

If there is honestly nothing to check (a handful of SQL migrations that the server's tests apply), say so in a comment in `stack_validate`, naming the step that covers it.

**Desktop apps** (2.14.0, 05 §11). The language's recipe covers validate and audit; the interface needs a driver for the manual test and the acceptance tests, named in the stack's ADR and wrapped as `AES_UI_DRIVER`:
- **A web view (Tauri, Electron):** WebDriver. Tauri uses `tauri-driver` (Windows and Linux; on Linux with `webkit2gtk-driver`). Electron uses Playwright's Electron support. The page inside is tested like a web page.
- **A native Rust toolkit:** egui uses `egui_kittest` (AccessKit, with screenshots through its snapshot feature). Slint has its testing backend. iced has its own simulator. The tests drive the real app's view, without a window.
- **Any other toolkit:** the platform's accessibility API (AT-SPI on Linux, UI Automation on Windows, Accessibility on macOS). The app has to expose names and roles; that is also what accessibility needs.
- **CI on Linux:** `xvfb-run` (package `xvfb`) when the driver needs a display. A screenshot is evidence only on a real or virtual display.

**React Native / Expo:**
- JavaScript side: `npm`/`yarn`/`pnpm` + `typescript`, with `expo lint`, `tsc --noEmit`, `jest`.
- If `ios/` and `android/` are committed (bare workflow): `cocoapods` and `gradle`, with their own setup on `macos-latest` and `ubuntu-latest`.
- With Expo's managed workflow (no native folders in the repository), only the JavaScript side.

**OSV-Scanner** (`google/osv-scanner`) reads most lockfiles, so it is the fallback auditor for an ecosystem without its own: `osv-scanner --lockfile <file>` (pinned version, installed in the action).


## `stack_task`: what a task's change can break (2.25.0)

| Ecosystem | How to find the parts and what depends on them |
|---|---|
| cargo | `bash ci/aes-crates.sh "$1"` (AES's): it prints `-p <crate>…`, `all` or nothing. Then `cargo clippy $crates --all-targets --locked -- -D warnings` and `cargo test $crates --locked`. `aes-update.sh` writes it for you |
| npm, pnpm, yarn (workspaces) | `npx turbo run lint test --filter="...[$1]"`, `npx nx affected -t lint test --base="$1"` or `pnpm --filter "...[$1]" test`: the dots before the bracket add the dependents. A single package: its lint and `npx vitest run --changed "$1"` (or `npx jest --changedSince="$1"`) |
| nuget (.NET) | the test projects whose `ProjectReference` closure has a changed project: `dotnet-affected --from "$1"` (a tool with a pinned version), or `dotnet test` on each |
| go | `go list -f '{{.ImportPath}} {{join .Deps " "}}' ./...` gives the packages that depend on the changed ones; `go test` caches the rest, so `go vet ./... && go test ./...` is often enough |
| gradle, maven | `./gradlew :<module>:check` plus the modules that depend on it (`buildDependents`); `mvn -B verify -pl <module> -amd` |
| pip, bundler, composer, hex | one part: the whole suite. Several packages in one repository: each changed one, and those that install it by path |

The structure is the seed's (`ci/stack.sh`): the changed files without the documents, nothing if none is left, `stack_validate` if one belongs to no known part.

## Rules that make mistakes impossible, and property-based tests (2.6)

The level-1 principles that can be a rule (AES 10 §7) go to the linter, with a message that names the root fix. The property tool covers 05 §3.1.

| Ecosystem / language | Boundaries between layers (forbidden imports) | APIs the project bans | Property-based tests |
|---|---|---|---|
| TypeScript / JavaScript | `dependency-cruiser` (`forbidden` rules), or ESLint `import/no-restricted-paths` | ESLint `no-restricted-syntax` / `no-restricted-imports` / `no-restricted-globals` with a `message` (e.g. React's `useEffect` outside the framework's hooks, raw `setTimeout` in components) | `fast-check` (with Vitest or Jest) |
| Rust | the crate's module visibility (`pub(crate)`), or split into crates; a check of `use` paths in `stack_validate` | `clippy.toml` `disallowed-methods` / `disallowed-types` with a `reason` (e.g. `std::time::SystemTime::now` in domain code), `#![deny(clippy::unwrap_used)]` | `proptest` |
| .NET | `NetArchTest` / `ArchUnitNET` in the tests | `BannedApiAnalyzers` (`BannedSymbols.txt`) | `FsCheck` (`CsCheck`) |
| Python | `import-linter` contracts | `ruff` `flake8-tidy-imports` `banned-api` with a message | `hypothesis` |
| Ruby | `packwerk` | `rubocop` custom cops / `Style/…` disables with a reason | `rantly`, `prop_check` |
| Go | `go-arch-lint`, or `depguard` (golangci-lint) | `forbidigo` (golangci-lint) | `testing/quick`, `rapid` |
| Java / Kotlin | `ArchUnit` | `forbiddenapis`, Detekt `ForbiddenMethodCall` | `jqwik`, `kotest` property |
| PHP | `deptrac` | PHPStan `disallowed-calls` | `eris` |
| Elixir | `boundary` | Credo custom checks | `stream_data` |
| Dart / Flutter | `import_lint` / custom lints | `custom_lint` | `glados` |
| C / C++ | the build's targets and visibility | `clang-tidy` checks, `-Werror` | `rapidcheck` |
