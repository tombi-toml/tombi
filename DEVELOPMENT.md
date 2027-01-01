# Developer Documentation

## Tool versions

Install [mise](https://mise.jdx.dev/) and run `mise install` from the repository root. The versions of Go, Java, Node.js, pnpm, Python, Rust, uv, and wasm-pack are declared in `mise.toml`. Activate mise in your shell so its shims take precedence over other version managers.

VS Code / Cursor tasks in `.vscode/tasks.json` run Node tooling through `mise exec`, so the `node` / `pnpm` versions from `mise.toml` are used even when Homebrew or another tool also provides them on `PATH`.

## Debug CLI

> [!NOTE]
> The version of the built `tombi` command is `0.0.0-dev`. If you want to execute a specific version, please refer to the [Installation Document](https://tombi-toml.github.io/tombi/docs/installation).

### Use Cargo
```sh
cargo tombi
```

### Use Python
```sh
# Setup Python Environment
uv sync
source .venv/bin/activate

# Build and Run
maturin dev --uv && tombi
```

## Debug VSCode Extension
1. Select `Run and Debug` from the sidebar
2. Select `Run Extension (Debug Build)` from the dropdown
3. Press the green play button ▶️

## Working on the IntelliJ plugin

To get started, open the `editors/intellij` subdirectory in IntelliJ IDEA,
then configure Gradle.

When a pull request is opened, the plugin will be built automatically.
The plugin artifact can then be downloaded from the corresponding workflow run.

### Building the IntelliJ plugin

```shell
$ cd editors/intellij
$ ./gradlew buildPlugin
```

### Running the IntelliJ plugin tests

```shell
$ cd editors/intellij
$ ./gradlew check
```

### IntelliJ plugin development resources

* [IntelliJ Platform SDK Documentation](https://plugins.jetbrains.com/docs/intellij/welcome.html)
* [JetBrains Marketplace Documentation](https://plugins.jetbrains.com/docs/marketplace/discover-jetbrains-marketplace.html)
* [InteliJ Platform Explorer](https://plugins.jetbrains.com/intellij-platform-explorer/extensions)

## Build Tombi JSON Schemas

```sh
cargo xtask codegen jsonschema
```

## Rust tests

The easiest way to test a specific test case is to run the code action of the specific test case with [VSCode Rust Analyzer](https://marketplace.visualstudio.com/items?itemName=rust-lang.rust-analyzer).

When running with Cargo nextest, run `RUST_LOG=trace cargo nextest run -- $TEST_NAME` to output detailed logs.

## toml-test

To test if it passes [toml-test](https://github.com/toml-lang/toml-test), run the following.

```sh
# Please first install toml-test
go install github.com/toml-lang/toml-test/v2/cmd/toml-test@latest

# Run the toml-test
cargo xtask toml-test
```

## Check Performance

```sh
cargo tombi-flamegraph format
# Open the flamegraph in a browser or using a platform-specific command:
# macOS: open .tmp/flamegraph.svg
# Linux: xdg-open .tmp/flamegraph.svg
# Alternatively, manually open the file in your web browser.
```
