.PHONY: build test preview

build:
	cargo build --release --locked
	install -m 755 target/release/agy-ui ./agy-ui

test: build
	cargo fmt --check
	cargo clippy --locked --all-targets -- -D warnings
	cargo test --locked
	python3 -B tests/terminal.py ./agy-ui
	python3 -B tests/workspace.py
	python3 -B tests/screen.py
	python3 -B tests/tmux_copy.py

preview: build
	python3 -B tests/preview.py
