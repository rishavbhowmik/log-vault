import Cocoa
import FlutterMacOS
import UniformTypeIdentifiers

class MainFlutterWindow: NSWindow {
  /// Tells the app about files that are dragged over the window.
  private var drops: FlutterMethodChannel?
  private var pictures: Pictures?
  private var screenshots: Screenshots?
  private var strip: FlutterMethodChannel?

  /// The press that a drag of the window begins with.
  private var pressed: NSEvent?

  override func awakeFromNib() {
    let flutterViewController = FlutterViewController()
    let windowFrame = self.frame
    // No title bar: the app draws under the three buttons (title_strip.dart).
    self.styleMask.insert(.fullSizeContentView)
    self.titlebarAppearsTransparent = true
    self.titleVisibility = .hidden
    // An empty toolbar: with one, macOS rounds the corners of the window more,
    // and puts the three buttons lower.
    self.toolbar = NSToolbar(identifier: "main")
    self.toolbarStyle = .unified
    // In full screen macOS would show the empty toolbar as a bar over the app.
    let center = NotificationCenter.default
    center.addObserver(
      self, selector: #selector(enterFullScreen),
      name: NSWindow.willEnterFullScreenNotification, object: self)
    center.addObserver(
      self, selector: #selector(exitFullScreen),
      name: NSWindow.willExitFullScreenNotification, object: self)
    self.contentViewController = flutterViewController
    self.setFrame(windowFrame, display: true)

    // macOS would keep a picture of the window on disk, with the text in it.
    self.isRestorable = false

    RegisterGeneratedPlugins(registry: flutterViewController)
    drops = FlutterMethodChannel(
      name: "log-vault/drops",
      binaryMessenger: flutterViewController.engine.binaryMessenger)
    pictures = Pictures(messenger: flutterViewController.engine.binaryMessenger)
    screenshots = Screenshots(messenger: flutterViewController.engine.binaryMessenger)
    strip = FlutterMethodChannel(
      name: "log-vault/window",
      binaryMessenger: flutterViewController.engine.binaryMessenger)
    strip?.setMethodCallHandler { [weak self] call, reply in
      switch call.method {
      case "drag": self?.drag()
      case "doubleClick": self?.doubleClick()
      case "chooseExport": return self?.chooseExport(reply) ?? reply(nil)
      default: return reply(FlutterMethodNotImplemented)
      }
      reply(nil)
    }
    registerForDraggedTypes([.fileURL])

    super.awakeFromNib()
  }

  @objc private func enterFullScreen() {
    toolbar = nil
  }

  @objc private func exitFullScreen() {
    toolbar = NSToolbar(identifier: "main")
  }

  override func sendEvent(_ event: NSEvent) {
    if event.type == .leftMouseDown { pressed = event }
    super.sendEvent(event)
  }

  private func drag() {
    // Let go already: there is nothing to drag any more.
    guard let pressed, NSEvent.pressedMouseButtons & 1 == 1 else { return }
    performDrag(with: pressed)
  }

  /// What the system settings say a double click on a title bar does.
  private func doubleClick() {
    switch UserDefaults.standard.string(forKey: "AppleActionOnDoubleClick") {
    case "None": break
    case "Minimize": performMiniaturize(nil)
    default: performZoom(nil)
    }
  }

  /// Asks for an `.edn` file. Gives its path, or nothing.
  private func chooseExport(_ reply: @escaping FlutterResult) {
    let panel = NSOpenPanel()
    panel.message = "Choose the .edn file that Logseq exported"
    panel.prompt = "Choose"
    if let edn = UTType(filenameExtension: "edn") { panel.allowedContentTypes = [edn] }
    panel.beginSheetModal(for: self) { answer in
      reply(answer == .OK ? panel.url?.path : nil)
    }
  }

  /// The red button quits, as Cmd+Q does. The window stays until everything is
  /// saved: closed first, it could not ask what to do when saving fails.
  @objc func windowShouldClose(_ sender: NSWindow) -> Bool {
    NSApp.terminate(nil)
    return false
  }

  /// Where the drag is, from the top left.
  private func place(_ drag: NSDraggingInfo) -> [CGFloat] {
    let at = drag.draggingLocation
    return [at.x, (contentView?.bounds.height ?? 0) - at.y]
  }

  @objc func draggingEntered(_ drag: NSDraggingInfo) -> NSDragOperation {
    return draggingUpdated(drag)
  }

  @objc func draggingUpdated(_ drag: NSDraggingInfo) -> NSDragOperation {
    drops?.invokeMethod("over", arguments: place(drag))
    return .copy
  }

  @objc func draggingExited(_ drag: NSDraggingInfo?) {
    drops?.invokeMethod("out", arguments: nil)
  }

  @objc func performDragOperation(_ drag: NSDraggingInfo) -> Bool {
    let urls = drag.draggingPasteboard.readObjects(
      forClasses: [NSURL.self], options: [.urlReadingFileURLsOnly: true])
    let files = (urls as? [URL] ?? []).map { url in
      // "é" can be one character or two. As one, search finds it.
      [url.path, url.lastPathComponent.precomposedStringWithCanonicalMapping]
    }
    drops?.invokeMethod("drop", arguments: ["at": place(drag), "files": files])
    return !files.isEmpty
  }
}
