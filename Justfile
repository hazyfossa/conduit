build-builder *args:
    cargo xwin build -p conduit-builder --target x86_64-pc-windows-msvc {{args}}

build-runtime *args:
    cargo xwin build -p conduit-runtime --target x86_64-pc-windows-msvc {{args}}

build *args:
    @just build-runtime {{args}}
    @just build-builder {{args}}

clippy:
    cargo clippy --target x86_64-pc-windows-msvc

open-builder:
    ./target/x86_64-pc-windows-msvc/release/conduit-builder.exe