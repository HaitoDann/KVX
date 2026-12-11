# KVX — thin entry points. All non-trivial logic lives in tools/runner.
# Firmware: make run FW=uefi  (default: bios)

FW      ?= bios
PROFILE ?= debug
RUNNER  := target/release/kvx-runner
KERNEL  := target/x86_64-kvx/$(PROFILE)/kvx-kernel
CARGO_PROFILE := $(if $(filter release,$(PROFILE)),--release,)
export KVX_FIRMWARE := $(FW)

.PHONY: all build iso run debug test selfcheck check limine limine-hashes clean runner

all: build

runner:
	cargo build --release -p kvx-runner

build:
	cd kernel && cargo build $(CARGO_PROFILE)

limine: runner
	$(RUNNER) fetch-limine

# Print hashes of the commit pinned in tools/limine.lock (for upgrades).
limine-hashes: runner
	$(RUNNER) limine-hashes

iso: build runner
	$(RUNNER) iso $(KERNEL) build/kvx.iso

run: build runner
	$(RUNNER) run $(KERNEL)

# QEMU paused with a gdb stub (-s -S), gdb attached with kernel symbols.
debug: build runner
	$(RUNNER) debug $(KERNEL)

# Kernel tests under QEMU (cargo hands each test ELF to the runner).
test: runner
	cd kernel && cargo test $(CARGO_PROFILE)

# Prove that a failing test and a hung test are both reported (and named).
selfcheck: runner
	$(RUNNER) selfcheck

# Host-side checks: formatting, lints, unit tests of portable crates.
check:
	cargo fmt --all --check
	cargo clippy --workspace --exclude kvx-kernel -- -D warnings
	cd kernel && cargo clippy -- -D warnings
	cargo test

clean:
	cargo clean
	rm -rf build qemu.log
