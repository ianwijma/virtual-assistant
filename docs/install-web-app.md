# Use Heem in a browser

The web app is Heem without installing an app. It is the same app as on the
phone, on a phone, a tablet or a computer. This is the web app's part of the
install guide, for a server that is installed and set up.

Status: a part for the install guide, which takes it from here. The steps for
an iPhone and an iPad are not tried on a real one yet.

## 1. Trust your server, once on each device

Heem runs in your own home, so your browser does not know it yet. Without this
step the browser warns you, and Heem cannot use the microphone or open without
home.

1. Connect the device to your home network.
2. In the browser, open `http://` with the address of your server, such as
   `http://192.168.1.20`. Type `http`, without an `s`. The address is the one
   you chose when you set up the server.
3. Touch **Download the certificate**.
4. Follow the pictures under **Trust it on this device**. Firefox on a computer
   has steps of its own, also when Chrome on that computer trusts Heem already.
5. Close the browser and open it again.

To be sure that the certificate is really yours, open **Check the certificate
first** on that page. It tells how to compare it with the server's log.

## 2. Open it and set it up

Touch **Open web app** on the same page, or in the menu of the admin panel.
Keep a bookmark: it is the address of your server with `/app`.

| | Personal | Household |
|---|---|---|
| For | Your own phone, tablet or computer | A screen in a room, for everybody |
| You need | Your email address, and the code that you get | An admin who approves it in the admin panel |
| It shows | The whole app | The idle screen, with talking, lists and timers |

- **On a computer that others use too:** what Heem saved stays in the browser
  when you close it. Sign out when you are done.
- **Heem works in one tab at a time.** Another tab offers **Use here**.

## 3. Talk to it

Touch **Talk to Heem**, or your assistant's own name, and allow the microphone.
Heem only listens while its page is in view.

- **When the browser refuses the microphone,** a bar says what to do. Typing
  always works.
- **To call it by its wake word** on a personal page, open Settings, Voice,
  Listening. A household screen does it from the start.

## 4. Without home

The first time, leave Heem open until it says "Heem now opens without home too."
After that it opens when your server is off or out of reach.

- You can read, and change lists and timers. The changes are sent when home is
  back.
- The assistant and voice need home.
- **A timer rings only while Heem is open.** For an alarm that has to wake you,
  use the Android app or a household device.
- **A browser may clear what it saved.** Safari can do so after 7 days in which
  you did not use Heem. Changes that were not sent are then lost, and you set it
  up again.

## 5. Away from home

This needs [Tailscale](https://tailscale.com) on the server's computer and on
your device, in the same Tailscale network. The server needs no setting for it.

1. Find the Tailscale address of the server. Either:
   - run `tailscale ip -4` on the server's computer, or
   - open the Tailscale app on your device and look for the server's computer.
     It is a number that starts with `100.`
2. Open `https://`, that address and `/app`, such as `https://100.64.0.5/app`.
   The certificate of step 1 counts here too.
3. Set it up again. For a browser this is another web app, with a sign-in and
   saved changes of its own.

Back home, open the address of your home again. That first set-up is still
there.

## Updates

**Update the server first, then the apps on your devices.** A newer app may not
keep its connection to an older server. The web app comes with the server, so
it needs no update of its own: it says "Heem … is ready", with **Load**.

If the server went back to an older version, the web app says so and keeps your
changes until the server is updated.
