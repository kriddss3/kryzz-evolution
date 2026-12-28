# Offline provider planning

The 41-entry v0.4 directory exposes public model route metadata. Saving a route never reads a credential, connects to a model, starts OpenCode or authorizes spending. Model IDs below illustrate the syntax. All automatic engines remain blocked in this preview.

```sh
./kryzz providers --via native --role build
./kryzz providers --new --via opencode
./kryzz providers kimi
./kryzz -p studio app route build native deepseek/example
./kryzz -p studio app route critic rules
./kryzz -p studio app route reviewer rules
./kryzz -p studio --json app routes
./kryzz -p studio --json app engine-plan --steps 4 --max-calls 4
```

`native` identifies the planned normal OpenCode tool loop for a build role using DeepSeek, OpenAI or Groq. `opencode` identifies a separate single structured answer with tools disabled. The CLI validates both configurations and reports `execution: blocked` in the plan. The shipped builder defaults to `manual`. The two advisory defaults are `rules`.

| Setting | Bound | Default |
|---|---|---|
| Per-role seconds | 1–90 | 60 |
| Total role tokens | Output limit through 100,000 | 24,000 |
| Output tokens | 1–8,192 | 4,096 |
| Call cap | 0–3 ordinarily, 0–10 with a native builder | 1 |
| Native steps | 2–8, required for native only | Unset |

A native plan reserves the full step allowance plus one invocation per automatic advisor. Other automatic roles reserve one call each, including local routes. Manual handoff and rules require none. The spend flag indicates planned nonlocal invocations. Credentials, automatic routing labels, unsupported roles and arbitrary gateway origins are rejected. The local profile permits a port from 1024 to 65535. The interactive Alibaba preset accepts only the two reference endpoints.

Use `app route build manual` to restore the manual builder before `app handoff PLAN --out NEW_DIRECTORY`. Inspect the public request and keep the operator preset and owner checks private. See the [route schema](../schemas/route.schema.json) and [engine contract](ENGINE_CONTRACT.md).
