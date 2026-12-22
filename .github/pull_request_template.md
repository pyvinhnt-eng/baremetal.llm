## Summary

What changed and why? Link the issue or phase item if applicable.

## How it was checked

List the commands run and their real results (including any failures or
skips). Do not claim a test that was not run.

## Checklist

- [ ] `tools/verify-public.sh` passes, and any changed Rust is clean under
      `cargo fmt --all --check` and
      `cargo clippy --workspace --all-targets -- -D warnings`.
- [ ] No secrets, real phone serials, user names or personal paths in files,
      logs, evidence, commits or this PR; evidence was sanitized with
      `tools/security/sanitize-evidence.py` and `tools/security/scan-repo.sh`
      reports no unallowlisted finding.
- [ ] No model weights, datasets, firmware, keystores or signing files are
      included.
- [ ] Documentation is updated where behavior, limits or evidence status
      changed, and repo-relative links resolve.
- [ ] No phone was flashed, erased or otherwise written to; tests use mocks
      and no public issue discloses a security vulnerability.
- [ ] Numerical parity (kernel bit-identity), thermal limits, watchdogs and
      deployment safety checks were not weakened.
