# Release guard

The private `release` library and `release-guard` binary compare two committed
Git trees and decide whether the second contains a generated release edit.

```sh
cargo run -p release-guard -- check --repo . --base "$H" --head "$A"
```

See the [guard reference](docs/guard.md) for its accepted changes, verdict,
and version-bump rehearsal.
