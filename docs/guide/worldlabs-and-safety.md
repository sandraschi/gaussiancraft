# World Labs Marble and spend guards

GaussianCraft's `worlds` client talks to World Labs Marble (a paid online service) with strict dry-run defaults, a hard local spend cap and isolated credential storage.

## Dry-run by default and hard spend cap

- **`generate` is always a dry run** unless you explicitly pass `confirm_spend: true`.
- Every confirmed submit (~1500 API credits for `marble-1.1`) is appended to `marble-ledger.jsonl` inside `%LOCALAPPDATA%\gaussiancraft` (or `GAUSSIANCRAFT_DATA`) only after the HTTP POST succeeds.
- A cumulative local cap (`GAUSSIANCRAFT_MARBLE_CAP`, default `4500` credits) refuses further submits automatically. A per-call `max_credits` parameter can lower the limit, never raise it.
- Note that API credits are separate from `marble.worldlabs.ai` web credits (check `platform.worldlabs.ai`).

## Credential isolation (`craft-secrets`)

- Store your key in Windows Credential Manager via `gaussiancraft-cli secret set worlds` (prompts with hidden input), or set `WORLDLABS_API_KEY`.
- Run `gaussiancraft-cli secret status` to verify where a key comes from without ever printing its value.
- **Zero MCP secret access**: no MCP tool or command-bus operation can read, write or log secrets.

## Path confinement

Set `GAUSSIANCRAFT_ROOT` to confine CLI reads/writes under one directory. In MCP mode, agents always require explicit read and write roots (`-ReadRoot` / `-WriteRoot`), and symlinks or paths escaping those folders are refused.
