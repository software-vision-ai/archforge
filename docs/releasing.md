# Releasing Archforge

Every push to the `release` branch runs `.github/workflows/release.yml`. It builds every package
on GitHub's runners and creates or updates a **draft** GitHub release named `Archforge v<version>`.
Nobody sees a draft until it is published.

## Versions

The version lives in one place, `[workspace.package] version` in the root `Cargo.toml`, and moves
only through the version tool:

```sh
cargo xtask version              # prints it, e.g. 0.1.0
cargo xtask version 0.2.0        # or 0.2.0-rc.1; updates Cargo.toml and Cargo.lock
```

A release adds features as a minor version (0.2.0, 0.3.0); a release of fixes alone is a patch
(0.2.1). A version with a suffix (`0.2.0-rc.1`) is a pre-release. A version that is published
can't be released again, so the next release always bumps it first.

## Cutting a release

1. **Bump the version** on `main` with the version tool, through a pull request as any change.
2. **Push `main` to `release`:**

   ```sh
   git push origin main:release
   ```

   The workflow starts by itself.
3. **Wait for the draft.** After about 40 minutes the Releases page has the draft
   `Archforge v<version>`, with every package, `SHA256SUMS` and 104 screenshots: the README
   gallery's 8, which the workflow makes no draft without, and the 96 guide pictures
   of the wiki and the user manual (see [Screenshots](#screenshots)). Its notes are Archforge's own
   lines (install Dolt first, which packages are signed, what isn't available yet) above GitHub's
   notes from the pull requests merged since the last release: *What's Changed*, *New Contributors*
   and the *Full Changelog* link.
4. **Check it.** Download a package or two, and follow the
   [release checklist](release-checklist.md) in the running app.
5. **Publish** the draft on GitHub. Publishing creates the tag `v<version>` on the commit that was
   built.
6. **Look at the pictures.** A release becomes the latest once it is published, and the README's
   gallery then shows its screenshots: open the repository's front page in a light and in a dark
   appearance and see that all four load. A pre-release never becomes the latest, so the README
   keeps showing the previous release's pictures; check the pre-release's own instead, at
   `releases/download/v<version>/screenshot-<name>-<light|dark>.png`.

Pushing to `release` again before publishing rebuilds the same draft: its packages and notes are
replaced. Once the draft is published, the workflow refuses that version, so bump it first.

**Dry runs:** a pull request that touches `packaging/`, the workflow or `rust-toolchain.toml` (the
Rust version every package is built with), and a run started by hand (*Actions → Release → Run
workflow*), build and check every package without releasing anything; the packages stay on the run
as artefacts.

## What gets built

| System | Packages | Built on |
|---|---|---|
| macOS 11 or later, universal (Apple silicon and Intel) | `archforge-<v>-macos-universal.dmg` | `macos-15` |
| Windows 10 or later, x64 | `archforge-<v>-windows-x64.msi`, `archforge-<v>-windows-x64.zip` | `windows-latest` |
| Windows 11 on ARM, ARM64 | `archforge-<v>-windows-arm64.msi`, `archforge-<v>-windows-arm64.zip` | `windows-11-arm` |
| Linux x86_64 and aarch64, glibc 2.35 or later | `archforge-<v>-linux-<arch>.{AppImage,AppImage.zsync,deb,rpm,tar.gz}` | `ubuntu-22.04`, `ubuntu-22.04-arm` |

The macOS and Linux packages carry `archforge-cli`, the command-line tool agents run
(`archforge-cli mcp --bridge <port>`), which the in-app chat is to start. It is built in release
mode with the application and placed beside its executable, where `archforge_control::cli_path`
finds it:

| Package | The application | `archforge-cli` |
|---|---|---|
| macOS dmg | `Archforge.app/Contents/MacOS/archforge` | `Archforge.app/Contents/MacOS/archforge-cli`, universal too |
| Linux tar.gz (and the Flatpak made from it) | `bin/archforge` | `bin/archforge-cli` |
| Linux deb and rpm | `/usr/bin/archforge` | `/usr/bin/archforge-cli` |
| Linux AppImage | `usr/bin/archforge` inside the image | `usr/bin/archforge-cli` inside the image |

Inside the macOS bundle it is covered when the bundle is signed and notarised: the signing step
signs it first, with the same identity and the hardened runtime, then the bundle. The workflow
checks that every package holds it, and that the dmg's and the AppImage's report the release's
version (`archforge-cli --version`). The Windows packages don't carry it yet.

Each comes from its script under `packaging/`. Every package reports its version, commit and date
(`archforge --version`): the workflow sets `ARCHFORGE_BUILD_SHA` and `ARCHFORGE_BUILD_DATE`, which
`apps/archforge/build.rs` reads; a plain `cargo build` reports a dev build. Where a system takes
only numbers (the macOS bundle, the Windows installer and version resource), a pre-release carries
its numbers alone, `0.2.0` of `0.2.0-rc.1`; file names keep the whole version.

## Screenshots

The README's gallery shows four screens in the visitor's appearance: Home, an ER diagram, a UML
class diagram and File → Generate. The pictures are never committed. The workflow renders them
from the release's own commit with `cargo xtask screens --gallery <dir>` (the screens and their
file names are `GALLERY` in `xtask/src/screens.rs`) and attaches them to the release as
`screenshot-<name>-<light|dark>.png`. The same command renders 48 guide screens beside
them (`WIKI_GALLERY`, published as `screenshot-guide-<name>-<light|dark>.png`), which the README
doesn't show: the wiki shows them, and the user manual's
[Going further](manual/05-uml-class-model.md#going-further) shows those of its sections. The
README, the wiki and the manual load them from `releases/latest/download/`, so every published
release refreshes them, and they show the latest release. A pre-release carries its own
pictures too, but `latest` skips it.

The gallery stays whole in two ways:

- **The workflow refuses a release without it.** After rendering, the Screenshots job checks that
  every `screenshot-*.png` the README names is among the pictures. The draft needs that job, so a
  missing picture stops the release before anything is published. A test in `xtask/src/screens.rs`
  keeps `GALLERY` and the README's pictures in step, another that every `WIKI_GALLERY` screen
  is one the snapshot example draws and that no two published pictures share a name, a third
  that every guide picture the manual loads is one `WIKI_GALLERY` publishes, and a fourth that
  the numbers of pictures this page gives are the galleries' own.
- **Look after publishing**, as step 6 above says: the front page for a release, the
  pre-release's own `releases/download/v<version>/` files for a pre-release. A draft can't be
  checked through `latest`.

A release published without the pictures (v0.1.0 was, before the Screenshots job existed) shows
broken pictures on the front page until they are attached. Render them from that release's tag
into a clean `dist/screenshots`:

```sh
git switch --detach v<version>
rm -rf dist/screenshots && mkdir -p dist/screenshots
cargo xtask screens --gallery dist/screenshots
```

A tag older than the `--gallery` option (v0.1.0 is one) ignores it and writes every screen to
`plan/screens/<screen>-<light|dark>.png` instead. Copy the four screens `GALLERY` names to their
gallery names there (a tag older than `WIKI_GALLERY` has no guide screens to attach):

```sh
rm -rf dist/screenshots && mkdir -p dist/screenshots
cargo xtask screens
for pair in home:home workspace-cross-schema:er-diagram workspace-class-members:class-diagram workspace-generate:generate; do
  for theme in light dark; do
    cp "plan/screens/${pair%%:*}-$theme.png" "dist/screenshots/screenshot-${pair##*:}-$theme.png"
  done
done
```

Look at them before uploading: rendered from the tag, they show only what that release has. Then
attach them with a `SHA256SUMS` that lists them, made from the release's own files (on macOS,
`shasum -a 256` in place of `sha256sum`):

```sh
assets=$(mktemp -d)
gh release download v<version> --dir "$assets"
cp dist/screenshots/*.png "$assets"/
rm "$assets/SHA256SUMS"
(cd "$assets" && sha256sum -- * >SHA256SUMS)
gh release upload v<version> dist/screenshots/*.png "$assets/SHA256SUMS" --clobber
```

The packages themselves stay as they were; only the pictures and the checksum list change.

To change what the gallery shows, edit `GALLERY` and the README's Screenshots section together (a
test keeps them in step), and render them locally with the same command to look at them first. To
change the guide screens, edit `WIKI_GALLERY` together with the wiki pages and the manual's
sections that load them.

## Signing the macOS package

No release is signed yet: 0.16.0 and those before it ship the disk image unsigned, so macOS asks
before it first opens Archforge, as the README says. Once the six secrets below are set, a release's
disk image is signed with a Developer ID, notarised by Apple and stapled, and macOS opens Archforge
without a warning. Signing needs no change to the workflow, and the release's notes say by
themselves whether the macOS package is signed. Three pages say that the packages are not signed,
and change in the pull request before the first signed release: the README's *Get started*, the
manual's [introduction](manual/01-introduction.md) and
[Getting started](manual/02-getting-started.md).

With the secrets set, the macOS job's **Sign, notarise and staple the disk image** step runs
`packaging/macos/package.sh <version> --sign`. The script signs `archforge-cli` and then the bundle,
both with the hardened runtime, builds the disk image again and signs it. Then it sends the image to
Apple's notary service and staples Apple's ticket to it. If Apple refuses the image, the script
prints Apple's log of why and fails. The **Check the disk image** step then checks the signatures,
the hardened runtime of both executables, Gatekeeper's verdict and the stapled ticket.

The Windows packages are not signed yet, so Windows SmartScreen asks before it first opens
Archforge, as the README says.

### When a run signs

A pull request's run never signs. The workflow skips the signing step for every pull request, so the
disk image stays unsigned and the run needs no secrets. For the other runs, which of the six
secrets are set decides:

| Run | No secret set | All six set | Some set |
|---|---|---|---|
| Push to `release`, or a run started by hand | Unsigned, with a warning | Signed, and sent to Apple | Fails and names the missing secrets |

The secrets are repository secrets (*Settings → Secrets and variables → Actions*). GitHub never
gives them to a pull request's run from a fork, and the skipped step keeps them from every other
pull request's run.

### The six secrets

| Secret | What it holds |
|---|---|
| `MACOS_CERTIFICATE_P12` | The Developer ID Application certificate and its private key, as a `.p12` file, in base64 |
| `MACOS_CERTIFICATE_PASSWORD` | The password the `.p12` file was exported with |
| `MACOS_SIGNING_IDENTITY` | The certificate's name, such as `Developer ID Application: Name (TEAMID)` |
| `MACOS_NOTARY_KEY_P8` | The App Store Connect API key's `.p8` file, in base64 |
| `MACOS_NOTARY_KEY_ID` | The API key's Key ID |
| `MACOS_NOTARY_ISSUER` | The Issuer ID of the team's API keys |

To make the three certificate secrets, on a Mac that holds the Developer ID Application
certificate:

1. In Keychain Access, find the certificate, select it together with its private key, and choose
   **File → Export Items…**. Save it as a `.p12` file with a password.
2. Copy the file in base64 and paste it as `MACOS_CERTIFICATE_P12`:

   ```sh
   base64 -i cert.p12 | pbcopy
   ```

3. Set `MACOS_CERTIFICATE_PASSWORD` to the export password.
4. Set `MACOS_SIGNING_IDENTITY` to the certificate's name. `security find-identity -v -p codesigning`
   lists it.
5. Delete the `.p12` file.

To make the three notary secrets:

1. In App Store Connect, open **Users and Access → Integrations → Team Keys** and make a key with the
   Developer role or higher.
2. Download its `.p8` file. Apple lets you download it only once.
3. Copy the file in base64 and paste it as `MACOS_NOTARY_KEY_P8`:

   ```sh
   base64 -i AuthKey_XXXX.p8 | pbcopy
   ```

4. Set `MACOS_NOTARY_KEY_ID` to the key's Key ID, and `MACOS_NOTARY_ISSUER` to the Issuer ID shown
   above the list of keys.

### Renewing them

A Developer ID certificate lasts five years. Before it expires, make a new one in the Apple
Developer account, export it as above, and replace `MACOS_CERTIFICATE_P12` and
`MACOS_CERTIFICATE_PASSWORD`. If the new certificate's name differs, replace
`MACOS_SIGNING_IDENTITY` too.

An API key does not expire, but it can be revoked in App Store Connect. If it is, make a new one and
replace `MACOS_NOTARY_KEY_P8`, `MACOS_NOTARY_KEY_ID` and `MACOS_NOTARY_ISSUER`.

An expired certificate or a revoked key fails the signing step, and the workflow makes no draft.

### Checking a disk image by hand

On a Mac, check a downloaded disk image with these commands:

```sh
dmg=archforge-<version>-macos-universal.dmg
codesign --verify --strict --verbose=2 "$dmg"
xcrun stapler validate "$dmg"
hdiutil attach "$dmg" -readonly -nobrowse -mountpoint /tmp/archforge-dmg
app=/tmp/archforge-dmg/Archforge.app
codesign --verify --strict --deep --verbose=2 "$app"
codesign -d --verbose=2 "$app/Contents/MacOS/archforge"
codesign -d --verbose=2 "$app/Contents/MacOS/archforge-cli"
spctl --assess --type execute -vv "$app"
hdiutil detach /tmp/archforge-dmg
```

Both `codesign --verify` commands say `valid on disk` and `satisfies its Designated Requirement`.
`stapler validate` says `The validate action worked!`. Both `codesign -d` commands show `runtime`
in the `flags=` of their `CodeDirectory` line. `spctl` says `accepted` and
`source=Notarized Developer ID`.

Then open the disk image on a Mac that has never run Archforge, as the
[release checklist](release-checklist.md#9-the-macos-disk-image) says.
