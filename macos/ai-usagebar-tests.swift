// Test harness for ai-usagebar-menubar.swift.
//
// The app is a single Swift file with no Xcode project, so there is no XCTest
// bundle. Instead, the app's `@main` entry point is guarded by
// `#if !SWIFT_TEST_HARNESS`, and this file — compiled together with the app in
// one module — supplies its own `@main TestRunner`, calling the app's helpers
// (arcAngles, tomlValueInText, parse) directly.
//
// Run:  ./macos/run-tests.sh
// Gate: pure-logic regression coverage for the review fixes.

import AppKit

private var failures = 0

private func assertEqual<T: Equatable>(_ got: T, _ expected: T, _ name: String,
                                       file: String = #file, line: Int = #line) {
    if got == expected {
        print("  ✓ \(name)")
    } else {
        print("  ✗ \(name): got \(got), expected \(expected) (\(file):\(line))")
        failures += 1
    }
}

// Floating-point arc angles accumulate rounding error; compare within an epsilon.
private func assertEqualDeg(_ got: CGFloat, _ expected: CGFloat, _ name: String,
                            file: String = #file, line: Int = #line) {
    if abs(got - expected) < 1e-6 {
        print("  ✓ \(name)")
    } else {
        print("  ✗ \(name): got \(got), expected \(expected) (\(file):\(line))")
        failures += 1
    }
}

private func assertNil(_ got: Any?, _ name: String,
                       file: String = #file, line: Int = #line) {
    if got == nil {
        print("  ✓ \(name)")
    } else {
        print("  ✗ \(name): expected nil, got \(String(describing: got)) (\(file):\(line))")
        failures += 1
    }
}

private func assertNotNil(_ got: Any?, _ name: String,
                          file: String = #file, line: Int = #line) {
    if got != nil {
        print("  ✓ \(name)")
    } else {
        print("  ✗ \(name): expected non-nil (\(file):\(line))")
        failures += 1
    }
}

// ─── Ring arc geometry (the pace-arc regression) ─────────────────────────
//
// drawArc previously restarted at 12 o'clock, so the overshoot overpainted the
// calm fill. arcAngles(from:to:) must place [from,to] contiguously: the segment
// end at `from` equals the start at `to`, so two adjacent segments join.
func testRingArc() {
    print("ring arc geometry")
    // p=80, e=50 → boundary = min(0.8, 0.5) = 0.5. Calm [0, 0.5], over [0.5, 0.8].
    let calm = arcAngles(from: 0, to: 0.5)
    let over = arcAngles(from: 0.5, to: 0.8)
    // Contiguous: calm end == over start (the overshoot picks up at the marker).
    assertEqual(calm.endDeg, over.startDeg, "p80/e50 calm-end == over-start (no gap)")
    // Calm spans 0..0.5 of the ring (180°), over spans 0.5..0.8 (108°).
    let calmSpan = calm.startDeg - calm.endDeg
    let overSpan = over.startDeg - over.endDeg
    assertEqualDeg(calmSpan, 180.0, "calm span is half the ring (180°)")
    assertEqualDeg(overSpan, 108.0, "over span is 0.3 of the ring (108°)")

    // p=30, e=50 → no overshoot; only the calm arc [0, 0.3] is drawn.
    let only = arcAngles(from: 0, to: 0.3)
    assertEqualDeg(only.startDeg - only.endDeg, 108.0, "p30/e50 single arc span (108°)")

    // From == to → zero-length segment (guard prevents drawing).
    let zero = arcAngles(from: 0.4, to: 0.4)
    assertEqual(zero.startDeg, zero.endDeg, "zero-length segment is degenerate")
}

// ─── TOML parsing: booleans, api_key, arrays ─────────────────────────────
func testTomlParsing() {
    print("TOML booleans, keys and arrays")
    // Bare false.
    let bareFalse = """
    [anthropic]
    show_default_account = false
    """
    assertEqual(tomlValueInText(bareFalse, section: "anthropic", key: "show_default_account"), "false",
                "bare show_default_account = false")

    // Bare true.
    let bareTrue = """
    [openrouter]
    show_default_account = true
    """
    assertEqual(tomlValueInText(bareTrue, section: "openrouter", key: "show_default_account"), "true",
                "bare show_default_account = true")

    // Inline comment on a bare boolean.
    let commented = """
    [anthropic]
    show_default_account = true  # per-account usage row
    """
    assertEqual(tomlValueInText(commented, section: "anthropic", key: "show_default_account"), "true",
                "bare bool with inline comment")

    for newline in ["\n", "\r\n"] {
        let annotated = [
            "[openai] # Named accounts only",
            "show_default_account = false # Keep the default out",
            "[grok] # A quoted hash is part of the value",
            "api_key = \"test#key\" # Trailing comment",
            "[novita] # Environment override",
            "api_key_env = 'TEST_NOVITA_KEY' # Trailing comment",
            "[ui] # Overview preferences",
            "overview_menubar_max = 7 # Numeric setting",
            "overview_vendors = [\"openai#work\", 'novita'] # Ordered subset",
        ].joined(separator: newline)
        assertEqual(tomlValueInText(annotated, section: "openai", key: "show_default_account"), "false",
                    "commented header preserves account visibility with LF or CRLF")
        assertEqual(tomlValueInText(annotated, section: "grok", key: "api_key"), "test#key",
                    "header comments do not remove quoted hashes")
        assertEqual(tomlValueInText(annotated, section: "novita", key: "api_key_env"), "TEST_NOVITA_KEY",
                    "commented header preserves the environment override")
        assertEqual(tomlValueInText(annotated, section: "ui", key: "overview_menubar_max"), "7",
                    "commented header preserves numeric Overview preferences")
        assertEqual(tomlStringArrayInText(annotated, section: "ui", key: "overview_vendors"),
                    ["openai#work", "novita"], "array parsing still preserves quoted hashes")

        let nested = [
            "[openai] # No setting here",
            "# show_default_account = false",
            "[[openai.accounts]] # Separate account table",
            "show_default_account = false",
            "[grok] # Separate provider",
            "show_default_account = false",
        ].joined(separator: newline)
        assertNil(tomlValueInText(nested, section: "openai", key: "show_default_account"),
                  "comments and child or unrelated tables cannot supply a parent setting")
    }

    // Quoted string still works (api_key).
    let quoted = """
    [grok]
    api_key = "sk-test-123"
    """
    assertEqual(tomlValueInText(quoted, section: "grok", key: "api_key"), "sk-test-123",
                "quoted api_key")

    // `#` inside a quoted value is data, not a comment.
    let hashInQuotes = """
    [grok]
    api_key = "sk-abc#def"
    """
    assertEqual(tomlValueInText(hashInQuotes, section: "grok", key: "api_key"), "sk-abc#def",
                "quoted api_key keeps an embedded #")

    // Trailing comment after a quoted value.
    let quotedComment = """
    [grok]
    api_key = "x" # trailing comment
    """
    assertEqual(tomlValueInText(quotedComment, section: "grok", key: "api_key"), "x",
                "quoted api_key with trailing comment")

    // Custom api_key_env.
    let customEnv = """
    [novita]
    api_key_env = "MY_NOVITA_KEY"
    """
    assertEqual(tomlValueInText(customEnv, section: "novita", key: "api_key_env"), "MY_NOVITA_KEY",
                "custom api_key_env")

    // Omitted key returns nil.
    let omitted = """
    [anthropic]
    credentials_path = "/tmp/creds.json"
    """
    assertNil(tomlValueInText(omitted, section: "anthropic", key: "show_default_account"),
              "omitted key is nil")

    // Section scoping: a key under another section must not leak.
    let scoped = """
    [openrouter]
    show_default_account = true

    [deepseek]
    api_key = "ds-key"
    """
    assertNil(tomlValueInText(scoped, section: "deepseek", key: "show_default_account"),
              "key does not leak across sections")
    assertEqual(tomlValueInText(scoped, section: "deepseek", key: "api_key"), "ds-key",
                "api_key read from the right section")

    let overview = """
    [ui]
    overview_vendors = ["cursor", 'anthropic', "openai"] # ordered subset
    """
    assertEqual(tomlStringArrayInText(overview, section: "ui", key: "overview_vendors")?
                    .joined(separator: ","),
                "cursor,anthropic,openai", "quoted string array")
    let multilineOverview = """
    [ui]
    overview_vendors = [
        "anthropic", # every named account
        "cursor",
    ]
    """
    assertEqual(tomlStringArrayInText(multilineOverview, section: "ui",
                                      key: "overview_vendors")?.joined(separator: ","),
                "anthropic,cursor", "multiline string array with comments")
    let emptyOverview = """
    [ui]
    overview_vendors = []
    """
    assertEqual(tomlStringArrayInText(emptyOverview, section: "ui", key: "overview_vendors")?
                    .isEmpty, true, "empty string array")
    let malformedOverview = """
    [ui]
    overview_vendors = ["cursor", 42]
    """
    assertNil(tomlStringArrayInText(malformedOverview, section: "ui", key: "overview_vendors"),
              "malformed string array rejected")
}

// ─── Parser: balances per vendor, no fake 0% rows ────────────────────────
//
// A balance-only vendor must surface its real balance and suppress the 5h/7d
// windows; a rate-limit vendor must show windows and no balance.
func snapshot(_ format: String, vendor: String, fields: [String]) -> Snapshot? {
    // Substitute the requested fields into the FORMAT layout, mirroring what the
    // Rust binary emits. Unknown placeholders stay literal and `t()` discards them.
    var values: [String: String] = [:]
    for (i, f) in fields.enumerated() { values["\(i)"] = f }
    let joined = format.components(separatedBy: ";;").enumerated().map { (i, tok) -> String in
        // Replace {placeholder} tokens with the test field at that index when the
        // caller wants a concrete value; otherwise leave the placeholder so `t()`
        // treats it as empty.
        if let v = values["\(i)"], !v.isEmpty { return v }
        return tok
    }.joined(separator: ";;")
    return parse(joined + ";;__aiub_end__", vendor: vendor)
}

func testUnavailableReadingHidesPreviousUsage() {
    for status in ["Loading…", "⚠"] {
        let app = AppDelegate()
        for key in ["session", "weekly", "sonnet", "extra"] {
            app.rows[key] = NSMenuItem()
        }
        app.lastSnapshot = parse("Pro;;62;;1h;;81;;2d;;;;;;;;;;", vendor: "anthropic")
        app.consume(#"{"text":"\#(status)","tooltip":"No reading"}"#)
        assertNil(app.lastSnapshot, "\(status) clears the previous snapshot")
        assertEqual(app.rows.values.allSatisfy { $0.isHidden }, true,
                    "\(status) hides the previous usage rows")
        assertEqual(app.headerItem.attributedTitle?.string, "No reading",
                    "\(status) keeps the CLI explanation")
    }
}

func testParserBalances() {
    print("parser balances per vendor")
    // Build a field array long enough to cover the highest index a case needs.
    func fields(through max: Int, set: [Int: String]) -> [String] {
        (0...max).map { set[$0] ?? "" }
    }

    let grokbot = snapshot(FORMAT, vendor: "grokbot",
                          fields: fields(through: 16, set: [0: "Cursor Ultra", 3: "70", 4: "5d 0h", 14: "50", 16: "gbt"]))
    assertEqual(grokbot?.weekly?.pct, 70, "grokbot weekly usage")
    assertEqual(grokbot?.weekly?.elapsed, 50, "grokbot elapsed alias drives the marker")
    assertNil(grokbot?.session, "grokbot does not fabricate a session")
    let grokbotMissingReset = snapshot(FORMAT, vendor: "grokbot",
                                     fields: fields(through: 16, set: [3: "70", 4: "—", 14: "0", 16: "gbt"]))
    assertNil(grokbotMissingReset?.weekly?.elapsed, "grokbot missing reset has no marker")
    let grokbotMissingPeriod = snapshot(FORMAT, vendor: "grokbot",
                                      fields: fields(through: 16, set: [3: "70", 4: "5d 0h", 16: "gbt"]))
    assertNil(grokbotMissingPeriod?.weekly?.elapsed, "grokbot missing period has no marker")
    let grokbotNoAllowance = snapshot(FORMAT, vendor: "grokbot",
                                    fields: fields(through: 16, set: [0: "Grok Bot Plan", 16: "gbt"]))
    assertNil(grokbotNoAllowance?.weekly, "grokbot no allowance has no weekly meter")

    // OpenRouter: balance at 17, vendor_short "opr".
    let opr = snapshot(FORMAT, vendor: "openrouter",
                       fields: fields(through: 17, set: [16: "opr", 17: "$12.34"]))
    assertNotNil(opr?.creditBalance, "openrouter has a balance")
    assertEqual(opr?.creditBalance, "$12.34", "openrouter balance value")
    assertEqual(opr?.hasUsageWindows, false, "openrouter suppresses 5h/7d windows")

    // DeepSeek: balance at 18.
    let dsk = snapshot(FORMAT, vendor: "deepseek",
                       fields: fields(through: 18, set: [18: "$5.00"]))
    assertEqual(dsk?.creditBalance, "$5.00", "deepseek balance value")
    assertEqual(dsk?.hasUsageWindows, false, "deepseek suppresses 5h/7d windows")

    // Kilo: balance at 19.
    let klo = snapshot(FORMAT, vendor: "kilo",
                       fields: fields(through: 19, set: [19: "$3.50"]))
    assertEqual(klo?.creditBalance, "$3.50", "kilo balance value")
    assertEqual(klo?.hasUsageWindows, false, "kilo suppresses 5h/7d windows")

    // Moonshot: balance at 21 (km_balance) — proves the dispatch keys on the
    // selected vendor, not on vendor_short ("kmi" collided with Kimi on
    // binaries up to 0.16).
    let moon = snapshot(FORMAT, vendor: "moonshot",
                        fields: fields(through: 21, set: [21: "¥42.00"]))
    assertEqual(moon?.creditBalance, "¥42.00", "moonshot balance via km_balance")

    // Lyceum: balance at 52 (appended after oll_monthly, keeping indices stable).
    let lyc = snapshot(FORMAT, vendor: "lyceum",
                       fields: fields(through: 52, set: [52: "$7.77"]))
    assertEqual(lyc?.creditBalance, "$7.77", "lyceum balance via lyceum_balance")
    assertEqual(lyc?.hasUsageWindows, false, "lyceum suppresses 5h/7d windows")

    let martllm = snapshot(FORMAT, vendor: "martllm",
                           fields: fields(through: 69, set: [69: "$12.05"]))
    assertEqual(martllm?.creditBalance, "$12.05", "MartLLM balance via ull_balance")
    assertEqual(martllm?.hasUsageWindows, false, "MartLLM has no quota windows")
    assertEqual(martllm?.amountTag, "cr", "MartLLM remains a credit balance")

    let fireworks = snapshot(FORMAT, vendor: "fireworks",
                             fields: fields(through: 71, set: [71: "$18.50"]))
    assertEqual(fireworks?.creditBalance, "$18.50", "Fireworks cost via fw_monthly_cost")
    assertEqual(fireworks?.amountTag, "MTD", "Fireworks does not claim a balance")
    assertEqual(fireworks?.amountLabel, "Month-to-date cost (UTC)", "Fireworks cost label")
    assertEqual(fireworks?.hasUsageWindows, false, "Fireworks does not claim quota windows")

    let explabs = snapshot(FORMAT, vendor: "explabs",
                           fields: fields(through: 70, set: [70: "-$2.00"]))
    assertEqual(explabs?.creditBalance, "-$2.00", "Experiential Labs mirrors its wallet")
    assertEqual(explabs?.hasUsageWindows, false, "Experiential Labs mirrors wallet only")

    // DeepInfra: balance at 53 (appended after lyceum_balance, keeping indices stable).
    let dif = snapshot(FORMAT, vendor: "deepinfra",
                       fields: fields(through: 53, set: [53: "$15.50"]))
    assertEqual(dif?.creditBalance, "$15.50", "deepinfra balance via dif_balance")
    assertEqual(dif?.hasUsageWindows, false, "deepinfra suppresses 5h/7d windows")
    assertEqual(moon?.hasUsageWindows, false, "moonshot suppresses 5h/7d windows")

    // Grok: balance at 22.
    let grk = snapshot(FORMAT, vendor: "grok",
                       fields: fields(through: 22, set: [22: "$9.99"]))
    assertEqual(grk?.creditBalance, "$9.99", "grok balance value")

    // Anthropic API with a monthly limit → spend-vs-limit bar, no duplicate
    // session/weekly, and no headline balance (the bar replaces it).
    let aapiLimit = snapshot(FORMAT, vendor: "anthropic_api",
                             fields: fields(through: 26, set: [
                                23: "$12.00 / $100 · 12%", 24: "12", 25: "$12.00", 26: "$100"
                             ]))
    assertEqual(aapiLimit?.hasUsageWindows, false, "anthropic_api suppresses session/weekly")
    assertNil(aapiLimit?.creditBalance, "anthropic_api with limit drops the headline")
    assertEqual(aapiLimit?.extra?.pct, 12, "anthropic_api extra bar pct")
    assertEqual(aapiLimit?.extra?.limit, "$100", "anthropic_api extra bar limit")

    // Anthropic API without a limit → headline balance only.
    let aapiNoLimit = snapshot(FORMAT, vendor: "anthropic_api",
                               fields: fields(through: 23, set: [23: "$12.34/mo"]))
    assertEqual(aapiNoLimit?.creditBalance, "$12.34/mo", "anthropic_api headline without limit")
    assertNil(aapiNoLimit?.extra, "anthropic_api without limit has no extra bar")

    // Rate-limit vendor (Anthropic): windows present, no balance.
    let cld = snapshot(FORMAT, vendor: "anthropic",
                       fields: fields(through: 16, set: [
                          1: "42", 2: "5h", 3: "60", 4: "Mon", 16: "cld"
                       ]))
    assertEqual(cld?.hasUsageWindows, true, "anthropic shows windows")
    assertNil(cld?.creditBalance, "anthropic has no balance")
    assertEqual(cld?.session?.pct, 42, "anthropic session pct")

    // Cursor: two included-usage pools carried on the session/weekly aliases
    // (session = Cursor Models, weekly = Other Models), both real, no balance.
    // The bars are relabeled away from the "Session"/"Weekly" time-window names.
    let cur = snapshot(FORMAT, vendor: "cursor",
                       fields: fields(through: 16, set: [
                          0: "Cursor Ultra", 1: "98", 2: "8d", 3: "100", 4: "8d", 16: "cur"
                       ]))
    assertEqual(cur?.hasUsageWindows, true, "cursor shows windows")
    assertNil(cur?.creditBalance, "cursor has no balance")
    assertEqual(cur?.session?.pct, 98, "cursor Cursor Models pct")
    assertEqual(cur?.weekly?.pct, 100, "cursor Other Models pct")
    assertEqual(cur?.sessionLabel, "Cursor Models", "cursor relabels the session bar")
    assertEqual(cur?.weeklyLabel, "Other Models", "cursor relabels the weekly bar")
    assertEqual(cur?.sessionTag, "auto", "cursor session tag")
    assertEqual(cur?.weeklyTag, "premium", "cursor weekly tag")

    // Both pools share the billing cycle, so the one elapsed share the widget
    // prints on the session and weekly aliases places both pace markers. A
    // cycle of unknown length prints no elapsed and draws no marker.
    let curPaced = snapshot(FORMAT, vendor: "cursor",
                            fields: fields(through: 16, set: [
                               0: "Cursor Ultra", 1: "70", 2: "5d 0h", 3: "30", 4: "5d 0h",
                               13: "50", 14: "50", 16: "cur"
                            ]))
    assertEqual(curPaced?.session?.elapsed, 50, "cursor Cursor Models marker follows the cycle")
    assertEqual(curPaced?.weekly?.elapsed, 50, "cursor Other Models marker follows the cycle")
    let curUnstated = snapshot(FORMAT, vendor: "cursor",
                               fields: fields(through: 16, set: [
                                  0: "Cursor Ultra", 1: "70", 2: "5d 0h", 3: "30", 4: "5d 0h", 16: "cur"
                               ]))
    assertNil(curUnstated?.session?.elapsed, "cursor with no exact cycle has no session marker")
    assertNil(curUnstated?.weekly?.elapsed, "cursor with no exact cycle has no weekly marker")

    // Antigravity has two independent model pools, each with a 5h and weekly
    // window. The fourth window reuses `extra_pct`, but it is not a spend bar:
    // its model/reset/elapsed fields follow Cursor's total at the FORMAT tail.
    let agy = snapshot(FORMAT, vendor: "antigravity",
                       fields: fields(through: 30, set: [
                          0: "Pro", 1: "12", 2: "4h", 3: "34", 4: "5d",
                          7: "78", 10: "Third-party models", 11: "56", 12: "3h",
                          13: "20", 14: "30", 15: "40", 16: "agy",
                          28: "Third-party models", 29: "6d", 30: "50"
                       ]))
    assertEqual(agy?.session?.pct, 12, "antigravity Gemini 5h pct")
    assertEqual(agy?.weekly?.pct, 34, "antigravity Gemini weekly pct")
    assertEqual(agy?.sonnet?.pct, 56, "antigravity third-party 5h pct")
    assertEqual(agy?.secondaryWeekly?.pct, 78, "antigravity third-party weekly pct")
    assertEqual(agy?.secondaryWeekly?.reset, "6d", "antigravity fourth reset")
    assertEqual(agy?.secondaryWeekly?.elapsed, 50, "antigravity fourth elapsed")
    assertEqual(agy?.sessionLabel, "Gemini 5h", "antigravity primary 5h label")
    assertEqual(agy?.weeklyLabel, "Gemini Weekly", "antigravity primary weekly label")
    assertEqual(agy?.sonnetLabel, "Third-party models 5h", "antigravity third-party 5h label")
    assertEqual(agy?.secondaryWeeklyLabel, "Third-party models Weekly", "antigravity fourth label")
    assertNil(agy?.extra, "antigravity fourth window is not a spend bar")

    // Z.AI's monthly MCP-tools pool fills the same fourth-window slot.
    let zai = snapshot(FORMAT, vendor: "zai",
                       fields: fields(through: 33, set: [
                          0: "GLM Coding Pro", 1: "42", 2: "2h", 3: "15", 4: "3d",
                          13: "40", 14: "35", 16: "zai",
                          31: "7", 32: "24d 13h", 33: "60"
                       ]))
    assertEqual(zai?.session?.pct, 42, "zai session pct")
    assertEqual(zai?.weekly?.pct, 15, "zai weekly pct")
    assertEqual(zai?.secondaryWeekly?.pct, 7, "zai MCP pct")
    assertEqual(zai?.secondaryWeekly?.reset, "24d 13h", "zai MCP reset")
    assertEqual(zai?.secondaryWeekly?.elapsed, 60, "zai MCP elapsed drives the pace marker")
    assertEqual(zai?.secondaryWeeklyLabel, "MCP tools", "zai MCP label")
    assertNil(zai?.extra, "zai MCP window is not a spend bar")

    // `{zai_mcp_pct}` flattens an account with no MCP quota to "0", so the row
    // must key off the reset — otherwise every Z.AI user grows a phantom 0% row.
    let zaiNoMcp = snapshot(FORMAT, vendor: "zai",
                            fields: fields(through: 33, set: [
                               0: "GLM Coding Pro", 1: "42", 2: "2h", 3: "15", 4: "3d",
                               16: "zai", 31: "0", 32: "—", 33: "0"
                            ]))
    assertNil(zaiNoMcp?.secondaryWeekly, "no MCP quota reported → no fourth row")
    assertEqual(zaiNoMcp?.secondaryWeeklyLabel, "", "no MCP quota reported → no label")

    // An older binary knows nothing of `{zai_mcp_*}` and leaves them literal.
    let zaiOldBinary = snapshot(FORMAT, vendor: "zai",
                                fields: fields(through: 16, set: [
                                   0: "GLM Coding Pro", 1: "42", 2: "2h", 3: "15",
                                   4: "3d", 16: "zai"
                                ]))
    assertEqual(zaiOldBinary?.session?.pct, 42, "old binary still parses the windows it knows")
    assertNil(zaiOldBinary?.secondaryWeekly, "unknown placeholders → no fourth row")

    // The MCP pool only rides this slot for Z.AI; another vendor's fields at the
    // same indices must not conjure one.
    let notZai = snapshot(FORMAT, vendor: "anthropic",
                          fields: fields(through: 33, set: [
                             0: "Max", 1: "10", 2: "2h", 3: "20", 4: "3d",
                             31: "7", 32: "24d 13h", 33: "60"
                          ]))
    assertEqual(notZai?.session?.pct, 10, "the non-Z.AI snapshot still parsed")
    assertNil(notZai?.secondaryWeekly, "the MCP slot is Z.AI-only")

    // A non-Cursor vendor keeps the default time-window labels.
    assertEqual(cld?.sessionLabel, "Session", "anthropic keeps the Session label")
    assertEqual(cld?.weeklyTag, "7d", "anthropic keeps the 7d tag")

    let copilot = snapshot(FORMAT, vendor: "copilot",
                           fields: fields(through: 49, set: [
                              0: "Copilot Business", 1: "25", 2: "20d", 3: "50", 4: "20d", 16: "cop",
                              38: "10", 39: "20d"
                           ]))
    assertEqual(copilot?.hasUsageWindows, true, "copilot shows windows")
    assertNil(copilot?.creditBalance, "copilot has no balance")
    assertEqual(copilot?.session?.pct, 25, "copilot premium pct")
    assertEqual(copilot?.session?.unlimited, false, "copilot premium finite")
    assertEqual(copilot?.sessionLabel, "Premium", "copilot premium label")
    assertEqual(copilot?.sessionTag, "pm", "copilot premium tag")
    assertEqual(copilot?.weekly?.pct, 50, "copilot chat pct")
    assertEqual(copilot?.weekly?.unlimited, false, "copilot chat finite")
    assertEqual(copilot?.weeklyLabel, "Chat", "copilot chat label")
    assertEqual(copilot?.weeklyTag, "ch", "copilot chat tag")
    assertEqual(copilot?.sonnet?.pct, 10, "copilot completions pct")
    assertEqual(copilot?.sonnet?.unlimited, false, "copilot completions finite")
    assertEqual(copilot?.sonnetLabel, "Completions", "copilot completions label")

    let copilotUnlimited = snapshot(FORMAT, vendor: "copilot",
                                    fields: fields(through: 49, set: [
                                       0: "individual", 1: "11", 2: "22d 3h", 3: "0", 4: "22d 3h", 16: "ghc",
                                       38: "0", 39: "22d 3h",
                                       47: "unlimited", 48: "unlimited", 49: "200"
                                    ]))
    assertEqual(copilotUnlimited?.hasUsageWindows, true, "copilot individual shows windows")
    assertEqual(copilotUnlimited?.session?.pct, 11, "copilot individual premium pct")
    assertEqual(copilotUnlimited?.session?.unlimited, false, "copilot individual premium is finite")
    assertEqual(copilotUnlimited?.weekly?.pct, 0, "copilot individual chat pct")
    assertEqual(copilotUnlimited?.weekly?.unlimited, true, "copilot individual chat is unlimited")
    assertEqual(copilotUnlimited?.sonnet?.pct, 0, "copilot individual completions pct")
    assertEqual(copilotUnlimited?.sonnet?.unlimited, true, "copilot individual completions is unlimited")

    let minimax = snapshot(FORMAT, vendor: "minimax",
                           fields: fields(through: 46, set: [
                              0: "Standard", 1: "30", 2: "3h", 3: "70", 4: "4d",
                              13: "15", 14: "45", 16: "mmx",
                              41: "5", 42: "2d", 43: "12",
                              44: "99", 45: "6d", 46: "80"
                           ]))
    assertEqual(minimax?.hasUsageWindows, true, "minimax shows windows")
    assertEqual(minimax?.session?.pct, 30, "minimax session pct")
    assertEqual(minimax?.sessionLabel, "Text 5h", "minimax session label")
    assertEqual(minimax?.weekly?.pct, 70, "minimax weekly pct")
    assertEqual(minimax?.weeklyLabel, "Text Weekly", "minimax weekly label")
    assertEqual(minimax?.session?.elapsed, 15, "minimax session elapsed")
    assertEqual(minimax?.weekly?.elapsed, 45, "minimax weekly elapsed")
    assertEqual(minimax?.sonnet?.pct, 5, "minimax video pct")
    assertEqual(minimax?.sonnet?.elapsed, 12, "minimax video elapsed")
    assertEqual(minimax?.sonnetLabel, "Video 5h", "minimax video label")
    assertEqual(minimax?.secondaryWeekly?.pct, 99, "minimax video weekly pct")
    assertEqual(minimax?.secondaryWeekly?.elapsed, 80, "minimax video weekly elapsed")
    assertEqual(minimax?.secondaryWeeklyLabel, "Video Weekly", "minimax video weekly label")

    let ocg = snapshot(FORMAT, vendor: "opencode-go",
                       fields: fields(through: 35, set: [
                          0: "OpenCode Go", 1: "0", 2: "1h 29m", 3: "0", 4: "5d 4h", 16: "ocg",
                          34: "34", 35: "24d 0h"
                       ]))
    assertEqual(ocg?.hasUsageWindows, true, "opencode-go shows windows")
    assertEqual(ocg?.session?.pct, 0, "opencode-go session pct")
    assertEqual(ocg?.sessionLabel, "Session", "opencode-go session label")
    assertEqual(ocg?.sessionTag, "5h", "opencode-go session tag")
    assertEqual(ocg?.weekly?.pct, 0, "opencode-go weekly pct")
    assertEqual(ocg?.weeklyLabel, "Weekly", "opencode-go weekly label")
    assertEqual(ocg?.sonnet?.pct, 34, "opencode-go monthly pct")
    assertEqual(ocg?.sonnet?.reset, "24d 0h", "opencode-go monthly reset")
    assertEqual(ocg?.sonnetLabel, "Monthly", "opencode-go monthly label")

    let ocgFloat = snapshot(FORMAT, vendor: "opencode-go",
                            fields: fields(through: 35, set: [
                               0: "OpenCode Go", 1: "78.9", 2: "2h", 3: "12.4", 4: "4d", 16: "ocg",
                               34: "34.0", 35: "20d"
                            ]))
    assertEqual(ocgFloat?.session?.pct, 79, "opencode-go parses floating percentage")
    assertEqual(ocgFloat?.weekly?.pct, 12, "opencode-go parses floating weekly")
    assertEqual(ocgFloat?.sonnet?.pct, 34, "opencode-go parses floating monthly")

    let mistral = snapshot(FORMAT, vendor: "mistral",
                           fields: fields(through: 16, set: [
                              0: "EDU", 1: "16", 2: "25d", 3: "0", 4: "25d",
                              13: "0", 14: "0", 16: "mis"
                           ]))
    assertEqual(mistral?.session?.pct, 16, "mistral API pct")
    assertEqual(mistral?.sessionLabel, "API budget", "mistral API label")
    assertEqual(mistral?.sessionTag, "api", "mistral API tag")
    assertEqual(mistral?.session?.elapsed, nil, "mistral API elapsed is nil")
    assertEqual(mistral?.weekly?.pct, 0, "mistral Vibe pct")
    assertEqual(mistral?.weeklyLabel, "Vibe budget", "mistral Vibe label")
    assertEqual(mistral?.weeklyTag, "vibe", "mistral Vibe tag")
    assertEqual(mistral?.weekly?.elapsed, nil, "mistral Vibe elapsed is nil")

    let mistralNoApi = snapshot(FORMAT, vendor: "mistral",
                                fields: fields(through: 16, set: [
                                   0: "EDU", 1: "", 2: "", 3: "40", 4: "25d",
                                   13: "", 14: "0", 16: "mis"
                                ]))
    assertEqual(mistralNoApi?.session, nil, "mistral without API budget has no session window")
    assertEqual(mistralNoApi?.weekly?.pct, 40, "mistral without API budget keeps Vibe pct")
    assertEqual(mistralNoApi?.weeklyLabel, "Vibe budget", "mistral without API budget keeps Vibe label")
    assertEqual(mistralNoApi?.weeklyTag, "vibe", "mistral without API budget keeps Vibe tag")
    assertEqual(mistralNoApi?.weekly?.elapsed, nil, "mistral Vibe elapsed is nil without API budget")

    let cmd = snapshot(FORMAT, vendor: "commandcode",
                       fields: fields(through: 37, set: [
                          0: "Command Code", 1: "15", 2: "4h 30m", 3: "40", 4: "5d", 16: "cmd",
                          36: "65", 37: "20d"
                       ]))
    assertEqual(cmd?.hasUsageWindows, true, "commandcode shows windows")
    assertEqual(cmd?.session?.pct, 15, "commandcode session pct")
    assertEqual(cmd?.sessionLabel, "Session", "commandcode session label")
    assertEqual(cmd?.sessionTag, "5h", "commandcode session tag")
    assertEqual(cmd?.weekly?.pct, 40, "commandcode weekly pct")
    assertEqual(cmd?.weeklyLabel, "Weekly", "commandcode weekly label")
    assertEqual(cmd?.sonnet?.pct, 65, "commandcode monthly pct")
    assertEqual(cmd?.sonnetLabel, "Monthly", "commandcode monthly label")

    let ollama = snapshot(FORMAT, vendor: "ollama",
                          fields: fields(through: 16, set: [
                             0: "pro", 1: "82", 2: "4h 59m", 3: "23", 4: "6d 0h",
                             13: "10", 14: "45", 16: "oll"
                          ]))
    assertEqual(ollama?.hasUsageWindows, true, "ollama shows windows")
    assertEqual(ollama?.session?.pct, 82, "ollama session pct")
    assertEqual(ollama?.sessionLabel, "Session", "ollama session label")
    assertEqual(ollama?.sessionTag, "5h", "ollama session tag")
    assertEqual(ollama?.session?.elapsed, 10, "ollama session elapsed")
    assertEqual(ollama?.weekly?.pct, 23, "ollama weekly pct")
    assertEqual(ollama?.weeklyLabel, "Weekly", "ollama weekly label")
    assertEqual(ollama?.weekly?.elapsed, 45, "ollama weekly elapsed")
    assertNil(ollama?.sonnet, "session/weekly ollama has no monthly bar")

    // Monthly-only shape: session/weekly placeholders stay empty (not "0"),
    // monthly rides the primary bar. A present window at 0% used is still 0.
    let ollamaMonthly = snapshot(FORMAT, vendor: "ollama",
                                 fields: fields(through: 51, set: [
                                    0: "pro", 16: "oll", 50: "42", 51: "—"
                                 ]))
    assertEqual(ollamaMonthly?.hasUsageWindows, true, "ollama monthly shows a window")
    assertEqual(ollamaMonthly?.session?.pct, 42, "ollama monthly pct on the primary bar")
    assertEqual(ollamaMonthly?.sessionLabel, "Monthly", "ollama monthly label")
    assertEqual(ollamaMonthly?.sessionTag, "mo", "ollama monthly tag")
    assertNil(ollamaMonthly?.weekly, "ollama monthly suppresses fake 5h/7d")
    assertNil(ollamaMonthly?.sonnet, "ollama monthly is not a third-slot bar")

    let ollamaMonthlyZero = snapshot(FORMAT, vendor: "ollama",
                                     fields: fields(through: 51, set: [
                                        0: "pro", 16: "oll", 50: "0"
                                     ]))
    assertEqual(ollamaMonthlyZero?.session?.pct, 0, "present 0% monthly is real usage")
    assertEqual(ollamaMonthlyZero?.sessionLabel, "Monthly", "zero monthly keeps the label")
    assertNil(ollamaMonthlyZero?.weekly, "zero monthly still has no 5h/7d")

    let ollamaEmpty = snapshot(FORMAT, vendor: "ollama",
                               fields: fields(through: 16, set: [0: "pro", 16: "oll"]))
    assertNil(ollamaEmpty?.session, "omitted windows are not 0% session")
    assertNil(ollamaEmpty?.weekly, "omitted windows are not 0% weekly")

    let sgk = snapshot(FORMAT, vendor: "supergrok",
                       fields: fields(through: 40, set: [
                          0: "SuperGrok", 1: "45", 2: "3d", 3: "45", 4: "3d", 16: "sgk",
                          40: "Weekly"
                       ]))
    assertEqual(sgk?.hasUsageWindows, true, "supergrok shows windows")
    assertEqual(sgk?.session?.pct, 45, "supergrok session pct")
    assertEqual(sgk?.sessionLabel, "Weekly usage", "supergrok session label")
    assertNil(sgk?.weekly, "supergrok suppresses duplicate weekly window")

    let nous = snapshot(FORMAT, vendor: "nous",
                        fields: fields(through: 16, set: [
                           0: "Nous Research", 1: "60", 2: "15d", 3: "60", 4: "15d", 16: "nous"
                        ]))
    assertEqual(nous?.hasUsageWindows, true, "nous shows windows")
    assertEqual(nous?.session?.pct, 60, "nous session pct")
    assertEqual(nous?.sessionLabel, "Usage", "nous session label")
    assertEqual(nous?.sessionTag, "us", "nous session tag")
    assertNil(nous?.weekly, "nous suppresses duplicate weekly window")

    let kiro = snapshot(FORMAT, vendor: "kiro",
                        fields: fields(through: 16, set: [
                           0: "Kiro", 1: "80", 2: "7d", 3: "80", 4: "7d", 16: "kiro"
                        ]))
    assertEqual(kiro?.hasUsageWindows, true, "kiro shows windows")
    assertEqual(kiro?.session?.pct, 80, "kiro session pct")
    assertEqual(kiro?.sessionLabel, "Credits", "kiro session label")
    assertEqual(kiro?.sessionTag, "cr", "kiro session tag")
    assertNil(kiro?.weekly, "kiro suppresses duplicate weekly window")

    // Devin: daily quota at 54-56 (empty session alias on 1, 2, 13), weekly at 3, 4, 14.
    let dvn = snapshot(FORMAT, vendor: "devin",
                       fields: fields(through: 56, set: [
                          0: "Devin", 3: "31", 4: "2d", 14: "40", 16: "dvn",
                          54: "15", 55: "2h", 56: "25"
                       ]))
    assertEqual(dvn?.hasUsageWindows, true, "devin shows windows")
    assertNil(dvn?.creditBalance, "devin has no balance-only creditBalance")
    assertEqual(dvn?.session?.pct, 15, "devin daily pct mapped to session window")
    assertEqual(dvn?.session?.reset, "2h", "devin daily reset")
    assertEqual(dvn?.session?.elapsed, 25, "devin daily elapsed")
    assertEqual(dvn?.sessionLabel, "Daily", "devin session label is Daily")
    assertEqual(dvn?.sessionTag, "1d", "devin session tag is 1d")
    assertEqual(dvn?.weekly?.pct, 31, "devin weekly pct")
    assertEqual(dvn?.weekly?.reset, "2d", "devin weekly reset")
    assertEqual(dvn?.weekly?.elapsed, 40, "devin weekly elapsed")
    assertEqual(dvn?.weeklyLabel, "Weekly", "devin weekly label is Weekly")
    assertEqual(dvn?.weeklyTag, "7d", "devin weekly tag is 7d")

    let dvnOldBinary = snapshot(FORMAT, vendor: "devin",
                                fields: fields(through: 16, set: [
                                   0: "Devin", 3: "31", 4: "2d", 14: "40", 16: "dvn"
                                ]))
    assertEqual(dvnOldBinary?.hasUsageWindows, true, "devin old binary shows windows")
    assertNil(dvnOldBinary?.session, "devin old binary has no daily window")
    assertEqual(dvnOldBinary?.weekly?.pct, 31, "devin old binary still parses weekly window")

    // Cline: 5h quota at 57-58, 7d at 59-60, 30d at 61-62.
    let cln = snapshot(FORMAT, vendor: "cline",
                       fields: fields(through: 62, set: [
                          0: "ClinePass Tier 2", 1: "10", 2: "3h", 3: "40", 4: "4d", 16: "cln",
                          57: "10", 58: "3h", 59: "40", 60: "4d", 61: "70", 62: "25d"
                       ]))
    assertEqual(cln?.hasUsageWindows, true, "cline shows windows")
    assertNil(cln?.creditBalance, "cline has no balance-only creditBalance")
    assertEqual(cln?.session?.pct, 10, "cline 5h pct")
    assertEqual(cln?.session?.reset, "3h", "cline 5h reset")
    assertEqual(cln?.sessionLabel, "5 hours", "cline session label is 5 hours")
    assertEqual(cln?.sessionTag, "5h", "cline session tag is 5h")
    assertEqual(cln?.weekly?.pct, 40, "cline 7d pct")
    assertEqual(cln?.weekly?.reset, "4d", "cline 7d reset")
    assertEqual(cln?.weeklyLabel, "Weekly", "cline weekly label is Weekly")
    assertEqual(cln?.weeklyTag, "7d", "cline weekly tag is 7d")
    assertEqual(cln?.sonnet?.pct, 70, "cline 30d pct mapped to third window")
    assertEqual(cln?.sonnet?.reset, "25d", "cline 30d reset")
    assertEqual(cln?.sonnetLabel, "Monthly", "cline sonnet label is Monthly")

    let clnOldBinary = snapshot(FORMAT, vendor: "cline",
                                fields: fields(through: 16, set: [
                                   0: "ClinePass", 1: "15", 2: "2h", 3: "35", 4: "5d", 16: "cln"
                                ]))
    assertEqual(clnOldBinary?.hasUsageWindows, true, "cline old binary shows windows")
    assertEqual(clnOldBinary?.session?.pct, 15, "cline old binary falls back to session slot")
    assertEqual(clnOldBinary?.sessionLabel, "5 hours", "cline old binary keeps 5 hours label")
    assertEqual(clnOldBinary?.weekly?.pct, 35, "cline old binary falls back to weekly slot")
    assertEqual(clnOldBinary?.weeklyLabel, "Weekly", "cline old binary keeps Weekly label")
    assertNil(clnOldBinary?.sonnet, "cline old binary has no monthly window")

    let clnNoQuota = snapshot(FORMAT, vendor: "cline",
                              fields: fields(through: 62, set: [
                                 0: "Free", 16: "cln",
                                 57: "—", 58: "—", 59: "—", 60: "—", 61: "—", 62: "—"
                              ]))
    assertNil(clnNoQuota?.session, "cline unquoted session is nil")
    assertNil(clnNoQuota?.weekly, "cline unquoted weekly is nil")
    assertNil(clnNoQuota?.sonnet, "cline unquoted monthly is nil")

    // Model Studio: monthly quota at 63-64.
    // Three-window account: session at 1-2, weekly at 3-4, monthly at 63-64.
    let mst = snapshot(FORMAT, vendor: "modelstudio",
                       fields: fields(through: 64, set: [
                          0: "Token Plan", 1: "15", 2: "3h 12m", 3: "45", 4: "4d 2h", 16: "mst",
                          63: "75", 64: "18d 0h"
                       ]))
    assertEqual(mst?.hasUsageWindows, true, "modelstudio shows windows")
    assertNil(mst?.creditBalance, "modelstudio has no balance-only creditBalance")
    assertEqual(mst?.session?.pct, 15, "modelstudio 5h pct")
    assertEqual(mst?.session?.reset, "3h 12m", "modelstudio 5h reset")
    assertEqual(mst?.sessionLabel, "Session", "modelstudio session label is Session")
    assertEqual(mst?.sessionTag, "5h", "modelstudio session tag is 5h")
    assertEqual(mst?.weekly?.pct, 45, "modelstudio 7d pct")
    assertEqual(mst?.weekly?.reset, "4d 2h", "modelstudio 7d reset")
    assertEqual(mst?.weeklyLabel, "Weekly", "modelstudio weekly label is Weekly")
    assertEqual(mst?.weeklyTag, "7d", "modelstudio weekly tag is 7d")
    assertEqual(mst?.sonnet?.pct, 75, "modelstudio 30d pct mapped to third window")
    assertEqual(mst?.sonnet?.reset, "18d 0h", "modelstudio 30d reset")
    assertEqual(mst?.sonnetLabel, "Monthly", "modelstudio sonnet label is Monthly")

    // Monthly-only account (Token Plan individual): session and weekly absent.
    let mstMonthlyOnly = snapshot(FORMAT, vendor: "modelstudio",
                                  fields: fields(through: 64, set: [
                                     0: "Token Plan", 16: "mst",
                                     63: "60", 64: "22d 8h"
                                  ]))
    assertEqual(mstMonthlyOnly?.hasUsageWindows, true, "modelstudio monthly-only shows windows")
    assertEqual(mstMonthlyOnly?.session?.pct, 60, "modelstudio monthly routes to primary sessionWindow")
    assertEqual(mstMonthlyOnly?.session?.reset, "22d 8h", "modelstudio monthly reset on sessionWindow")
    assertEqual(mstMonthlyOnly?.sessionLabel, "Monthly", "modelstudio monthly-only session label is Monthly")
    assertEqual(mstMonthlyOnly?.sessionTag, "mo", "modelstudio monthly-only session tag is mo")
    assertNil(mstMonthlyOnly?.weekly, "modelstudio monthly-only has no weekly window")
    assertNil(mstMonthlyOnly?.sonnet, "modelstudio monthly-only does not duplicate monthly into sonnet")

    // A percentage is usable even when the API omits the reset timestamp.
    let mstMonthlyUnknownReset = snapshot(FORMAT, vendor: "modelstudio",
                                          fields: fields(through: 64, set: [
                                             0: "Token Plan", 16: "mst",
                                             63: "35", 64: "—"
                                          ]))
    assertEqual(mstMonthlyUnknownReset?.session?.pct, 35, "modelstudio monthly parses without a reset")
    assertEqual(mstMonthlyUnknownReset?.session?.reset, "—", "modelstudio preserves an unknown reset")
    assertEqual(mstMonthlyUnknownReset?.sessionLabel, "Monthly", "modelstudio unknown-reset row stays monthly")

    // Old binary fallback: slots 63-64 absent or empty.
    let mstOldBinary = snapshot(FORMAT, vendor: "modelstudio",
                                fields: fields(through: 16, set: [
                                   0: "Token Plan", 1: "20", 2: "4h", 3: "50", 4: "6d", 16: "mst"
                                ]))
    assertEqual(mstOldBinary?.hasUsageWindows, true, "modelstudio old binary shows windows")
    assertEqual(mstOldBinary?.session?.pct, 20, "modelstudio old binary parses session window")
    assertEqual(mstOldBinary?.weekly?.pct, 50, "modelstudio old binary parses weekly window")
    assertNil(mstOldBinary?.sonnet, "modelstudio old binary has no monthly window")

    // No-quota / unquoted state: all windows empty or "—".
    let mstNoQuota = snapshot(FORMAT, vendor: "modelstudio",
                              fields: fields(through: 64, set: [
                                 0: "Token Plan", 16: "mst",
                                 1: "—", 2: "—", 3: "—", 4: "—", 63: "—", 64: "—"
                              ]))
    assertNil(mstNoQuota?.session, "modelstudio unquoted session is nil")
    assertNil(mstNoQuota?.weekly, "modelstudio unquoted weekly is nil")
    assertNil(mstNoQuota?.sonnet, "modelstudio unquoted monthly is nil")

    // Synthetic: subscription request quota at 65-66.
    let syn = snapshot(FORMAT, vendor: "synthetic",
                       fields: fields(through: 66, set: [
                          0: "Synthetic", 1: "42", 2: "15d", 16: "syn",
                          65: "42", 66: "15d"
                       ]))
    assertEqual(syn?.hasUsageWindows, true, "synthetic shows windows")
    assertNil(syn?.creditBalance, "synthetic has no balance-only creditBalance")
    assertEqual(syn?.session?.pct, 42, "synthetic subscription pct")
    assertEqual(syn?.session?.reset, "15d", "synthetic subscription reset")
    assertEqual(syn?.sessionLabel, "Subscription", "synthetic session label is Subscription")
    assertEqual(syn?.sessionTag, "sub", "synthetic session tag is sub")
    assertNil(syn?.weekly, "synthetic has no weekly window")
    assertNil(syn?.sonnet, "synthetic has no third window")

    // Old binary fallback: slots 65-66 absent, reads session slots 1-2.
    let synOldBinary = snapshot(FORMAT, vendor: "synthetic",
                                fields: fields(through: 16, set: [
                                   0: "Synthetic", 1: "25", 2: "10d", 16: "syn"
                                ]))
    assertEqual(synOldBinary?.hasUsageWindows, true, "synthetic old binary shows windows")
    assertEqual(synOldBinary?.session?.pct, 25, "synthetic old binary falls back to session slot")
    assertEqual(synOldBinary?.sessionLabel, "Subscription", "synthetic old binary keeps Subscription label")
    assertEqual(synOldBinary?.sessionTag, "sub", "synthetic old binary keeps sub tag")
    assertNil(synOldBinary?.weekly, "synthetic old binary has no weekly window")

    // No-quota / unquoted plan:
    let synNoQuota = snapshot(FORMAT, vendor: "synthetic",
                              fields: fields(through: 66, set: [
                                 0: "Synthetic", 16: "syn",
                                 1: "—", 2: "—", 65: "—", 66: "—"
                              ]))
    assertNil(synNoQuota?.session, "synthetic unquoted session is nil")
    assertNil(synNoQuota?.weekly, "synthetic unquoted weekly is nil")
}

func testKimiMonthlyMirror() {
    print("Kimi monthly pool in the macOS mirror")
    func fields(through max: Int, set: [Int: String]) -> [String] {
        (0...max).map { set[$0] ?? "" }
    }
    let tokens = FORMAT.components(separatedBy: ";;")
    assertEqual(Array(tokens[67...68]), ["{kimi_monthly_pct}", "{kimi_monthly_reset}"],
                "Kimi fields retain their FORMAT indices")
    assertEqual(tokens[69], "{ull_balance}", "MartLLM balance is appended to FORMAT")
    assertEqual(tokens[70], "{explabs_balance}", "Experiential Labs balance is appended to FORMAT")
    assertEqual(tokens[71], "{fw_monthly_cost}", "Fireworks cost retains its FORMAT index")
    assertEqual(tokens[72], "{ve_usd}", "Venice balance retains its FORMAT index")
    assertEqual(Array(tokens[73...74]), ["{okd_monthly_pct}", "{okd_monthly_reset}"],
                "OpenKodo fields are appended to FORMAT")
    assertEqual(tokens[75], "{bf16_balance}", "BF16 balance is appended to FORMAT")
    assertEqual(Array(tokens[76...77]), ["{oai_spend_pct}", "{oai_spend_reset}"],
                "Codex spend limit fields are appended to FORMAT")
    assertEqual(tokens[78], "{nodecode_balance}", "Nodecode balance is appended to FORMAT")
    let codexSpendOnly = snapshot(FORMAT, vendor: "openai", fields: fields(through: 77, set: [
        0: "ChatGPT Business", 16: "gpt", 76: "24", 77: "1h 00m"
    ]))
    assertEqual(codexSpendOnly?.session?.pct, 24, "Codex Business spend limit becomes primary bar")
    assertEqual(codexSpendOnly?.sessionLabel, "Individual limit", "Codex Business primary bar label")
    assertNil(codexSpendOnly?.weekly, "Codex Business spend-only omits weekly bar")
    let codexSessionAndSpend = snapshot(FORMAT, vendor: "openai", fields: fields(through: 77, set: [
        0: "ChatGPT Business", 1: "12", 2: "4h 00m", 16: "gpt", 76: "90", 77: "1h 00m"
    ]))
    assertEqual(codexSessionAndSpend?.session?.pct, 12, "Codex rolling session stays primary")
    assertEqual(codexSessionAndSpend?.sonnet?.pct, 90, "Codex spend limit reaches third quota row")
    assertEqual(codexSessionAndSpend?.sonnetLabel, "Individual limit", "Codex third row label")
    let openkodo = snapshot(FORMAT, vendor: "openkodo", fields: fields(through: 74, set: [
        0: "OpenKodo Pro", 1: "94", 2: "2h 30m", 3: "48", 4: "6d 1h", 16: "okd", 73: "19", 74: "29d 1h"
    ]))
    assertEqual(openkodo?.session?.pct, 94, "OpenKodo 5-hour window")
    assertEqual(openkodo?.weekly?.pct, 48, "OpenKodo weekly window")
    assertEqual(openkodo?.sonnet?.pct, 19, "OpenKodo monthly window")
    assertEqual(openkodo?.sonnetLabel, "Monthly", "OpenKodo monthly label")
    let venice = snapshot(FORMAT, vendor: "venice", fields: fields(through: 72, set: [
        0: "Venice", 16: "ven", 72: "$50.23"
    ]))
    assertEqual(venice?.creditBalance, "$50.23", "Venice shows its USD balance")
    assertEqual(venice?.hasUsageWindows, false, "Venice has no quota windows")
    let bf16 = snapshot(FORMAT, vendor: "bf16", fields: fields(through: 75, set: [
        0: "BF16", 16: "bfa", 75: "$42.50"
    ]))
    assertEqual(bf16?.creditBalance, "$42.50", "BF16 shows its available USD balance")
    assertEqual(bf16?.hasUsageWindows, false, "BF16 has no quota windows")
    let nodecode = snapshot(FORMAT, vendor: "nodecode", fields: fields(through: 78, set: [
        0: "Nodecode", 16: "ncd", 78: "€12.40"
    ]))
    assertEqual(nodecode?.creditBalance, "€12.40", "Nodecode shows its prepaid balance")
    assertEqual(nodecode?.hasUsageWindows, false, "Nodecode has no quota windows")
    assertEqual(tokens[65], "{synthetic_pct}", "existing Synthetic percentage index is unchanged")
    assertEqual(tokens[66], "{synthetic_reset}", "existing Synthetic reset index is unchanged")

    let monthly = snapshot(FORMAT, vendor: "kimi", fields: fields(through: 68, set: [
        0: "Test plan", 1: "13", 2: "4h", 16: "kmi", 67: "68", 68: "9d 6h"
    ]))!
    assertEqual(monthly.session?.pct, 13, "Kimi keeps its rolling window")
    assertNil(monthly.weekly, "monthly Kimi accounts have no invented weekly window")
    assertEqual(monthly.sonnet?.pct, 68, "Kimi monthly pool reaches the third quota row")
    assertEqual(monthly.sonnet?.reset, "9d 6h", "Kimi monthly reset is preserved")
    assertEqual(monthly.sonnetLabel, "Monthly", "Kimi third quota row is labelled Monthly")
    assertNil(monthly.sonnet?.elapsed, "Kimi monthly pool has no guessed pacing marker")
    let app = AppDelegate()  // overviewHeadline reads only the synthetic snapshot.
    assertEqual(app.overviewHeadline(monthly).pct, 68, "Overview includes Kimi monthly usage")
    assertEqual(app.overviewHeadline(monthly).reset, "9d 6h", "Overview uses the monthly reset")

    let monthlyOnly = snapshot(FORMAT, vendor: "kimi", fields: fields(through: 68, set: [
        0: "Test plan", 16: "kmi", 67: "68", 68: "9d 6h"
    ]))!
    assertNil(monthlyOnly.session, "monthly-only Kimi has no invented rolling window")
    assertNil(monthlyOnly.weekly, "monthly-only Kimi has no invented weekly window")
    assertEqual(app.overviewHeadline(monthlyOnly).pct, 68, "Overview handles monthly-only Kimi")

    let zero = snapshot(FORMAT, vendor: "kimi", fields: fields(through: 68, set: [
        0: "Test plan", 16: "kmi", 67: "0", 68: "—"
    ]))
    assertEqual(zero?.sonnet?.pct, 0, "a reported zero monthly usage is still present")
    assertEqual(zero?.sonnet?.reset, "—", "a monthly pool can have an unknown reset")

    // An older binary may leave the new tokens literal, or omit the tail.
    let legacyFields = fields(through: 66, set: [
        0: "Test plan", 1: "13", 2: "4h", 3: "36", 4: "5d", 16: "kmi"
    ])
    let unknownTail = snapshot(FORMAT, vendor: "kimi", fields: legacyFields)
    let missingTail = parse(legacyFields.joined(separator: ";;"), vendor: "kimi")
    for legacy in [unknownTail, missingTail] {
        assertEqual(legacy?.session?.pct, 13, "legacy Kimi keeps its rolling reading")
        assertEqual(legacy?.weekly?.pct, 36, "legacy Kimi keeps its weekly reading")
        assertNil(legacy?.sonnet, "legacy Kimi does not invent a monthly pool")
    }
    let resetOnly = snapshot(FORMAT, vendor: "kimi", fields: fields(through: 68, set: [
        0: "Test plan", 16: "kmi", 68: "9d 6h"
    ]))
    assertNil(resetOnly?.sonnet, "a reset without monthly usage does not invent a quota")
    let otherVendor = snapshot(FORMAT, vendor: "openai", fields: fields(through: 68, set: [
        0: "Test plan", 1: "13", 2: "4h", 67: "68", 68: "9d 6h"
    ]))
    assertNil(otherVendor?.sonnet, "Kimi's monthly fields do not change other vendors")
}

// ─── Run ─────────────────────────────────────────────────────────────────
func testOverviewHeadline() {
    print("overview headline (cursor combined, rate-limit worst window)")
    let app = AppDelegate()  // overviewHeadline reads only the snapshot
    // Anthropic-style: biggest of 5h / weekly / scoped model (Fable), not the first.
    let anthropic = Snapshot(
        plan: "Max", hasUsageWindows: true, creditBalance: nil,
        session: Window(pct: 30, reset: "3h", elapsed: nil),
        weekly: Window(pct: 55, reset: "5d", elapsed: nil),
        sonnet: Window(pct: 80, reset: "5d", elapsed: nil), sonnetLabel: "Fable", extra: nil)
    assertEqual(app.overviewHeadline(anthropic).pct, 80, "anthropic = biggest of 5h/weekly/Fable")
    let antigravity = Snapshot(
        plan: "Pro", hasUsageWindows: true, creditBalance: nil,
        session: Window(pct: 20, reset: "3h", elapsed: nil),
        weekly: Window(pct: 40, reset: "4d", elapsed: nil),
        sonnet: Window(pct: 60, reset: "2h", elapsed: nil),
        sonnetLabel: "Third-party models", extra: nil,
        secondaryWeekly: Window(pct: 95, reset: "6d", elapsed: nil),
        secondaryWeeklyLabel: "Third-party models")
    assertEqual(app.overviewHeadline(antigravity).pct, 95,
                "antigravity overview includes fourth window")
    // Cursor: the combined total, not the worse of the two pools.
    let cursor = Snapshot(
        plan: "Cursor Ultra", hasUsageWindows: true, creditBalance: nil,
        session: Window(pct: 98, reset: "12d", elapsed: nil),
        weekly: Window(pct: 100, reset: "12d", elapsed: nil),
        sonnet: nil, sonnetLabel: "", extra: nil, cursorTotalPct: 62)
    assertEqual(app.overviewHeadline(cursor).pct, 62, "cursor = combined total (not max pool)")
    let minimax = Snapshot(
        plan: "Standard", hasUsageWindows: true, creditBalance: nil,
        session: Window(pct: 30, reset: "3h", elapsed: 15),
        weekly: Window(pct: 70, reset: "4d", elapsed: 45),
        sonnet: Window(pct: 10, reset: "2d", elapsed: 12),
        sonnetLabel: "Video 5h", extra: nil,
        secondaryWeekly: Window(pct: 99, reset: "6d", elapsed: 80),
        secondaryWeeklyLabel: "Video Weekly")
    assertEqual(app.overviewHeadline(minimax).pct, 99,
                "minimax overview selects 99% video weekly quota")
    let copilotSnap = Snapshot(
        plan: "individual", hasUsageWindows: true, creditBalance: nil,
        session: Window(pct: 11, reset: "22d 3h", elapsed: nil, unlimited: false),
        weekly: Window(pct: 0, reset: "22d 3h", elapsed: nil, unlimited: true),
        sonnet: Window(pct: 0, reset: "22d 3h", elapsed: nil, unlimited: true),
        sonnetLabel: "Completions", extra: nil,
        secondaryWeekly: nil, secondaryWeeklyLabel: "")
    let copilotHead = app.overviewHeadline(copilotSnap)
    assertEqual(copilotHead.pct, 11, "copilot overview prioritizes finite quota over unlimited")
    assertEqual(copilotHead.value, "11%", "copilot overview value is 11%")

    let allUnlimitedSnap = Snapshot(
        plan: "Unlimited Plan", hasUsageWindows: true, creditBalance: nil,
        session: Window(pct: 0, reset: "20d", elapsed: nil, unlimited: true),
        weekly: Window(pct: 0, reset: "20d", elapsed: nil, unlimited: true),
        sonnet: nil, sonnetLabel: "", extra: nil,
        secondaryWeekly: nil, secondaryWeeklyLabel: "")
    let allUnlimitedHead = app.overviewHeadline(allUnlimitedSnap)
    assertEqual(allUnlimitedHead.pct, 0, "all unlimited snapshot pct is 0")
    assertEqual(allUnlimitedHead.value, "Unlimited", "all unlimited snapshot value is Unlimited")
}

func testVendorCycle() {
    print("vendor swap cycle (⌥⌘\\)")
    let ids = ["anthropic", "cursor", "zai"]
    assertEqual(nextVendorId(current: "anthropic", in: ids) ?? "?", "cursor", "forward from first")
    assertEqual(nextVendorId(current: "zai", in: ids) ?? "?", "anthropic", "forward wraps to first")
    assertEqual(
        nextVendorId(current: "cursor", in: ids, forward: false) ?? "?", "anthropic", "backward")
    assertEqual(
        nextVendorId(current: "anthropic", in: ids, forward: false) ?? "?", "zai",
        "backward wraps to last")
    assertEqual(
        nextVendorId(current: "gone", in: ids) ?? "?", "anthropic",
        "an absent current starts at the first")
    assertEqual(nextVendorId(current: "x", in: []) == nil, true, "empty list yields nil")
    // The ring ends on the synthetic "overview" target, then wraps to the first.
    let ring = ["anthropic", "cursor", "overview"]
    assertEqual(nextVendorId(current: "cursor", in: ring) ?? "?", "overview", "last vendor → overview")
    assertEqual(nextVendorId(current: "overview", in: ring) ?? "?", "anthropic", "overview wraps to first")
}

func testClaudeAccounts() {
    // [[anthropic.accounts]] label extraction, in file order, ignoring other
    // sections/keys and both quote styles.
    let toml = """
    [ui]
    primary = "cursor"

    [anthropic]
    enabled = true
    show_default_account = false

    [[anthropic.accounts]]
    label = "struct"
    credentials_path = "~/x/struct/.credentials.json"

    [[anthropic.accounts]]
    label = 'gmail'
    credentials_path = "~/x/gmail/.credentials.json"

    [cursor]
    enabled = true

    [[openrouter.accounts]]
    label = "work"
    api_key_env = "OPENROUTER_WORK_API_KEY"
    """
    assertEqual(anthropicAccountLabels(inTOML: toml).joined(separator: ","),
                "struct,gmail", "labels in file order")
    assertEqual(anthropicAccountLabels(inTOML: "[anthropic]\nenabled = true").isEmpty, true,
                "no account blocks → no labels")
    // A `label` key outside an accounts block must not count.
    assertEqual(anthropicAccountLabels(inTOML: "[ui]\nlabel = \"nope\"").isEmpty, true,
                "label outside [[anthropic.accounts]] ignored")

    // Explicit wins over discovered on a clash; discovered appended sorted.
    assertEqual(mergedAccountLabels(explicit: ["b"], discovered: ["a", "b", "c"])
                    .joined(separator: ","),
                "b,a,c", "explicit first, clash dropped")

    // show_default_account semantics mirror Rust: ignored without accounts.
    assertEqual(showDefaultAccount(configValue: "false", hasAccounts: false), true,
                "no accounts → default always shown")
    assertEqual(showDefaultAccount(configValue: "false", hasAccounts: true), false,
                "false hides the default")
    assertEqual(showDefaultAccount(configValue: nil, hasAccounts: true), true,
                "omitted → shown")

    // accounts_dir discovery: every subdir is an account (Keychain-backed
    // logins need not have a .credentials.json), sorted.
    let fm = FileManager.default
    let dir = NSTemporaryDirectory() + "aiusagebar-tests-\(ProcessInfo.processInfo.processIdentifier)"
    defer { try? fm.removeItem(atPath: dir) }
    for sub in ["zeta", "alpha", "nofile"] {
        try? fm.createDirectory(atPath: "\(dir)/\(sub)", withIntermediateDirectories: true)
    }
    fm.createFile(atPath: "\(dir)/zeta/.credentials.json", contents: Data("{}".utf8))
    fm.createFile(atPath: "\(dir)/alpha/.credentials.json", contents: Data("{}".utf8))
    fm.createFile(atPath: "\(dir)/stray.json", contents: Data("{}".utf8))
    assertEqual(discoverAccountLabels(inDir: dir).joined(separator: ","),
                "alpha,nofile,zeta", "account subdirs, sorted")
    assertEqual(discoverAccountLabels(inDir: dir + "/missing").isEmpty, true,
                "missing dir → empty")

    // Pseudo-id mapping round-trip.
    assertEqual(accountLabel(of: "anthropic@gmail") ?? "?", "gmail", "label extracted")
    assertEqual(accountLabel(of: "anthropic") == nil, true, "base id has no label")
    assertEqual(baseVendorId("anthropic@gmail"), "anthropic", "account → base vendor")
    assertEqual(baseVendorId("cursor"), "cursor", "base id unchanged")
    assertEqual(vendorArgs(for: "anthropic@gmail").joined(separator: " "),
                "--vendor anthropic --account gmail", "account fetch args")
    assertEqual(accountLabels(inTOML: toml, vendor: "openrouter"), ["work"],
                "provider-specific account array is parsed")
    assertEqual(baseVendorId("openrouter@work"), "openrouter",
                "OpenRouter account → base vendor")
    assertEqual(vendorArgs(for: "openrouter@work").joined(separator: " "),
                "--vendor openrouter --account work", "OpenRouter account fetch args")
    assertEqual(entryDisplayName("openrouter@work"), "OpenRouter · work",
                "OpenRouter account display name")
    assertEqual(vendorArgs(for: "zai").joined(separator: " "), "--vendor zai", "vendor fetch args")
    assertEqual(entryDisplayName("anthropic@gmail"), "Claude · gmail", "account display name")
    assertEqual(entryDisplayName("overview"), "Overview", "overview display name")
    assertEqual(vendorArgs(for: "copilot").joined(separator: " "), "--vendor copilot", "copilot fetch args")
    assertEqual(vendorArgs(for: "supergrok").joined(separator: " "), "--vendor supergrok", "supergrok fetch args")
    assertEqual(vendorArgs(for: "minimax").joined(separator: " "), "--vendor minimax", "minimax fetch args")
    assertEqual(vendorArgs(for: "kiro").joined(separator: " "), "--vendor kiro", "kiro fetch args")
    assertEqual(vendorArgs(for: "nous").joined(separator: " "), "--vendor nous", "nous fetch args")
    assertEqual(vendorArgs(for: "opencode-go").joined(separator: " "), "--vendor opencode-go", "opencode-go fetch args")
    assertEqual(vendorArgs(for: "commandcode").joined(separator: " "), "--vendor commandcode", "commandcode fetch args")

    let overviewEntries = [
        MenuEntry(id: "anthropic@struct", name: "Claude · struct"),
        MenuEntry(id: "anthropic@gmail", name: "Claude · gmail"),
        MenuEntry(id: "openai", name: "Codex"),
        MenuEntry(id: "cursor", name: "Cursor"),
    ]
    assertEqual(filterOverviewEntries(overviewEntries, requested: ["cursor", "anthropic"])
                    .map { $0.id }.joined(separator: ","),
                "cursor,anthropic@struct,anthropic@gmail",
                "overview config order includes every requested account")
    assertEqual(filterOverviewEntries(overviewEntries, requested: ["missing", "openai"])
                    .map { $0.id }.joined(separator: ","),
                "openai", "overview skips unavailable vendors")
    assertEqual(filterOverviewEntries(overviewEntries, requested: nil)
                    .map { $0.id }.joined(separator: ","),
                "anthropic@struct,anthropic@gmail,openai,cursor",
                "omitted overview list keeps all entries")

    // The swap ring cycles across accounts like any other entry.
    let ring = ["anthropic@struct", "anthropic@gmail", "cursor", "overview"]
    assertEqual(nextVendorId(current: "anthropic@struct", in: ring) ?? "?",
                "anthropic@gmail", "ring steps between accounts")
    assertEqual(nextVendorId(current: "overview", in: ring) ?? "?",
                "anthropic@struct", "ring wraps to the first account")
}

func testCompactToggle() {
    // Under the threshold → bars, unless Collapse forces the text mode.
    assertEqual(overviewUsesBars(count: 3, barsMax: 4, compact: false), true,
                "≤ barsMax without compact → bars")
    assertEqual(overviewUsesBars(count: 3, barsMax: 4, compact: true), false,
                "Collapse forces %-text even under the threshold")
    assertEqual(overviewUsesBars(count: 5, barsMax: 4, compact: false), false,
                "past the threshold → %-text regardless")
    assertEqual(overviewUsesBars(count: 4, barsMax: 4, compact: false), true,
                "boundary: exactly barsMax still draws bars")
}

func testMenuLabelWidth() {
    print("menuLabelWidth")
    assertEqual(menuLabelWidth([]), 12, "no labels keeps the 12-column floor")
    assertEqual(menuLabelWidth(["Session", "Weekly"]), 12, "short labels keep the floor")
    // Cursor's pools: the 13-char label sets the column for the 12-char one.
    assertEqual(menuLabelWidth(["Cursor Models", "Other Models"]), 14,
                "a longer label widens the column for its siblings, plus one space")
    assertEqual(menuLabelWidth(["Other Models"]), 13, "a 12-char label still keeps a gap")
    assertEqual(rightAligned("49%", width: 4), " 49%", "a shorter value is padded on the left")
    assertEqual(rightAligned("100%", width: 4), "100%", "the widest value is untouched")
    assertEqual(rightAligned("1000%", width: 4), "1000%", "a wider value is never cut")
}

func testShortReset() {
    assertEqual(shortReset("4d 1h"), "4d", "days+hours → leading days")
    assertEqual(shortReset("2h 05m"), "2h", "hours+minutes → leading hours")
    assertEqual(shortReset("0h 05m"), "5m", "under an hour → minutes, no leading zero")
    assertEqual(shortReset("0h 00m"), "0m", "zero minutes stays 0m")
    assertEqual(shortReset("now"), "now", "already reset")
    assertEqual(shortReset("—"), nil, "em-dash → nil")
    assertEqual(shortReset(""), nil, "empty → nil")
}

func testResetSeconds() {
    assertEqual(resetSeconds("4d 1h"), 4 * 86_400 + 3_600, "days+hours")
    assertEqual(resetSeconds("23h 59m"), 23 * 3_600 + 59 * 60, "hours+minutes")
    assertEqual(resetSeconds("0h 05m"), 5 * 60, "leading-zero minutes parse")
    assertEqual(resetSeconds("now"), 0, "already reset → zero seconds")
    assertEqual(resetSeconds("—"), nil, "em-dash → nil")
    assertEqual(resetSeconds(""), nil, "empty → nil")
}

func testResetClockLabel() {
    let now = Date(timeIntervalSince1970: 1_700_000_000) // fixed instant
    // Preference off: the countdown passes through unchanged.
    assertEqual(resetClockLabel("4h 59m", fallback: "4h 59m", showClock: false, now: now),
                "4h 59m", "preference off returns the fallback untouched")
    // Preference on, same calendar day: renders a time only.
    let sameDay = resetClockLabel("1h 00m", fallback: "1h 00m", showClock: true, now: now)
    assertNotNil(sameDay, "same-day reset renders a clock label")
    assertEqual(sameDay?.contains("—"), false, "same-day label is not the em-dash")
    // Preference on, several days out: still renders something (date + time).
    let daysOut = resetClockLabel("6d 0h", fallback: "6d 0h", showClock: true, now: now)
    assertNotNil(daysOut, "far-out reset still renders a clock label")
    // Unreported countdown stays unreported regardless of the preference.
    assertEqual(resetClockLabel("—", fallback: nil, showClock: true, now: now), nil,
                "em-dash countdown has no clock label to show")
}

func testOverviewProviderToggle() {
    // The top-bar summary keeps only providers not toggled off, in order.
    let ids = ["anthropic@struct", "anthropic@gmail", "cursor"]
    assertEqual(overviewVisibleIds(ids, hidden: []), ids, "nothing hidden → all shown, in order")
    assertEqual(overviewVisibleIds(ids, hidden: ["anthropic@gmail"]),
                ["anthropic@struct", "cursor"], "a hidden provider drops out, order preserved")
    assertEqual(overviewVisibleIds(ids, hidden: Set(ids)), [], "all hidden → empty summary")
    assertEqual(overviewVisibleIds(ids, hidden: ["gone"]), ids, "a stale hidden id matches nothing")
}

func testSystemIntegrations() {
    print("launch agent + hot-key status")
    do {
        let executable = "/Applications/Test & Tools/ai-usagebar-menubar"
        let data = try launchAgentPlist(executable: executable)
        let object = try PropertyListSerialization.propertyList(from: data, options: [], format: nil)
        let plist = object as? [String: Any]
        assertEqual(plist?["Label"] as? String, LAUNCH_AGENT_LABEL,
                    "launch agent label")
        assertEqual((plist?["ProgramArguments"] as? [String])?.first, executable,
                    "launch agent executable is preserved")
        assertEqual(plist?["RunAtLoad"] as? Bool, true, "launch agent runs at login")
    } catch {
        print("  ✗ launch agent plist: \(error)")
        failures += 1
    }
    assertEqual(hotKeyRegistrationSucceeded(noErr), true, "noErr is registration success")
    assertEqual(hotKeyRegistrationSucceeded(OSStatus(-1)), false,
                "nonzero OSStatus is registration failure")
}

/// `account status --json` parsing and the two strings built from it. Every
/// field is optional in the schema, so the interesting cases are the missing
/// ones: a Mac with no Claude Desktop app, and an older binary that doesn't
/// know the subcommand at all.
func testAccountStatus() {
    let full = """
    {"desktop":{"available":true,"data_dir":"/d","profiles_dir":"/p",
      "active_label":"toptal","active_account_uuid":"u1",
      "profiles":[{"label":"gmail","active":false},{"label":"toptal","active":true}]},
     "cli":{"active_label":"struct","active_account_uuid":"u2",
      "accounts":[{"label":"struct","active":true},{"label":"toptal","active":false}]},
     "usage_accounts":[{"label":"struct","desktop":false},
                       {"label":"gmail","desktop":true}]}
    """
    let s = parseAccountStatus(Data(full.utf8))
    assertEqual(s?.desktopActive, "toptal", "desktop active label")
    assertEqual(s?.cliActive, "struct", "cli active label")
    assertEqual(s?.desktopLabels ?? [], ["gmail", "toptal"], "desktop labels keep file order")
    assertEqual(s?.cliLabels ?? [], ["struct", "toptal"], "cli labels keep file order")
    assertEqual(s?.usageAccounts ?? [],
                [UsageAccount(label: "struct", desktop: false),
                 UsageAccount(label: "gmail", desktop: true)],
                "usage accounts preserve Rust source selection")
    assertEqual(accountsSummaryLine(s!), "Desktop: toptal   ·   Code: struct", "summary line")

    // No Claude Desktop app: the whole half is null, the CLI half still shows.
    let linux = parseAccountStatus(Data("""
        {"desktop":null,"cli":{"active_label":"work","accounts":[{"label":"work"}]}}
        """.utf8))
    assertNil(linux?.desktopActive, "null desktop has no active label")
    assertEqual(linux?.desktopLabels ?? ["x"], [], "null desktop has no labels")
    assertEqual(accountsSummaryLine(linux!), "Code: work", "summary drops the absent half")

    // An account list with nobody active still renders, marked unknown.
    let orphan = parseAccountStatus(Data(#"{"cli":{"accounts":[{"label":"work"}]}}"#.utf8))
    assertEqual(accountsSummaryLine(orphan!), "Code: ?", "unknown active is shown, not hidden")
    assertEqual(orphan?.cliLabels ?? [], ["work"], "an unmatched active still lists its accounts")

    // A Mac with the app installed but nothing captured yet: no summary line,
    // but `desktopAvailable` keeps the submenu (and "Add account…") alive.
    let fresh = parseAccountStatus(Data(#"{"desktop":{"available":true,"profiles":[]}}"#.utf8))
    assertEqual(fresh?.desktopAvailable, true, "an empty profile list is still available")
    assertEqual(accountsSummaryLine(fresh!), "", "nothing captured renders no line")
    assertEqual(linux?.desktopAvailable, false, "null desktop is unavailable")

    // Nothing at all: no summary line, and no Desktop submenu.
    let bare = parseAccountStatus(Data("{}".utf8))
    assertEqual(bare?.desktopAvailable, false, "absent desktop key is unavailable")
    assertEqual(accountsSummaryLine(bare!), "", "empty status renders no line")

    // An older binary rejects the subcommand and prints usage on stderr, so
    // stdout is empty or not JSON — must be nil, never a crash.
    assertNil(parseAccountStatus(Data()), "empty output")
    assertNil(parseAccountStatus(Data("error: unrecognized subcommand".utf8)), "non-JSON output")
    assertNil(parseAccountStatus(Data("[1,2,3]".utf8)), "JSON that is not an object")

    // Routines deleted in one account but alive in another.
    let withConflicts = parseAccountStatus(Data("""
        {"desktop":{"available":true,"profiles":[{"label":"gmail"}],"deletion_conflicts":[
          {"key":"opaque-conflict-1","id":"t1","kind":"routine","summary":"0 5 * * *  (daily-report)","deleted_by":"hotmail",
           "still_in":["gmail","struct"]}]}}
        """.utf8))
    assertEqual(withConflicts?.deletionConflicts.count, 1, "conflict parsed")
    assertEqual(withConflicts?.deletionConflicts.first?.id, "t1", "conflict id")
    assertEqual(withConflicts?.deletionConflicts.first?.key, "opaque-conflict-1", "typed conflict key")
    assertEqual(withConflicts?.deletionConflicts.first?.line,
                "[routine] 0 5 * * *  (daily-report) — deleted in hotmail", "conflict line")
    // An older binary has no such key, and a status with none must stay empty
    // so the dialog never appears for nothing.
    assertEqual(withConflicts.map { _ in fresh?.deletionConflicts.isEmpty }, true,
                "absent deletion_conflicts is empty")

    let many = (1...12).map {
        DeletionConflict(key: "opaque-\($0)", id: "t\($0)", kind: "chat", summary: "s\($0)",
                         deletedBy: "b", stillIn: ["a"])
    }
    assertEqual(conflictPreview(many).components(separatedBy: "\n").count, 11,
                "preview caps at 10 plus a summary line")
    assertEqual(conflictPreview(many).hasSuffix("… e mais 2"), true, "preview counts the rest")
    assertEqual(conflictPreview(Array(many.prefix(3))).contains("e mais"), false,
                "a short list is not summarised")

    assertEqual(switchArgs(label: "work", desktop: true,
                           deleting: ["opaque-1", "opaque-2"]),
                ["account", "switch", "work", "--desktop", "-y",
                 "--delete-conflict", "opaque-1",
                 "--delete-conflict", "opaque-2"],
                "confirmed deletions are passed through")
    assertEqual(switchArgs(label: "work", desktop: true),
                ["account", "switch", "work", "--desktop", "-y"], "desktop switch args")
    assertEqual(switchArgs(label: "work", desktop: false),
                ["account", "switch", "work", "--cli", "-y"], "cli switch args")

    // The add script is shell text, so a label from a free-text field must not
    // be able to end the quoted argument and run something else.
    let script = addAccountScript(binary: "/usr/local/bin/ai-usagebar", label: "work", desktop: true)
    assertEqual(script.contains("'/usr/local/bin/ai-usagebar' account add 'work' --desktop"), true,
                "desktop add command")
    assertEqual(addAccountScript(binary: "/b", label: "w", desktop: false)
                    .contains("'/b' account add 'w'\n"), true, "cli add command has no --desktop")
    let nasty = addAccountScript(binary: "/b", label: "a'; rm -rf ~; echo '", desktop: false)
    assertEqual(nasty.contains("rm -rf ~;\n"), false, "injected command stays inside the quotes")
    assertEqual(nasty.contains(#"'a'\''; rm -rf ~; echo '\'''"#), true, "label is escaped")
}

func testDesktopAccounts() {
    // A Desktop account id round-trips through accountLabel (so display, dedup
    // and baseVendorId treat it as Claude) but is flagged for --desktop.
    let id = DESKTOP_ACCOUNT_ID_PREFIX + "gmail"
    assertEqual(accountLabel(of: id), "gmail", "desktop id yields its label")
    assertEqual(baseVendorId(id), "anthropic", "desktop id is an anthropic entry")
    assertEqual(isDesktopAccountId(id), true, "desktop id detected")
    assertEqual(isDesktopAccountId(CLAUDE_ACCOUNT_ID_PREFIX + "gmail"), false, "cli id is not desktop")

    // vendorArgs adds --desktop only for a desktop account.
    assertEqual(vendorArgs(for: id), ["--vendor", "anthropic", "--account", "gmail", "--desktop"],
                "desktop account passes --desktop")
    assertEqual(vendorArgs(for: CLAUDE_ACCOUNT_ID_PREFIX + "gmail"),
                ["--vendor", "anthropic", "--account", "gmail"],
                "cli account omits --desktop")

    let shared = claudeAccountMenuEntries([
        UsageAccount(label: "work", desktop: true),
        UsageAccount(label: "personal", desktop: false),
    ])
    assertEqual(shared.map { $0.id },
                [DESKTOP_ACCOUNT_ID_PREFIX + "work", CLAUDE_ACCOUNT_ID_PREFIX + "personal"],
                "menu uses the source selected by Rust status")

    let router = VendorCatalogEntry(id: "openrouter", name: "OpenRouter", shortName: "or",
        kind: "api_key", enabled: true, configured: true, needsCredential: true, env: "", login: "")
    let openRouter = apiKeyAccountMenuEntries(vendor: router, labels: ["work", "personal"])
    assertEqual(openRouter.map { $0.id }, ["openrouter@work", "openrouter@personal"],
                "OpenRouter accounts use generic report ids")
    assertEqual(openRouter.map { $0.name }, ["OpenRouter · work", "OpenRouter · personal"],
                "OpenRouter account names come from the catalog")
}

func testSubprocessEnvironment() {
    print("subprocess environment PATH injection")
    let env = subprocessEnvironment()
    let path = env["PATH"] ?? ""
    assertEqual(path.contains("/opt/homebrew/bin"), true, "PATH contains /opt/homebrew/bin")
    assertEqual(path.contains("/usr/local/bin"), true, "PATH contains /usr/local/bin")
    assertEqual(path.contains(".cargo/bin"), true, "PATH contains .cargo/bin")
}

func testVendorCatalogContract() {
    print("vendor catalog contract (ai-usagebar vendors --json)")
    // `enabled` is the menubar's only source of a vendor's default state —
    // the app keeps no slug list of its own (a hand copy once disagreed with
    // Rust about Ollama Cloud), so the opt-in-or-enabled default a vendor
    // ships with must ride this field.
    let fixtureJson = """
    {"vendors":[{"configured":true,"enabled":true,"env":"GITHUB_COPILOT_TOKEN","id":"copilot","kind":"oauth","login":"gh auth login","name":"GitHub Copilot","needs_credential":true,"short_name":"ghc"},{"configured":false,"enabled":false,"env":"","id":"supergrok","kind":"local","login":"","name":"SuperGrok","needs_credential":true,"short_name":"sgk"},{"configured":true,"enabled":true,"env":"","id":"antigravity","kind":"local","login":"","name":"Antigravity","needs_credential":false,"short_name":"agy"}]}
    """
    let data = Data(fixtureJson.utf8)
    guard let catalog = parseVendorCatalog(data) else {
        assertEqual(false, true, "parseVendorCatalog succeeded")
        return
    }
    assertEqual(catalog.count, 3, "catalog decodes injected fixture entries")

    let copilot = catalog.first { $0.id == "copilot" }
    assertEqual(copilot?.kind, "oauth", "copilot kind is oauth")
    assertEqual(copilot?.cli, "gh", "copilot cli is gh")
    assertEqual(copilot?.login, "gh auth login", "copilot login command")
    assertEqual(copilot?.env, "GITHUB_COPILOT_TOKEN", "copilot env var")
    assertEqual(copilot?.enabled, true, "copilot enabled via catalog")

    let supergrok = catalog.first { $0.id == "supergrok" }
    assertEqual(supergrok?.kind, "local", "supergrok kind is local")
    assertEqual(supergrok?.shortName, "sgk", "supergrok short name is sgk")
    assertEqual(supergrok?.configured, false, "supergrok configured via catalog")
    assertEqual(supergrok?.enabled, false, "supergrok opt-in default via catalog")

    let antigravity = catalog.first { $0.id == "antigravity" }
    assertEqual(antigravity?.needsCredential, false, "antigravity needs no credential")

    let entries = vendorEntries(active: "overview", catalog: catalog)
    let entryIds = entries.map { $0.id }
    assertEqual(entryIds.contains("copilot"), true, "vendorEntries contains configured copilot")
    assertEqual(entryIds.contains("supergrok"), false, "vendorEntries omits disabled supergrok")

    assertEqual(entryDisplayName("copilot", catalog: catalog), "GitHub Copilot", "copilot display name from catalog")
    assertEqual(entryDisplayName("supergrok", catalog: catalog), "SuperGrok", "supergrok display name from catalog")
}

func testVendorCatalogLifecycle() {
    print("vendor catalog lifecycle (generation guard and overview refresh)")
    let app = AppDelegate()
    assertEqual(app.vendorCatalogGeneration, 0, "initial vendorCatalogGeneration is zero")

    let originalCatalog = vendorCatalog
    let originalOverride = app.refreshOverride
    let originalInFlight = app.refreshInFlight
    let originalQueued = app.refreshQueued
    let prevVendor = DEF.string(forKey: "vendor")
    defer {
        vendorCatalog = originalCatalog
        app.refreshOverride = originalOverride
        app.refreshInFlight = originalInFlight
        app.refreshQueued = originalQueued
        DEF.set(prevVendor, forKey: "vendor")
    }

    let catalog1 = [
        VendorCatalogEntry(id: "copilot", name: "GitHub Copilot", shortName: "ghc",
                           kind: "oauth", enabled: true, configured: true,
                           needsCredential: true, env: "GITHUB_COPILOT_TOKEN", login: "gh auth login")
    ]
    let catalog2 = [
        VendorCatalogEntry(id: "supergrok", name: "SuperGrok", shortName: "sgk",
                           kind: "local", enabled: true, configured: true,
                           needsCredential: true, env: "", login: "")
    ]

    app.vendorCatalogGeneration = 1
    let gen1 = app.vendorCatalogGeneration
    app.vendorCatalogGeneration = 2
    let gen2 = app.vendorCatalogGeneration

    let appliedStale = app.applyVendorCatalog(catalog1, generation: gen1)
    assertEqual(appliedStale, false, "stale catalog generation is rejected")
    assertEqual(vendorCatalog.contains { $0.id == "copilot" }, false, "stale catalog is not stored")

    let appliedRecent = app.applyVendorCatalog(catalog2, generation: gen2)
    assertEqual(appliedRecent, true, "most recent catalog generation is applied")
    assertEqual(vendorCatalog.contains { $0.id == "supergrok" }, true, "newest catalog is stored")

    DEF.set("overview", forKey: "vendor")

    app.refreshOverride = nil
    app.refreshInFlight = true
    app.refreshQueued = false
    app.vendorCatalogGeneration = 3
    app.applyVendorCatalog(catalog1, generation: 3)
    assertEqual(app.refreshQueued, true, "catalog arrival marks refreshQueued when refresh is in flight")

    var refreshInvoked = false
    app.refreshOverride = { refreshInvoked = true }
    app.refreshInFlight = false
    app.refreshQueued = false
    app.vendorCatalogGeneration = 4
    app.applyVendorCatalog(catalog2, generation: 4)
    assertEqual(refreshInvoked, true, "catalog arrival executes refresh when idle")
}

func testCopilotAccounts() {
    let config = """
    [[copilot.accounts]]
    label = "work"
    user = "octocat-work"
    [[openai.accounts]]
    label = "codex"
    codex_auth_path = "/fixture/codex/auth.json"
    [[copilot.accounts]]
    label = 'personal'
    user = "octocat"
    """
    let labels = accountLabels(inTOML: config, vendor: "copilot")
    assertEqual(labels, ["work", "personal"],
                "Copilot labels keep config order and exclude other providers")

    func catalog(enabled: Bool, configured: Bool) -> [VendorCatalogEntry] {
        [VendorCatalogEntry(id: "copilot", name: "Copilot", shortName: "cop", kind: "oauth",
            enabled: enabled, configured: configured, needsCredential: true, env: "",
            login: "gh auth login")]
    }
    let ready = catalog(enabled: true, configured: true)

    // Named accounts follow the default entry, in order.
    let entries = vendorEntries(active: "overview", catalog: ready,
                                copilotLabels: { labels })
    assertEqual(entries.map { $0.id }, ["copilot", "copilot@work", "copilot@personal"],
                "selector lists the active gh account and every named one")
    assertEqual(entries.map { $0.name }, ["Copilot", "Copilot · work", "Copilot · personal"],
                "account names come from the catalog name")

    // No accounts: unchanged single entry, exactly as before #378.
    assertEqual(vendorEntries(active: "overview", catalog: ready, copilotLabels: { [] })
                    .map { $0.id },
                ["copilot"], "with no accounts the entry list is unchanged")

    // A disabled provider contributes nothing, accounts or not.
    assertEqual(vendorEntries(active: "copilot@work", catalog: catalog(enabled: false,
                                                                      configured: true),
                              copilotLabels: { labels }).count,
                0, "disabled Copilot exposes no accounts")

    // Rust's `--account` mapping: the label, not the gh login, reaches argv.
    assertEqual(vendorArgs(for: "copilot@work"), ["--vendor", "copilot", "--account", "work"],
                "the pseudo-id selects the label; Rust maps it to the gh login")

    assertEqual(preferenceVendorIds(catalog: ready, claude: [], apiKeyAccounts: [:],
                                    codex: [], copilot: labels),
                ["copilot", "copilot@work", "copilot@personal"],
                "Preferences includes every named Copilot account")
}

func testDevinAccounts() {
    let config = """
    [[devin.accounts]]
    label = "work"
    credentials_path = "~/.devin-work/credentials.toml"

    [[devin.accounts]]
    label = "personal"
    credentials_path = "~/.devin-personal/credentials.toml"
    """
    let labels = accountLabels(inTOML: config, vendor: "devin")
    assertEqual(labels, ["work", "personal"], "extracts the Devin account labels in file order")

    func catalog(enabled: Bool, configured: Bool) -> [VendorCatalogEntry] {
        [VendorCatalogEntry(id: "devin", name: "Devin", shortName: "dvn", kind: "local",
            enabled: enabled, configured: configured, needsCredential: true, env: "",
            login: "devin auth login")]
    }
    let ready = catalog(enabled: true, configured: true)

    let entries = vendorEntries(active: "overview", catalog: ready,
                                devinLabels: { labels })
    assertEqual(entries.map { $0.id }, ["devin", "devin@work", "devin@personal"],
                "selector lists the default and every named Devin account")
    assertEqual(entries.map { $0.name }, ["Devin", "Devin · work", "Devin · personal"],
                "account names come from the catalog name")

    assertEqual(vendorEntries(active: "overview", catalog: ready, devinLabels: { [] })
                    .map { $0.id },
                ["devin"], "with no accounts the entry list is unchanged")

    assertEqual(vendorEntries(active: "devin@work", catalog: catalog(enabled: false,
                                                                    configured: true),
                              devinLabels: { labels }).count,
                0, "disabled Devin exposes no accounts")

    assertEqual(vendorArgs(for: "devin@work"), ["--vendor", "devin", "--account", "work"],
                "fetch selects the named credentials via Rust")

    assertEqual(preferenceVendorIds(catalog: ready, claude: [], apiKeyAccounts: [:],
                                    codex: [], copilot: [], devin: labels),
                ["devin", "devin@work", "devin@personal"],
                "Preferences includes every named Devin account")
}

func testCodexAccounts() {
    let config = """
    [[openai.accounts]]
    label = "work"
    codex_auth_path = "/fixture/work/auth.json"
    [[openrouter.accounts]]
    label = "router"
    [[openai.accounts]]
    label = 'personal'
    """
    let labels = accountLabels(inTOML: config, vendor: "openai")
    assertEqual(labels, ["work", "personal"], "Codex labels preserve order and exclude other providers")
    func catalog(enabled: Bool, configured: Bool) -> [VendorCatalogEntry] {
        [VendorCatalogEntry(id: "openai", name: "Codex", shortName: "cdx", kind: "oauth",
            enabled: enabled, configured: configured, needsCredential: true, env: "", login: "codex login")]
    }
    let ready = catalog(enabled: true, configured: true)
    // `[openai] show_default_account` comes from the test, never from the real config.
    let unset: (String) -> String? = { _ in nil }
    let entries = vendorEntries(active: "overview", catalog: ready, codexLabels: { labels },
                                showDefaultSetting: unset)
    let ids = entries.map { $0.id }
    assertEqual(ids, ["openai", "openai@work", "openai@personal"], "selector includes default and named Codex accounts")
    assertEqual(entries.map { $0.name }, ["Codex", "Codex · work", "Codex · personal"], "names come from catalog")
    assertEqual(vendorEntries(active: "overview", catalog: catalog(enabled: true, configured: false),
                             codexLabels: { labels }).map { $0.id },
                ["openai@work", "openai@personal"], "named accounts need no default login")
    assertEqual(vendorEntries(active: "openai", catalog: catalog(enabled: true, configured: false),
                             codexLabels: { [] }).map { $0.id }, ["openai"], "active default remains visible")
    // `show_default_account = false` leaves the unnamed entry out once there are
    // named accounts, as Rust's tabs do, and is ignored without them (#697).
    let hidden: (String) -> String? = { $0 == "openai" ? "false" : nil }
    assertEqual(vendorEntries(active: "overview", catalog: ready, codexLabels: { labels },
                              showDefaultSetting: hidden).map { $0.id },
                ["openai@work", "openai@personal"], "show_default_account = false hides the default Codex entry")
    assertEqual(vendorEntries(active: "overview", catalog: ready, codexLabels: { [] },
                              showDefaultSetting: hidden).map { $0.id },
                ["openai"], "show_default_account = false is ignored without named Codex accounts")
    for header in ["[openai]", "[openai] # Work accounts"] {
        for newline in ["\n", "\r\n"] {
            let text = [
                header, "show_default_account = false",
                "[[openai.accounts]] # Office", "label = \"work\"",
                "[[openrouter.accounts]] # Another provider", "label = 'router'",
                "[[openai.accounts]]# Home", "label = 'personal'",
            ].joined(separator: newline)
            let named = accountLabels(inTOML: text, vendor: "openai")
            let parsed: (String) -> String? = {
                tomlValueInText(text, section: $0, key: "show_default_account")
            }
            assertEqual(vendorEntries(active: "overview", catalog: ready, codexLabels: { named },
                                      showDefaultSetting: parsed).map { $0.id },
                        ["openai@work", "openai@personal"],
                        "real TOML parsing keeps the default Codex account hidden across line endings and header comments")
        }
    }
    let disabled = catalog(enabled: false, configured: true)
    assertEqual(vendorEntries(active: "openai@work", catalog: disabled, codexLabels: { labels }).count,
                0, "disabled Codex exposes no accounts")
    assertEqual(filterOverviewEntries(entries, requested: ["openai"]).map { $0.id }, ids,
                "Overview filter includes every Codex account")
    assertEqual(nextVendorId(current: "openai", in: ids), "openai@work", "shortcut cycles into named account")
    assertEqual(nextVendorId(current: "openai@personal", in: ids), "openai", "shortcut wraps from named account")
    assertEqual(vendorArgs(for: "openai@work"), ["--vendor", "openai", "--account", "work"],
                "fetch selects the named auth file via Rust")
    assertEqual(entryDisplayName("openai@work", catalog: ready), "Codex · work", "preference label uses catalog name")
    assertEqual(preferenceVendorIds(catalog: ready, claude: [], apiKeyAccounts: [:], codex: labels), ids,
                "Preferences includes named Codex accounts")
    assertEqual(preferenceVendorIds(catalog: disabled, claude: [], apiKeyAccounts: [:], codex: labels), [],
                "Preferences respects disabled Codex")
}

func testApiKeyAccounts() {
    print("API-key vendor accounts")
    func catalog(_ id: String, _ name: String, configured: Bool) -> [VendorCatalogEntry] {
        [VendorCatalogEntry(id: id, name: name, shortName: "x", kind: "api_key",
            enabled: true, configured: configured, needsCredential: true, env: "", login: "")]
    }
    let labels = ["work", "personal"]
    let deepseek = catalog("deepseek", "DeepSeek", configured: true)
    let entries = vendorEntries(active: "overview", catalog: deepseek, codexLabels: { [] },
                                apiKeyLabels: { $0 == "deepseek" ? labels : [] })
    assertEqual(entries.map { $0.id }, ["deepseek", "deepseek@work", "deepseek@personal"],
                "DeepSeek expands into named accounts after the default")
    assertEqual(entries.map { $0.name }, ["DeepSeek", "DeepSeek · work", "DeepSeek · personal"],
                "names come from the catalog")
    assertEqual(vendorEntries(active: "overview", catalog: catalog("orcarouter", "OrcaRouter", configured: false),
                              codexLabels: { [] }, apiKeyLabels: { _ in ["team"] }).map { $0.id },
                ["orcarouter@team"], "named accounts need no default key")
    assertEqual(vendorEntries(active: "overview", catalog: catalog("cursor", "Cursor", configured: true),
                              codexLabels: { [] }, apiKeyLabels: { _ in labels }).map { $0.id },
                ["cursor"], "vendors without an accounts array never expand")
    assertEqual(vendorArgs(for: "deepseek@work"), ["--vendor", "deepseek", "--account", "work"],
                "fetch selects the named key via Rust")
    assertEqual(preferenceVendorIds(catalog: deepseek, claude: [], apiKeyAccounts: ["deepseek": labels],
                                    codex: []),
                ["deepseek", "deepseek@work", "deepseek@personal"],
                "Preferences includes named API-key accounts")
    assertEqual(accountLabels(inTOML: "[[kilo.accounts]]\nlabel = \"team\"\n", vendor: "kilo"), ["team"],
                "any vendor's array is parsed")
    assertEqual(API_KEY_ACCOUNT_VENDORS.contains("deepinfra"), true,
                "deepinfra is in API_KEY_ACCOUNT_VENDORS")
    assertEqual(API_KEY_ACCOUNT_VENDORS.contains("anthropic_api"), true,
                "anthropic_api is in API_KEY_ACCOUNT_VENDORS")
    assertEqual(API_KEY_ACCOUNT_VENDORS.count, 12,
                "twelve API-key account vendors match Rust Config::API_KEY_ACCOUNT_VENDORS")
    assertEqual(accountLabels(inTOML: "[[anthropic_api.accounts]]\nlabel = \"org-prod\"\n", vendor: "anthropic_api"),
                ["org-prod"], "anthropic_api accounts array is parsed")
    let anthropicApi = catalog("anthropic_api", "Anthropic API", configured: true)
    assertEqual(preferenceVendorIds(catalog: anthropicApi, claude: [],
                                    apiKeyAccounts: ["anthropic_api": ["org-prod"]],
                                    codex: []),
                ["anthropic_api", "anthropic_api@org-prod"],
                "Preferences includes named Anthropic API accounts")
    assertEqual(vendorEntries(active: "overview", catalog: anthropicApi,
                              codexLabels: { [] },
                              apiKeyLabels: { _ in ["org-prod"] }).map { $0.id },
                ["anthropic_api", "anthropic_api@org-prod"],
                "Anthropic API expands into named organization accounts")
}

func testEnableVendorCommand() {
    let dir = FileManager.default.temporaryDirectory.appendingPathComponent(UUID().uuidString)
    try! FileManager.default.createDirectory(at: dir, withIntermediateDirectories: true)
    defer { try? FileManager.default.removeItem(at: dir) }
    let script = dir.appendingPathComponent("backend")
    try! "#!/bin/sh\n[ \"$#\" = 3 ] && [ \"$1\" = settings ] && [ \"$2\" = enable ] && [ \"$3\" = anthropic ]\n"
        .write(to: script, atomically: true, encoding: .utf8)
    try! FileManager.default.setAttributes([.posixPermissions: 0o700], ofItemAtPath: script.path)
    assertNil(enableVendor(binary: script.path, id: "anthropic"), "enable passes exact backend arguments")
    assertNotNil(enableVendor(binary: script.path, id: "openai"), "backend failure remains visible")
    assertNotNil(enableVendor(binary: dir.appendingPathComponent("missing").path, id: "anthropic"),
                 "missing executable remains visible")
}

func testDisabledVendorPreferences() {
    for enabled in [false, true] {
        for configured in [false, true] {
            let v = VendorCatalogEntry(id: "anthropic", name: "Claude", shortName: "cla",
                kind: "oauth", enabled: enabled, configured: configured,
                needsCredential: true, env: "", login: "claude")
            let status = vendorStatusText(v, cliPresent: true)
            let button = vendorButtonLabel(v, cliPresent: true)
            if !enabled {
                assertEqual(status, configured ? "Disabled — credential available" : "Disabled",
                            "disabled status is independent of sign-in")
                assertEqual(button, "Enable", "disabled provider offers explicit opt-in")
            } else {
                assertEqual(status, configured ? "✓ Configured" : "⚠ Not signed in — claude",
                            "enabled provider keeps credential status")
                assertEqual(button, configured ? "Sign in again" : "Sign in",
                            "enabled provider keeps sign-in action")
            }
        }
    }
}

@main
struct TestRunner {
    static func main() {
        testCopilotAccounts()
        testDevinAccounts()
        testCodexAccounts()
        testApiKeyAccounts()
        testEnableVendorCommand()
        testDisabledVendorPreferences()
        testRingArc()
        testTomlParsing()
        testParserBalances()
        testUnavailableReadingHidesPreviousUsage()
        testKimiMonthlyMirror()
        testOverviewHeadline()
        testVendorCycle()
        testClaudeAccounts()
        testDesktopAccounts()
        testCompactToggle()
        testMenuLabelWidth()
        testShortReset()
        testResetSeconds()
        testResetClockLabel()
        testOverviewProviderToggle()
        testAccountStatus()
        testSystemIntegrations()
        testSubprocessEnvironment()
        testVendorCatalogContract()
        testVendorCatalogLifecycle()
        if failures > 0 {
            print("\n\(failures) test(s) FAILED")
            exit(1)
        }
        print("\nall tests passed")
    }
}
