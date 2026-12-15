# Security policy

## Supported versions

Only the latest release gets security fixes. At this time that is 1.0.x.

## Report a vulnerability

Do not open a public issue for a security problem.

Report it in private through GitHub Security Advisories:

1. Open the repository's **Security** tab.
2. Click **Report a vulnerability**.
3. Describe the problem and how to reproduce it.

Include the Supercharger version, your Windows version, and the steps you took. A proof of concept or a log helps.

This is a small volunteer project. Replies are best effort, with no set time and no bug bounty.

## Scope

In scope:

- The desktop app, the `supercharge-service` Windows service, `supercharge-cli` and `supercharge-mcp`.
- The named pipe and its access control.
- The elevated tool runner, the installer and its hooks.
- The built-in AI and MCP approval gates.
- Storage hygiene: key storage, log files and update paths.

Out of scope:

- The installer is unsigned. The SmartScreen warning is known; it is not a vulnerability.
- A problem that needs an administrator account that is already compromised.
- Reports from automated scanners without a working example.

## Design notes for researchers

- The service is a local Windows service. Its pipe accepts only the account that installed Supercharger (the installer records that user's SID).
- The app launches elevated tools only from its install folder under `C:\Program Files\Supercharger`.
- Tweak and cleaner calls go through approval levels. Expert tweaks need a High-integrity approver.
- The app webview runs with a Content-Security-Policy.
- AI API keys and sign-in sessions are stored locally and encrypted with Windows DPAPI.
- The catalog under `crates/tweaks/catalog/` lists every change a tweak can make.
