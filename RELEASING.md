# Releasing

## Every release

1. Set the new version in `Cargo.toml` under `[workspace.package]`, and run `npm test` so that `Cargo.lock` follows.
2. In `CHANGELOG.md`, give the changes under "Unreleased" a heading such as `## [0.0.2]`.
3. Commit both, then push a tag with the same version:

   ```sh
   git tag v0.0.2
   git push origin v0.0.2
   ```

4. GitHub tests the code, builds the installer and saves a **draft** release with the installer, its checksum and the licences of the libraries. It also signs a record of where the installer was built. Players can't see a draft.
5. Install the draft's installer and try it in a match. Then publish the draft on the releases page.

To try the build without a release, start the "Release" workflow by hand on the Actions page. The files are then attached to that run.
