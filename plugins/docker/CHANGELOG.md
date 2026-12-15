# Changelog of the docker plugin

The plugin is versioned on its own; its source is `ElsiKora/Gate:docker@<version>`.

## [0.3.1](https://github.com/ElsiKora/Gate/compare/plugin-docker-v0.3.0...plugin-docker-v0.3.1) (unreleased)

Built for the plugin interface `gate:plugin@0.3.0`; it loads in any 0.3 core, 0.3.0 to 0.3.7.
No rule id, aspect, option or finding message changes, and no rule changes behaviour.

### Security

- **deps:** `serde_json` moves from 1.0.154 to 1.0.157, out of RUSTSEC-2026-0649 (deserializing
  `RawValue` from a `Map` skips JSON validation), RUSTSEC-2026-0650 (parsing a `Value` from
  untrusted input can overflow the stack) and RUSTSEC-2026-0659 (deserializing a `bool` map key can
  produce a non-UTF-8 error message). None of the three reaches a rule: RUSTSEC-2026-0649 and
  RUSTSEC-2026-0650 need `serde_json`'s `raw_value` feature, which no crate of Gate enables, and
  RUSTSEC-2026-0659 needs a map with `bool` keys, which no rule reads. ([66ca3fc](https://github.com/ElsiKora/Gate/commit/66ca3fc0ea9ec37a63398f8699704ee7e479afb1))

# 0.3.0 (2026-11-21)

Built for the plugin interface `gate:plugin@0.3.0`; it loads only in a 0.3.0 core.

### Features

- `docker/dockerfile`: an image file is `Dockerfile`, its bases are pinned by digest, it is built in
  stages, its runtime stages run as a user that is not root and carry the OCI labels, it has no
  `HEALTHCHECK`, its `<name>.dockerignore` keeps secrets out of the context, and no build argument or
  environment variable holds a secret.
- `docker/compose`: a compose file is `docker-compose.[<scenario>.]<purpose>.yml`, its services are
  `<owner>-<purpose>-<role>` without `container_name`, its images are pinned, it writes no secret
  outside an end-to-end file, it publishes ports on the loopback address only (the help writes the
  entry on `127.0.0.1` with the same host and container ports, `"5432:5432"` as
  `"127.0.0.1:5432:5432"`), and a service others wait for as healthy declares its health check.
- Presets `docker/recommended` (both rules at `error`) and `docker/adoption` (both at `warning`).
