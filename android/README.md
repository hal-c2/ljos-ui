# The Android project template

`ljos android bundle` and `ljos android run` copy this Gradle project into
the target directory (`<target>/android/<package>/`), fill in the
application's id, label and library, put the library cargo-ndk built for
each ABI into `app/src/main/jniLibs`, and run Gradle. Nothing here is built
in place.

| Placeholder (between two `@` in the files) | What `ljos android` writes |
|---|---|
| `APPLICATION_ID` | `--application-id`, by default `dev.ljos.<package>` |
| `LABEL` | `--label`, by default the package's name |
| `LIB_NAME` | the package's library (`lib<name>.so`) |
| `PERMISSIONS` | a `<uses-permission>` of each of `permissions` |
| `VERSION_CODE`, `VERSION_NAME` | `version_code`, by default MAJOR·1 000 000 + MINOR·1 000 + PATCH of the package's version, and that version |
| `LINKS` | a VIEW filter on the activity for each of `schemes` |
| `OWN_INCLUDE`, `OWN_DEPENDENCY` | the `:own` library, when the package names `dir` |

What an application adds goes in its `Cargo.toml`:

```toml
[package.metadata.ljos.android]
permissions = ["CAMERA", "POST_NOTIFICATIONS"]
# Links of these schemes open the application at them (`scheme://…`).
schemes = ["example"]
# Its own Java (src/), resources (res/) and manifest entries
# (AndroidManifest.xml), beside Cargo.toml.
dir = "android"
# The namespace of that library's R, by default `<application id>.own`.
namespace = "org.example.app"
# What its Java uses.
dependencies = ["androidx.core:core:1.17.0"]
# By default made from the package's version.
version_code = 7
```

- `dir` is built as a library, `own/` in the project, which the application
  depends on: Gradle merges its manifest into the template's, so it can add
  receivers, services, `<queries>`, `<uses-feature>` and attributes of
  `<application>` (an icon, `allowBackup`); one the template sets too needs
  `tools:replace`. Its Java can't see the template's classes. A receiver or
  service runs in a process the system may start without the activity, so it
  loads the application's library itself (`System.loadLibrary`) before
  calling into it.
- A link of a scheme in `schemes` goes to the application's router
  (ARCHITECTURE.md §10.4): the one that started it, and, since the activity
  is `singleTask`, the ones it is handed while running.

- GameActivity 4.4.0 (what android-activity 0.6.1 is written against),
  minSdk 26, targetSdk 36, arm64-v8a and x86_64.
- The manifest takes every configuration change, so a rotation, a fold or a
  new font scale resizes the running application instead of making the
  activity again (ARCHITECTURE.md §10.2).
- `dev.ljos.LjosActivity` hands Back to the application through the
  activity's back dispatcher (since API 33 the system's gesture never
  reaches the native side as a key).
- `dev.ljos.LjosServices` is the system's services for the native side
  (`ljos_jni`): the clipboard, the opener of links, the application's own
  directories, and its secrets, kept with AES-GCM under a key in the Android
  Keystore. Keep its methods if the application shrinks its code (R8): the
  native side calls them by name.
- `dev.ljos.LjosCamera` is the system's cameras for ljos_media's
  `Camera`: Camera2 streams YUV_420_888 pictures into an `ImageReader`, and
  each one's planes reach the native side as direct buffers with their
  strides. An application that uses a camera declares `"CAMERA"` in
  `[package.metadata.ljos.android] permissions` and asks for it
  (QtCore's `CameraPermission`) before starting the camera; without it the camera's
  `error` says the system refused.
- `dev.ljos.LjosWebView` is the system's WebView for ljos_webengine's
  `WebEngineView` (the `webengine` feature of `ljos`). Each view's WebView
  sits in a layout of the activity under the application's surface and is
  never shown: it draws into an `ImageReader`, whose pictures the native
  side makes the view's image. An application that loads pages from the
  network declares `"INTERNET"` in `[package.metadata.ljos.android]
  permissions`; `file:`, `data:` and `loadHtml` pages need nothing.
- The inspector: `ljos android run --mcp=inspect` builds the library with
  `ljos/mcp` and starts the activity with the `dev.ljos.MCP` extra, which
  `LjosActivity` hands to the application as `LJOS_MCP` (in a debuggable
  package only), with its files directory as `LJOS_MCP_DIR`.
  `app/src/debug/AndroidManifest.xml` gives a debug package the INTERNET
  permission its loopback socket needs. `ljos android connect` then forwards
  a port of the computer to it and writes a token file that `ljos observe`
  and `ljos attach` take.
- Saves while it runs: `ljos android run --watch` builds the library with
  `ljos/dev` and starts the activity with the `dev.ljos.SOURCES` extra (a
  loopback port and a token), which `LjosActivity` hands to the application
  as `LJOS_DEV_SOURCES` (in a debuggable package only), with its files
  directory as `LJOS_DEV_DIR`. `adb reverse` leads that port, which the phone
  chose, to the computer; the application connects to it and writes each save
  into its user directory, or `ljos-dev/` in its files directory, where it is
  applied.
- Gradle 8.13 with AGP 8.13 runs on JDK 21; `ljos android` passes the JDK in
  `JAVA_HOME` to Gradle. A release is signed with the key in
  `LJOS_ANDROID_KEYSTORE` (with `LJOS_ANDROID_KEYSTORE_PASSWORD`,
  `LJOS_ANDROID_KEY_ALIAS` and `LJOS_ANDROID_KEY_PASSWORD`), read as Gradle
  runs so no password is written into the project; without it, with the
  debug key. `ljos android` makes a relative `LJOS_ANDROID_KEYSTORE`
  absolute against the directory it runs in; Gradle run by hand in the
  generated project reads it against `app/`, so give it an absolute path.
