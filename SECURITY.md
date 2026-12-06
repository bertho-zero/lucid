# Security policy

Lucid produces the Clarity contract that is published on Stacks, and a published contract cannot be changed. A compiler defect can reach a deployed contract and make it lose funds: report it privately, as described below, not in a public issue.

## Reporting a vulnerability

Use GitHub's private vulnerability reporting: the **Security** tab of the repository, then **Report a vulnerability** ([direct link](https://github.com/bertho-zero/lucid/security/advisories/new)). Do not open a public issue, pull request or discussion for it.

Give what a compilation bug report gives: the Lucid source, the Clarity produced, the output of `lucidc --version`, the version of Clarinet, the command line or the `lucid.json` used, and the expected and the observed behaviour, ideally as a simnet scenario. A minimal program helps most.

## Supported versions

Lucid is before 1.0 and changes in breaking ways. Only the latest release, the newest version in the [changelog](CHANGELOG.md), receives security fixes; a fix is released as a new version, and older versions are not patched.

## Disclosure

- The report is acknowledged within 7 days.
- Once it is reproduced, you are told whether it is in scope, which versions it affects, and how it will be fixed.
- The fix is released with a GitHub security advisory that gives the affected versions and programs and how to check a deployed contract (recompile its source with the fixed release and compare the Clarity). The advisory credits the reporter, unless they prefer otherwise.
- Disclosure is coordinated: keep the details private until the advisory is published, or for 90 days after the report, whichever comes first. The delay can be extended by agreement when a fix needs more time.

## Scope

In scope:

- **Miscompilation.** The Clarity produced does not do what the Lucid source says: a check that does not run, a write, transfer or exit that differs, a value computed differently, a published name or ABI other than the documented one.
- **Missing diagnostic.** An error or a warning that the documentation ([SPEC.md](SPEC.md), [docs/](docs/README.md), [Warnings](docs/warnings.md)) announces for a pattern is not raised on that pattern.
- **Non-deterministic output.** The same source, compiler version and options give different Clarity.
- **Refused form accepted.** The compiler accepts a form that the documentation says it refuses, and the Clarity produced behaves differently from what the source says.

Out of scope:

- Defects of Clarity, the Stacks node, Clarinet, its simnet or the Clarinet SDK: report them upstream, to [stacks-core](https://github.com/stacks-network/stacks-core/blob/main/SECURITY.md) or [Clarinet](https://github.com/stx-labs/clarinet), with the Clarity that shows them.
- Contracts written in Lucid by others: report to their authors, unless the cause is the compiler.
- Defects that cannot change a published contract, such as a crash, a refusal of a valid program, or an unclear message: open an ordinary issue.
