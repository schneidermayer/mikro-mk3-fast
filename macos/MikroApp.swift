import AppKit
import SwiftUI

enum Studio {
    static let background = Color(hex: 0x111416)
    static let sidebar = Color(hex: 0x161A1C)
    static let surface = Color(hex: 0x1D2225)
    static let inset = Color(hex: 0x15191B)
    static let line = Color.white.opacity(0.075)
    static let text = Color(hex: 0xEEEFE7)
    static let muted = Color(hex: 0x87918F)
    static let accent = Color(hex: 0xAAE9C8)
    static let palette: [Color] = [
        0x555D60, 0xF07777, 0xF69B68, 0xF3B77D, 0xEACD7B, 0xE6DF70,
        0xBCDC7D, 0x79CA89, 0x9BE0BF, 0x76CED1, 0x68B7C9, 0x81A4E8,
        0xA49ADD, 0xB397E8, 0xC697D3, 0xDA8CB5, 0xE996CB, 0xF1F0E7
    ].map(Color.init(hex:))
    static let colorNames = ["Off", "Red", "Orange", "Light orange", "Warm yellow", "Yellow", "Lime", "Green", "Mint", "Cyan", "Turquoise", "Blue", "Plum", "Violet", "Purple", "Magenta", "Fuchsia", "White"]
    static var quitTitle: String {
        if let v = Bundle.main.object(forInfoDictionaryKey: "CFBundleShortVersionString") as? String, !v.isEmpty {
            return "Quit Mikro MK3 Fast \(v)"
        }
        return "Quit Mikro MK3 Fast"
    }
}

extension Color {
    init(hex: UInt32) {
        self.init(.sRGB, red: Double((hex >> 16) & 255) / 255, green: Double((hex >> 8) & 255) / 255, blue: Double(hex & 255) / 255, opacity: 1)
    }
}

@MainActor final class MikroAppDelegate: NSObject, NSApplicationDelegate {
    let model = MikroModel()
    private var editor: NSWindow?

    func applicationDidFinishLaunching(_ notification: Notification) {
        let launchedAtLogin = MikroLaunchContext.isLoginItem(NSAppleEventManager.shared().currentAppleEvent)
        model.appBehavior.openEditor = { [weak self] in self?.prepareEditor() }
        model.appBehavior.prepareForLaunch()
        if !launchedAtLogin { model.appBehavior.showWindow() }
    }

    func applicationDidBecomeActive(_ notification: Notification) {
        model.loginItem.refresh()
    }

    func applicationShouldTerminateAfterLastWindowClosed(_ sender: NSApplication) -> Bool {
        !model.appBehavior.runInBackground
    }
    func applicationShouldHandleReopen(_ sender: NSApplication, hasVisibleWindows flag: Bool) -> Bool {
        model.appBehavior.showWindow()
        return false
    }
    func applicationShouldTerminate(_ sender: NSApplication) -> NSApplication.TerminateReply {
        model.shutdown { sender.reply(toApplicationShouldTerminate: true) }
        return .terminateLater
    }

    private func prepareEditor() {
        guard editor == nil else { return }
        // Create the editor only on request. A SwiftUI Window scene automatically
        // opens on macOS 14, before we can inspect the login Apple event.
        let window = NSWindow(
            contentRect: NSRect(x: 0, y: 0, width: 1180, height: 800),
            styleMask: [.titled, .closable, .miniaturizable, .resizable, .fullSizeContentView],
            backing: .buffered, defer: false
        )
        window.title = "Mikro MK3 Fast"
        window.titleVisibility = .hidden
        window.titlebarAppearsTransparent = true
        window.isReleasedWhenClosed = false
        window.isRestorable = false
        window.contentMinSize = NSSize(width: 1120, height: 750)
        window.contentView = NSHostingView(rootView: MikroWindow(model: model)
            .preferredColorScheme(.dark)
            .alert("Mikro MK3 Fast", isPresented: Binding(get: { self.model.errorMessage != nil }, set: { if !$0 { self.model.errorMessage = nil } })) {
                Button("OK", role: .cancel) { self.model.errorMessage = nil }
            } message: { Text(self.model.errorMessage ?? "") })
        window.center()
        editor = window
        model.appBehavior.attach(window: window)
    }
}

@main struct MikroApp: App {
    @NSApplicationDelegateAdaptor(MikroAppDelegate.self) var delegate
    private var model: MikroModel { delegate.model }

    var body: some Scene {
        @Bindable var behavior = model.appBehavior
        // Settings supplies app commands without an automatically presented scene.
        Settings { EmptyView() }
        .commands {
            CommandGroup(replacing: .newItem) { }
            CommandGroup(after: .newItem) {
                Button("Import Preset…") { model.importPreset() }.keyboardShortcut("o")
                Button("Export Preset…") { model.exportPreset() }.keyboardShortcut("s", modifiers: [.command, .shift])
            }
            CommandGroup(replacing: .appSettings) {
                Button("App behavior…") { model.showSetup() }.keyboardShortcut(",")
                Button("Run in background") { model.appBehavior.hideWindow() }
            }
            CommandGroup(replacing: .appTermination) {
                Button(Studio.quitTitle) { NSApplication.shared.terminate(nil) }.keyboardShortcut("q")
            }
            CommandGroup(replacing: .help) {
                Button("Mikro MK3 Fast Help") { model.showSetup() }
            }
        }
        MenuBarExtra(isInserted: $behavior.showInMenuBar) {
            MikroMenuBarContent(model: model)
        } label: {
            Image(systemName: "square.grid.3x3.fill").accessibilityLabel("Mikro MK3 Fast")
        }.menuBarExtraStyle(.menu)
    }
}

struct MikroWindow: View {
    @Bindable var model: MikroModel
    @State private var showingReset = false
    @State private var preparedPages: Set<Workspace> = [.pads]

    var body: some View {
        HStack(spacing: 0) {
            MikroSidebar(model: model, showingReset: $showingReset)
            Rectangle().fill(Studio.line).frame(width: 1)
            VStack(spacing: 0) {
                ZStack {
                    ForEach(Workspace.allCases, id: \.self) { workspace in
                        let active = model.workspace == workspace
                        if active || preparedPages.contains(workspace) {
                            page(workspace)
                                .opacity(active ? 1 : 0)
                                .allowsHitTesting(active)
                                .disabled(!active)
                                .accessibilityHidden(!active)
                                .zIndex(active ? 1 : 0)
                        }
                    }
                }.frame(maxWidth: .infinity, maxHeight: .infinity)
                if model.canUndoAssignmentReset { MikroAssignmentUndoBanner(model: model) }
                MikroFooter(model: model)
            }
        }
        .frame(minWidth: 1120, minHeight: 750)
        .background(Studio.background)
        .foregroundStyle(Studio.text)
        .font(.system(size: 13))
        .tint(Studio.accent)
        // Retain visited pages for quick tab changes without warming unused pages.
        .onChange(of: model.workspace, initial: true) { _, workspace in preparedPages.insert(workspace) }
        .confirmationDialog("Restore default mappings and pad colors?", isPresented: $showingReset) {
            Button("Restore Defaults", role: .destructive) { model.reset() }
            Button("Cancel", role: .cancel) { }
        } message: { Text("Export a preset first if you want to keep your current settings.") }
    }

    @ViewBuilder private func page(_ workspace: Workspace) -> some View {
        switch workspace {
        case .pads: MikroPadsPage(model: model)
        case .buttons: MikroButtonsPage(model: model)
        case .knob: KnobWorkspace(model: model)
        case .touchStrip: TouchStripWorkspace(model: model)
        case .setup: MikroSetupPage(model: model)
        }
    }
}

struct MikroMenuBarContent: View {
    @Bindable var model: MikroModel

    var body: some View {
        @Bindable var behavior = model.appBehavior
        Text("Maschine Mikro MK3 · \(model.stateTitle)")
        Divider()
        Button("Show Mikro MK3 Fast") { model.appBehavior.showWindow() }
        Button(model.hasProcess ? "Stop driver" : "Start driver", action: model.toggleDriver)
            .disabled(model.preview)
        Button("All notes off (Panic)") { model.panic() }.disabled(!model.hasProcess)
        Divider()
        Menu("App behavior") {
            Toggle("Run in background", isOn: $behavior.runInBackground)
            Toggle("Show in menu bar", isOn: $behavior.showInMenuBar)
            Toggle("Show in Dock", isOn: $behavior.showInDock)
        }
        Button("Setup…") { model.showSetup() }
        Divider()
        Button(Studio.quitTitle) { NSApplication.shared.terminate(nil) }.keyboardShortcut("q")
    }
}
