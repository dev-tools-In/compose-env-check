# compose-env-check

[![CI](https://github.com/dev-tools-In/compose-env-check/actions/workflows/ci.yml/badge.svg)](https://github.com/dev-tools-In/compose-env-check/actions/workflows/ci.yml)

Catch missing Docker Compose variables before a deploy. Get the file, line and variable name for each problem in one run. The Rust CLI runs offline without Docker and leaves values and custom error messages out of its output.

A common trap is setting `TAG` in a service's `env_file` and expecting it to fill in `image: "api:${TAG}"`. Compose expands the image name before it supplies the container environment. An unresolved plain reference can become a blank string. This check exits with code 1 so CI can catch it.

## Install

Download an archive from [GitHub Releases](https://github.com/dev-tools-In/compose-env-check/releases/latest), unpack it and put the executable on your PATH. Or install from the tagged source with stable Rust and Cargo.

```sh
cargo install --locked --git https://github.com/dev-tools-In/compose-env-check --tag v0.1.0
```

## Try it

From a directory containing a Compose file, run `compose-env-check`. To try the bundled [sample](examples/compose.yaml) from a checkout, first run it with no variables.

```sh
compose-env-check --no-shell --no-env-file -f examples/compose.yaml
```

```text
examples/compose.yaml:5: DEMO_PORT is required but unset
examples/compose.yaml:7: DEMO_GREETING is unset and will expand to a blank string
Set variables in the shell or an interpolation env file. A service's env_file only supplies the container.
```

The tag has a default, so it needs no input. Supply the other two variables to pass.

```sh
compose-env-check --no-shell --env-file examples/.env.example -f examples/compose.yaml
```

## Check a pull request

Commit a template with safe sample values. Use `--no-shell` to keep the runner's environment from hiding missing entries. Use `--strict` to catch blanks in plain references too.

```sh
compose-env-check --no-shell --strict --env-file .env.example -f compose.yaml -f compose.prod.yaml
```

| Option | Behavior |
| --- | --- |
| `-f`, `--file PATH` | Check each supplied file independently, before merging. Defaults to the first of `compose.yaml`, `compose.yml`, `docker-compose.yaml`, `docker-compose.yml` in the current directory. |
| `--env-file PATH` | Replace automatic loading of the current directory's `.env`. Repeat to layer files. Later definitions win. Shell variables take precedence, even when empty. |
| `--no-env-file` | Skip automatic `.env` loading. |
| `--no-shell` | Ignore process variables. |
| `--strict` | Flag empty plain references in YAML. Explicit operators retain their normal behavior. |
| `--json` | Print a JSON array of findings, or `[]` on success. |

Exit codes are **0** for a clean check, **1** for findings and **2** for invalid arguments, unreadable files or parse errors. Errors go to stderr. A finding looks like this.

```json
{"file":"compose.yaml","line":5,"variable":"DEMO_PORT","kind":"required_missing"}
```

The four kinds are `missing`, `empty`, `required_missing` and `required_empty`.

## Scope

- Checks YAML values, including list entries. Skips keys and YAML comments. Anchors are checked at their definition. The line points to the scalar's start for multiline values.
- Supports `$VAR`, `${VAR}`, `$$`, nested defaults, required variables and alternatives. Only the selected branch is evaluated. A colon in `:-`, `:?` or `:+` treats empty as unset. Nesting is limited to 64 levels.
- Reads UTF-8 dotenv assignments in order, including optional `export`, comments and quoted values. Single-quoted dotenv values are literal. Unquoted and double-quoted assignments can reference earlier variables. The checker only needs presence and emptiness, so it does not reproduce every escape or special Docker CLI setting.
- Supply all files explicitly for multi-file projects. The checker does not follow `include`, `extends` or service `env_file` paths, infer `COMPOSE_PROJECT_NAME`, evaluate profiles, or check container runtime variables. It does not validate your Compose schema. Use `docker compose config --quiet` alongside it.

See Docker's [interpolation rules](https://docs.docker.com/reference/compose-file/interpolation/) and [variable sources](https://docs.docker.com/compose/how-tos/environment-variables/variable-interpolation/).

## Development

Run `cargo test --locked`, `cargo fmt --check` and `cargo clippy --locked --all-targets -- -D warnings`.

To release, raise `version` in `Cargo.toml`, run `cargo build` to update `Cargo.lock`, and merge to `main`. The CI run on `main` keeps an archive for each platform for 7 days. Download the three archives, write their hashes to `SHA256SUMS`, and attach all four files to a GitHub release with a `vX.Y.Z` tag. Update the tag in the install command above.

Licensed under [MIT](LICENSE).
