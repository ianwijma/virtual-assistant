// A stand-in for the Heem server that knows no device: it answers every hello
// with a welcome without a device, as after an admin removed this desktop.
const at = "/tmp/tls";
Bun.serve({
  port: 8443,
  tls: { key: Bun.file(`${at}/key.pem`), cert: Bun.file(`${at}/cert.pem`) },
  fetch(request, server) {
    return server.upgrade(request) ? undefined : new Response("no");
  },
  websocket: {
    message(socket, text) {
      if (typeof text !== "string") return;
      const { type, id, body } = JSON.parse(text);
      if (type !== "session.hello") return;
      console.log("hello, with a credential:", body.credential !== undefined);
      socket.send(
        JSON.stringify({
          type: "session.welcome",
          id: 1,
          re: id,
          body: {
            version: { major: 1, minor: 0 },
            server_version: "stand-in",
            household_name: "Home",
          },
        }),
      );
    },
  },
});
