.PHONY: build test test-kitty preview

build:
	cargo build --release --locked
	install -m 755 target/release/agy-ui ./agy-ui

test: build
	cargo fmt --check
	cargo clippy --locked --all-targets -- -D warnings
	cargo test --locked
	python3 -B tests/terminal.py ./agy-ui

test-kitty: build
	kitty +runpy 'import runpy; runpy.run_path("tests/kitty_screen.py", run_name="__main__")'

preview: build
	python3 -B tests/preview.py
