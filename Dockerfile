# syntax=docker/dockerfile:1
FROM node:24.13.1-bookworm-slim@sha256:a81a03dd965b4052269a57fac857004022b522a4bf06e7a739e25e18bce45af2 AS dependencies
RUN npm install --global npm@11.8.0
WORKDIR /workspace
RUN chown node:node /workspace && mkdir -p /home/node/.npm && chown node:node /home/node/.npm
USER node
COPY --chown=node:node package.json package-lock.json .npmrc .nvmrc ./
COPY --chown=node:node apps/web/package.json ./apps/web/
COPY --chown=node:node packages/project-schema/package.json ./packages/project-schema/
COPY --chown=node:node packages/editor-core/package.json ./packages/editor-core/
COPY --chown=node:node packages/media-engine/package.json ./packages/media-engine/
COPY --chown=node:node packages/rendering/package.json ./packages/rendering/
RUN --mount=type=cache,target=/home/node/.npm,uid=1000,gid=1000 npm ci

FROM dependencies AS developer-base
USER root
RUN apt-get update && apt-get install --yes --no-install-recommends make ca-certificates \
    && rm -rf /var/lib/apt/lists/*
USER node

FROM developer-base AS source
COPY --chown=node:node . .
RUN node scripts/docker-deps.mjs --mark && mkdir -p apps/web/node_modules
ENTRYPOINT ["node", "scripts/docker-entrypoint.mjs"]

# Validate built artifacts without introducing a production server.
FROM source AS validation
RUN npm run typecheck && npm run lint && node --test tests/tooling/devex.test.mjs && npm run test && npm run build

FROM dependencies AS browser-dependencies
USER root
ENV PLAYWRIGHT_BROWSERS_PATH=/opt/playwright
RUN apt-get update && apt-get install --yes --no-install-recommends ffmpeg ca-certificates \
    && npx playwright install --with-deps chromium \
    && rm -rf /var/lib/apt/lists/*
USER node

FROM browser-dependencies AS browser-tests
COPY --chown=node:node . .
RUN node scripts/docker-deps.mjs --mark
ENTRYPOINT ["node", "scripts/docker-entrypoint.mjs"]
ENV CI=true
CMD ["npm", "run", "test:e2e", "--", "--workers=2"]

FROM source AS development
EXPOSE 5173
HEALTHCHECK --interval=10s --timeout=3s --start-period=30s --retries=6 \
  CMD node -e "fetch('http://127.0.0.1:5173/').then(r=>process.exit(r.ok?0:1)).catch(()=>process.exit(1))"
CMD ["npm", "run", "dev", "--", "--host", "0.0.0.0", "--port", "5173", "--strictPort"]
