# Releasing ModDeck

The maintainer publishes Windows x64 installers from a reviewed commit on `main`. Public contributions go through forks and pull requests. The release workflow checks both the repository and the triggering account.

## Prepare a release

1. Update `package.json`, `src-tauri/tauri.conf.json`, the application version in `src-tauri/Cargo.toml` and its matching entry in `src-tauri/Cargo.lock`. Add release notes to [CHANGELOG.md](../CHANGELOG.md).
2. Run `node scripts/check-version.mjs vX.Y.Z` with the intended tag and follow the [local checks](../CONTRIBUTING.md). Wait for all checks to pass on the exact commit on `main`.
3. Tag that commit with `git tag vX.Y.Z <commit>` and push the tag with `git push origin vX.Y.Z`. Use a fresh version for each release.
4. The [release workflow](../.github/workflows/release.yml) prepares a draft with the NSIS installer, its Tauri signature, `SHA256SUMS.txt` and `latest.json`. Check the version, installer hash, signature, release URLs and Windows x64 metadata. Test installation in a clean Windows environment when possible.
5. Replace the short draft text with highlights, requirements and limitations. Publish the reviewed draft and check that the latest release endpoint serves the matching manifest. Keep released tags and existing downloads unchanged.

## Experimental Linux and macOS packages

1. In GitHub Actions, run `.github/workflows/experimental.yml` manually from `main` and enter an existing version tag such as `v0.2.0`. Build the tagged source without moving the tag. Keep workflow and documentation changes on `main`.
2. The workflow targets Linux x64 (`.deb` and AppImage) on Ubuntu 22.04 and universal macOS (Intel and Apple Silicon, `.dmg`) on `macos-latest`. The macOS app uses ad hoc signing and has no Apple notarization.
3. Review the package inspection and startup checks. Download the workflow artifacts and SHA-256 checksums, then verify the versions, architectures and hashes. These checks do not cover manual desktop testing.
4. After review, the repository owner manually attaches the packages and their checksums to the matching GitHub release. Label them experimental and disclose the lack of manual desktop testing. Keep the Tauri `latest.json` manifest exclusive to Windows x64.

## Distribution configuration

The GitHub Actions environment `release` is scoped to version tags. Its secrets are `TAURI_SIGNING_PRIVATE_KEY` and `TAURI_SIGNING_PRIVATE_KEY_PASSWORD`. Only the bundling step needs them. Keep a recoverable, protected copy of the signing key outside Git and never paste it into logs, issues or pull requests.

The application embeds the public key in `src-tauri/tauri.conf.json`. The release build uses `src-tauri/tauri.release.conf.json` to enable [Tauri updater signatures](https://v2.tauri.app/plugin/updater/). Local builds do not need a signing key. Windows Authenticode is a separate certificate system. The app currently checks for releases and leaves installation to the user.

Fork maintainers must set their own repository, owner check, release environment, updater endpoint and public key before distributing a fork. Keep the application identifier distinct to avoid conflicting with existing local data.
