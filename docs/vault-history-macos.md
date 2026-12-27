# Vault history on macOS

This guide describes one person's setup, with a small Mac app that no Ikarus command installs. Skip it unless your administrator put this app in place.

[Vault history](vault-version-control.md) · [Scheduled history](vault-history-scheduled.md)

## Give the applet access

macOS file-access consent belongs to the applet.

1. Run `ikarus node units --check`. It names each file of the job that is missing or different. No command installs these files on a Mac. Have the host administrator confirm the selected job and put its applet, helper script and launchd entry in place.
2. Run `ikarus node units`. It loads the job only when the launchd entry and the helper script match and only you can change the applet. It does not check what the applet contains, so confirm where the applet came from before you give it access.
3. Allow the first-run consent dialog. If dismissed, add `VaultCommit.app` under System Settings → Privacy and Security → Full Disk Access.

Inspect the job without running it:

```bash
launchctl print "gui/$(id -u)/local.vault-commit"
```

To request an immediate scheduled commit:

```bash
launchctl kickstart "gui/$(id -u)/local.vault-commit"
```

Preserve an existing applet and its consent. Rebuilding can change its identity. For an existing installation, review the following example against the approved job before making changes.

```bash
osacompile -o ~/.vault-git/VaultCommit.app \
  -e 'do shell script "/bin/bash " & quoted form of (POSIX path of (path to home folder)) & ".vault-git/bin/vault-commit.sh"'
```
