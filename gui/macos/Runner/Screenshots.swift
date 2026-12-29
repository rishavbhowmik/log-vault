import Carbon.HIToolbox
import Cocoa
import FlutterMacOS
import ScreenCaptureKit

/// Pictures of the screen, by a shortcut that works in every program:
/// Ctrl+Shift+3 for a whole screen, Ctrl+Shift+4 for a part of it. All in
/// memory: nothing is written to disk or to the clipboard.
class Screenshots {
  private let channel: FlutterMethodChannel

  /// Makes the PNGs, one after another.
  private let queue = DispatchQueue(label: "log-vault.screenshots", qos: .userInitiated)

  private var keys: [EventHotKeyRef] = []
  private var handler: EventHandlerRef?

  /// While a part is being chosen: one for each screen.
  private var covers: [Cover] = []

  /// Counts the presses. One that is not the last any more is given up.
  private var turn = 0
  private var busy = false

  init(messenger: FlutterBinaryMessenger) {
    channel = FlutterMethodChannel(name: "log-vault/screenshots", binaryMessenger: messenger)
    channel.setMethodCallHandler { [weak self] call, reply in
      guard let self else { return reply(nil) }
      switch call.method {
      case "listen": reply(self.listen())
      case "stop":
        self.stop()
        // After those still being made, which are sent first.
        self.queue.async { DispatchQueue.main.async { reply(nil) } }
      default: reply(FlutterMethodNotImplemented)
      }
    }
  }

  /// Takes the shortcuts. False if the system refuses one.
  private func listen() -> Bool {
    guard #available(macOS 14.0, *) else { return true }
    guard handler == nil else { return true }
    var pressed = EventTypeSpec(
      eventClass: OSType(kEventClassKeyboard), eventKind: UInt32(kEventHotKeyPressed))
    let me = Unmanaged.passUnretained(self).toOpaque()
    InstallEventHandler(
      GetApplicationEventTarget(),
      { _, event, me in
        var key = EventHotKeyID()
        GetEventParameter(
          event, EventParamName(kEventParamDirectObject), EventParamType(typeEventHotKeyID), nil,
          MemoryLayout<EventHotKeyID>.size, nil, &key)
        if let me {
          Unmanaged<Screenshots>.fromOpaque(me).takeUnretainedValue().take(whole: key.id == 3)
        }
        return noErr
      }, 1, &pressed, me, &handler)
    for (number, code) in [(3, kVK_ANSI_3), (4, kVK_ANSI_4)] {
      var key: EventHotKeyRef?
      RegisterEventHotKey(
        UInt32(code), UInt32(controlKey | shiftKey),
        EventHotKeyID(signature: OSType(0x6C76_7373), id: UInt32(number)),
        GetApplicationEventTarget(), 0, &key)
      if let key { keys.append(key) }
    }
    return keys.count == 2
  }

  private func stop() {
    keys.forEach { UnregisterEventHotKey($0) }
    keys = []
    if let handler { RemoveEventHandler(handler) }
    handler = nil
    turn += 1
    busy = false
    uncover()
  }

  private func uncover() {
    covers.forEach { $0.orderOut(nil) }
    covers = []
  }

  @available(macOS 14.0, *)
  private func take(whole: Bool) {
    guard !busy else { return }
    guard CGPreflightScreenCaptureAccess() else {
      // The system asks only the first time.
      CGRequestScreenCaptureAccess()
      return failed(
        "To take screenshots, allow log-vault in System Settings, Privacy & Security, "
          + "Screen Recording. Then start log-vault again.")
    }
    busy = true
    turn += 1
    let mine = turn
    let at = Date()
    let pointer = NSEvent.mouseLocation
    let pointed = NSScreen.screens.first { NSMouseInRect(pointer, $0.frame, false) }
    let screens = whole ? [pointed ?? NSScreen.main].compactMap { $0 } : NSScreen.screens
    Task { @MainActor in
      do {
        let taken = try await Screenshots.pictures(of: screens)
        guard mine == self.turn else { return }
        if whole {
          self.busy = false
          guard let (screen, picture) = taken.first else { return }
          self.flash(screen)
          self.send(picture, part: nil, at: at)
        } else {
          self.choose(from: taken, at: at)
        }
      } catch {
        guard mine == self.turn else { return }
        self.busy = false
        self.failed("Couldn't take a screenshot: \(error.localizedDescription)")
      }
    }
  }

  /// What is on each screen now, with every pixel it has.
  @available(macOS 14.0, *)
  private static func pictures(of screens: [NSScreen]) async throws -> [(NSScreen, CGImage)] {
    let content = try await SCShareableContent.current
    var taken: [(NSScreen, CGImage)] = []
    for screen in screens {
      let number = screen.deviceDescription[NSDeviceDescriptionKey("NSScreenNumber")]
      guard let id = number as? CGDirectDisplayID,
        let display = content.displays.first(where: { $0.displayID == id })
      else { continue }
      let filter = SCContentFilter(display: display, excludingWindows: [])
      let settings = SCStreamConfiguration()
      settings.width = Int(filter.contentRect.width * CGFloat(filter.pointPixelScale))
      settings.height = Int(filter.contentRect.height * CGFloat(filter.pointPixelScale))
      settings.showsCursor = false
      let picture = try await SCScreenshotManager.captureImage(
        contentFilter: filter, configuration: settings)
      taken.append((screen, picture))
    }
    guard !taken.isEmpty else { throw CocoaError(.featureUnsupported) }
    return taken
  }

  /// Covers every screen with its own picture, to drag an area on one.
  private func choose(from taken: [(NSScreen, CGImage)], at: Date) {
    covers = taken.map { screen, picture in
      Cover(screen: screen, picture: picture) { [weak self] part in
        guard let self else { return }
        self.uncover()
        self.busy = false
        if let part { self.send(picture, part: part, at: at) }
      }
    }
    covers.forEach { $0.orderFrontRegardless() }
    // The one that gets Esc.
    let pointer = NSEvent.mouseLocation
    (covers.first { NSMouseInRect(pointer, $0.frame, false) } ?? covers.first)?.makeKey()
  }

  /// White for a moment: the picture was taken.
  private func flash(_ screen: NSScreen) {
    let light = NSPanel(
      contentRect: screen.frame, styleMask: [.borderless, .nonactivatingPanel],
      backing: .buffered, defer: false)
    light.isReleasedWhenClosed = false
    light.level = .screenSaver
    light.collectionBehavior = [.canJoinAllSpaces, .fullScreenAuxiliary]
    light.ignoresMouseEvents = true
    light.hidesOnDeactivate = false
    light.backgroundColor = .white
    light.alphaValue = 0.5
    light.orderFrontRegardless()
    NSAnimationContext.runAnimationGroup({ $0.duration = 0.3; light.animator().alphaValue = 0 }) {
      light.orderOut(nil)
    }
  }

  private func send(_ picture: CGImage, part: CGRect?, at: Date) {
    queue.async {
      let png = autoreleasepool { Screenshots.png(picture, part: part) }
      DispatchQueue.main.async {
        guard let png else { return self.failed("Couldn't take a screenshot") }
        self.channel.invokeMethod(
          "taken",
          arguments: [
            "png": FlutterStandardTypedData(bytes: png),
            "at": Int(at.timeIntervalSince1970 * 1000),
          ])
      }
    }
  }

  /// Shown in the window of the app, so that comes to the front.
  private func failed(_ why: String) {
    NSApp.activate(ignoringOtherApps: true)
    channel.invokeMethod("failed", arguments: why)
  }

  /// `part` of the picture in pixels from its top left, or all of it. Without
  /// the alpha of the screen's picture: nothing can be seen through.
  static func png(_ picture: CGImage, part: CGRect?) -> Data? {
    let all = CGRect(x: 0, y: 0, width: picture.width, height: picture.height)
    guard let cut = picture.cropping(to: part ?? all),
      let context = CGContext(
        data: nil, width: cut.width, height: cut.height, bitsPerComponent: 8, bytesPerRow: 0,
        space: picture.colorSpace.flatMap { $0.model == .rgb ? $0 : nil }
          ?? CGColorSpace(name: CGColorSpace.sRGB)!,
        bitmapInfo: CGImageAlphaInfo.noneSkipLast.rawValue)
    else { return nil }
    context.draw(cut, in: CGRect(x: 0, y: 0, width: cut.width, height: cut.height))
    let data = NSMutableData()
    guard let solid = context.makeImage(),
      let to = CGImageDestinationCreateWithData(data, "public.png" as CFString, 1, nil)
    else { return nil }
    CGImageDestinationAddImage(to, solid, nil)
    return CGImageDestinationFinalize(to) ? data as Data : nil
  }
}

/// Lies over one screen and shows its picture, darker but for the area that is
/// dragged. The program that was in front stays the active one.
class Cover: NSPanel {
  init(screen: NSScreen, picture: CGImage, done: @escaping (CGRect?) -> Void) {
    super.init(
      contentRect: screen.frame, styleMask: [.borderless, .nonactivatingPanel],
      backing: .buffered, defer: false)
    isReleasedWhenClosed = false
    level = .screenSaver
    collectionBehavior = [.canJoinAllSpaces, .fullScreenAuxiliary]
    animationBehavior = .none
    // Hidden, it could not be ended, and the shortcuts would wait for it.
    hidesOnDeactivate = false
    isRestorable = false
    let size = CGRect(origin: .zero, size: screen.frame.size)
    contentView = AreaView(frame: size, picture: picture, done: done)
    makeFirstResponder(contentView)
  }

  // A window without a title bar gets no keys otherwise.
  override var canBecomeKey: Bool { true }
}

class AreaView: NSView {
  private let picture: CGImage
  private let done: (CGRect?) -> Void
  private let dark = CAShapeLayer()
  private let edge = CAShapeLayer()
  private var start: CGPoint?

  init(frame: CGRect, picture: CGImage, done: @escaping (CGRect?) -> Void) {
    self.picture = picture
    self.done = done
    super.init(frame: frame)
    layer = CALayer()
    wantsLayer = true
    layer?.contents = picture
    layer?.contentsGravity = .resize
    dark.fillColor = CGColor(gray: 0, alpha: 0.35)
    dark.fillRule = .evenOdd
    edge.fillColor = nil
    edge.strokeColor = CGColor(gray: 1, alpha: 0.9)
    layer?.addSublayer(dark)
    layer?.addSublayer(edge)
    mark(.zero)
    addTrackingArea(
      NSTrackingArea(
        rect: .zero, options: [.activeAlways, .inVisibleRect, .cursorUpdate, .mouseMoved],
        owner: self))
  }

  required init?(coder: NSCoder) { nil }

  override var acceptsFirstResponder: Bool { true }

  /// Else the first press on another screen would only choose its window.
  override func acceptsFirstMouse(for event: NSEvent?) -> Bool { true }

  override func cursorUpdate(with event: NSEvent) { NSCursor.crosshair.set() }
  override func mouseMoved(with event: NSEvent) { NSCursor.crosshair.set() }

  override func keyDown(with event: NSEvent) {
    if event.keyCode == UInt16(kVK_Escape) { done(nil) }
  }

  override func mouseDown(with event: NSEvent) {
    start = convert(event.locationInWindow, from: nil)
  }

  override func mouseDragged(with event: NSEvent) { mark(area(to: event)) }

  /// A click without a drag takes nothing.
  override func mouseUp(with event: NSEvent) {
    let area = area(to: event)
    start = nil
    done(area.width < 2 || area.height < 2 ? nil : pixels(of: area))
  }

  private func area(to event: NSEvent) -> CGRect {
    guard let start else { return .zero }
    let end = convert(event.locationInWindow, from: nil)
    return CGRect(
      x: min(start.x, end.x), y: min(start.y, end.y),
      width: abs(start.x - end.x), height: abs(start.y - end.y)
    ).intersection(bounds)
  }

  /// The view counts from the bottom, a picture from its top.
  private func pixels(of area: CGRect) -> CGRect {
    let across = CGFloat(picture.width) / bounds.width
    let down = CGFloat(picture.height) / bounds.height
    return CGRect(
      x: area.minX * across, y: (bounds.height - area.maxY) * down,
      width: area.width * across, height: area.height * down
    ).integral
  }

  private func mark(_ area: CGRect) {
    CATransaction.begin()
    CATransaction.setDisableActions(true)
    let path = CGMutablePath()
    path.addRect(bounds)
    path.addRect(area)
    dark.path = path
    edge.path = area.isEmpty ? nil : CGPath(rect: area, transform: nil)
    CATransaction.commit()
  }
}
