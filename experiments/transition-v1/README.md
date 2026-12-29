# Fence durable machine restarts with a file-backed supervisor

Run in a fresh checkout. Pull the public reference at a pinned commit and verify its digest. The supervisor compares the full previous checkpoint under an advisory lock on a separate inode. It syncs a staged file, renames it and syncs the directory. Only a successful writer can return a live instance. Treat post-rename sync failure as ambiguous and reload before retry. Requires a trusted private directory on a single Linux filesystem with cooperative writers. No distributed lock, authentication, application payload or external effect delivery is modeled.

Run from this directory with Rust 1.89 or newer.

```sh
curl -fsSL https://raw.githubusercontent.com/atto-lang/atto-common-source/a8beb29247a6f6d25ce26d169e005c3023884d41/experiments/transition-v1/machine.rs -o machine.rs
echo '603a31cefbb21f30283efe5b7b790dc5d1359823df0b96baeec412d8beeaa8cb  machine.rs' | sha256sum -c -
rustc --edition=2021 --test -Dwarnings supervisor.rs -o /tmp/supervisor
/tmp/supervisor
```
