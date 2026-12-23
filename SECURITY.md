# Security Policy

## Supported builds

This policy covers the latest official release on this repo's **Releases** page. Older
builds, forks, community launchers, repacks and re-uploads are not covered.

AlchemistVI is shared as it is. There is no support, and no guarantee of security fixes or
of a reply.

## Scope

**In scope:** the AlchemistVI source code, its build scripts, and the official release files.

**Out of scope:** game files and saves, third-party launchers, repacks, mods, anti-cheat or
DRM bypasses, and anything that needs a pirated or modified copy of the game.

## If you find a vulnerability

- Don't post working exploits, tokens, personal data or binaries in public.
- This repo has no private report form, and there is no bug bounty.
- The code is GPL-3.0-or-later, so you're free to fix the problem in your own copy.

## Verifying a download

Official files are only the ones attached to a release in this repo. Hash the **zip before
you extract it** and compare the result with `SHA256SUMS.txt` on the release:

```powershell
Get-FileHash .\AlchemistVI-v2-win64.zip
```

GitHub also shows a digest next to each release file. A matching hash proves you have the
exact file that was published. It doesn't prove that the build is free of bugs.

The exe isn't signed, so Windows or your antivirus may warn about it. Don't turn your
antivirus off or add exclusions for it. If you don't trust the zip, build it from the source,
or try it first in Windows Sandbox or a virtual machine without your accounts or saves.

## Malicious comments and downloads

Never run commands or download files posted by someone you don't trust, even if they call it a
fix or an update for AlchemistVI. If you see something suspicious:

- don't click its links or run its commands
- report the comment or account to GitHub
- don't repost the harmful part in a public warning

## Your data

Never share game files, saves or personal data in public. Check logs before you post them:
they can contain your Windows username and folder paths.

## Repository protection

GitHub secret scanning and push protection are turned on for this repo, to help keep
passwords and tokens out of the code.
