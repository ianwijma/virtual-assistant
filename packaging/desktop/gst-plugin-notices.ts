// Writes the notices of Tauri's GStreamer plugin (libgsttauriasset.so), which
// both desktop packages carry: the plugin, the crates built into it and their
// licence texts. The crates come from the lock file of the plugin's source at
// the released version.
//
// Usage: bun packaging/desktop/gst-plugin-notices.ts <output file>
import { createHash } from "node:crypto";
import {
  mkdirSync,
  mkdtempSync,
  readdirSync,
  readFileSync,
  rmSync,
  writeFileSync,
} from "node:fs";
import { tmpdir } from "node:os";
import { dirname, join, resolve } from "node:path";

// The release the Tauri CLI downloads the plugin from. build.sh checks that
// the file in the package is the one of this release.
const release = "gst-plugin-tauri-v0.0.2";
const commit = "17eb91d8402ed0286ed0be6a086acad8e10e6c15";
const repository = "https://github.com/tauri-apps/tauri-gstreamer-plugin";

const output = process.argv[2];
if (!output) {
  console.error("usage: gst-plugin-notices.ts <output file>");
  process.exit(2);
}
// Cargo runs from our repository, for its Rust version and its configuration.
const root = resolve(import.meta.dir, "../..");

function run(command: string[]): string {
  const result = Bun.spawnSync(command, { cwd: root, stderr: "inherit" });
  if (result.exitCode !== 0) {
    throw new Error(`failed: ${command.join(" ")}`);
  }
  return result.stdout.toString();
}

type Package = {
  id: string;
  name: string;
  version: string;
  license: string | null;
  manifest_path: string;
  targets: { kind: string[] }[];
};
type Node = {
  id: string;
  deps: { pkg: string; dep_kinds: { kind: string | null }[] }[];
};

const source = mkdtempSync(join(tmpdir(), "gst-plugin-"));
try {
  run(["git", "init", "-q", source]);
  run(["git", "-C", source, "fetch", "-q", "--depth", "1", repository, commit]);
  run(["git", "-C", source, "checkout", "-q", "FETCH_HEAD"]);
  // At this tag the lock file still has the plugin's own version before the
  // release. Set only that, so that `--locked` holds every dependency.
  const lockFile = join(source, "Cargo.lock");
  writeFileSync(
    lockFile,
    readFileSync(lockFile, "utf8").replace(
      'name = "gst-plugin-tauri"\nversion = "0.0.1"',
      'name = "gst-plugin-tauri"\nversion = "0.0.2"',
    ),
  );
  const metadata = JSON.parse(
    run([
      "cargo",
      "metadata",
      "--locked",
      "--format-version",
      "1",
      "--filter-platform",
      "x86_64-unknown-linux-gnu",
      "--manifest-path",
      join(source, "Cargo.toml"),
    ]),
  ) as { packages: Package[]; resolve: { root: string; nodes: Node[] } };

  const packages = new Map(metadata.packages.map((p) => [p.id, p]));
  const nodes = new Map(metadata.resolve.nodes.map((n) => [n.id, n]));
  // What is linked into the library: the normal dependencies, without the
  // build scripts' and without procedural macros, which run in the compiler.
  const linked = new Set<string>();
  const visit = (id: string) => {
    const found = packages.get(id);
    const isMacro = found?.targets.some((t) => t.kind.includes("proc-macro"));
    if (!found || isMacro || linked.has(id)) return;
    linked.add(id);
    for (const dependency of nodes.get(id)?.deps ?? []) {
      if (dependency.dep_kinds.some((k) => k.kind === null)) {
        visit(dependency.pkg);
      }
    }
  };
  visit(metadata.resolve.root);

  const crates = [...linked]
    .flatMap((id) => packages.get(id) ?? [])
    .sort((a, b) => a.name.localeCompare(b.name));
  const texts = new Map<string, { text: string; users: string[] }>();
  const lines: string[] = [];
  for (const crate of crates) {
    const name = `${crate.name} ${crate.version}`;
    if (!crate.license) throw new Error(`no licence stated for ${name}`);
    const folder = dirname(crate.manifest_path);
    const files = readdirSync(folder)
      .filter((file) => /^(licen[cs]e|copying|copyright|notice)/i.test(file))
      .sort();
    lines.push(
      `${name}: ${crate.license}${files.length ? "" : " (its package holds no licence file)"}`,
      `  https://crates.io/crates/${crate.name}/${crate.version}`,
    );
    for (const file of files) {
      const text = readFileSync(join(folder, file), "utf8").trim();
      const key = createHash("sha256").update(text).digest("hex");
      const known = texts.get(key) ?? { text, users: [] };
      known.users.push(`${crate.name} (${file})`);
      texts.set(key, known);
    }
  }

  const notices = [
    "Notices for Tauri's GStreamer plugin, libgsttauriasset.so.",
    "",
    `Version: ${release}. Licence: MIT OR Apache-2.0.`,
    `Source: ${repository}/tree/${release}`,
    "",
    "It also holds the Rust standard library (MIT OR Apache-2.0,",
    "https://github.com/rust-lang/rust) and these crates, the plugin itself",
    "among them:",
    "",
    ...lines,
    "",
    "==== Licence texts ====",
    ...[...texts.values()].flatMap(({ text, users }) => [
      "",
      `-- ${users.join(", ")}`,
      "",
      text,
    ]),
    "",
  ].join("\n");
  mkdirSync(dirname(resolve(output)), { recursive: true });
  writeFileSync(output, notices);
  console.log(`plugin notices: ${crates.length} crates`);
} finally {
  rmSync(source, { recursive: true, force: true });
}
