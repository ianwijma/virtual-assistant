# Signing in with Google

Signing in to Heem with a Google account, besides the mailed code. Part of
[the server design](README.md). How a device joins after that is in
[pairing](pairing.md).

Status: agreed.

## Design

- **A person types a short code on Google's own page** (decision 2565).
  Google sends nobody back to a server at home: it asks for an address on
  the internet, with https. So the device shows a code, the person types it
  on Google's page, there or on any other phone or computer, and the device
  goes on by itself.
- **It takes the place of the mailed code.** An accepted sign-in goes on with
  the registration of the device, as after a code. The mailed code always
  stays.
- **The button "Sign in with Google" is there once an admin has set Google
  up:** in the admin panel and in the apps. The first admin of a household
  uses the mailed code.
- **Google tells only who it is:** the scopes are `openid` and `email`. Heem
  cannot see mail or files, and stores nothing Google gives but the id and
  the address of a linked account.

## Whom an account signs in

1. The person who linked the account.
2. Otherwise the person whose address in Heem is the address of the
   account, when Google itself hands out that address: one of Gmail, or of a
   company that has its mail at Google. Of any other address Google only
   knows that the person had it once, so such an account is linked first.

An account that fits nobody is refused. It never makes a person.

## Linking an account

- **A person links other Google accounts on their own page** in the admin
  panel (decision 2566), with the same code. They remove them there too.
- **An account signs in one person.** One that somebody else linked, or that
  has somebody else's address, is refused.
- **The person gets a notification when an account is linked,** as whoever
  has their unlocked device could do it.
- An admin does not see or change the linked accounts of others. Removing a
  person from the household ends their sign-in in every way.

## The household's own app at Google

Each household registers its own app, as was decided for email (decision
719). An admin does this once, with the steps on the page "Google sign-in":

1. Make a project in the Google Cloud console.
2. Fill in its branding, for the audience External.
3. Make a client of the type "TVs and Limited Input devices".
4. Copy the client ID and the client secret into Heem.

There is no address to send people back to. Google asks for no review for
these two scopes.

- The client ID is in the table `google_sign_in_settings`, the secret in the
  vault as `google_sign_in.client_secret`. It is never sent back.
- The test asks Google for a code, which nobody types. It tells whether the
  client ID is right. Whether the secret is right shows at the first
  sign-in.
- Emptying the client ID ends signing in with Google and removes the
  secret. The linked accounts stay for when it is set up again.

## How it works

- `signin.methods_read` is answered to anyone with `signin.methods`: whether
  Google is set up.
- `signin.google_start` is answered with `signin.google_code`: the code, the
  address of Google's page, how long it works, and a secret token of this
  attempt.
- The device asks with `signin.google_check` every 3 seconds, and at once
  when the person comes back to it. The answer is `signin.google_waiting`,
  `signin.accepted` or `signin.google_refused` with the reason. Linking does
  the same with `google_accounts.link` and `google_accounts.link_check`.
- **The server asks Google no more often than Google wants,** whatever the
  devices ask.
- **An attempt is not bound to a connection:** a phone drops its own while
  its person is on Google's page. What Google answered is kept for two
  minutes. The attempts are in memory: after a restart the person starts
  again.
- **An attempt is used once.** A sign-in ends when a device is registered
  with it, on whichever connection; naming the device may take an hour. A
  linking links once, and asking again only tells which accounts are linked
  now.
- **Going back or leaving the page ends the attempt,** with
  `signin.google_cancel` or `google_accounts.link_cancel`, also while Google
  is being asked. Linking only happens in answer to a check, so an attempt
  nobody asks about links nothing.
- **A linking also ends with who asked for it:** when the device is signed
  out or the person removed while Google is being asked, nothing is linked.
- **When an admin changes or empties the app at Google, every attempt
  ends.**
- **The device shows by itself that a code has run out,** also without a
  connection. It is told how long the code works, not until what time, as
  its clock may be wrong.
- **The token of a linking signs nobody in,** and that of a sign-in links
  nothing.
- **Codes of Google count with the mailed codes** a place may ask for: 40 an
  hour.
- The answer comes straight from Google, over TLS, to a request with the
  household's own secret. The server checks who it is from, whom it is for
  and until when it holds.

## What to know

- **A person must only type a code they asked for themselves.** Whoever types
  the code of somebody else signs that device in as themselves. That is so
  with every sign-in of this kind. Google's page names the app, and only a
  device that reaches the server can ask for a code.
- **Accepted: a device nobody uses.** When the reply that registers a device
  gets lost, the person signs in again. The first device stays in the list
  until it is removed.
- **Accepted: closing the page at the very moment Google answers** can still
  link the account. The person approved it at Google themselves, and gets the
  notification.

## Verified and assumed

- Verified with a stand-in for Google: the whole way of a sign-in, a linking
  and the refusals.
- From Google's documentation, never tried with a real account: its answers,
  and that the answer to a code says who the person is (`id_token`).

## Open questions

- "Also another account": whom does a Google account sign in that nobody
  linked?
  Reading: the person with the same address, but only for an address that
  Google itself hands out. Any other account is linked first.
- What does a person see in the apps to link an account?
  Reading: nothing at first; it is on their own page in the admin panel,
  which every member can open.
