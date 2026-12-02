// Vite turns an import with `?url` into the URL of the file.
declare module "*.wav?url" {
  const url: string;
  export default url;
}
declare module "*.svg?url" {
  const url: string;
  export default url;
}
