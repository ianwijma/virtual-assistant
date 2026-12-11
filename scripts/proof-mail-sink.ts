/// <reference types="node" />
// A mail server that keeps every mail as a file and delivers none, for the
// Android voice proof: the server's sign-in codes land here.
//
//   bun scripts/proof-mail-sink.ts <port> <folder>
import { mkdirSync, writeFileSync } from "node:fs";
import { createServer } from "node:net";
import { join } from "node:path";
import { createInterface } from "node:readline";

const [port, folder] = [Number(process.argv[2]), process.argv[3]];
if (!port || !folder)
  throw new Error("usage: proof-mail-sink.ts <port> <folder>");
mkdirSync(folder, { recursive: true });
let count = 0;

createServer((socket) => {
  socket.on("error", () => {});
  const say = (line: string) => socket.write(`${line}\r\n`);
  let mail: string[] | undefined;
  createInterface({ input: socket }).on("line", (line) => {
    if (mail) {
      if (line !== ".") {
        mail.push(line);
        return;
      }
      count += 1;
      writeFileSync(join(folder, `mail-${count}.txt`), mail.join("\n"));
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
}).listen(port, "127.0.0.1", () => console.log(`[mail-sink] on ${port}`));
