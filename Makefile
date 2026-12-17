.PHONY: app install check check-app check-launch run

app:
	./scripts/build-macos.sh

install: app
	@for name in "Mikro MK3 Lite" "Mikro MK3 Fast"; do \
		if pgrep -x "$$name" >/dev/null 2>&1; then \
			osascript -e 'tell application id "com.schneidermayer.mikro-midi" to quit' >/dev/null 2>&1 || true; \
			for i in $$(seq 25); do pgrep -x "$$name" >/dev/null 2>&1 || break; sleep 0.2; done; \
			pgrep -x "$$name" >/dev/null 2>&1 && pkill -x "$$name" || true; \
		fi; \
	done
	mkdir -p "$(HOME)/Applications"
	rm -rf "$(HOME)/Applications/Mikro MK3 Lite.app" "$(HOME)/Applications/Mikro MK3 Fast.app"
	ditto "dist/Mikro MK3 Fast.app" "$(HOME)/Applications/Mikro MK3 Fast.app"
	codesign --verify --deep --strict "$(HOME)/Applications/Mikro MK3 Fast.app"
	open -g "$(HOME)/Applications/Mikro MK3 Fast.app"

check:
	cargo fmt --all -- --check
	cargo test --workspace --locked
	$(MAKE) check-app

MODEL_SOURCES = macos/MikroAppBehavior.swift macos/MikroLoginItem.swift macos/MikroModel.swift

check-app:
	mkdir -p target/swift-checks
	swiftc -parse-as-library macos/MikroAppBehavior.swift scripts/check-app-behavior.swift -o target/swift-checks/app-behavior
	target/swift-checks/app-behavior
	swiftc -parse-as-library macos/MikroLoginItem.swift scripts/check-login-item.swift -o target/swift-checks/login-item
	target/swift-checks/login-item
	swiftc -parse-as-library $(MODEL_SOURCES) scripts/check-background.swift -o target/swift-checks/background
	target/swift-checks/background
	swiftc -parse-as-library $(MODEL_SOURCES) scripts/check-assignments.swift -o target/swift-checks/assignments
	target/swift-checks/assignments

check-launch: app
	swift scripts/check-launch.swift "dist/Mikro MK3 Fast.app"

run: app
	open "dist/Mikro MK3 Fast.app"
