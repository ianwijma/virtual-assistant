# Android project

## The sideload test key

`sideload-test.jks` is public on purpose. It is not a secret.

- The app is sideloaded for now and is not in a store.
- Every APK, local or from CI, is signed with this one key, so a new APK
  installs over the old one without removing it first.
- The password is `android`, the alias is `sideload-test`.
- Anyone can sign an APK with it, so it is not safe for a store. A lasting,
  secret release key is chosen before a store release.

Made once with keytool: PKCS12, RSA 2048, valid for 10000 days.
