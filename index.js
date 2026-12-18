"use strict";

const native = require("./native.js");

class YAMLException extends Error {
  constructor(reason, mark) {
    super(reason);
    this.name = "YAMLException";
    this.reason = reason;
    if (mark !== undefined) {
      this.mark = mark;
    }
  }
}

function toNativeOpts(options) {
  if (!options) return undefined;
  return {
    allowProto: Boolean(options.allowProto),
    maxDepth: options.maxDepth,
    maxNodes: options.maxNodes,
  };
}

function load(input, options) {
  if (input === null || input === undefined) {
    return undefined;
  }
  const text = typeof input === "string" ? input : String(input);
  let json;
  try {
    json = native.loadJson(text, toNativeOpts(options));
  } catch (err) {
    const prefix = options && options.filename ? `${options.filename}: ` : "";
    throw new YAMLException(`${prefix}${err.message || err}`);
  }
  if (json === null || json === undefined) {
    return undefined;
  }
  return JSON.parse(json);
}

function loadAll(input, iterator, options) {
  let iter = iterator;
  let opts = options;
  if (typeof iterator === "object" && iterator !== null && options === undefined) {
    opts = iterator;
    iter = undefined;
  }
  if (input === null || input === undefined) {
    return iter ? undefined : [];
  }
  const text = typeof input === "string" ? input : String(input);
  let json;
  try {
    json = native.loadAllJson(text, toNativeOpts(opts));
  } catch (err) {
    const prefix = opts && opts.filename ? `${opts.filename}: ` : "";
    throw new YAMLException(`${prefix}${err.message || err}`);
  }
  const docs = JSON.parse(json);
  if (typeof iter === "function") {
    for (const doc of docs) {
      iter(doc);
    }
    return undefined;
  }
  return docs;
}

function loadBatch(inputs, options) {
  if (!Array.isArray(inputs)) {
    throw new TypeError("loadBatch expects an array of YAML strings");
  }
  const texts = inputs.map((item) => (item === null || item === undefined ? "" : String(item)));
  let jsonList;
  try {
    jsonList = native.loadBatchJson(texts, toNativeOpts(options));
  } catch (err) {
    throw new YAMLException(err.message || String(err));
  }
  return jsonList.map((entry) => (entry === null || entry === undefined ? undefined : JSON.parse(entry)));
}

function dump(object, options) {
  if (object === undefined) {
    return "";
  }
  const sortKeys = Boolean(options && options.sortKeys);
  const jsonInput = JSON.stringify(object);
  if (jsonInput === undefined) {
    return "";
  }
  try {
    return native.dumpJson(jsonInput, sortKeys);
  } catch (err) {
    throw new YAMLException(err.message || String(err));
  }
}

module.exports = {
  YAMLException,
  load,
  loadAll,
  loadBatch,
  dump,
};
