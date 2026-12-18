export class YAMLException extends Error {
  name: "YAMLException";
  reason: string;
  mark?: unknown;
  constructor(reason: string, mark?: unknown);
}

export interface LoadOptions {
  filename?: string;
  allowProto?: boolean;
  maxDepth?: number;
  maxNodes?: number;
}

export interface DumpOptions {
  sortKeys?: boolean;
}

export function load(input: string, options?: LoadOptions): unknown;
export function loadAll(input: string, options?: LoadOptions): unknown[];
export function loadAll(
  input: string,
  iterator: (doc: unknown) => void,
  options?: LoadOptions
): void;
export function loadBatch(inputs: string[], options?: LoadOptions): unknown[];
export function dump(object: unknown, options?: DumpOptions): string;
