/// <reference types="node" />
import { spawn } from "node:child_process";
import { existsSync } from "node:fs";
import { mkdir, mkdtemp, rm, symlink } from "node:fs/promises";
import { type AddressInfo, createServer, type Socket } from "node:net";
import { tmpdir } from "node:os";
import { join } from "node:path";
import { createInterface } from "node:readline";
import { fileURLToPath } from "node:url";

const REPO = fileURLToPath(new URL("../../../../../../", import.meta.url));
const START_WAIT_MS = 30_000;
const STOP_WAIT_MS = 10_000;
const MAIL_WAIT_MS = 60_000;

/** A mail server that keeps every mail and delivers none. */
export async function startMailSink() {
  const mails: string[] = [];
  const sockets = new Set<Socket>();
  const sink = createServer((socket) => {
    sockets.add(socket);
    socket.on("close", () => sockets.delete(socket));
    socket.on("error", () => {});
    // The server may go away while it is answered.
    const say = (line: string) => {
      if (socket.writable) socket.write(`${line}\r\n`);
    };
    let mail: string[] | undefined;
    const lines = createInterface({ input: socket });
    // It passes on the errors of the socket, also those that are heard there.
    lines.on("error", () => {});
    lines.on("line", (line) => {
      if (mail) {
        if (line !== ".") {
          mail.push(line);
          return;
        }
        mails.push(mail.join("\n"));
        mail = undefined;
        say("250 ok");
      } else if (/^DATA/i.test(line)) {
        mail = [];
        say("354 go");
      } else if (/^QUIT/i.test(line)) {
        say("221 bye");
        socket.end();
      } else say("250 ok");
    });
    say("220 sink");
  });
  await new Promise<void>((resolve) =>
    sink.listen(0, "127.0.0.1", () => resolve()),
  );
  const mailsTo = (email: string) =>
    mails.filter((mail) => mail.includes(`To: <${email}>`));
  return {
    port: (sink.address() as AddressInfo).port,
    countTo: (email: string) => mailsTo(email).length,
    /** The code in the mail that comes after the first `before` mails. */
    async codeTo(email: string, before: number): Promise<string> {
      const end = Date.now() + MAIL_WAIT_MS;
      while (Date.now() < end) {
        const code = mailsTo(email)[before]?.match(/\b\d{6}\b/)?.[0];
        if (code) return code;
        await new Promise((resolve) => setTimeout(resolve, 100));
      }
      throw new Error(`no mail with a code came for ${email}`);
    },
    stop() {
      for (const socket of sockets) socket.destroy();
      sink.close();
    },
  };
}

// A proxy nobody listens on: the server's downloads fail at once. The set-up
// would otherwise download the speech models (about 200 MB) in every run.
const NO_NETWORK = "http://127.0.0.1:9";

/**
 * Where the speech models are kept between runs, for a test that downloads them.
 * Without it each run downloads them.
 */
const KEPT_MODELS = process.env.HEEM_VOICE_MODELS;

/** Give the server the kept models. What it downloads is kept there too. */
export async function linkKeptModels(dataDir: string) {
  if (!KEPT_MODELS) return false;
  await mkdir(KEPT_MODELS, { recursive: true });
  await symlink(KEPT_MODELS, join(dataDir, "models"));
  // A run is only kept when it passed, and it needs all of them: one tells.
  return existsSync(
    join(
      KEPT_MODELS,
      "3dspeaker_speech_campplus_sv_zh_en_16k-common_advanced.onnx",
    ),
  );
}

interface ServerOptions {
  /**
   * Its own downloads reach the network, and the speech models are kept. Without
   * this they do not.
   */
  allowNetwork?: boolean;
  /** Without one it picks a free port. */
  httpsPort?: number;
  /** A build of the web app in another folder than its own `dist`. */
  webAppDir?: string;
  /** More environment variables for the server. */
  env?: Record<string, string>;
  /**
   * The folder of an unpacked server package. Its program then runs as an
   * installed one, under its supervisor, and serves only what the folder holds.
   * `webAppDir` does not go with it.
   */
  packageDir?: string;
}

/** What starts the server: the program, its options and its environment. */
function programOf(dataDir: string, options: ServerOptions) {
  const data = ["--data-dir", dataDir];
  const ports = [
    ...["--https-port", String(options.httpsPort ?? 0)],
    ...["--http-port", "0"],
  ];
  if (options.packageDir === undefined) {
    return {
      program: join(REPO, "target/debug/heem-server"),
      programArguments: [
        ...data,
        ...["--admin-dir", join(REPO, "apps/web-admin/dist")],
        "--web-app-dir",
        options.webAppDir ?? join(REPO, "apps/web-voice/dist"),
        ...ports,
      ],
      environment: process.env,
    };
  }
  return {
    program: join(options.packageDir, "heem-server"),
    programArguments: ["supervise", ...data, ...ports],
    // No setting of this machine reaches it, as in packaging/server/smoke.sh.
    environment: Object.fromEntries(
      Object.entries(process.env).filter(
        ([name]) => !name.startsWith("HEEM_") && name !== "ESPEAK_DATA_PATH",
      ),
    ),
  };
}

/** The built server on this data folder. It says in its log on which port. */
async function runServer(dataDir: string, options: ServerOptions) {
  const { program, programArguments, environment } = programOf(
    dataDir,
    options,
  );
  const server = spawn(program, programArguments, {
    stdio: ["ignore", "pipe", "inherit"],
    env: {
      ...environment,
      NO_COLOR: "1",
      RUST_LOG: "info",
      ...(options.allowNetwork
        ? {}
        : {
            HTTPS_PROXY: NO_NETWORK,
            https_proxy: NO_NETWORK,
            NO_PROXY: "127.0.0.1,localhost",
            no_proxy: "127.0.0.1,localhost",
          }),
      ...options.env,
    },
  });
  const exited = new Promise<void>((resolve) => {
    server.once("exit", () => resolve());
    server.once("error", () => resolve());
  });
  let starts = 0;
  const stop = async () => {
    // Ctrl-C is the server's own way to stop, and a supervisor then stops its
    // server first. A server that hangs is killed.
    server.kill("SIGINT");
    server.kill("SIGCONT");
    const timer = setTimeout(() => server.kill("SIGKILL"), STOP_WAIT_MS);
    await exited;
    clearTimeout(timer);
    // A supervisor starts a server that ended again, and the test would not see it.
    if (starts > 1) {
      throw new Error(`the server ended by itself: it started ${starts} times`);
    }
  };
  try {
    const port = await new Promise<string>((resolve, reject) => {
      const fail = (why: string) => reject(new Error(`the server ${why}`));
      const timer = setTimeout(() => fail("did not start"), START_WAIT_MS);
      exited.then(() => fail("stopped before it listened"));
      createInterface({ input: server.stdout }).on("line", (line) => {
        console.log(`[server] ${line}`);
        const found = line.match(/HTTPS on \S*:(\d+)/)?.[1];
        if (!found) return;
        starts += 1;
        clearTimeout(timer);
        resolve(found);
      });
    });
    return {
      port: Number(port),
      stop,
      freeze: () => void server.kill("SIGSTOP"),
    };
  } catch (error) {
    await stop();
    throw error;
  }
}

/**
 * The built server with a fresh database, the built panel, the built web app
 * and a mail sink. With `packageDir` all of them come from that package.
 */
export async function startTestServer(options: ServerOptions = {}) {
  const dataDir = await mkdtemp(join(tmpdir(), "heem-e2e-"));
  const mail = await startMailSink();
  let running: Awaited<ReturnType<typeof runServer>> | undefined;
  /** Stop the server. What it stored stays, for `startAgain`. */
  const stopForNow = async () => {
    const stopping = running;
    running = undefined;
    await stopping?.stop();
  };
  const stop = async () => {
    try {
      await stopForNow();
    } finally {
      mail.stop();
      await rm(dataDir, { recursive: true, force: true });
    }
  };
  let hasSpeechModels = false;
  try {
    if (options.allowNetwork) hasSpeechModels = await linkKeptModels(dataDir);
    running = await runServer(dataDir, options);
  } catch (error) {
    await stop();
    throw error;
  }
  const { port } = running;
  return {
    /** The speech models are there already, from an earlier run. */
    hasSpeechModels,
    origin: `https://localhost:${port}`,
    dataDir,
    mail,
    stop,
    stopForNow,
    /**
     * It answers no more, and its connections stay open, as after a power cut.
     * Not for a package: there only the supervisor would stand still.
     */
    freeze: () => running?.freeze(),
    /**
     * Start it after `stopForNow`, on the same port and data folder. What `changed`
     * has comes in place of that of the first start.
     */
    async startAgain(changed: Pick<ServerOptions, "env" | "webAppDir"> = {}) {
      running = await runServer(dataDir, {
        ...options,
        httpsPort: port,
        ...changed,
      });
    },
  };
}

export type TestServer = Awaited<ReturnType<typeof startTestServer>>;
