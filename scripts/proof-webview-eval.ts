/// <reference types="node" />
// Reads the page of the real app on the emulator, through the inspector that a
// debug build's web view opens. It is for looking. A step that changes the page
// this way (to get past a fault and prove what lies behind it) is not a proof of
// the product, and its report says so. First forward the socket:
//
//   adb forward tcp:9333 localabstract:webview_devtools_remote_<pid of the app>
//   bun scripts/proof-webview-eval.ts 9333 '<a JavaScript expression>'
//
// The value of the expression is printed as JSON.
const [port, expression] = process.argv.slice(2);
if (!port || !expression)
  throw new Error("usage: proof-webview-eval.ts <port> <expression>");

const pages = (await (
  await fetch(`http://localhost:${port}/json`)
).json()) as { type: string; webSocketDebuggerUrl: string }[];
const page = pages.find((entry) => entry.type === "page");
if (!page) throw new Error("the app has no page");

const socket = new WebSocket(page.webSocketDebuggerUrl);
await new Promise<void>((resolve, reject) => {
  socket.onopen = () => resolve();
  socket.onerror = () => reject(new Error("the inspector cannot be reached"));
});
const answer = new Promise<unknown>((resolve) => {
  socket.onmessage = (event) => {
    const message = JSON.parse(String(event.data)) as {
      id?: number;
      result?: { result?: { value?: unknown }; exceptionDetails?: unknown };
    };
    if (message.id !== 1) return;
    resolve(message.result?.exceptionDetails ?? message.result?.result?.value);
  };
});
socket.send(
  JSON.stringify({
    id: 1,
    method: "Runtime.evaluate",
    params: { expression, returnByValue: true },
  }),
);
console.log(JSON.stringify(await answer, null, 1));
socket.close();
