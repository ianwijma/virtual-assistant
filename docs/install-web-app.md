# Use Heem in a browser

The web app is Heem without installing an app. It is the same app as on the
phone, on a phone, a tablet or a computer. This is the web app's part of the
install guide, for a server that is installed and set up.

Status: a part for the install guide, which takes it from here. The steps for
an iPhone and an iPad are not tried on a real one yet.

The addresses below are for a server on its usual ports. When those were changed,
type the port behind the address. `http` and `https` each have their own, such as
`http://192.168.1.20:8080` and `https://192.168.1.20:8443/app`.

## 1. Trust your server, once on each device

Heem runs in your own home, so your browser does not know it yet. Without this
step the browser warns you, and Heem cannot use the microphone or open without
home.

1. Connect the device to your home network.
2. In the browser, open `http://` with the address of your server, such as
   `http://192.168.1.20`. Type `http`, without an `s`. The address is the one
   that was chosen when the server was set up.
3. Touch **Download the certificate**. Do not install it yet.
4. Check that it is really yours (on Android, first read the part below). Open **Check the certificate first** on that
   page and compare the fingerprint with the one in the server's log. If you
   cannot read that log, ask who set up the server. Stop when they differ. You
   can skip this check on a home network where you trust everybody.
5. Follow the pictures under **Trust it on this device**. Firefox on a computer
   has steps of its own, also when Chrome on that computer trusts Heem already.
6. Close the browser and open it again.

**On Android** use Chrome: Firefox there is not tried. Android may show the
fingerprint only after you installed the certificate. Then do step 5 first, and
compare before you open Heem or anything else. Search the settings for "Trusted
credentials", or on a Samsung "View security certificates", and look under
"User". The names may differ on your phone. Remove the certificate when the
fingerprint differs.

## 2. Open it and set it up

Touch **Open web app** on the same page, or in the menu of the admin panel. Make
a bookmark of the page that opens.

| | Personal | Household |
|---|---|---|
| For | Your own phone, tablet or computer | A screen in a room, for everybody |
| You need | Your email address, and the code that you get | An admin who approves it in the admin panel |
| It shows | The whole app | The idle screen, with talking, lists and timers |

- **Heem works in one tab at a time.** Another tab offers **Use here**.
- **On a computer that others use too,** give each person a browser profile or
  an account of their own. What Heem saved stays in the browser when you close
  it, and anyone who uses that browser can open it.
- **When you are done there,** sign out in the settings, at each address where
  you set Heem up. Signing out needs home. Without home, use **Reset this app**:
  it clears this browser too, with changes that were not sent. An admin then
  removes the device from the list in the admin panel.

## 3. Talk to it

1. On a household screen, touch the idle screen first.
2. In the Overview, touch **Talk to Heem**, or your assistant's own name.
3. Touch the figure. That starts the call.
4. Allow the microphone.

Heem only listens while its page is in view.

- **When the browser refuses the microphone,** a bar says what to do. Typing
  always works.
- **To call it by its wake word** on a personal page, open Settings, Voice,
  Listening, and turn on **While Heem is open and in view**. A household screen
  does it from the start.
- **When a bar says that Heem does not hear the wake word yet,** touch **Start
  listening**. Some browsers want one touch each time the page was loaded.

## 4. Without home

The first time, leave Heem open until it says "Heem now opens without home too."
After that it opens when your server is off or out of reach.

- You can read, and change lists and timers. The changes are sent when home is
  back.
- The assistant and voice need home.
- **Do not count on a browser to wake you.** A closed page cannot ring, and a
  browser may pause an open one or keep it silent. That also holds for a
  household screen in a browser. Set such an alarm on a device with the
  installed app.
- **A browser may clear what it saved.** Safari can do so after 7 days on which
  you used Safari but did not touch Heem. Changes that were not sent are then
  lost, and you set it up again.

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
keep its connection to an older server.

The web app comes with the server, so you never update it yourself. While it is
open it says "Heem … is ready", with **Load**. When it was closed everywhere, the
new version opens by itself.

If the server went back to an older version, the web app says so and keeps your
changes until the server is updated.
