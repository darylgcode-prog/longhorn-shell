cd /home/claude/longhorn; export RUSTC_BOOTSTRAP=1
cargo build --release $F --target x86_64-pc-windows-gnu -Zbuild-std=std,panic_abort 2>&1
