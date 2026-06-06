# powerview

CLI for Hunter Douglas PowerView **Gen 2** hubs (`PV Hub2.0`, REST API on port 80).

## Install

```sh
cargo install --path .
```

## Usage

Point it at your hub with `--hub <addr>` or `POWERVIEW_HUB`:

```sh
export POWERVIEW_HUB=192.168.1.100

powerview status                          # hub name + firmware
powerview shades list                     # all shades: position %, battery
powerview shades get 2243                 # one shade, full detail
powerview shades move 2243 --percent 50
powerview shades open 2243
powerview shades close 2243
powerview shades refresh 2243             # force radio poll (live position/battery)
powerview scenes list
powerview scenes activate 63287
powerview rooms list
```

Global `--json` prints the raw hub response for any command.

## Notes

- Positions are 0–100% (mapped to the hub's 0–65535 `posKind1` range).
- Gen 2 hubs are single-threaded and occasionally wedge; requests use a 5s
  timeout with 3 retries on connection errors.
- Gen 1 and Gen 3 hubs are not supported (Gen 3 uses a different API).

## License

MIT
