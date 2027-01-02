PREFIX ?= /usr/local

# The plugin Id is also the install directory name, so it must match
# KPlugin.Id in kde-plasmoid/package/metadata.json exactly.
PLASMOID_ID ?= io.github.akitaonrails.ai-usagebar
# abspath because install-plasmoid cd's into the package before walking it: a
# relative DESTDIR or PREFIX would otherwise resolve against that directory and
# quietly install the tree inside kde-plasmoid/package/ instead.
PLASMOID_DIR = $(abspath $(DESTDIR)$(PREFIX))/share/plasma/plasmoids/$(PLASMOID_ID)

.PHONY: build install uninstall install-plasmoid uninstall-plasmoid \
	plasmoid-i18n kde-i18n-test \
	test desktop-test plugin-test omarchy-visual-test popover-workbench mint-test mint-runtime-test xfce-test \
	macos-app macos-app-dist \
	qml-lint qml-test mjs-probe smoke clippy fmt clean

build:
	cargo build --release

install: build
	install -Dm755 -- target/release/ai-usagebar     "$(DESTDIR)$(PREFIX)/bin/ai-usagebar"
	install -Dm755 -- target/release/ai-usagebar-tui "$(DESTDIR)$(PREFIX)/bin/ai-usagebar-tui"
	install -Dm644 -- config.example.toml            "$(DESTDIR)$(PREFIX)/share/ai-usagebar/config.example.toml"
	install -Dm644 -- README.md                      "$(DESTDIR)$(PREFIX)/share/doc/ai-usagebar/README.md"
	install -Dm644 -- LICENSE                        "$(DESTDIR)$(PREFIX)/share/licenses/ai-usagebar/LICENSE"

uninstall:
	rm -f -- "$(DESTDIR)$(PREFIX)/bin/ai-usagebar"
	rm -f -- "$(DESTDIR)$(PREFIX)/bin/ai-usagebar-tui"
	rm -rf -- "$(DESTDIR)$(PREFIX)/share/ai-usagebar"
	rm -rf -- "$(DESTDIR)$(PREFIX)/share/doc/ai-usagebar"
	rm -rf -- "$(DESTDIR)$(PREFIX)/share/licenses/ai-usagebar"

# Deliberately NOT part of `install`: that target is what a Sway or GNOME user
# runs to get the CLI, and dropping a plasmoid into /usr/share/plasma on a
# machine with no Plasma is rude. KDE users run `make install install-plasmoid`.
#
# NOTE: KPackage only scans $XDG_DATA_DIRS, which on a stock Plasma session does
# NOT include /usr/local/share — a system install needs PREFIX=/usr.
#
# A tree walk rather than the explicit `install -Dm644` lines used above: the
# CLI's five artifacts are stable, but a plasmoid grows, and a .qml missing from
# an explicit list fails at *runtime* in plasmashell, which no test here catches.
#
# Provider brand SVGs are NOT stored under kde-plasmoid/ — they are the tray
# catalog at windows/popover/src/icons/providers/. Copy them into the install
# tree explicitly (find would miss a working-tree symlink and we refuse to
# duplicate the files in git).
PROVIDER_ICONS_SRC = windows/popover/src/icons/providers

# gettext catalogs for the applet's own strings, compiled into
# kde-plasmoid/package/contents/locale (gitignored). Plasma reads them from
# contents/locale/<lang>/LC_MESSAGES/ inside the package. The explicit build
# target requires GNU gettext; install-plasmoid can install without it.
plasmoid-i18n:
	kde-plasmoid/build-translations.sh

install-plasmoid:
	@test ! -L "$(PLASMOID_DIR)" || { echo "Remove the dev symlink at $(PLASMOID_DIR) before a copy install." >&2; exit 1; }
	@test ! -L "$(PLASMOID_DIR)/contents" || { echo "The plasmoid contents must be a directory, not a symlink." >&2; exit 1; }
	kde-plasmoid/build-translations.sh --optional
	rm -rf -- "$(PLASMOID_DIR)/contents/locale"
	cd kde-plasmoid/package && find metadata.json contents -type f \
	  ! -path 'contents/icons/providers/*' ! -path 'contents/locale/*' \
	  -exec install -Dm644 -- {} "$(PLASMOID_DIR)/{}" \;
	@if [ -d kde-plasmoid/package/contents/locale ]; then \
	  cp -R -- kde-plasmoid/package/contents/locale "$(PLASMOID_DIR)/contents/"; \
	fi
	install -d "$(PLASMOID_DIR)/contents/icons/providers"
	install -Dm644 -- $(PROVIDER_ICONS_SRC)/*.svg \
	  "$(PLASMOID_DIR)/contents/icons/providers/"

uninstall-plasmoid:
	rm -rf -- "$(PLASMOID_DIR)"

kde-i18n-test:
	python3 kde-plasmoid/test_translations.py

test:
	cargo test
	$(MAKE) desktop-test
	$(MAKE) plugin-test
	$(MAKE) mint-test
	$(MAKE) xfce-test
	$(MAKE) macos-package-test
	$(MAKE) wsl-recipe-test

.PHONY: wsl-recipe-test
wsl-recipe-test:
	python3 scripts/test-wsl-recipe.py

# The provider status mark matches status-page components by exact name, so a
# renamed component stops marking its provider without any error. This asks the
# live pages (no credentials) and fails naming what is gone; a page that does
# not answer 200 is reported and skipped, so offline it passes having checked
# nothing. `--nocapture` is what makes that visible: without it a passing run
# prints neither the pages it checked nor the ones it skipped. It is
# `#[ignore]`d for plain `cargo test`, which must stay offline: the AUR
# package runs it.
.PHONY: status-pages-test
status-pages-test:
	cargo test --test live status_page_components_live -- --ignored --nocapture

.PHONY: macos-package-test
macos-package-test:
	python3 -m unittest discover -s macos -p 'test_package_app.py'

# The macOS menu-bar app: package the release binaries as "AI Usage.app",
# keep the artifact under dist/, and install the copy into /Applications.
# macOS-only and deliberately not part of `install`, which serves CLI users
# on every platform. Quit the running app first: replacing a bundle whose
# executable is open leaves the old process on a deleted file.
VERSION := $(shell awk -F'"' '/^version = / {print $$2; exit}' Cargo.toml)
APP_BUNDLE = AI Usage.app
DIST_APP = dist/$(APP_BUNDLE)
APPLICATIONS_APP = /Applications/$(APP_BUNDLE)

.PHONY: macos-app macos-app-dist
macos-app: macos-app-dist
	rm -rf -- "$(APPLICATIONS_APP)"
	cp -R -- "$(DIST_APP)" "$(APPLICATIONS_APP)"
	@echo "✓ Installed $(APPLICATIONS_APP)"

# Just build the bundle into dist/, without touching /Applications.
macos-app-dist: build
	mkdir -p dist
	rm -rf -- "$(DIST_APP)"
	python3 macos/package-app.py target/release "$(DIST_APP)" "$(VERSION)"
	@echo "✓ Packaged $(DIST_APP)"

changelog-check:
	./scripts/check-changelog-immutable.sh

desktop-test:
	node gnome-extension/marker-logic.test.mjs
	node gnome-extension/layout.test.mjs
	node gnome-extension/report-model.test.mjs
	node gnome-extension/prefs.test.mjs
	node gnome-extension/terminal.test.mjs
	node gnome-extension/widget-model.test.mjs
	node gnome-extension-legacy/legacy-parity.test.mjs
	node kde-plasmoid/plasmoid-logic.test.mjs
	node windows/popover/popover.test.mjs
	node windows/popover/dev/workbench.test.mjs

# The popover SSR contract tests (popover.test.mjs + native-dashboard.test.mjs) run under
# vite's ssrLoadModule, so it needs the popover's node_modules — desktop-test
# deliberately stays bare-node because the Windows CI job has no npm install.
popover-ssr-test:
	cd windows/popover && npm ci --no-fund --no-audit && npm test

plugin-test:
	node omarchy/model.test.mjs
	node omarchy/priority.test.mjs
	node omarchy/notice.test.mjs

# Renders the real SettingsView twice through Quickshell's offscreen backend.
# This is intentionally opt-in: non-Omarchy CI runners do not have Quickshell
# or the shell's qs.Commons/qs.Ui modules installed.
omarchy-visual-test:
	./scripts/omarchy-visual-test.sh

# Builds a single self-contained offline HTML workbench in target/popover-workbench.html
# for iterating on popover CSS tokens and Classic/Native layouts without a local server.
popover-workbench:
	cd windows/popover && npm run build && npm run workbench

mint-test:
	PYTHONPATH=linux-mint python3 -m unittest discover -s linux-mint -p 'test_tray_model.py'

xfce-test:
	@if [ "$$(uname -s)" = Linux ]; then \
		python3 -m unittest discover -s xfce -p 'test_genmon.py'; \
	fi

mint-runtime-test:
	PYTHONPATH=linux-mint /usr/bin/python3 -m unittest discover -s linux-mint -p 'test_tray_runtime.py'

# Prefer Qt 6-specific locations. Some distributions put Qt 5 binaries on PATH
# under the generic names while keeping Qt 6 under /usr/lib/qt6/bin.
QT6_BINDIR := $(shell command -v qtpaths6 >/dev/null 2>&1 && qtpaths6 --binaries-dir 2>/dev/null)
PATH_QMLLINT6 := $(shell p=$$(command -v qmllint 2>/dev/null); \
	[ -n "$$p" ] && "$$p" --version 2>&1 | grep -Eq '(^|[[:space:]])6\.' && printf '%s' "$$p")
QT6_TOOL_DIRS := $(QT6_BINDIR) /usr/lib/qt6/bin /usr/lib64/qt6/bin $(dir $(PATH_QMLLINT6))
QMLLINT ?= $(firstword $(foreach d,$(QT6_TOOL_DIRS),$(wildcard $(d)/qmllint)) \
	$(shell command -v qmllint6 2>/dev/null))

# Kept out of desktop-test on purpose: that gate runs on the Windows CI job too
# and must need nothing but node, whereas these need Qt (qt6-declarative-dev-tools).
# --unqualified disable: i18n/i18nc are injected into every applet by the Plasma
# runtime, so qmllint flags every translated string as an unqualified access.
# Known remaining false positive: it cannot resolve the list type of the
# Plasmoid.contextualActions attached property, though the syntax used matches
# org.kde.plasma.systemmonitor and org.kde.kupapplet verbatim.
qml-lint:
	@test -x "$(QMLLINT)" || { echo "Qt 6 qmllint not found" >&2; exit 1; }
	@"$(QMLLINT)" --version 2>&1 | grep -Eq '(^|[[:space:]])6\.' || \
	  { echo "$(QMLLINT) is not Qt 6 qmllint" >&2; exit 1; }
	"$(QMLLINT)" --unqualified disable \
	  kde-plasmoid/package/contents/config/*.qml \
	  kde-plasmoid/package/contents/ui/*.qml

QMLTESTRUNNER ?= $(firstword $(foreach d,$(QT6_TOOL_DIRS),$(wildcard $(d)/qmltestrunner)) \
	$(shell command -v qmltestrunner6 2>/dev/null))

# Instantiates the visual components for real and asserts what they paint —
# segment widths, positions and colours. Only possible for the components that
# never touch the Plasmoid attached property: main.qml genuinely cannot be
# tested this way, because the applet host injects that at runtime and KDE
# documents no way to mock it. UsageBar.qml does not, so it can.
#
# Offscreen so it needs no display, but it still needs Qt and Kirigami, which is
# why it stays out of desktop-test and out of CI (ubuntu-latest is 24.04 and
# ships Plasma 5, with no Plasma 6 QML modules at all). tst_configgeneral.qml
# additionally needs kcmutils and org.kde.plasma.plasma5support, so on a
# Kirigami-only machine expect its Loader case to fail while the rest passes.
qml-test:
	@test -x "$(QMLTESTRUNNER)" || { echo "Qt 6 qmltestrunner not found" >&2; exit 1; }
	QT_QPA_PLATFORM=offscreen "$(QMLTESTRUNNER)" -input kde-plasmoid/qmltests

# Loads the package in a real Plasma applet host and runs the checks in
# contents/ui/main.qml. This is the only way to catch the V4-vs-V8 engine
# differences — Node accepts `catch {` and \p{...}, QML does not (the latter
# silently, which is why an automated check exists at all). Needs plasma-sdk
# and a running session; plasmoidviewer is a GUI app, hence the timeout.
#
# This is a real gate, not a report: it used to end in `|| true`, so it printed
# FAIL and still exited 0. grep's empty-match exit and plasmoidviewer's timeout
# code are both meaningless here, so the verdict comes from the probe's own
# markers instead — BOTH must be present and no line may say FAIL.
mjs-probe:
	@out=$$(QT_LOGGING_RULES="qml.debug=true" timeout 15 plasmoidviewer \
	  -a kde-plasmoid/probe -l topedge -f horizontal 2>&1 \
	  | grep -E "^qml: (ok|FAIL)|MJS PROBE" || true); \
	printf '%s\n' "$$out"; \
	case "$$out" in *FAIL*) \
	  echo "✗ mjs-probe: a check failed under the applet host"; exit 1 ;; esac; \
	case "$$out" in *"MJS PROBE OK"*) ;; *) \
	  echo "✗ mjs-probe: no verdict — needs plasma-sdk and a running Plasma session"; \
	  exit 1 ;; esac; \
	case "$$out" in *"MJS PROBE EXEC DONE"*) ;; *) \
	  echo "✗ mjs-probe: the executable-engine check never reported back"; exit 1 ;; esac; \
	echo "✓ mjs-probe: module loads and the timeout wrapper executes under V4"

smoke:
	@echo "Running live API smoke tests (requires creds in shell env)..."
	cargo test --test live -- --ignored --nocapture

clippy:
	cargo clippy --all-targets -- -D warnings

fmt:
	cargo fmt

clean:
	cargo clean
