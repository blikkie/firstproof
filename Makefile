.PHONY: all check check-all check-uniffi anti-slop build-core build-bridge build-app build-linux run-linux run-linux-dev test-linux install-linux uninstall-linux validate-linux-packaging build-wasm build-web-app build-web dev-web lint-web test-web prune clean clean-android clean-web test test-swift test-all test-parity test-calibration run bundle build-cli package-dmg package-cli package harvest-hardware venv setup-hooks build-android-bridge build-android-core build-android install-android run-android test-android

ARCH := $(shell uname -m)
UNAME_S := $(shell uname -s)
VERSION ?= 0.12.0
PREFIX ?= /usr/local
DESTDIR ?=
ifeq ($(UNAME_S),Darwin)
	HOST_DYLIB_EXT := dylib
	ifeq ($(ARCH),arm64)
		RUST_TARGET := aarch64-apple-darwin
	else
		RUST_TARGET := x86_64-apple-darwin
	endif
else
	HOST_DYLIB_EXT := so
	ifeq ($(ARCH),aarch64)
		RUST_TARGET := aarch64-unknown-linux-gnu
	else
		RUST_TARGET := x86_64-unknown-linux-gnu
	endif
endif

PYTHON := $(if $(wildcard .venv/bin/python3),.venv/bin/python3,python3)

FNM_BIN := $(shell if ! command -v npm >/dev/null 2>&1; then \
	for d in "$${FNM_DIR:-$$HOME/.local/share/fnm}/aliases/default/bin" "$$HOME/Library/Application Support/fnm/aliases/default/bin"; do \
		if [ -x "$$d/npm" ]; then printf '%s' "$$d"; break; fi; \
	done; \
fi)
ifneq ($(FNM_BIN),)
export PATH := $(FNM_BIN):$(PATH)
endif

ADB ?= $(shell command -v adb 2>/dev/null || { \
	for d in "$${ANDROID_HOME:-}" "$${ANDROID_SDK_ROOT:-}" "$$HOME/Android/Sdk" "$$HOME/Library/Android/sdk"; do \
		if [ -n "$$d" ] && [ -x "$$d/platform-tools/adb" ]; then printf '%s' "$$d/platform-tools/adb"; break; fi; \
	done; \
})

all: build-bridge

check:
	./scripts/check.sh

check-all:
	./scripts/check.sh --all

anti-slop:
	$(PYTHON) scripts/anti_slop_sensor.py

shaders:
	cargo run -p firstproof-core --bin firstproof-cli -- shaders

shaders-check:
	cargo run -p firstproof-core --bin firstproof-cli -- shaders --check


build-core:
	GIT_CONFIG_GLOBAL=/dev/null cargo build --release --target $(RUST_TARGET) -p firstproof-core --lib

build-bridge: build-core
	mkdir -p FirstProofBridge/Sources/FirstProofBridge
	mkdir -p FirstProofBridge/Sources/FirstProofCoreFFI/include
	mkdir -p FirstProofBridge/Sources/FirstProofShaderTypes/include
	GIT_CONFIG_GLOBAL=/dev/null cargo run --manifest-path firstproof-core/Cargo.toml --target $(RUST_TARGET) --features uniffi-cli --bin uniffi-bindgen -- generate \
		--library target/$(RUST_TARGET)/release/libfirstproof_core.dylib \
		--language swift \
		--out-dir FirstProofBridge/Sources/FirstProofBridge/ \
		--no-format \
		--metadata-no-deps
	[ ! -f FirstProofBridge/Sources/FirstProofBridge/firstproof_coreFFI.h ] || mv FirstProofBridge/Sources/FirstProofBridge/firstproof_coreFFI.h FirstProofBridge/Sources/FirstProofCoreFFI/include/
	[ ! -f FirstProofBridge/Sources/FirstProofBridge/firstproof_engineFFI.h ] || mv FirstProofBridge/Sources/FirstProofBridge/firstproof_engineFFI.h FirstProofBridge/Sources/FirstProofCoreFFI/include/
	[ ! -f FirstProofBridge/Sources/FirstProofBridge/firstproof_app_coreFFI.h ] || mv FirstProofBridge/Sources/FirstProofBridge/firstproof_app_coreFFI.h FirstProofBridge/Sources/FirstProofCoreFFI/include/
	rm -f FirstProofBridge/Sources/FirstProofBridge/firstproof_*FFI.modulemap
	printf 'module firstproof_coreFFI {\n    header "firstproof_coreFFI.h"\n    export *\n}\n\nmodule firstproof_engineFFI {\n    header "firstproof_engineFFI.h"\n    export *\n}\n\nmodule firstproof_app_coreFFI {\n    header "firstproof_app_coreFFI.h"\n    export *\n}\n' > FirstProofBridge/Sources/FirstProofCoreFFI/include/module.modulemap
	cp FirstProofApp/Sources/Shaders/ShaderTypes.h FirstProofBridge/Sources/FirstProofShaderTypes/include/ShaderTypes.h
	cp target/$(RUST_TARGET)/release/libfirstproof_core.a FirstProofBridge/Sources/FirstProofCoreFFI/include/
	swift build --package-path FirstProofBridge

build-app: build-bridge
	swift build --package-path FirstProofApp

run: build-bridge
	swift run --package-path FirstProofApp

bundle: build-app
	mkdir -p dist/FirstProof.app/Contents/MacOS
	mkdir -p dist/FirstProof.app/Contents/Resources
	cp FirstProofApp/Resources/Info.plist dist/FirstProof.app/Contents/
	cp FirstProofApp/Resources/AppIcon.icns dist/FirstProof.app/Contents/Resources/
	cp FirstProofApp/Sources/Shaders/*.metal dist/FirstProof.app/Contents/Resources/
	cp FirstProofApp/Sources/Shaders/ShaderTypes.h dist/FirstProof.app/Contents/Resources/
	if [ -f assets/lensfun/lensfun.json ]; then cp assets/lensfun/lensfun.json dist/FirstProof.app/Contents/Resources/; fi
	cp $(shell swift build --package-path FirstProofApp --show-bin-path)/FirstProofApp dist/FirstProof.app/Contents/MacOS/
	codesign --force --deep --sign - dist/FirstProof.app
	@echo "✅ Standalone bundle created at dist/FirstProof.app"

build-cli:
	GIT_CONFIG_GLOBAL=/dev/null cargo build --release --target $(RUST_TARGET) -p firstproof-core --bin firstproof-cli
	mkdir -p dist
	cp target/$(RUST_TARGET)/release/firstproof-cli dist/
	@echo "✅ Standalone CLI created at dist/firstproof-cli"

package-dmg: bundle
	@echo "==> Packaging macOS distributable disk image (DMG)..."
	rm -f dist/FirstProof-*-macos-*.dmg
	rm -rf dist/dmg_staging
	mkdir -p dist/dmg_staging
	cp -R dist/FirstProof.app dist/dmg_staging/
	ln -s /Applications dist/dmg_staging/Applications
	hdiutil create -volname "First Proof" -srcfolder dist/dmg_staging -ov -format UDZO dist/FirstProof-$(VERSION)-macos-$(ARCH).dmg
	rm -rf dist/dmg_staging
	@echo "✅ Distributable DMG created at dist/FirstProof-$(VERSION)-macos-$(ARCH).dmg"

package-cli: build-cli
	@echo "==> Packaging standalone CLI release tarball..."
	tar -czf dist/firstproof-cli-$(VERSION)-macos-$(ARCH).tar.gz -C dist firstproof-cli
	@echo "✅ Standalone CLI tarball created at dist/firstproof-cli-$(VERSION)-macos-$(ARCH).tar.gz"

package: package-dmg package-cli
	@echo "==> Generating release checksums..."
	(cd dist && shasum -a 256 FirstProof-$(VERSION)-macos-$(ARCH).dmg firstproof-cli-$(VERSION)-macos-$(ARCH).tar.gz > SHA256SUMS.txt)
	@echo "✅ Release package complete with SHA256 checksums in dist/SHA256SUMS.txt"

harvest-hardware:
	./scripts/harvest_hardware_data.sh

test:
	GIT_CONFIG_GLOBAL=/dev/null cargo test -p firstproof-core

test-swift:
	swift test --package-path FirstProofApp

test-all:
	GIT_CONFIG_GLOBAL=/dev/null cargo test
	GIT_CONFIG_GLOBAL=/dev/null cargo check -p firstproof-wasm --target wasm32-unknown-unknown
	cd firstproof-wasm && wasm-pack build --target web --out-dir pkg
	cd firstproof-wasm && wasm-pack build --target nodejs --out-dir pkg-node
	node firstproof-wasm/test_wasm.js

build-linux:
	cargo build --release -p firstproof-linux

run-linux:
	cargo run --release -p firstproof-linux

run-linux-dev:
	cargo run -p firstproof-linux

test-linux:
	LIBGL_ALWAYS_SOFTWARE=1 cargo test -p firstproof-linux

validate-linux-packaging:
	@if command -v desktop-file-validate >/dev/null 2>&1; then \
		desktop-file-validate firstproof-linux/data/photo.firstproof.App.desktop; \
	fi
	@if command -v appstreamcli >/dev/null 2>&1; then \
		appstreamcli validate --no-net firstproof-linux/data/photo.firstproof.App.metainfo.xml; \
	fi
	$(PYTHON) -c "import json, struct, xml.etree.ElementTree as ET; m = json.load(open('firstproof-linux/packaging/flatpak/photo.firstproof.App.json')); assert m['id'] == 'photo.firstproof.App'; ET.parse('firstproof-linux/data/icons/hicolor/symbolic/apps/photo.firstproof.App-symbolic.svg'); [(lambda s, hdr: None if hdr[:8] == b'\x89PNG\r\n\x1a\n' and struct.unpack('>II', hdr[16:24]) == (s, s) else (_ for _ in ()).throw(AssertionError(s)))(s, open(f'firstproof-linux/data/icons/hicolor/{s}x{s}/apps/photo.firstproof.App.png', 'rb').read(24)) for s in (64, 128, 256, 512)]"
	@echo "✅ Linux desktop metadata and Flatpak manifest validated"

install-linux: build-linux
	install -Dm755 target/release/firstproof-linux "$(DESTDIR)$(PREFIX)/bin/firstproof-linux"
	install -Dm644 firstproof-linux/data/photo.firstproof.App.desktop "$(DESTDIR)$(PREFIX)/share/applications/photo.firstproof.App.desktop"
	install -Dm644 firstproof-linux/data/photo.firstproof.App.metainfo.xml "$(DESTDIR)$(PREFIX)/share/metainfo/photo.firstproof.App.metainfo.xml"
	install -Dm644 firstproof-linux/data/icons/hicolor/64x64/apps/photo.firstproof.App.png "$(DESTDIR)$(PREFIX)/share/icons/hicolor/64x64/apps/photo.firstproof.App.png"
	install -Dm644 firstproof-linux/data/icons/hicolor/128x128/apps/photo.firstproof.App.png "$(DESTDIR)$(PREFIX)/share/icons/hicolor/128x128/apps/photo.firstproof.App.png"
	install -Dm644 firstproof-linux/data/icons/hicolor/256x256/apps/photo.firstproof.App.png "$(DESTDIR)$(PREFIX)/share/icons/hicolor/256x256/apps/photo.firstproof.App.png"
	install -Dm644 firstproof-linux/data/icons/hicolor/512x512/apps/photo.firstproof.App.png "$(DESTDIR)$(PREFIX)/share/icons/hicolor/512x512/apps/photo.firstproof.App.png"
	install -Dm644 firstproof-linux/data/icons/hicolor/symbolic/apps/photo.firstproof.App-symbolic.svg "$(DESTDIR)$(PREFIX)/share/icons/hicolor/symbolic/apps/photo.firstproof.App-symbolic.svg"
	@if [ -z "$(DESTDIR)" ]; then \
		if command -v update-desktop-database >/dev/null 2>&1; then update-desktop-database -q "$(PREFIX)/share/applications" || true; fi; \
		if command -v gtk4-update-icon-cache >/dev/null 2>&1; then gtk4-update-icon-cache -q -t -f "$(PREFIX)/share/icons/hicolor" || true; \
		elif command -v gtk-update-icon-cache >/dev/null 2>&1; then gtk-update-icon-cache -q -t -f "$(PREFIX)/share/icons/hicolor" || true; fi; \
	fi
	@echo "✅ Installed First Proof to $(DESTDIR)$(PREFIX)"

uninstall-linux:
	rm -f "$(DESTDIR)$(PREFIX)/bin/firstproof-linux" \
		"$(DESTDIR)$(PREFIX)/share/applications/photo.firstproof.App.desktop" \
		"$(DESTDIR)$(PREFIX)/share/metainfo/photo.firstproof.App.metainfo.xml" \
		"$(DESTDIR)$(PREFIX)/share/icons/hicolor/64x64/apps/photo.firstproof.App.png" \
		"$(DESTDIR)$(PREFIX)/share/icons/hicolor/128x128/apps/photo.firstproof.App.png" \
		"$(DESTDIR)$(PREFIX)/share/icons/hicolor/256x256/apps/photo.firstproof.App.png" \
		"$(DESTDIR)$(PREFIX)/share/icons/hicolor/512x512/apps/photo.firstproof.App.png" \
		"$(DESTDIR)$(PREFIX)/share/icons/hicolor/symbolic/apps/photo.firstproof.App-symbolic.svg"
	@if [ -z "$(DESTDIR)" ]; then \
		if command -v update-desktop-database >/dev/null 2>&1; then update-desktop-database -q "$(PREFIX)/share/applications" || true; fi; \
		if command -v gtk4-update-icon-cache >/dev/null 2>&1; then gtk4-update-icon-cache -q -t -f "$(PREFIX)/share/icons/hicolor" || true; \
		elif command -v gtk-update-icon-cache >/dev/null 2>&1; then gtk-update-icon-cache -q -t -f "$(PREFIX)/share/icons/hicolor" || true; fi; \
	fi
	@echo "✅ Uninstalled First Proof from $(DESTDIR)$(PREFIX)"

build-wasm:
	cd firstproof-wasm && wasm-pack build --target web --out-dir pkg
	cd firstproof-wasm && wasm-pack build --target nodejs --out-dir pkg-node

build-web-app:
	npm --prefix web run build

build-web: build-wasm build-web-app

dev-web:
	npm --prefix web run dev

lint-web:
	npm --prefix web run lint
	npm --prefix web run typecheck

test-web:
	npm --prefix web test $(if $(TEST),-- $(TEST),)

check-uniffi:
	cargo build -p firstproof-core --lib
	rm -rf /tmp/firstproof_uniffi_check
	cargo run --manifest-path firstproof-core/Cargo.toml --features uniffi-cli --bin uniffi-bindgen -- generate \
		--library target/debug/libfirstproof_core.$(HOST_DYLIB_EXT) \
		--language swift \
		--out-dir /tmp/firstproof_uniffi_check \
		--no-format \
		--metadata-no-deps
	rm -rf /tmp/firstproof_uniffi_check

build-android-bridge:
	cargo build -p firstproof-core --lib
	cargo run --manifest-path firstproof-core/Cargo.toml --features uniffi-cli --bin uniffi-bindgen -- generate \
		--library target/debug/libfirstproof_core.$(HOST_DYLIB_EXT) \
		--language kotlin \
		--out-dir android/app/src/main/java \
		--no-format \
		--metadata-no-deps

build-android-core:
	@set -e; \
	mkdir -p android/app/src/main/jniLibs; \
	ndk_home="$${ANDROID_NDK_HOME:-}"; \
	if [ -z "$$ndk_home" ]; then \
		for d in "$${ANDROID_HOME:-}" "$${ANDROID_SDK_ROOT:-}" "$$HOME/Android/Sdk" "$$HOME/Library/Android/sdk"; do \
			if [ -n "$$d" ] && [ -d "$$d/ndk" ]; then \
				latest="$$(ls -1 "$$d/ndk" 2>/dev/null | sort -t. -k1,1n -k2,2n -k3,3n | tail -n 1)"; \
				if [ -n "$$latest" ] && [ -d "$$d/ndk/$$latest" ]; then ndk_home="$$d/ndk/$$latest"; break; fi; \
			fi; \
		done; \
	fi; \
	if [ -n "$$ndk_home" ]; then export ANDROID_NDK_HOME="$$ndk_home"; fi; \
	cargo ndk -t arm64-v8a -t x86_64 -o android/app/src/main/jniLibs build --release -p firstproof-core --lib; \
	if [ -n "$$ndk_home" ]; then \
		for host_tag in linux-x86_64 darwin-x86_64 darwin-arm64; do \
			strip_bin="$$ndk_home/toolchains/llvm/prebuilt/$$host_tag/bin/llvm-strip"; \
			if [ -x "$$strip_bin" ]; then \
				"$$strip_bin" --strip-debug android/app/src/main/jniLibs/*/*.so; \
				break; \
			fi; \
		done; \
	fi

build-android: build-android-core
	android/gradlew -p android assembleDebug

install-android: build-android-core
	android/gradlew -p android installDebug

run-android: install-android
	@if [ -z "$(ADB)" ]; then echo "Error: adb not found on PATH or in ANDROID_HOME/ANDROID_SDK_ROOT/Android Sdk"; exit 1; fi
	$(ADB) $(if $(SERIAL),-s $(SERIAL),) shell am start -n photo.firstproof.camera/.MainActivity

test-android:
	android/gradlew -p android testDebugUnitTest $(foreach t,$(TESTS),--tests "$(t)")

test-parity:
	GIT_CONFIG_GLOBAL=/dev/null cargo test -p firstproof-core --test dual_engine_synthetic_parity -- --nocapture


test-calibration:
	GIT_CONFIG_GLOBAL=/dev/null cargo run --manifest-path firstproof-core/Cargo.toml --target $(RUST_TARGET) --bin calibrate

setup-hooks:
	pre-commit install
	@echo "✅ Pre-commit hooks installed (.git/hooks/pre-commit)"

venv:
	python3 -m venv .venv
	.venv/bin/pip install --upgrade pip
	.venv/bin/pip install -r requirements.txt
	@echo "✅ First Proof Python virtual environment ready at .venv"

clean-android:
	rm -rf android/app/build android/build android/.gradle android/app/src/main/jniLibs
	@echo "✅ Android build artifacts and native JNI libraries cleaned."

clean-web:
	rm -rf firstproof-wasm/pkg firstproof-wasm/pkg-node web/dist
	@echo "✅ Web and WASM artifacts cleaned."

prune:
	@if [ -d target ]; then \
		echo "target/ before: $$(du -sh target | cut -f1)"; \
		cargo clean --workspace; \
		rm -rf target/*/incremental target/*/*/incremental; \
		echo "target/ after:  $$(du -sh target | cut -f1)"; \
		echo "✅ Stale workspace build outputs and incremental caches pruned (dependencies kept warm)."; \
	else \
		echo "target/ does not exist; nothing to prune."; \
	fi

clean: clean-android clean-web
	cargo clean
	rm -f FirstProofBridge/Sources/FirstProofCoreFFI/include/libfirstproof_core.a
	rm -rf FirstProofApp/.build FirstProofBridge/.build dist/
	@echo "✅ All platform artifacts, intermediate caches, and Rust target directories cleaned."
