// A release build of the server, held to the size of a small one by a control
// group of the kernel (systemd-run, so it needs sudo), and what it uses there.
import { execFileSync, spawn } from "node:child_process";
import { readFileSync } from "node:fs";
import { homedir } from "node:os";
import process from "node:process";
import { createInterface } from "node:readline";
import { fileURLToPath } from "node:url";
import { sleep } from "./connection";

const REPO = fileURLToPath(new URL("../../../../", import.meta.url));
const SERVER =
  process.env.HEEM_MEASURE_SERVER ?? `${REPO}target/release/heem-server`;
const START_WAIT_MS = 60_000;
const ENGINES_WAIT_MS = 120_000;
const STOP_WAIT_MS = 15_000;

export interface Limit {
  cores: number;
  memoryGb: number;
}

export interface Usage {
  /** Parts of the whole limit, 0 to 1. */
  meanProcessor: number;
  highestProcessor: number;
  highestMemoryMb: number;
}

let serversStarted = 0;

export async function startLimitedServer(dataDir: string, limit: Limit) {
  const unit = `heem-measure-${process.pid}-${++serversStarted}.scope`;
  const child = spawn(
    "sudo",
    [
      ...["systemd-run", "--scope", "--quiet", "--collect", `--unit=${unit}`],
      ...[`--uid=${process.getuid?.()}`, `--gid=${process.getgid?.()}`],
      ...["-p", `AllowedCPUs=0-${limit.cores - 1}`],
      ...["-p", `MemoryMax=${limit.memoryGb}G`, "-p", "MemorySwapMax=0"],
      ...["--", "env", "NO_COLOR=1", `HOME=${homedir()}`, SERVER],
      ...["--data-dir", dataDir, "--https-port", "0", "--http-port", "0"],
    ],
    { stdio: ["ignore", "pipe", "inherit"] },
  );
  let hasExited = false;
  const exited = new Promise<void>((resolve) => {
    const end = () => {
      hasExited = true;
      resolve();
    };
    child.once("exit", end);
    child.once("error", end);
  });
  const lines: string[] = [];
  createInterface({ input: child.stdout }).on("line", (line) => {
    lines.push(line);
    if (/WARN|ERROR/.test(line)) console.log(`[server] ${line}`);
  });
  /** The first group of a line of its log. */
  const logged = async (pattern: RegExp, waitMs: number) => {
    const end = Date.now() + waitMs;
    for (;;) {
      for (const line of lines) {
        const found = line.match(pattern);
        if (found) return found[1] ?? "";
      }
      if (hasExited || Date.now() > end) {
        throw new Error(
          `the server ${hasExited ? "stopped" : "did not say"} before ${pattern}:\n${lines.slice(-20).join("\n")}`,
        );
      }
      await sleep(50);
    }
  };

  const groupFile = (name: string) =>
    readFileSync(`/sys/fs/cgroup${group}/${name}`, "utf8").trim();
  const numberIn = (text: string, pattern: RegExp) =>
    Number(text.match(pattern)?.[1] ?? Number.NaN);
  let group = "";
  let processId = 0;

  const stop = async () => {
    // Straight to the server: sudo does not pass on a signal of its own group.
    if (processId && !hasExited) process.kill(processId, "SIGINT");
    else child.kill();
    await Promise.race([exited, sleep(STOP_WAIT_MS)]);
    if (!hasExited && processId) process.kill(processId, "SIGKILL");
    await exited;
  };

  try {
    const port = Number(await logged(/HTTPS on \S*:(\d+)/, START_WAIT_MS));
    group = execFileSync(
      "systemctl",
      ["show", "--property=ControlGroup", "--value", unit],
      { encoding: "utf8" },
    ).trim();
    processId = Number(groupFile("cgroup.procs").split("\n")[0]);
    // What the kernel says, not what was asked for.
    const processors = groupFile("cpuset.cpus.effective");
    const memoryBytes = Number(groupFile("memory.max"));
    const wanted = limit.cores === 1 ? "0" : `0-${limit.cores - 1}`;
    if (
      processors !== wanted ||
      memoryBytes !== limit.memoryGb * 1024 ** 3 ||
      !processId
    ) {
      throw new Error(
        `the limit does not hold: processors ${processors}, memory ${memoryBytes}`,
      );
    }

    const processorSeconds = () =>
      numberIn(groupFile("cpu.stat"), /^usage_usec (\d+)/m) / 1e6;
    const memoryMb = () =>
      numberIn(
        readFileSync(`/proc/${processId}/status`, "utf8"),
        /^VmRSS:\s+(\d+) kB/m,
      ) / 1024;

    return {
      port,
      stop,
      limitInForce: `processors ${processors}, memory ${memoryBytes / 1024 ** 3} GB, no swap`,
      processorSeconds,
      /** Its speech models are loaded, from the set-up of an earlier run. */
      enginesBuilt: () =>
        logged(/(the speech engines are built)/, ENGINES_WAIT_MS),
      /** Look at it each second, until the function it gives is called. */
      watch() {
        const startedAt = performance.now();
        const usedBefore = processorSeconds();
        let last = { at: startedAt, used: usedBefore };
        let highestProcessor = 0;
        let highestMemoryMb = memoryMb();
        const look = () => {
          if (hasExited) return;
          const now = { at: performance.now(), used: processorSeconds() };
          const share =
            (now.used - last.used) / ((now.at - last.at) / 1000) / limit.cores;
          highestProcessor = Math.max(highestProcessor, share);
          highestMemoryMb = Math.max(highestMemoryMb, memoryMb());
          last = now;
        };
        const timer = setInterval(look, 1000);
        return (): Usage => {
          clearInterval(timer);
          if (hasExited) throw new Error("the server stopped while measured");
          const seconds = (performance.now() - startedAt) / 1000;
          return {
            meanProcessor:
              (processorSeconds() - usedBefore) / seconds / limit.cores,
            highestProcessor,
            highestMemoryMb,
          };
        };
      },
    };
  } catch (error) {
    await stop();
    throw error;
  }
}

export type LimitedServer = Awaited<ReturnType<typeof startLimitedServer>>;
