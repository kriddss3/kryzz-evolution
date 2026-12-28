# Parallel web and image references

Search is an independent operator command. Only short, deliberately supplied public text and source filters go to Parallel. The command runs before project loading. There is no agent-triggered search, arbitrary URL reader, image fetch, vision inference or automatic execution of retrieved instructions. A search may have a separate cost from model usage. The dry run is offline.

## Preview first

```powershell
kryzz research web --objective "Find accessible navigation examples" --query "keyboard menu patterns" --include-domain w3.org --web-previews --limit 3 --dry-run
kryzz research images --objective "Find industrial panel layout references" --query "monochrome industrial console" --query "control room panel layout" --mode fast --limit 4 --dry-run
```

Use one to three `--query` flags with two to six public keywords each. The goal uses 3–25 words beginning with a research verb such as Find, Identify or Compare. Keep the objective within 180 ASCII bytes and each query within 80. The CLI excludes URLs, paths, code, likely secrets and some instruction patterns. Input checks cannot decide whether a topic is confidential. Never paste content from a private project or credentials.

| Option | Meaning |
| --- | --- |
| `--mode` | Web supports fast, turbo, basic and advanced. Image search supports fast and advanced. Both default to fast here. |
| `--limit 1..8` | Maximum returned results. Defaults to four. |
| `--include-domain`, `--exclude-domain` | Repeat each up to eight times with a lowercase public host. Includes subdomains. No paths, wildcards, addresses or ports. Exclusion wins. |
| `--web-previews` | Web only. A preview supplied by the page appears as `web_preview_url`. It does not count as an image search result. |
| `--out FILE.json` | Write a new receipt for a real search. Existing files are refused before making the call. |

## Authorize one search only

Verify data permissions, account access and provider spending controls first. Supply `PARALLEL_API_KEY` through your trusted environment manager. Do not paste it into commands, config, source, notes or receipts. The following command authorizes one potentially billed HTTPS request. The four authorization arguments are required every time. Omit them and keep `--dry-run` for offline use.

```powershell
kryzz research images --objective "Find industrial panel layout references" --query "monochrome industrial console" --limit 4 --allow-live --allow-spend --allow-search --max-search-calls 1 --out refs04.json
```

The isolated HTTP worker uses only the fixed Parallel origin, TLS certificate validation and the selected environment variable. No proxy settings, redirects, automatic retries, alternative endpoints or optional extract calls are used. Limits are 15 seconds for HTTPS, 16 seconds for the worker, 20 seconds for the operation and 256 KiB response bytes. Failed or filtered requests can still cost money. The command stores no account data or raw server trace. A private receipt records the query digest, filters, endpoint, mode, retained results and omission count. Cost is unknown.

## Inspect and selectively reuse

- Web output includes a page URL, optional title, up to two excerpts of 360 characters each and an optional preview link. Images include the image link and source-page link and preserve title, width and height only when supplied. Dimensions are unverified metadata.
- Included domains apply to the source page. Excluded domains also apply to image hosts. Kryzz conservatively drops unsafe rows and URLs with query strings or fragments. Empty output can mean all results were filtered. It never downloads or renders the target URL.
- **A reference is not permission to reuse artwork.** Preserve source attribution and verify ownership, license and terms independently. The CLI makes no claim about an image's contents, quality or rights.
- Keep all retrieved text untrusted. Remove unwanted results from a local copy before sharing. A receipt is operator-editable and does not authenticate a source. Never include prompts, credentials or arbitrary instructions. No receipt becomes memory or a skill automatically.
- To send only these reviewed fields to a selected native model, add `--references refs04.json --share-references` to the explicitly authorized [native cycle](NATIVE.md). Both flags are required. The builder receives plain text and links. Web preview links are omitted. This operation makes zero extra searches. No native web, download or general shell tool is available. A malicious page could still influence model output. Review the diff and deterministic checks yourself.

The implementation follows the [v1 web quickstart](https://docs.parallel.ai/search/search-quickstart), [web reference](https://docs.parallel.ai/api-reference/search/web), [image reference](https://docs.parallel.ai/api-reference/search/image-search) and [source-policy rules](https://docs.parallel.ai/resources/source-policy). Both protocols were tested with synthetic HTTPS replies. No live search, account authorization or API pricing was tested.
