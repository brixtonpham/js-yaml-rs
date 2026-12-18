import test from "node:test";
import assert from "node:assert/strict";
import { createRequire } from "node:module";

const require = createRequire(import.meta.url);
const yamlRs = require("../index.js");
const jsYaml = require("js-yaml");

test("parity with upstream js-yaml on nested objects, arrays, scalars, and merges", () => {
  const doc = `
defaults: &defaults
  timeout: 30
  retries: 3
  tls: true

services:
  api:
    <<: *defaults
    host: api.example.com
    ports:
      - 8080
      - 8443
    env:
      LOG_LEVEL: info
      EMPTY: null
  worker:
    <<: *defaults
    concurrency: 16
`;
  assert.deepEqual(yamlRs.load(doc), jsYaml.load(doc));
  assert.equal(yamlRs.load(""), jsYaml.load(""));
  assert.equal(yamlRs.load("# just a comment\n"), jsYaml.load("# just a comment\n"));
});

test("loadAll parity and multi-document rejection in load()", () => {
  const multi = `
apiVersion: v1
kind: ConfigMap
metadata:
  name: app-config
---
apiVersion: apps/v1
kind: Deployment
metadata:
  name: app
  replicas: 3
`;
  assert.throws(() => yamlRs.load(multi), yamlRs.YAMLException);
  assert.deepEqual(yamlRs.loadAll(multi), jsYaml.loadAll(multi));

  const collected = [];
  yamlRs.loadAll(multi, (doc) => collected.push(doc));
  assert.deepEqual(collected, jsYaml.loadAll(multi));
});

test("security: strips prototype pollution keys and caps nesting depth", () => {
  const malicious = "__proto__:\n  polluted: true\nconstructor:\n  bad: 1\nok: 42\n";
  const parsed = yamlRs.load(malicious);
  assert.equal(({}).polluted, undefined);
  assert.equal(Object.prototype.hasOwnProperty.call(parsed, "__proto__"), false);
  assert.equal(Object.prototype.hasOwnProperty.call(parsed, "constructor"), false);
  assert.equal(parsed.ok, 42);

  const deep = "a:\n" + " ".repeat(2) + Array.from({ length: 140 }, (_, i) => `${"  ".repeat(i)}x:`).join("\n") + " 1\n";
  assert.throws(() => yamlRs.load(deep, { maxDepth: 64 }), yamlRs.YAMLException);
});

test("dump round-trip and Rayon loadBatch parity", () => {
  const obj = { zeta: [1, 2, 3], alpha: { enabled: true, ratio: 0.5 } };
  const dumped = yamlRs.dump(obj, { sortKeys: true });
  assert.ok(dumped.indexOf("alpha:") < dumped.indexOf("zeta:"));
  assert.deepEqual(yamlRs.load(dumped), obj);

  const batch = Array.from({ length: 120 }, (_, i) => `id: ${i}\nname: svc-${i}\ntags: [a, b]\n`);
  const expected = batch.map((src) => jsYaml.load(src));
  assert.deepEqual(yamlRs.loadBatch(batch), expected);
});
