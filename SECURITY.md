# Security

## Check your download

Only download the overlay from the [releases page](https://github.com/DinarW/dbd-overlay/releases). GitHub builds every installer from the public code.

- **Checksum.** Each release has a `checksum-sha256.txt`. In PowerShell, `Get-FileHash dbd-overlay-<version>-setup.exe` has to show the same value.
- **Proof of origin.** For releases after 0.0.2, GitHub also signs a record of which code an installer was built from. With the [GitHub CLI](https://cli.github.com), check it like this:

  ```sh
  gh attestation verify dbd-overlay-<version>-setup.exe --repo DinarW/dbd-overlay
  ```

The installer has no Windows signature, so Windows may warn about an unknown publisher.

## Report a security problem

Please [report it privately](https://github.com/DinarW/dbd-overlay/security/advisories/new) and not in a public issue. Say which version you use and how to repeat the problem. Fixes go into the newest version only.
