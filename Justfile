build package *args:
	MBX_LINKER=system cargo xwin build -p conduit-{{package}} --target x86_64-pc-windows-msvc {{args}}

build-all *args:
    @just build runtime {{args}}
    @just build builder {{args}}

clippy:
    cargo clippy --target x86_64-pc-windows-msvc

builder *args:
    ./target/x86_64-pc-windows-msvc/release/conduit-builder.exe {{args}}
