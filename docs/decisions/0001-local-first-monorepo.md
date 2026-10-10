# ADR 0001: Local-first modular monorepo

Status: accepted by owner for M1 implementation. Date: 2026-10-10.

## Context

A solo developer needs an extensible editor without service overhead. The repository contains only README and no architecture to preserve. Basic editing must run locally and no paid infrastructure is authorized.

## Decision

Use React/strict TypeScript/Vite/Tailwind/Zustand with npm workspaces. Keep one web application and four responsibility-based packages as they gain implementations: schema, core, media-engine and rendering. Domain logic has no React dependency; browser resources stay behind adapters. Timeline UI stays in the app initially. No framework or package is scaffolded in M0.

## Alternatives

A single app with all logic mixed into React is initially simpler but makes domain/media testing and rendering reuse difficult. A large monorepo with timeline/shared packages and orchestration tools adds early maintenance without consumers. A mandatory Laravel/cloud app conflicts with local/offline requirements. Desktop-native first expands packaging effort and changes the browser product scope.

## Consequences and revisit gate

Package exports and dependency rules require discipline but enable isolated tests and future services. npm tooling avoids an extra orchestrator until build caching/scale warrants it. React/Zustand must not become duplicate sources of persisted state. M1 verifies tool versions/licenses and build/test ergonomics; revisit package splitting only with measured coupling or reuse.
