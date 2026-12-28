# Portable release bundles

Portable bundles provide a repeatable archive containing the graphical editor and command-line
tools. A pushed `v*` tag uses the exact tag name as the embedded bundle version, verifies every
archive against its neighboring SHA-256 file, records GitHub artifact provenance, and publishes
all platform assets on the corresponding GitHub Release. Installer, platform code signing and
notarization, and automatic updates remain separate milestones. The graphical editor separately
maintains isolated local crash-recovery records for committed unsaved ROM changes.

The first complete hosted development matrix is GitHub Actions run
[`31661670448`](https://github.com/YungRaj/lunar-magic/actions/runs/31661670448) at exact commit
`8e1831def854249801dcccc3d0c4e6c9d29060ee`. All four package jobs completed successfully and
uploaded non-expired `0.1.0-dev` artifacts: Linux x86-64 (`9166459522`, 12,560,717 bytes), Windows
x86-64 (`9166481149`, 8,800,289 bytes), Apple Silicon macOS (`9166444227`, 9,503,398 bytes), and
Intel macOS (`9166500547`, 9,968,570 bytes). This proves the hosted build/test/package/upload path;
the tag-only publication job was correctly skipped and therefore is not evidence of a published
release. Each downloaded artifact was then independently extracted: all four neighboring SHA-256
files validate, every tar contains the exact eight required payloads, and every `LMRELEASE1`
manifest binds their byte lengths and digests.

FuSoYa's authoritative Lunar Magic 3.63 download is itself a portable WinZip file (SHA-256
`305efeaae3c593e45f98d2c82281ae2a98abfb667080a52a78d21ba7799da7da`) with five archive entries:
32-bit and 64-bit `Lunar Magic.exe`, `readme.txt`, `Lunar Magic.chm`, and the `x64/` directory. It
has no installer, signing/notarization workflow, or automatic updater. Those Rust distribution
extensions are useful hardening, but are not missing original Lunar Magic features.

## Bundle contents

`lm-package` creates `lunar-magic-rust-VERSION-TARGET.tar.gz` and a neighboring
`.tar.gz.sha256` checksum plus a canonical `.tar.gz.update` update manifest. The archive contains
one top-level directory and these files in a stable order:

- `lm-launcher`, `lm-native`, `lm-cli`, and the isolated `lm-libretro` live-emulator backend (with `.exe` on Windows)
- `README.md`
- `LICENSE-MIT` and `LICENSE-APACHE`
- `RELEASE-MANIFEST.txt`

The release manifest records the version, target, byte length, and SHA-256 digest of every other
payload. Tar ownership, timestamps, modes, ordering, and gzip timestamps are normalized, so the
same inputs and arguments produce byte-identical archives. Inputs must be bounded regular files.
Publication uses create-new semantics and cleans up a newly created archive if its checksum cannot
or update manifest cannot also be created; an existing output is never replaced. The bounded
`LMUPDATE1` manifest binds the version, platform target, archive filename, exact byte length, and
SHA-256 digest. Consumers reject non-newer versions, wrong targets, malformed components, length
mismatches, and digest mismatches before offering an update.

After verification, the updater stages the archive with create-new semantics in an explicitly
selected directory, flushes it to stable storage, reopens it, and repeats the complete
version/target/length/digest verification. Verification failures create no file, collisions never
replace an existing archive, and write/reopen/final-verification failures remove only the newly
created staged file.

In the native editor, choose **Help → Stage verified update…**, select the `.update` file beside
its declared archive, review the verified version/platform/name/size, then explicitly choose a
staging folder. Merely selecting an offer creates no files. Once staging succeeds, either keep the
verified archive only or explicitly choose an install root. The latter extracts a new immutable
version directory, atomically activates its checksummed selector, and reports the exact executable
the launcher will use. An activation failure removes the newly extracted directory and leaves no
new selector. The editor never replaces its running executable or relaunches implicitly: exit and
restart through `lm-launcher`, with the prior selector retained for rollback.

The extraction core installs a verified bundle into a brand-new
`lunar-magic-rust-VERSION-TARGET` directory. It never edits the running version in place. Only flat
regular files below that exact archive prefix are accepted; links, devices, traversal, nested paths,
duplicates, invalid tar checksums/sizes, decompression overflow, and missing required executables
fail with complete cleanup of the new directory. An existing version directory is preserved.

Version activation uses a small `LMCURRENT1` selector in the install root, never an in-place binary
replacement. The selector binds a direct child version directory and executable filename to the
executable's SHA-256 digest, is published via a synced same-directory temporary rename, and retains
the prior valid selector for rollback. Resolution canonicalizes containment and rehashes the target
before launch, so a moved, external, or modified executable fails closed.

Users start `lm-launcher` from the install root. It resolves and verifies the current selector,
forwards all operating-system arguments directly to the selected immutable `lm-native` without a
shell, waits for that process, and returns its exit status. The launcher is included in every
platform archive and bound by both release and update manifests.

## Build and verify locally

For a native Linux x86-64 build, run:

```sh
cargo build --locked --release --target x86_64-unknown-linux-gnu -p lm-native -p lm-cli -p lm-libretro -p lm-launcher -p lm-mcp
cargo run --locked --release -p lm-package -- \
  --bin-dir target/x86_64-unknown-linux-gnu/release \
  --output-dir dist \
  --target x86_64-unknown-linux-gnu \
  --version 1.1.0
```

Verify and inspect the result before distributing it:

```sh
cd dist
shasum -a 256 -c lunar-magic-rust-1.1.0-x86_64-unknown-linux-gnu.tar.gz.sha256
tar -tzf lunar-magic-rust-1.1.0-x86_64-unknown-linux-gnu.tar.gz
tar -xOzf lunar-magic-rust-1.1.0-x86_64-unknown-linux-gnu.tar.gz \
  lunar-magic-rust-1.1.0-x86_64-unknown-linux-gnu/RELEASE-MANIFEST.txt
```

On Windows, compare `Get-FileHash -Algorithm SHA256` with the first field of the checksum file.

## Continuous integration scope

The portable-release workflow builds Linux x86-64, Windows x86-64, macOS Apple Silicon, and macOS
Intel bundles. It runs on every `main` push, on a pull request that changes a release input, on
manual dispatch, and on a pushed `v*` tag. Non-tag runs use concurrency cancellation per ref and
target so a newer commit replaces obsolete hosted package work; immutable tag runs are never
cancelled. Each native runner executes the packager, updater, and launcher contract tests before
packaging; the Windows launcher gate uses a real copied `cmd.exe` payload to prove selector
switching, rollback, process execution, and exit-status propagation, while all platforms compile
the same tamper-checking path. Non-tag runs produce `1.1.0-dev` CI artifacts retained for 14 days.
A pushed `v*` tag instead derives the version from that tag and, only after all four matrix builds
succeed, downloads the complete set, verifies every checksum with strict parsing, attests the
artifacts, and creates the matching GitHub Release with generated notes. The release job has scoped
`contents: write`, `id-token: write`, and `attestations: write` permissions; build jobs retain
read-only access.
