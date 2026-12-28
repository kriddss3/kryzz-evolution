# Offline provider configuration

Kryzz validates public route metadata offline. No command in this build connects to a provider, starts OpenCode, logs in, reads API keys or grants spend authority. The v0.3 registry preserves the names of credential variables for discovery. Do not supply secret values in route names, models, notes or source.

Use the executable from your build or the Linux archive.

```sh
./kryzz providers --role build --via opencode
./kryzz providers kimi
./kryzz -p studio app route build opencode local/demo-model --port 11434
./kryzz -p studio app route critic rules
./kryzz -p studio app route reviewer rules
./kryzz -p studio --json app routes
./kryzz -p studio --json app engine-plan --max-calls 1
```

The saved role records use the [route schema](../schemas/route.schema.json). All roles are checked against the embedded service and transport allowlist on load. Unrecognized routes, credentials in inputs, automatic routing labels and arbitrary endpoint overrides are rejected. Use only public, concrete model IDs. The local profile permits a dedicated port from 1024 to 65535. Alibaba's interactive preset accepts only the documented fixed endpoints.

| Setting | Bound | Default |
|---|---|---|
| Role seconds | 1–90 | 60 |
| Total role tokens | Output limit through 100,000 | 24,000 |
| Output tokens | 1–8,192 | 4,096 |
| Planned model invocations | 0–3 | 1 |

Each automatic role consumes one planned call, including a local model. Manual exchange and rules consume none. The spend flag describes whether a nonlocal invocation would be involved. It does not grant approval. The OpenCode adapter interface selects the external CLI's standard native tool loop. It has no bundled engine, connected network transport, live event reader or Parallel search implementation.

Use `app route build manual` to restore the default manual builder before `app handoff PLAN --out NEW_DIRECTORY`. Review the request and keep the operator preset and owner checks private.
