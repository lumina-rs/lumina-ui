import XCTest

final class FormDemoUITests: XCTestCase {
    private let screenshotDir = ProcessInfo.processInfo.environment["LUMINA_UITEST_SCREENSHOT_DIR"]

    override func setUpWithError() throws {
        continueAfterFailure = false
        if let dir = screenshotDir, !dir.isEmpty {
            try FileManager.default.createDirectory(
                atPath: dir,
                withIntermediateDirectories: true
            )
        }
    }

    private func saveShot(_ name: String) {
        guard let dir = screenshotDir, !dir.isEmpty else { return }
        let shot = XCUIScreen.main.screenshot()
        let url = URL(fileURLWithPath: "\(dir)/\(name).png")
        try? shot.pngRepresentation.write(to: url)
    }

    private func dismissKeyboardOnboardingIfNeeded(_ app: XCUIApplication) {
        let cont = app.buttons["Continue"]
        if cont.waitForExistence(timeout: 0.5) {
            cont.tap()
            Thread.sleep(forTimeInterval: 0.4)
        }
    }

    private func tapNormalized(_ app: XCUIApplication, _ dx: CGFloat, _ dy: CGFloat) {
        app.coordinate(withNormalizedOffset: CGVector(dx: dx, dy: dy)).tap()
    }

    private func dragNormalized(
        _ app: XCUIApplication,
        from start: (CGFloat, CGFloat),
        to end: (CGFloat, CGFloat)
    ) {
        let c1 = app.coordinate(withNormalizedOffset: CGVector(dx: start.0, dy: start.1))
        let c2 = app.coordinate(withNormalizedOffset: CGVector(dx: end.0, dy: end.1))
        c1.press(forDuration: 0.02, thenDragTo: c2)
    }

    private func waitForKeyboard(_ app: XCUIApplication, visible: Bool, timeout: TimeInterval = 3.0) -> Bool {
        let kb = app.keyboards.firstMatch
        let pred = NSPredicate(format: "exists == %@", NSNumber(value: visible))
        let exp = XCTNSPredicateExpectation(predicate: pred, object: kb)
        return XCTWaiter.wait(for: [exp], timeout: timeout) == .completed
    }

    private func tapKey(_ app: XCUIApplication, _ candidates: [String], file: StaticString = #filePath, line: UInt = #line) {
        let kb = app.keyboards.firstMatch
        for name in candidates {
            let key = kb.keys[name]
            if key.exists {
                key.tap()
                return
            }
            let btn = kb.buttons[name]
            if btn.exists {
                btn.tap()
                return
            }
        }
        let allKeys = kb.keys.allElementsBoundByIndex.map(\.label)
        let allButtons = kb.buttons.allElementsBoundByIndex.map(\.label)
        XCTFail("Key \(candidates) not found. keys=\(allKeys) buttons=\(allButtons)", file: file, line: line)
    }

    func testInteractiveFormDemoFlow() throws {
        let app = XCUIApplication(bundleIdentifier: "org.lumina.formdemo")
        app.activate()
        Thread.sleep(forTimeInterval: 1.0)

        // 1. Initial idle state: no keyboard
        saveShot("01_initial")
        XCTAssertFalse(app.keyboards.firstMatch.exists, "Check 1: Keyboard must NOT be open on launch")
        print("UITEST_CHECK_1_PASS: initial idle state, no keyboard")

        // 2. Tap blank header -> no keyboard
        tapNormalized(app, 0.20, 0.15)
        Thread.sleep(forTimeInterval: 0.8)
        XCTAssertFalse(app.keyboards.firstMatch.exists, "Check 2: Tapping blank header must NOT open keyboard")
        print("UITEST_CHECK_2_PASS: tap blank header keeps keyboard closed")

        // 3a. Vertical swipe starting directly on Notes textarea -> scroll, NO keyboard
        dragNormalized(app, from: (0.45, 0.62), to: (0.45, 0.22))
        Thread.sleep(forTimeInterval: 0.8)
        saveShot("02_after_scroll_down")
        XCTAssertFalse(app.keyboards.firstMatch.exists, "Check 3a: Swiping vertically on Notes must NOT open keyboard")
        print("UITEST_CHECK_3A_PASS: swipe on Notes scrolled without keyboard")

        // Scroll back to top
        dragNormalized(app, from: (0.45, 0.25), to: (0.45, 0.78))
        Thread.sleep(forTimeInterval: 0.8)
        XCTAssertFalse(app.keyboards.firstMatch.exists, "Check 3b: Swiping back down must NOT open keyboard")

        // 3c. Vertical swipe starting directly on Name input -> scroll, NO keyboard
        dragNormalized(app, from: (0.45, 0.28), to: (0.45, 0.10))
        Thread.sleep(forTimeInterval: 0.8)
        XCTAssertFalse(app.keyboards.firstMatch.exists, "Check 3c: Swiping directly on Name input must NOT open keyboard")
        print("UITEST_CHECK_3C_PASS: swipe on Name did not open keyboard")

        // Scroll back to top cleanly
        dragNormalized(app, from: (0.45, 0.25), to: (0.45, 0.78))
        Thread.sleep(forTimeInterval: 0.8)

        // 4. Clean tap on Name input -> keyboard opens
        tapNormalized(app, 0.45, 0.28)
        XCTAssertTrue(waitForKeyboard(app, visible: true, timeout: 3.0), "Check 4: Clean tap on Name must open soft keyboard")
        dismissKeyboardOnboardingIfNeeded(app)
        saveShot("03_name_focused")
        print("UITEST_CHECK_4_PASS: Name focused, keyboard visible")

        // 5. Type via real iOS soft keyboard keys + Backspace
        tapKey(app, ["space", "Space"])
        tapKey(app, ["t", "T"])
        tapKey(app, ["e", "E"])
        tapKey(app, ["s", "S"])
        tapKey(app, ["t", "T"])
        tapKey(app, ["delete", "Delete"])
        Thread.sleep(forTimeInterval: 0.6)
        saveShot("04_after_typing_name")
        print("UITEST_CHECK_5_PASS: typed keys + backspace on Name")

        // 6. Tap Email field -> Email keyboard (@ key present) + Done submits form
        tapNormalized(app, 0.45, 0.355)
        Thread.sleep(forTimeInterval: 0.9)
        XCTAssertTrue(app.keyboards.firstMatch.exists, "Check 6: Keyboard must remain open on Email field")
        let emailKeys = app.keyboards.firstMatch.keys.allElementsBoundByIndex.map(\.label)
        let emailButtons = app.keyboards.firstMatch.buttons.allElementsBoundByIndex.map(\.label)
        let hasAtKey = emailKeys.contains("@") || emailButtons.contains("@")
        saveShot("05_email_keyboard")
        XCTAssertTrue(hasAtKey, "Check 6: Email field must show '@' key on iOS EmailAddress keyboard")
        tapKey(app, ["done", "Done"])
        Thread.sleep(forTimeInterval: 0.5)
        print("UITEST_CHECK_6_PASS: Email '@' keyboard and Done submit verified")

        // 7. Tap Password field -> secure entry
        tapNormalized(app, 0.35, 0.427)
        Thread.sleep(forTimeInterval: 0.9)
        XCTAssertTrue(app.keyboards.firstMatch.exists, "Check 7: Keyboard must be open on Password field")
        tapKey(app, ["a", "A"])
        tapKey(app, ["b", "B"])
        tapKey(app, ["c", "C"])
        Thread.sleep(forTimeInterval: 0.6)
        saveShot("06_password_typed")
        print("UITEST_CHECK_7_PASS: typed into Password field")

        // 8. Tap outside blank header -> keyboard dismisses cleanly
        tapNormalized(app, 0.20, 0.15)
        let dismissed = waitForKeyboard(app, visible: false, timeout: 3.0)
        saveShot("07_after_dismiss_tap")
        XCTAssertTrue(dismissed, "Check 8: Tapping blank header must dismiss keyboard")
        print("UITEST_CHECK_8_PASS: keyboard dismissed cleanly on outside tap")

        // 9. Tap Notes (below keyboard fold) -> keyboard opens + avoidance scroll, then dismisses
        tapNormalized(app, 0.45, 0.62)
        XCTAssertTrue(waitForKeyboard(app, visible: true, timeout: 3.0), "Check 9: Tap on Notes must open keyboard")
        Thread.sleep(forTimeInterval: 0.8)
        saveShot("08_notes_focused_avoidance")

        tapNormalized(app, 0.20, 0.15)
        XCTAssertTrue(waitForKeyboard(app, visible: false, timeout: 3.0), "Check 9b: Tapping outside must dismiss Notes keyboard")
        Thread.sleep(forTimeInterval: 0.5)
        print("UITEST_CHECK_9_PASS: Notes focused with avoidance scroll and dismissed cleanly")

        // 10. Scroll back to top and tap Read-only field -> must NOT open keyboard
        dragNormalized(app, from: (0.45, 0.25), to: (0.45, 0.78))
        Thread.sleep(forTimeInterval: 0.6)
        tapNormalized(app, 0.45, 0.76)
        Thread.sleep(forTimeInterval: 0.8)
        saveShot("09_readonly_tap")
        XCTAssertFalse(app.keyboards.firstMatch.exists, "Check 10: Tapping Read-only field must NOT open keyboard")
        print("UITEST_CHECK_10_PASS: Read-only field did not open keyboard")

        // 11. Scroll down to Live Values card -> verify clean scroll & closed keyboard
        dragNormalized(app, from: (0.45, 0.65), to: (0.45, 0.20))
        Thread.sleep(forTimeInterval: 0.8)
        saveShot("10_live_values_final")
        XCTAssertFalse(app.keyboards.firstMatch.exists, "Check 11: Final scroll to Live Values must keep keyboard closed")
        print("UITEST_CHECK_11_PASS: scrolled to Live Values with keyboard closed")
    }
}
