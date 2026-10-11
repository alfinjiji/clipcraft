# Developer setup (native Linux and Docker)

ClipCraft is one local-first browser app. Docker is optional developer tooling: it runs Node/Vite, not a backend or media render service. Browser projects/originals remain in the browser's IndexedDB/OPFS. [Audit and baseline](../implementation/MILESTONE_4_1_AUDIT.md), [troubleshooting](TROUBLESHOOTING.md), [creator plan](../roadmap/CREATOR_FIRST.md).

## Native Linux

1. Install Git, GNU Make and current desktop Chrome. Use Node **24.13.1** and npm **11.8.0**. If using nvm: `nvm install 24.13.1`, `nvm use 24.13.1`, then `npm install --global npm@11.8.0`. Do not disable engine checks. Follow the official Node/nvm installation instructions when those tools are absent.
2. Clone the repository, enter it and check out the approved branch. Run `make setup` (locked `npm ci`).
3. Run `make dev` (or `make dev DEV_ARGS="--port 5175 --strictPort"` for an isolated port); open the printed localhost URL, normally `http://127.0.0.1:5173`. Start with your own imported media and keep original files/manifests backed up. Empty projects contain no demos.
4. For browser tests on Debian/Ubuntu, install development-only FFmpeg/ffprobe (`sudo apt-get install ffmpeg`) and browser dependencies (`npx playwright install --with-deps chromium`). Or select installed Chrome with `PLAYWRIGHT_CHANNEL=chrome`. The app ships no FFmpeg binary.
5. Run `make help`, `make test-tooling`, `make lint`, `make typecheck`, `make test`, `make build`, and `make test-e2e`. Set `CLIPCRAFT_FFMPEG`/`CLIPCRAFT_FFPROBE` if tools are not on PATH. `CLIPCRAFT_E2E_PORT` selects an isolated browser-test origin; dev/production suites run sequentially. Native scripts continue working directly without Make or Docker.

## Docker development

Install Docker Engine with the Compose plugin using [official Linux instructions](https://docs.docker.com/engine/install/); verify `docker version` and `docker compose version`. Docker daemon access is required. Do not automatically change host groups, use privileged containers or mount the Docker socket into the app.

```sh
make docker-build
make docker-up
# Open http://127.0.0.1:5173 in your host desktop browser.
make docker-logs
# Ctrl-C stops following logs; it does not stop the service.
make docker-test
make docker-build-production
make docker-down
```

`docker-up` builds and waits for the actual HTTP health check. The server listens on `0.0.0.0` **inside** its container; the host publication is **127.0.0.1 only**. For an occupied port, run `CLIPCRAFT_DOCKER_PORT=5175 make docker-up` and open that port. To isolate concurrent worktrees, set a distinct `COMPOSE_PROJECT_NAME` for every Docker command. Do not run cleanup against someone else's project name.

The pinned Node base has an immutable multi-platform digest; npm is pinned separately. The development service runs as `node`, UID/GID 1000, with an init process, no extra capabilities, no-new-privileges and process-group signal forwarding. Linux hosts with another UID need write access for generated artifacts in the bind mount; do not recursively chown the repository. Make creates the host workspace-cache mount directory as the invoking user before startup/testing; a separate volume masks its contents to avoid native/container cache mixing. This qualification uses UID 1000. Docker Desktop mounts and alternate host ownership require separate validation.

Source is bind-mounted for Vite HMR. `node_modules` is masked by a dedicated dependency volume, Vite's workspace-local `apps/web/node_modules` cache has its own volume, and npm's download cache has another volume; host and container native modules never mix. Dependencies seed from the built image. A SHA-256 fingerprint covers lockfile/root/workspace manifests, `.npmrc` and `.nvmrc`; changed inputs trigger `npm ci` before starting a command, and failed installs never mark success. Rebuild after runtime/toolchain changes. Cache volumes are retained on ordinary shutdown; they contain dependencies, not browser projects/media. Cache refresh requires network when missing packages are needed.

Production validation is a separate Docker build target that runs typecheck/lint/tooling/unit tests and produces Vite artifacts. It launches no production server and changes no runtime deployment architecture. `.dockerignore` allows known project inputs and excludes dependencies/build output/Git/environment files and common credential directories/key files. Never add credentials to allowed project source.

## Browser/media testing

`make docker-test-e2e` builds the isolated `browser-tests` target, installs **the lockfile's Playwright 1.64.0 Chromium** and development-only FFmpeg, then runs both full suites with two workers and no retries. It does not use the interactive development service or mount a host browser profile. Each test browser's fixture data is ephemeral, and one-off containers are removed afterward. One GiB private shared memory and a four-GiB container memory limit bound the test environment; there is no host IPC/GPU/privileged requirement.

Playwright's test Chromium runs with its normal test launch settings, including disabled browser sandbox. Non-root container execution, dropped capabilities and Docker's default isolation remain; use **owned local fixtures only**, never untrusted external browsing. This is a test environment, not a browser deployment for creators. [Playwright Docker guidance](https://playwright.dev/docs/docker).

Container browser results establish only the recorded headless software environment. Retain native Chrome real-media tests and separate headed/GPU/physical audio qualification. Run `CLIPCRAFT_BASE_URL=http://127.0.0.1:5173 node scripts/smoke-dev.mjs` against a running dev server to verify actual editor startup, source bind-mount HMR and secure-context OPFS access in a fresh host browser. It creates/removes only its own temporary module and touches no existing source file.

Docker does not make a missing native codec available, and input decode support does not imply output encoding support. Unsupported profiles remain blocked; do not weaken assertions or use retries/skips to pass. See [M4 compatibility](../implementation/MILESTONE_4_MEDIA.md) and [M4.1 results](../implementation/MILESTONE_4_1_STATUS.md).

## Make command reference

- `help`: readable command list; `setup`: `npm ci`; `dev`: native `npm run dev`.
- `build`: production build; `test`: unit/integration suite; `test-e2e`: full development suite, build, then full production suite, two workers.
- `lint`: ESLint/boundaries/source formatting; `typecheck`: strict TypeScript; `format-check`: existing source check plus Compose YAML formatting.
- `check`: developer tooling tests and every existing native gate, including production browser tests. Failures stop the sequence and return nonzero.
- `test-tooling`: six Node tests for real-script wrappers, failure propagation, cache invalidation, safe cleanup, signals and version agreement.
- `docker-build`, `docker-up`, `docker-down`, `docker-logs`: build, healthy startup, stop without volume removal, follow logs.
- `docker-test`: container unit/integration suite; `docker-build-production`: isolated static/unit/build validation; `docker-test-e2e`: actual container Chromium dev/production suites.
- `clean`: removes **only empty** known generated directories. Nonempty directories, symlinks, source, untracked files, dependencies, Docker volumes and browser storage remain untouched. It is deliberately not a recursive artifact purge.

GNU Make propagates child failures as a nonzero Make exit status; it does not promise identical numeric exit codes. `NPM` and `DOCKER` can select installed command paths; environment variables flow to their real underlying scripts. Do not pass unknown package-script names or bypass pinned engine checks.
