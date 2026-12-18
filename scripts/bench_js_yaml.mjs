import { performance } from "node:perf_hooks";
import { createRequire } from "node:module";

const require = createRequire(import.meta.url);
const yamlRs = require("../index.js");
const jsYaml = require("js-yaml");

function makeManifest(nServices) {
  const lines = ["version: '3.9'", "services:"];
  for (let i = 0; i < nServices; i++) {
    lines.push(`  svc_${i}:`);
    lines.push(`    image: ghcr.io/org/service-${i}:1.${i}.0`);
    lines.push(`    replicas: ${(i % 5) + 1}`);
    lines.push("    ports:");
    lines.push(`      - ${8000 + i}`);
    lines.push("    environment:");
    lines.push(`      SERVICE_ID: "svc-${i}"`);
    lines.push("      LOG_LEVEL: info");
    lines.push("      ENABLED: true");
  }
  return lines.join("\n") + "\n";
}

function bench(label, fnJs, fnRs, iters) {
  for (let i = 0; i < 5; i++) {
    fnJs();
    fnRs();
  }
  const t0 = performance.now();
  for (let i = 0; i < iters; i++) fnJs();
  const jsMs = (performance.now() - t0) / iters;

  const t1 = performance.now();
  for (let i = 0; i < iters; i++) fnRs();
  const rsMs = (performance.now() - t1) / iters;

  const speedup = jsMs / rsMs;
  console.log(
    `${label.padEnd(32)} ${jsMs.toFixed(3).padStart(10)} ms ${rsMs.toFixed(3).padStart(12)} ms ${speedup.toFixed(1).padStart(8)}x`
  );
}

const small = makeManifest(5);
const medium = makeManifest(50);
const large = makeManifest(300);
const batch = Array.from({ length: 200 }, (_, i) => makeManifest(10 + (i % 5)));

console.log(
  `${"Workload".padEnd(32)} ${"js-yaml".padStart(13)} ${"js-yaml-rs".padStart(15)} ${"Speedup".padStart(9)}`
);
console.log("-".repeat(72));
bench("Small manifest (5 services)", () => jsYaml.load(small), () => yamlRs.load(small), 1000);
bench("Medium manifest (50 services)", () => jsYaml.load(medium), () => yamlRs.load(medium), 200);
bench("Large manifest (300 services)", () => jsYaml.load(large), () => yamlRs.load(large), 40);
bench(
  "Batch 200 manifests (Rayon)",
  () => batch.map((s) => jsYaml.load(s)),
  () => yamlRs.loadBatch(batch),
  15
);
