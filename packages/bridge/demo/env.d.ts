// The few Bun and Node names the check scripts use, so the type check needs
// no @types packages. Harness only.
declare const Bun: {
  serve(options: {
    port: number;
    fetch(request: Request): Response | Promise<Response>;
  }): { port: number; stop(close?: boolean): void };
  spawn(
    command: string[],
    options?: {
      env?: Record<string, string | undefined>;
      stdout?: "pipe" | "inherit" | "ignore";
      stderr?: "pipe" | "inherit" | "ignore";
    },
  ): {
    pid: number;
    stdout: ReadableStream<Uint8Array>;
    exited: Promise<number>;
    kill(signal?: number | string): void;
  };
  file(path: string): {
    exists(): Promise<boolean>;
    text(): Promise<string>;
  } & Blob;
};

declare const process: {
  env: Record<string, string | undefined>;
  exit(code: number): never;
};

declare module "node:fs/promises" {
  export function access(path: string): Promise<void>;
  export function mkdtemp(prefix: string): Promise<string>;
  export function rm(
    path: string,
    options: { recursive: boolean; force: boolean },
  ): Promise<void>;
}
declare module "node:os" {
  export function tmpdir(): string;
}
declare module "node:path" {
  export function join(...parts: string[]): string;
  export function normalize(path: string): string;
}
declare module "node:url" {
  export function fileURLToPath(url: URL | string): string;
}
