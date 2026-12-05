# Security Policy

## Supported Versions

| Version | Supported |
| --- | --- |
| Latest stable release | Yes |
| Earlier releases | No |
| Release candidates | Preview only |

Only the [latest stable release](https://github.com/jimoto-no-llm/rustdsh/releases/latest) is supported. Prebuilt
installers (install.sh / install.ps1) always pull the latest release
unless pinned.

## Reporting a Vulnerability

Do not open a public issue for security reports.

1. Use GitHub's [private vulnerability report](https://github.com/jimoto-no-llm/rustdsh/security/advisories/new).
2. Include: affected version/commit, OS, repro steps or PoC, and impact
   (credential exposure, arbitrary exec, sandbox escape, ...).
3. Expect an initial response within 72 hours.

What happens next:

- We confirm the report and agree on a disclosure timeline (default 90 days).
- We ship a fix and credit you in the release notes (opt-out OK).
- rdsh doctor / rdsh auth output may be requested. Redact tokens first.

## Scope Notes

By default, delegated `dsh` sessions run with upstream `dsh` tools and normal host file access. Opt-in isolation activates via `--share-file <relative-path>` (repeatable), `rdsh features on agent_tool_sandbox`, or `RDSH_SECURITY=1` (refuses to launch if `$DSH_HOME/rdsh.json` explicitly sets `features.agent_tool_sandbox = false`).

### Protected delegated tools

Strict isolation requires Linux `x86_64`, `/usr/bin/bwrap`, `/usr/bin/prlimit`, and an audited `@deepseek-ai/dsh` + `@deepseek-ai/dsh-tools` pair (`0.2.0-rc.2`, `0.2.1-alpha.1`, `0.2.1-alpha.3`, `0.2.1-rc.3`, `0.2.1-rc.4`, `0.2.2-alpha.2`, `0.2.2-alpha.3`, `0.2.2-rc.1`, `0.2.2-rc.2`, `0.2.2-rc.3`, `0.2.2-rc.4`, `0.2.2-rc.5`) verified by SHA-256 in [src/tool_security.rs](src/tool_security.rs) and [security/preload.mjs](security/preload.mjs), and fails closed on unsupported combinations.

- **Restricts**: registers `rdsh_inspect` inside `bwrap` + seccomp + `prlimit` (no network, no host filesystem modification, no privilege escalation, no plugins, and no background jobs, disposable `/tmp`, read-only `/workspace` snapshot of only explicitly shared regular files, max 256 files / 1 MiB each / 8 MiB total, rejecting symlinks, hard links, dotfiles, and credential/key filenames).
- **Does not restrict**: other upstream `dsh` tools keep normal host permissions, shared file contents can reach the configured LLM provider, plugins and profiles run as trusted code, direct upstream `dsh` execution bypasses `rdsh`, and upstream Harness vulnerabilities should also be reported upstream.

### Local dashboard

- The Node dashboard (`dashboard/*`) binds to loopback by default. Tailscale Serve QR URLs are credentials. Never paste them into public issues.
