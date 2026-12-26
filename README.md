# consent

Two Rust crates: one asks a person to approve something, the other hands a secret to a command only
after that approval.

| crate | what it is |
|---|---|
| [`user-request`](crates/user-request/README.md) | A library and a command. A program asks the person for one of a fixed set of things (use a secret, answer one lane's startup dialog, restore one plan, write a secret to one file, run one command with a secret) and gets back a grant no longer than what the person approved. Each kind has a compiled-in maximum; the kinds are listed in [its README](crates/user-request/README.md#kinds). |
| `with-secret` | A command. Run one program with one secret in its environment, after a person at the machine approves. Secrets are kept in an encrypted vault. Design: [`WITH-SECRET-DESIGN.md`](WITH-SECRET-DESIGN.md); operations: [`docs/WITH-SECRET-RUNBOOK.md`](docs/WITH-SECRET-RUNBOOK.md). |

It was built for one setup, a person supervising several AI coding agents ("lanes"), and the wording
of the prompts and help text reflects that. "The secret's owner" is whoever can pass the approval
prompt on that machine.

## Install

```
cargo install with-secret
cargo install user-request   # list and revoke approvals, check the audit log; on Linux, enroll the key
```

Both are on crates.io, which can be behind this repository. Installing or building needs Rust 1.95 or
newer (`rust-version` in `Cargo.toml`).

**Windows** needs Windows Hello set up for your account.

**Linux** approves with a FIDO2 security key, which is a build feature that needs `pkg-config` and
`libudev-dev`:

```
cargo install with-secret --features fido2
cargo install user-request --features fido2
user-request enroll          # once; touch the key
```

⚠️ On Linux nothing displays the prompt: the key blinks and you touch it, without being shown who is
asking or for what. Touch it only when you have just started the request yourself.

Without an enrolled key, `vault list` still shows names (never values), and everything that needs an
approval, including `vault set` and running a command with a secret, is refused as `Unavailable`.
macOS is not tested, approvals included.

## First use

Run these yourself in an ordinary terminal (the value is typed, never piped or passed as an argument):

```
with-secret vault set DB_URL --env DATABASE_URL --access read --lanes outside-claude
with-secret DB_URL --reason "run the database migration" -- your-command --its-args
```

- The name is `UPPER_SNAKE`. `--env` is the variable the program sees.
- `--access` is `read` or `write`: a label that `vault list` shows. Nothing enforces it.
- `--lanes` says who may ask. A person in their own terminal is `outside-claude`; a new secret must
  name someone, or `none`.
- The second command asks for approval (on Windows, a Hello prompt naming who, which secret and for
  how long). `--reason` is required, at least 10 characters.
  The approval lasts until local midnight unless `--window-mins` says otherwise.
- One approval covers that secret for the same requester, which for a person is the same shell, and
  for **any command** run from it until it ends: later runs do not ask again. `with-secret revoke
  DB_URL` ends it now.
- The program's output has the secret's value masked.

`with-secret --help` lists the rest (`vault list`, `vault allow`, `vault remove`, `revoke`).

## Honest scope

- **Approval is Windows Hello or a FIDO2 key, and nothing else.** The SMS and push channels in
  `user-request` are not built and answer `Unavailable`. A program using the library can supply its
  own `Channel` or `Consent` implementation. There is deliberately no terminal yes/no prompt.
- **`with-secret` stops accidental exposure, not deliberate misuse.** A process that is given a
  secret can print it in another form, and any process running as the same user can decrypt the vault
  (design doc section 3).
- **On Linux the vault key is a file beside the vault**, weaker than Windows DPAPI: a copy of the
  directory carries both.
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
is a leftover from where the code started, kept so existing vaults and approvals keep working.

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
