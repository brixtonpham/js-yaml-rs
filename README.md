# js-yaml-rs

Fast, safe-by-default Rust + NAPI-RS drop-in replacement for npm [`js-yaml`](https://github.com/nodeca/js-yaml) with Rayon multi-core batch parsing, prototype-pollution stripping, and depth/node DoS limits.

## Install

```bash
npm install js-yaml-rs
```

## Quick start

```js
const yaml = require("js-yaml-rs");

const config = yaml.load("host: localhost\nport: 8080\n");
const docs = yaml.loadAll("a: 1\n---\nb: 2\n");
const serialized = yaml.dump(config, { sortKeys: true });

// Parallel multi-core batch parsing (Rayon)
const parsed = yaml.loadBatch(listOfYamlStrings);
```

## Security

- Safe-by-default YAML 1.2 parsing (no arbitrary JS code/function/regexp tag execution).
- Prototype-pollution keys (`__proto__`, `constructor`, `prototype`) are stripped by default.
- Configurable `maxDepth` (default `128`) and `maxNodes` (default `250_000`) guards against deeply nested or alias-expansion payloads.

## Benchmarks

Measured on Apple Silicon (`Node.js`, `js-yaml 4.1.0`, `npm run bench`):

| Workload | `js-yaml` | `js-yaml-rs` | Speedup |
| --- | ---: | ---: | ---: |
| Small manifest (5 services) | 0.021 ms | 0.031 ms | 0.7× |
| Medium manifest (50 services) | 0.164 ms | 0.268 ms | 0.6× |
| Large manifest (300 services) | 1.019 ms | 1.697 ms | 0.6× |
| Batch 200 manifests (`loadBatch`, Rayon) | 8.363 ms | 2.704 ms | **3.1×** |

Single-document `load()` pays the NAPI + JSON bridge overhead against V8's JITted `js-yaml`; `js-yaml-rs` shines on **multi-document / batch pipelines (`loadBatch`)** where Rayon parallelizes parsing across CPU cores (**3.1× faster**) and when you need built-in prototype-pollution stripping plus strict `maxDepth` / `maxNodes` DoS caps.

## License

MIT
