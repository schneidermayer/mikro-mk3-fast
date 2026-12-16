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
    static let palette: [Color] = [Color(hex: 0x555D60), Color(hex: 0xF07777), Color(hex: 0xF69B68), Color(hex: 0xF3B77D), Color(hex: 0xEACD7B), Color(hex: 0xE6DF70), Color(hex: 0xBCDC7D), Color(hex: 0x79CA89), Color(hex: 0x9BE0BF), Color(hex: 0x76CED1), Color(hex: 0x68B7C9), Color(hex: 0x81A4E8), Color(hex: 0xA49ADD), Color(hex: 0xB397E8), Color(hex: 0xC697D3), Color(hex: 0xDA8CB5), Color(hex: 0xE996CB), Color(hex: 0xF1F0E7)]
    static let colorNames = ["Off", "Red", "Orange", "Light orange", "Warm yellow", "Yellow", "Lime", "Green", "Mint", "Cyan", "Turquoise", "Blue", "Plum", "Violet", "Purple", "Magenta", "Fuchsia", "White"]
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
        window.title = "Mikro MK3 Lite"
        window.titleVisibility = .hidden
        window.titlebarAppearsTransparent = true
        window.isReleasedWhenClosed = false
        window.isRestorable = false
        window.contentMinSize = NSSize(width: 1120, height: 750)
        window.contentView = NSHostingView(rootView: MikroWindow(model: model)
            .preferredColorScheme(.dark)
            .alert("Mikro MK3 Lite", isPresented: Binding(get: { self.model.errorMessage != nil }, set: { if !$0 { self.model.errorMessage = nil } })) {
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
        // Settings supplies app commands without an automatically presented scene.
        Settings { EmptyView() }
        .commands {
            CommandGroup(replacing: .newItem) { }
            CommandGroup(after: .newItem) {
                Button("Import Preset…") { model.importPreset() }.keyboardShortcut("o")
                Button("Export Preset…") { model.exportPreset() }.keyboardShortcut("s", modifiers: [.command, .shift])
            }
            CommandGroup(replacing: .appSettings) {
                Button("App behavior…") {
                    model.workspace = .setup
                    model.appBehavior.showWindow()
                }.keyboardShortcut(",")
                Button("Run in background") { model.appBehavior.hideWindow() }
            }
            CommandGroup(replacing: .help) {
                Button("Mikro MK3 Lite Help") {
                    model.workspace = .setup
                    model.appBehavior.showWindow()
                }
            }
        }
        MenuBarExtra(isInserted: Binding(
            get: { model.appBehavior.showInMenuBar },
            set: { model.appBehavior.showInMenuBar = $0 }
        )) {
            MikroMenuBarContent(model: model)
        } label: {
            Image(systemName: "square.grid.3x3.fill").accessibilityLabel("Mikro MK3 Lite")
        }.menuBarExtraStyle(.menu)
    }
}

struct MikroWindow: View {
    @Bindable var model: MikroModel
    @State private var showingReset = false

    var body: some View {
        HStack(spacing: 0) {
            MikroSidebar(model: model, showingReset: $showingReset)
            Rectangle().fill(Studio.line).frame(width: 1)
            VStack(spacing: 0) {
                WorkspaceStack(model: model, workspace: model.workspace)
                    .frame(maxWidth: .infinity, maxHeight: .infinity)
                if model.canUndoAssignmentReset { MikroAssignmentUndoBanner(model: model) }
                MikroFooter(model: model)
            }
        }
        .frame(minWidth: 1120, minHeight: 750)
        .background(Studio.background)
        .foregroundStyle(Studio.text)
        .font(.system(size: 13))
        .tint(Studio.accent)
        .confirmationDialog("Restore default mappings and pad colors?", isPresented: $showingReset) {
            Button("Restore Defaults", role: .destructive) { model.reset() }
            Button("Cancel", role: .cancel) { }
        } message: { Text("Export a preset first if you want to keep your current settings.") }
    }
}

/// Keeps each visited page in its own hosting view and switches by hiding and
/// showing those AppKit views. Hiding pages inside one SwiftUI stack made every
/// tab change re-lay out all visited pages (about 40 ms; this takes about 6 ms).
/// Hidden views also leave hit testing, the key view loop, and accessibility.
struct WorkspaceStack: NSViewRepresentable {
    let model: MikroModel
    let workspace: Workspace

    func makeNSView(context: Context) -> PageContainer { PageContainer() }

    func updateNSView(_ container: PageContainer, context: Context) {
        container.show(workspace, model: model)
    }

    @MainActor final class PageContainer: NSView {
        private var pages: [Workspace: NSView] = [:]

        func show(_ workspace: Workspace, model: MikroModel) {
            if pages[workspace] == nil {
                let host = NSHostingView(rootView: WorkspacePage(workspace: workspace, model: model))
                // A separate hosting view does not inherit the window's SwiftUI styling.
                host.appearance = NSAppearance(named: .darkAqua)
                host.frame = bounds
                addSubview(host)
                pages[workspace] = host
            }
            for (page, view) in pages { view.isHidden = page != workspace }
        }

        override func layout() {
            super.layout()
            for view in subviews { view.frame = bounds }
        }
    }
}

/// One workspace page with the window's shared text style and tint.
private struct WorkspacePage: View {
    let workspace: Workspace
    let model: MikroModel

    var body: some View {
        Group {
            switch workspace {
            case .pads: MikroPadsPage(model: model)
            case .buttons: MikroButtonsPage(model: model)
            case .knob: KnobWorkspace(model: model)
            case .touchStrip: TouchStripWorkspace(model: model)
            case .setup: MikroSetupPage(model: model)
            }
        }
        .foregroundStyle(Studio.text)
        .font(.system(size: 13))
        .tint(Studio.accent)
        .preferredColorScheme(.dark)
    }
}

struct MikroMenuBarContent: View {
    @Bindable var model: MikroModel

    var body: some View {
        Text("Maschine Mikro MK3 · \(model.stateTitle)")
        Divider()
        Button("Show Mikro MK3 Lite") { model.appBehavior.showWindow() }
        Button(model.hasProcess ? "Stop driver" : "Start driver") {
            if model.hasProcess { model.stop() } else { model.start() }
        }.disabled(model.preview)
        Button("All notes off (Panic)") { model.panic() }.disabled(!model.hasProcess)
        Divider()
        Menu("App behavior") {
            Toggle("Run in background", isOn: $model.appBehavior.runInBackground)
            Toggle("Show in menu bar", isOn: $model.appBehavior.showInMenuBar)
            Toggle("Show in Dock", isOn: $model.appBehavior.showInDock)
        }
        Button("Setup…") {
            model.workspace = .setup
            model.appBehavior.showWindow()
        }
        Divider()
        Button("Quit Mikro MK3 Lite") { NSApplication.shared.terminate(nil) }.keyboardShortcut("q")
    }
}
