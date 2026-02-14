.PHONY: help test coverage

help:
	@echo "Available targets:"
	@echo "  make test    Run workspace tests"
	@echo "  make coverage  Generate local HTML coverage report"

test:
	@command -v cargo >/dev/null 2>&1 || { \
		echo "cargo not found on PATH."; \
		echo "Install Rust toolchain: https://rustup.rs"; \
		exit 1; \
	}
	cargo test --workspace

coverage:
	@command -v cargo >/dev/null 2>&1 || { \
		echo "cargo not found on PATH."; \
		echo "Install Rust toolchain: https://rustup.rs"; \
		exit 1; \
	}
	@command -v cargo-llvm-cov >/dev/null 2>&1 || { \
		echo "cargo-llvm-cov not found."; \
		echo "Install with: cargo install cargo-llvm-cov"; \
		exit 1; \
	}
	cargo llvm-cov --workspace --html --output-dir target/llvm-cov/html
	@echo "Coverage report: target/llvm-cov/html/index.html"
