# Releasing

A release publishes the package to crates.io, attaches the binaries for Linux,
Windows and macOS and the `.deb` and `.rpm` packages to a GitHub Release, and
deploys the site to GitHub Pages: the web app. The Scoop bucket, the Homebrew
tap and the AUR package follow it. A breaking change bumps the major version.

1. **Release branch.** On `chore/release-x.y.z`, rename `## [Unreleased]` in
   `CHANGELOG.md` to `## [x.y.z] - YYYY-MM-DD`, open a new empty
   `## [Unreleased]` above it, and set the `version` in `Cargo.toml`, then run
   `cargo check` so `Cargo.lock` records it - the release build is `--locked`.
   Merge it through a pull request.
2. **Rehearse the deploy.** Once CI is green on the merge commit, run
   `.github/workflows/pages.yml` by hand from `main` and look at the live site:
   the web app, its footer naming the new version. Nothing after this step can
   be taken back, and the workflow builds without running a test, so this is
   where a site that does not build or does not start is caught. It deploys only
   once the repository's Pages source is "GitHub Actions" and its `github-pages`
   environment allows both `main` and `v*` tags.
3. **Publish the package** from the merge commit:

   ```sh
   cargo publish
   ```

   A published version cannot be replaced, and the checks the tag runs come
   after it. Make them by hand first: the package's version is `x.y.z`, and
   `CHANGELOG.md` has a `## [x.y.z]` section.

4. **Tag and push:**

   ```sh
   git tag -s vx.y.z -m vx.y.z
   git push origin vx.y.z
   ```

   The tag runs `.github/workflows/release.yml`, which refuses a tag that is not
   `v` and the package's version, cuts the release notes from the changelog's
   section for it, builds the binaries and packages, attests each, and creates
   the GitHub Release. It also runs `pages.yml`, which deploys the site again
   whatever CI or the release says of the commit, so tag only the commit
   rehearsed.

5. **The package repos.** The bucket and the tap check for a release on a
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

   The AUR's `scotfree-bin` is updated by hand, in its clone:

   ```sh
   sed -i 's/^pkgver=.*/pkgver=x.y.z/; s/^pkgrel=.*/pkgrel=1/' PKGBUILD
   updpkgsums
   makepkg --printsrcinfo > .SRCINFO
   git commit -am "x.y.z" && git push
   ```
