# PowerView CLI

Rust CLI for the Hunter Douglas PowerView Gen 2 hub (`PV Hub2.0`, REST API on
port 80 under `/api/`). Source lives in `src/`. How-it-works notes:
`docs/wiki/systems/cli.md` (stub).

## What it must do

Hub addressing
- [x] `--hub <addr>` selects the hub; falls back to `POWERVIEW_HUB` env var; errors with a clear message when neither is set.
- [x] HTTP requests time out after 5s and retry 3 times on connection errors (hub is single-threaded and flaky); HTTP 4xx/5xx are not retried.

Shades
- [x] `shades list` prints ID, decoded name, room id, position percent, battery word; sorted by name.
- [x] `shades get <id>` prints full detail incl. firmware and raw battery strength.
- [x] `shades move <id> --percent <0-100>` PUTs `{"shade":{"id":N,"positions":{"posKind1":1,"position1":P}}}` with percent mapped to 0–65535.
- [x] `shades open <id>` / `shades close <id>` are move 100% / 0%.
- [x] `shades refresh <id>` GETs with `?refresh=true` (forces radio poll).
- [x] Shades without a `positions` field render `-`, not an error.
- [x] Names are base64-decoded; invalid base64 falls back to the raw string.

Scenes / rooms
- [x] `scenes list` prints ID, decoded name, room id; sorted by room then order.
- [x] `scenes activate <id>` GETs `/api/scenes?sceneId=<id>` and reports triggered shade count (accepts `shadeIds` or `sceneIds` response key).
- [x] `rooms list` prints ID, decoded name; sorted by order.

Status
- [x] `status` prints hub name (decoded from userdata) and firmware `rev.subRev.build`.

Output
- [x] Global `--json` prints the raw hub response as pretty JSON for every subcommand.

## How it works

- `docs/wiki/systems/cli.md` (stub — not yet written)

## Implementation inventory

- `src/main.rs` — clap derive surface, hub address resolution, dispatch
- `src/client.rs` — `HubClient`: blocking reqwest, base URL, timeout, retry
- `src/util.rs` — base64 name decode, percent ↔ 0–65535 position helpers
- `src/shades.rs` — shades subcommands, parse/format, move body builder
- `src/scenes.rs` — scenes list/activate
- `src/rooms.rs` — rooms list
- `src/status.rs` — fwversion + userdata

## Tests asserting this spec

- `src/util.rs` (decode/percent helpers)
- `src/shades.rs`, `src/scenes.rs`, `src/rooms.rs`, `src/status.rs` — in-module
  tests parsing real hub captures in `tests/fixtures/*.json`
- Live verification 2026-06-06 against a local Gen 2 hub (fw 2.0.1056): all
  subcommands incl. a no-op `move` exercised; `scenes activate` NOT live-tested
  (would physically move blinds).

## Known gaps (current cycle)

- [ ] `scenes activate` unverified against live hub (code path identical to other GETs).

## Out of scope

- Gen 1 / Gen 3 hubs (Gen 3 uses a different API; only a Gen 2 hub exists on this network).
- Shade groups, repeaters, scheduled events, hub discovery via mDNS (hub IP is stable; use `--hub`/env).
- posKind2 control (displayed when reported, never written).
