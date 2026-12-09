// The few names the Vite config uses, so the type check needs no @types packages.
declare module "*.css";
declare module "node:url" {
  export function fileURLToPath(url: URL | string): string;
}
