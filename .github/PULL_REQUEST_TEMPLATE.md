## Summary

<!-- Briefly describe what this PR changes and why. -->

Fixes #

## Verification

<!-- List the headless `cargo test` commands or checks you ran locally. -->

```bash
cargo test --locked
```

## Checklist

- [ ] I have starred this repository (required by [`.github/workflows/star-check.yml`](.github/workflows/star-check.yml); unstarred external PRs are automatically paused with the `needs-star` label and temporarily closed, then reopened automatically as soon as you star the repo or comment `/check-star`)
- [ ] Changes target `main` and stay focused on a single issue or improvement
- [ ] Relevant headless unit tests (`cargo test --bin skydive-linux <filter>`) are added or updated and pass
- [ ] Privacy and security boundaries in [`SECURITY.md`](SECURITY.md) are preserved (no telemetry, no secret leaks)
