# Releasing

A release's workflow publishes the package to crates.io, attaches the binaries
for Linux, Windows and macOS, the `.deb` and `.rpm` packages and the Android APK
to a GitHub Release, and deploys the site to GitHub Pages: the web app. The
Scoop bucket and the Homebrew tap follow it. A breaking change bumps the major
version.

1. **Release branch.** On `chore/release-x.y.z`, rename `## [Unreleased]` in
   `CHANGELOG.md` to `## [x.y.z] - YYYY-MM-DD`, open a new empty
   `## [Unreleased]` above it, and set the `version` in `Cargo.toml`, then run
   `cargo check` so `Cargo.lock` records it - the release build is `--locked`.
   Merge it through a pull request.
2. **Rehearse the release and the deploy.** Once CI is green on the merge
   commit, run two workflows by hand from `main`. Nothing after this step can be
   taken back.
   - `.github/workflows/release.yml` builds and packages every target and,
     without a tag, publishes nothing. CI does not build the window on Windows
     or macOS, so this is where a build that fails there is caught. It also
     builds the APK, signed with a throwaway key, and starts it in an emulator;
     the `android-smoke` artifact holds its screen and log.
   - `.github/workflows/pages.yml` deploys the site; look at it live: the web
     app, its footer naming the new version. The workflow builds without running
     a test, so this is where a site that does not build or does not start is
     caught. It deploys only once the repository's Pages source is "GitHub
     Actions" and its `github-pages` environment allows both `main` and `v*`
     tags.
3. **Tag the merge commit and push the tag:**

   ```sh
   git tag -s vx.y.z -m vx.y.z
   git push origin vx.y.z
   ```

   The tag runs `.github/workflows/release.yml`. It goes on only if the tag is
   `v` and the package's version, is signed by the maintainer, and points at a
   commit on `main`, if the changelog has notes for the version, and if none of
   its dependencies has been yanked or has a RustSec advisory that `deny.toml`
   does not ignore: a vulnerability, or a crate unmaintained or unsound. It then
   builds the binaries and packages, signs the APK with the key in the `android`
   environment, publishes the package to crates.io with a short-lived token from
   the `crates-io` environment, attests each file, and creates the GitHub
   Release with the changelog's section as its notes. Nothing is published until
   every target has built. The tag also runs `pages.yml`, which deploys the site
   again whatever CI or the release says of the commit, so tag only the commit
   rehearsed.

   GitHub cancels the macOS build when it finds no machine for it in 15 minutes,
   here or in the rehearsal, and nothing is published. Rerun that one job, and
   the run goes on from there.

   If the push started no run, run the workflow by hand from the tag ("Use
   workflow from" the tag). Once `publish` has succeeded, rerun only the failed
   jobs: crates.io refuses the same version twice.

4. **The package repos.** The bucket and the tap check for a release on a
   schedule and update themselves within hours. A day later, check that
   `SlightlyFunnyDeal/scoop-bucket` and `SlightlyFunnyDeal/homebrew-tap` each
   have a commit for `x.y.z`. GitHub switches off a scheduled workflow after 60
   days without activity, so for either that has none:

   ```sh
   gh workflow enable excavator.yml -R SlightlyFunnyDeal/scoop-bucket
   gh workflow run excavator.yml -R SlightlyFunnyDeal/scoop-bucket
   gh workflow enable update.yml -R SlightlyFunnyDeal/homebrew-tap
   gh workflow run update.yml -R SlightlyFunnyDeal/homebrew-tap
   ```

## The Android key

Every APK is signed with one release key, and Android installs an update only
over an APK signed with the same key. A new key means each user must uninstall
the app, which deletes their plans, before installing the next. The key is made
once, as a PKCS12 keystore, and kept with a backup outside the repository. The
`android` environment, which deploys only `v*` tags, holds it as three secrets:
`ANDROID_KEYSTORE` (the keystore in base64), `ANDROID_KEYSTORE_PASSWORD` and
`ANDROID_KEY_ALIAS`. A tag whose environment lacks the key fails rather than
shipping an APK signed with a throwaway one.
