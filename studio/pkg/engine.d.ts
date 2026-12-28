declare namespace wasm_bindgen {
	/* tslint:disable */
	/* eslint-disable */
	export function compile_and_check(infra: string, prof: string, op: string): any;
	export function simulate(infra: string, prof: string, op: string, seed?: number | null, max_inflight?: number | null): any;
	export function emit_manifest(infra: string, target: string): string;
	export function optimize_infra(infra: string, prof: string, op: string, budget_trials: number): any;
	export function hunt(infra: string, prof: string, op: string, budget: number): any;
	export function import_manifest(data: string, k8s: boolean): string;
	export function compare_infra(base: string, candidate: string, prof: string, op: string): string;
	export function simulate_json(infra: string, prof: string, op: string): string;
	export function blast_radius(infra: string, prof: string, op: string, budget: number): any;
	export function ingest_telemetry(infra: string, otel: string, prom: string): any;
	export function optimize_ha(infra: string, prof: string, op: string, budget: number): any;
	export function terraform_files(infra: string): any;
	export function playground(src: string): any;
	
}

declare type InitInput = RequestInfo | URL | Response | BufferSource | WebAssembly.Module;

declare interface InitOutput {
  readonly memory: WebAssembly.Memory;
  readonly compile_and_check: (a: number, b: number, c: number, d: number, e: number, f: number) => any;
  readonly simulate: (a: number, b: number, c: number, d: number, e: number, f: number, g: number, h: number, i: number) => [number, number, number];
  readonly emit_manifest: (a: number, b: number, c: number, d: number) => [number, number, number, number];
  readonly optimize_infra: (a: number, b: number, c: number, d: number, e: number, f: number, g: number) => [number, number, number];
  readonly hunt: (a: number, b: number, c: number, d: number, e: number, f: number, g: number) => [number, number, number];
  readonly import_manifest: (a: number, b: number, c: number) => [number, number, number, number];
  readonly compare_infra: (a: number, b: number, c: number, d: number, e: number, f: number, g: number, h: number) => [number, number, number, number];
  readonly simulate_json: (a: number, b: number, c: number, d: number, e: number, f: number) => [number, number, number, number];
  readonly blast_radius: (a: number, b: number, c: number, d: number, e: number, f: number, g: number) => [number, number, number];
  readonly ingest_telemetry: (a: number, b: number, c: number, d: number, e: number, f: number) => [number, number, number];
  readonly optimize_ha: (a: number, b: number, c: number, d: number, e: number, f: number, g: number) => [number, number, number];
  readonly terraform_files: (a: number, b: number) => [number, number, number];
  readonly playground: (a: number, b: number) => [number, number, number];
  readonly __wbindgen_exn_store: (a: number) => void;
  readonly __externref_table_alloc: () => number;
  readonly __wbindgen_externrefs: WebAssembly.Table;
  readonly __wbindgen_malloc: (a: number, b: number) => number;
  readonly __wbindgen_realloc: (a: number, b: number, c: number, d: number) => number;
  readonly __externref_table_dealloc: (a: number) => void;
  readonly __wbindgen_free: (a: number, b: number, c: number) => void;
  readonly __wbindgen_start: () => void;
}

/**
* If `module_or_path` is {RequestInfo} or {URL}, makes a request and
* for everything else, calls `WebAssembly.instantiate` directly.
*
* @param {{ module_or_path: InitInput | Promise<InitInput> }} module_or_path - Passing `InitInput` directly is deprecated.
*
* @returns {Promise<InitOutput>}
*/
declare function wasm_bindgen (module_or_path?: { module_or_path: InitInput | Promise<InitInput> } | InitInput | Promise<InitInput>): Promise<InitOutput>;
