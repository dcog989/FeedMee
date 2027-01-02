# --- just conventions ---------------------------------------------------------------
# - One runner per repo: no Makefile; scripts stay in package.json/Cargo.toml; CI calls `just`, never the tool underneath.
# - Same recipe names everywhere; add a recipe instead of typing the raw tool.
# - Stages exist where the project has them; a missing stage is exempt, lint and format never.
# - `install` is the only `sudo` recipe. Optional: dev, run, package, clean, update, release.
# - check mirrors CI, lockfiles included (`cargo test --locked`, `bun install --frozen-lockfile`); jobs may narrow it to `just lint` / `just test`.
# - Forwarding recipes are one body line, never the script body; cross-directory work lives here, not in a `package.json` script that `cd`s away.
# - Recipes hold only unguessable knowledge: flags, ordering, env vars, install prefixes, tool versions; not a `cargo build` alias.
# - POSIX `sh` unless fish is needed; no secrets, no network in `check`, no system mutation outside `install`.
# - No recipe installs or downloads tools: call them from PATH; CI pins and installs them.
# - CI jobs that lack a tool narrow `check`, never add an install step to a recipe.
# - Hooks pass file lists to `*-staged` and argument recipes.
# - Edit this header in `~/Projects/.scaffold/template/justfile.jinja` first, then the repos.
# --- end just conventions -----------------------------------------------------------

import? 'format.just'

#----------------------------------------------------------------------
# Verify the repo: lint, format check, types, tests, build and workflows.
default: check

#----------------------------------------------------------------------
# Release binary, without installers.
build:
    bunx tauri build --no-bundle

#----------------------------------------------------------------------
# Full Tauri bundles: AppImage, deb, rpm, NSIS.
bundle:
    bunx tauri build

#----------------------------------------------------------------------
# Print the changelog for a tag (`just changelog v1.2.3`).
changelog at:
    cog changelog --at {{ at }}

#----------------------------------------------------------------------
# Everything a release publishes, plus workflow lint.
check:
    #!/bin/sh
    [ -d node_modules ] || { echo "dependencies are not installed: run 'just init'" >&2; exit 1; }
    just check-release workflows

#----------------------------------------------------------------------
# Rust backend only: rustfmt and clippy.
check-backend:
    cargo fmt --manifest-path src-tauri/Cargo.toml --check
    cargo clippy --locked --manifest-path src-tauri/Cargo.toml --all-targets --all-features -- -D warnings

#----------------------------------------------------------------------
# Biome check over the frontend.
check-frontend:
    bunx biome check .

#----------------------------------------------------------------------
# Lint, format check, types, tests and build.
check-release: lint format-check conventions check-types test build

#----------------------------------------------------------------------
# Svelte type check.
check-types:
    bunx svelte-kit sync
    bunx svelte-check --tsconfig ./tsconfig.json --config ./vite.config.js

#----------------------------------------------------------------------
# Remove build artifacts and dependencies.
clean:
    rm -rf .svelte-kit build coverage .pkg node_modules src-tauri/gen src-tauri/target website/dist website/public/assets

#----------------------------------------------------------------------
# Verify a commit message file, as the commit-msg hook passes it.
commit-check file *args:
    cog verify --file {{ file }} {{ args }}

#----------------------------------------------------------------------
# Verify commit messages in a range (`just commits origin/main..HEAD`).
commits range="origin/main..HEAD":
    cog check {{ range }}

#----------------------------------------------------------------------
# Fail if the conventions header, recipe order or dividers differ.
conventions:
    #!/bin/sh
    set -eu
    head -15 justfile | grep -qx '# --- end just conventions -----------------------------------------------------------' || {
        echo "conventions header missing or moved" >&2
        exit 1
    }
    recipes=$(awk '/^[a-z][a-z0-9-]*( |:)/ { sub(/[ :].*/, ""); if ($0 != "default") print }' justfile)
    printf '%s\n' "$recipes" | LC_ALL=C sort -c || {
        echo "justfile recipes are not sorted" >&2
        exit 1
    }
    [ "$(grep -c '^#----------------------------------------------------------------------$' justfile)" -eq "$(awk '/^[a-z][a-z0-9-]*( |:)/ { sub(/[ :].*/, ""); print }' justfile | wc -l)" ] || {
        echo "every recipe needs one divider" >&2
        exit 1
    }

#----------------------------------------------------------------------
# Frontend coverage report.
coverage:
    bunx vitest run --coverage

#----------------------------------------------------------------------
# Report which tools the recipes need are missing.
doctor:
    #!/bin/sh
    set -u
    missing=0
    for tool in git cog actionlint zizmor bun cargo typos shfmt taplo yamlfmt; do
        if command -v "$tool" >/dev/null 2>&1; then
            printf 'ok      %s\n' "$tool"
        else
            printf 'MISSING %s\n' "$tool"
            missing=1
        fi
    done
    exit "$missing"

#----------------------------------------------------------------------
# Rewrite frontend and Rust formatting.
format: format-config
    bunx biome check --write .
    cargo fmt --manifest-path src-tauri/Cargo.toml

#----------------------------------------------------------------------
# Fail if anything needs formatting.
format-check: format-config-check
    bunx biome format .
    cargo fmt --manifest-path src-tauri/Cargo.toml -- --check

#----------------------------------------------------------------------
# rustfmt over a file list, as the pre-commit hook passes it.
format-rust-staged *files:
    cargo fmt --manifest-path src-tauri/Cargo.toml -- {{ files }}

#----------------------------------------------------------------------
# Biome over a file list, as the pre-commit hook passes it.
format-staged *files:
    bunx biome check --write --no-errors-on-unmatched --files-ignore-unknown=true {{ files }}

#----------------------------------------------------------------------
# Regenerate the Tauri icons from the source SVG, dropping the unused Windows Store assets.
icons:
    #!/bin/sh
    bunx tauri icon assets/feedmee.svg
    rm -rf src-tauri/icons/android src-tauri/icons/ios src-tauri/icons/icon.icns src-tauri/icons/Square*Logo.png src-tauri/icons/StoreLogo.png

#----------------------------------------------------------------------
# Install dependencies from bun.lock and create Cargo.lock.
init:
    bun install
    cargo fetch --manifest-path src-tauri/Cargo.toml

#----------------------------------------------------------------------
# Install the built package with pacman.
install: package
    sudo pacman -U --noconfirm .pkg/*.pkg.tar.zst

#----------------------------------------------------------------------
# Typos, Biome and Clippy lint.
lint:
    typos .
    bunx biome lint .
    cargo clippy --manifest-path src-tauri/Cargo.toml --locked --all-targets --all-features -- -D warnings

#----------------------------------------------------------------------
# typos over a file list, as the pre-commit hook passes it (--force-exclude keeps the _typos.toml exclusions).
lint-typos-staged *files:
    typos --force-exclude {{ files }}

#----------------------------------------------------------------------
# makepkg from PKGBUILD into .pkg/.
package:
    #!/bin/sh
    set -eu
    just build
    mkdir -p .pkg
    rm -f .pkg/*.pkg.tar.zst
    cp PKGBUILD .pkg/
    cd .pkg
    makepkg -f --noconfirm

#----------------------------------------------------------------------
# Bump, commit, tag and push the version from conventional commits.
release:
    cog bump --auto

#----------------------------------------------------------------------
# Tauri dev with hot reload.
run:
    bunx tauri dev

#----------------------------------------------------------------------
# Regenerate the SvelteKit types before a type check.
sync:
    bunx svelte-kit sync

#----------------------------------------------------------------------
# Frontend (Vitest) and Rust test suites.
test:
    bunx vitest run
    cargo test --locked --manifest-path src-tauri/Cargo.toml

#----------------------------------------------------------------------
# Rust backend tests.
test-backend:
    cargo test --locked --manifest-path src-tauri/Cargo.toml

#----------------------------------------------------------------------
# Refresh dependencies to their latest allowed versions.
update:
    bun update --latest
    cargo upgrade --manifest-path src-tauri/Cargo.toml
    cargo update --manifest-path src-tauri/Cargo.toml --verbose

#----------------------------------------------------------------------
# Website dev server (HMR).
website:
    bun run website

#----------------------------------------------------------------------
# Static website into website/dist.
website-build:
    bunx --bun vite build --config website/vite.config.js

#----------------------------------------------------------------------
# Lint workflows with actionlint and zizmor (auditor persona).
workflows:
    actionlint
    zizmor --offline --persona=auditor .github/workflows
