# consent

Two Rust crates: one asks a person to approve something, the other hands a secret to a command only
after that approval.

| crate | what it is |
|---|---|
| [`user-request`](crates/user-request/README.md) | A library and a command. A program asks the person for one of a fixed set of things (use a secret, answer one lane's startup dialog, restore one plan, write a secret to one file, run one command with a secret) and gets back a grant no longer than what the person approved. Each kind has a compiled-in maximum; the kinds are listed in [its README](crates/user-request/README.md#kinds). `with-secret` asks for "use a secret", whose only maximum is that it has an end, and which covers any command. "Run one command with a secret" is a separate, one-use kind that `with-secret` does not use. |
| `with-secret` | A command. Run one program with one secret in its environment, after a person at the machine approves. Secrets are kept in an encrypted vault. Design: [`WITH-SECRET-DESIGN.md`](WITH-SECRET-DESIGN.md); operations: [`docs/WITH-SECRET-RUNBOOK.md`](docs/WITH-SECRET-RUNBOOK.md). |

It was built for one setup, a person supervising several AI coding agents ("lanes"), and the wording
of the prompts and help text reflects that. "The secret's owner" is whoever can pass the approval
prompt on that machine.

## Install

```
cargo install with-secret
cargo install user-request   # list and revoke approvals, check the audit log; on Linux, enroll the key
```

Both are on crates.io, which can be behind this repository; `with-secret --help` shows what your
installed version has. Installing or building needs Rust 1.95 or
newer (`rust-version` in `Cargo.toml`).

**Windows** needs Windows Hello set up for your account.

**Linux** approves with a FIDO2 security key, which is a build feature that needs `pkg-config` and
`libudev-dev`:

```
cargo install with-secret --features fido2
cargo install user-request --features fido2
user-request enroll          # once; touch the key
```

The key has no screen, so the prompt is shown in a desktop notification before the key is asked. That needs `/usr/bin/notify-send` (libnotify) and a desktop
session; where the notification cannot be sent, the request is refused and the key is not asked. A
touch shows that a person was there, not that they read the text: read the notification first, and
touch only for a request you expect. A prompt to use a secret says who is asking. A prompt to change
the vault (`vault set`, `vault remove`, `vault allow`) does not, on Linux or Windows.

The notification is in 0.21.0 and later; `cargo install --list` shows which release you have. With
an earlier one, touch the key only when you have just started the request yourself.

Without an enrolled key, `vault list` still shows names (never values), and everything that needs an
approval, including `vault set` and running a command with a secret, is refused as `Unavailable`.
macOS is not tested at all: not whether the `fido2` feature builds, nor whether anything can be
approved.

## First use

Run these yourself in an ordinary terminal (the value is typed, never piped or passed as an argument):

```
with-secret vault set DB_URL --env DATABASE_URL --access read --lanes outside-claude
with-secret DB_URL --reason "run the database migration" -- your-command --its-args
```

- Both commands ask for approval: storing the secret, then using it. `vault set` asks you to type
  the value twice, without showing it.
- If nobody answers, the command fails without running the program; it waits 9 minutes, or
  `--wait-secs` (at most 14 minutes).
- The name is `UPPER_SNAKE`. `--env` is the variable the program sees.
- `--access` is `read` or `write`: a label that `vault list` shows. Nothing enforces it.
- `--lanes` says who may ask. Anything that is not run by a Claude Code process is `outside-claude`: a person in their own
  terminal, and also a script, a CI job or another agent tool. A Claude Code session
  has the role its lane state file records (the `lane-state` crate), or `unmanaged-claude` if it has
  none. A new secret must name someone, or `none`;
  several are separated by commas (`--lanes outside-claude,my-lane`).
- The second command asks for approval (on Windows, a Hello prompt naming who, which secret and for
  how long). `--reason` is required, at least 10 characters.
  The approval lasts until local midnight, or for `--window-mins` minutes: any length (a secret approval has
  no maximum beyond having an end), and the prompt shows the end.
- One approval covers that secret for the same requester, which for a person is the same shell, and
  for **any command** run from that shell (except ones recognised as dumping the environment, which are
  refused) until the approval ends: later runs do not ask again. Outside
  Claude Code the requester is the process that started `with-secret` (your shell, or a script's
  interpreter), so a new shell or a new script run is asked again. For a Claude Code session the requester is that Claude Code
  process: everything it runs, subagents included, is covered until the approval ends or the session
  restarts. Finding the Claude Code process is not yet verified on Linux, where a session may count as
  `outside-claude`. `with-secret revoke DB_URL` ends every approval for that secret,
  whoever holds it.
- The program's output has the secret's value masked.

`with-secret --help` lists the rest (`vault list`, `vault allow`, `vault remove`, `revoke`).

## Honest scope

- **Approval is Windows Hello or a FIDO2 key, and nothing else.** The SMS and push channels in
  `user-request` are not built and answer `Unavailable`. A program using the library can supply its
  own `Channel` or `Consent` implementation. There is deliberately no terminal yes/no prompt.
- **`with-secret` stops accidental exposure, not deliberate misuse.** A process that is given a
  secret can print it in another form, and any process running as the same user can decrypt the vault
  (design doc section 3).
- **On Linux the vault key is a file beside the vault directory**, weaker than Windows DPAPI: a copy
  of the state directory holding both carries both.
- **Pre-1.0:** a change of the second version number can break the API. Breaking changes are marked
  in [`CHANGELOG.md`](CHANGELOG.md).
- The live Windows Hello tests are `#[ignore]`d and need a person at the desktop; CI does not run them.

## History

This repository was split out of [`ciresnave/OverMind`](https://github.com/ciresnave/OverMind) with
`git filter-repo`, so the commits that touched these crates keep their history (the hashes differ
from OverMind's, the diffs do not). The source of every file under `crates/`, `WITH-SECRET-DESIGN.md`,
`docs/WITH-SECRET-RUNBOOK.md` and `docs/superpowers/plans/2026-10-01-with-secret.md` was
byte-identical to OverMind `main` at `57fae94` (0.12.0) at the split; only the two crate manifests
differed (they inherit `rust-version` from the workspace here). They have changed since. Version numbers continue OverMind's (0.12.0) so an
installed binary still says which release it came from. Both crates share one version. See
[`CHANGELOG.md`](CHANGELOG.md).

## Where data lives

On Windows both crates keep their state under `%LOCALAPPDATA%\OverMind\` (`user-request\`,
`with-secret\`); elsewhere under `$XDG_STATE_HOME/OverMind/` or `~/.local/state/OverMind/`. The name
is a leftover from where the code started, kept so existing vaults and approvals keep working. A copy
of the approval audit log's latest hash is kept outside it, in the `lane-state` directory
(`C:\Projects\.lane-state\` on Windows).

## Development

```
cargo fmt --check
cargo clippy --workspace --all-targets -- -D warnings
cargo test --workspace
coderipper check SUP-016 --project . --deny medium    # every source file declares its licence
```

The last command needs [`coderipper`](https://crates.io/crates/coderipper) (`cargo install coderipper`).
The minimum Rust version is checked in CI.

## Licence

MIT OR Apache-2.0, at your option. See `LICENSE-MIT` and `LICENSE-APACHE`.
