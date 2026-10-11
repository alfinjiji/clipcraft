.DEFAULT_GOAL := help
NPM ?= npm
DEV_ARGS ?=
DOCKER ?= docker
COMPOSE = $(DOCKER) compose
.PHONY: help setup dev build test test-e2e lint typecheck format-check check docker-build docker-up docker-down docker-logs docker-test clean test-tooling docker-build-production docker-test-e2e docker-prepare
help:
	@printf '%s\n' 'ClipCraft developer commands' '  setup                 Locked native npm ci' '  dev                   Native loopback Vite' '  build                 Production artifacts' '  test                  Unit/integration tests' '  test-e2e              Full native development + production browser gates' '  lint                  ESLint, boundaries, formatting' '  typecheck             Strict TypeScript' '  format-check          Source/config formatting' '  check                 Tooling + all native gates, including production E2E' '  test-tooling          Developer tooling invariants' '  docker-build          Build pinned development image' '  docker-up             Start loopback development service and wait for health' '  docker-down           Stop project containers; retain volumes' '  docker-logs           Follow development logs' '  docker-test           Container unit/integration tests' '  docker-build-production Validate static checks/units/build in image' '  docker-test-e2e       Full isolated Chromium dev + production suites' '  clean                 Remove only empty generated directories; retain every file'
setup:
	$(NPM) ci
dev:
	$(NPM) run dev -- $(DEV_ARGS)
build:
	$(NPM) run build
test:
	$(NPM) run test
test-e2e:
	$(NPM) run test:e2e -- --workers=2
	$(NPM) run build
	$(NPM) run test:e2e:production -- --workers=2
lint:
	$(NPM) run lint
typecheck:
	$(NPM) run typecheck
format-check:
	$(NPM) run format:check
	$(NPM) exec -- prettier --check compose.yaml
check:
	node --test tests/tooling/devex.test.mjs
	$(NPM) run typecheck
	$(NPM) run lint
	$(NPM) run test
	$(NPM) run build
	$(NPM) run test:e2e -- --workers=2
	$(NPM) run test:e2e:production -- --workers=2
test-tooling:
	node --test tests/tooling/devex.test.mjs
docker-build:
	$(COMPOSE) build dev
docker-prepare:
	mkdir -p apps/web/node_modules
docker-up: docker-prepare
	$(COMPOSE) up --detach --build --wait dev
docker-down:
	$(COMPOSE) down
docker-logs:
	$(COMPOSE) logs --follow dev
docker-test: docker-prepare
	$(COMPOSE) run --rm --no-deps dev npm run test
docker-build-production:
	$(DOCKER) build --target validation .
docker-test-e2e:
	$(COMPOSE) build browser-tests
	$(COMPOSE) run --rm --no-deps browser-tests sh -c 'npm run test:e2e -- --workers=2 && npm run build && npm run test:e2e:production -- --workers=2'
clean:
	node scripts/clean.mjs
