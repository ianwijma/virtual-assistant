// Writes the notes of a GitHub release, for the release workflow.
//
//   bun scripts/release-notes.ts <vX.Y.Z[-rc.N]> > release-notes.md
//
// Prints Markdown: what the release is, the files to download and every commit
// since the previous release, up to HEAD. A candidate lists the changes since
// the last tag, a release those since the last release. It needs the full git
// history with its tags. No dependencies.
//
// GITHUB_REPOSITORY and IMAGE replace the repository and the container image.
import { execFileSync } from "node:child_process";
import { join } from "node:path";

// GitHub refuses a longer release body.
const MAX_LENGTH = 125_000;

export type Release = {
  tag: string;
  previousTag: string | undefined;
  subjects: string[];
  repository: string;
  image: string;
};

// A commit subject must not ping anyone or be read as HTML. Code spans do
// neither, and would show the replacements as they are, so they are kept.
export function safeSubject(subject: string): string {
  return subject
    .split(/(`[^`]+`)/)
    .map((part, i) =>
      i % 2 === 1
        ? part
        : part.replaceAll("<", "&lt;").replaceAll("@", "@<!-- -->"),
    )
    .join("");
}

export function releaseNotes(release: Release): string {
  const { tag, previousTag, subjects, repository, image } = release;
  const intro = tag.includes("-")
    ? `Release candidate ${tag}. It is a release candidate, not a release.`
    : `Release ${tag}.`;
  const url = `https://github.com/${repository}`;
  const head = [
    intro,
    "",
    "## Downloads",
    "",
    "| File | What it is |",
    "|---|---|",
    `| \`heem-server-${tag}-x86_64-linux.tar.gz\` | Server for x86_64 Linux, with the admin panel and its systemd unit |`,
    `| \`heem-server-${tag}-aarch64-linux.tar.gz\` | Server for ARM64 Linux, with the admin panel and its systemd unit |`,
    `| \`heem-desktop-${tag}-x86_64.AppImage\` | Desktop app for x86_64 Linux, as an AppImage |`,
    `| \`heem-desktop-${tag}-x86_64.deb\` | Desktop app for x86_64 Linux, as a Debian package |`,
    `| \`heem-${tag}.apk\` | Android app (ARM64 and x86_64), signed with the public sideload test key |`,
    `| \`heem-storybook-${tag}.tar.gz\` | Storybook of the interface components, as a static site |`,
    "",
    "Each file has a `.sha256` next to it. Download both into one folder and run `sha256sum -c <file>.sha256`.",
    "",
    `Container image of the server (x86_64 and ARM64): \`${image}:${tag.replace(/^v/, "")}\``,
    "",
    previousTag ? `## Changes since ${previousTag}` : "## Changes",
    "",
    previousTag
      ? `[Compare ${previousTag}...${tag}](${url}/compare/${previousTag}...${tag})`
      : `[All commits](${url}/commits/${tag})`,
    "",
    "<details>",
    `<summary>${subjects.length} ${subjects.length === 1 ? "commit" : "commits"}</summary>`,
    "",
    "",
  ].join("\n");
  const foot = "\n</details>\n";

  const lines = subjects.map((s) => `- ${safeSubject(s)}\n`);
  let list = lines.join("");
  if (head.length + list.length + foot.length > MAX_LENGTH) {
    // Room for the "and N more" line.
    let room = MAX_LENGTH - head.length - foot.length - 40;
    let kept = 0;
    while (kept < lines.length && lines[kept].length <= room) {
      room -= lines[kept].length;
      kept += 1;
    }
    list = `${lines.slice(0, kept).join("")}- and ${lines.length - kept} more\n`;
  }
  return head + list + foot;
}

if (import.meta.main) {
  try {
    const tag = process.argv[2] ?? "";
    if (!/^v\d+\.\d+\.\d+(-rc\.\d+)?$/.test(tag))
      throw new Error(`"${tag}" is not vX.Y.Z or vX.Y.Z-rc.N.`);
    const git = (...args: string[]) =>
      execFileSync("git", args, {
        cwd: join(import.meta.dir, ".."),
        encoding: "utf8",
        maxBuffer: 16 * 1024 * 1024,
      }).trim();

    // The tags before HEAD, without the one of this release.
    const match = ["--list", "v*", "--merged", "HEAD"];
    const earlier = git("tag", ...match)
      .split("\n")
      .some((t) => t && t !== tag && (tag.includes("-") || !t.includes("-")));
    const previousTag = earlier
      ? git(
          "describe",
          "--tags",
          "--abbrev=0",
          "--match=v*",
          `--exclude=${tag}`,
          ...(tag.includes("-") ? [] : ["--exclude=*-*"]),
        )
      : undefined;
    const log = git(
      "log",
      "--no-merges",
      "--format=%s",
      previousTag ? `${previousTag}..HEAD` : "HEAD",
    );

    process.stdout.write(
      releaseNotes({
        tag,
        previousTag,
        subjects: log ? log.split("\n") : [],
        repository:
          process.env.GITHUB_REPOSITORY || "ianwijma/virtual-assistant",
        image: process.env.IMAGE || "ghcr.io/ianwijma/heem-server",
      }),
    );
  } catch (e) {
    console.error(e instanceof Error ? e.message : e);
    process.exit(1);
  }
}
