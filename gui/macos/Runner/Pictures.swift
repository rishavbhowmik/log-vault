import FlutterMacOS
import ImageIO
import PDFKit

/// Small pictures of files, and the pages of PDFs, for the app to show. All in
/// memory: nothing is written to disk, and nothing can be copied from it.
class Pictures {
  /// One thing at a time, and never on the thread that draws the window.
  private let queue = DispatchQueue(label: "log-vault.pictures", qos: .userInitiated)
  private let channel: FlutterMethodChannel

  /// The PDFs that are shown now. Only used on `queue`.
  private var open: [Int: PDFDocument] = [:]
  private var next = 1

  init(messenger: FlutterBinaryMessenger) {
    channel = FlutterMethodChannel(name: "log-vault/pictures", binaryMessenger: messenger)
    channel.setMethodCallHandler { [weak self] call, reply in
      guard let self else { return reply(nil) }
      let given = call.arguments as? [String: Any] ?? [:]
      self.queue.async {
        let answer = autoreleasepool { self.answer(call.method, given) }
        DispatchQueue.main.async { reply(answer) }
      }
    }
  }

  private func answer(_ method: String, _ given: [String: Any]) -> Any? {
    let file = (given["file"] as? FlutterStandardTypedData)?.data
    let id = given["id"] as? Int ?? 0
    switch method {
    case "thumbnail":
      guard let file, let size = given["size"] as? Int else { return nil }
      let pdf = given["pdf"] as? Bool ?? false
      let picture = pdf ? firstPage(file, size: size) : smaller(file, size: size)
      // A page is drawn on white, so nothing can be seen through.
      return picture.flatMap { encoded($0, solid: pdf) }.map {
        FlutterStandardTypedData(bytes: $0)
      }
    case "open":
      guard let file, let document = PDFDocument(data: file) else { return nil }
      if document.isLocked { return ["locked": true] }
      open[next] = document
      next += 1
      let sizes = (0..<document.pageCount).flatMap { index -> [Double] in
        guard let page = document.page(at: index) else { return [1, 1] }
        let size = Pictures.size(of: page)
        return [Double(size.width), Double(size.height)]
      }
      let data = sizes.withUnsafeBufferPointer { Data(buffer: $0) }
      return ["id": next - 1, "sizes": FlutterStandardTypedData(float64: data)]
    case "page":
      guard let page = open[id]?.page(at: given["index"] as? Int ?? 0),
        let width = given["width"] as? Int, let drawn = draw(page, width: width),
        let pixels = drawn.makeImage()?.dataProvider?.data as Data?
      else { return nil }
      return [
        "width": drawn.width, "height": drawn.height,
        "pixels": FlutterStandardTypedData(bytes: pixels),
      ]
    case "close":
      open[id] = nil
      return nil
    default:
      return FlutterMethodNotImplemented
    }
  }

  /// As it is seen: a page can be stored on its side.
  private static func size(of page: PDFPage) -> CGSize {
    let size = page.bounds(for: .cropBox).size
    return page.rotation % 180 == 0 ? size : CGSize(width: size.height, height: size.width)
  }

  /// The page on white, `width` pixels wide.
  private func draw(_ page: PDFPage, width: Int) -> CGContext? {
    let size = Pictures.size(of: page)
    guard size.width > 0, size.height > 0, width > 0 else { return nil }
    let scale = CGFloat(width) / size.width
    let height = min(20_000, max(1, Int((size.height * scale).rounded())))
    let order = CGBitmapInfo.byteOrder32Little.rawValue
    guard
      let context = CGContext(
        data: nil, width: width, height: height, bitsPerComponent: 8, bytesPerRow: width * 4,
        space: CGColorSpace(name: CGColorSpace.sRGB)!,
        bitmapInfo: CGImageAlphaInfo.premultipliedFirst.rawValue | order)
    else { return nil }
    context.setFillColor(CGColor(gray: 1, alpha: 1))
    context.fill(CGRect(x: 0, y: 0, width: width, height: height))
    context.scaleBy(x: scale, y: scale)
    page.draw(with: .cropBox, to: context)
    return context
  }

  private func firstPage(_ file: Data, size: Int) -> CGImage? {
    guard let document = PDFDocument(data: file), !document.isLocked,
      let page = document.page(at: 0)
    else { return nil }
    let seen = Pictures.size(of: page)
    let wide = CGFloat(size) * min(1, seen.width / max(1, seen.height))
    return draw(page, width: max(1, Int(wide)))?.makeImage()
  }

  private func smaller(_ file: Data, size: Int) -> CGImage? {
    let once = [kCGImageSourceShouldCache: false] as CFDictionary
    guard let source = CGImageSourceCreateWithData(file as CFData, once) else { return nil }
    let options: [CFString: Any] = [
      kCGImageSourceCreateThumbnailFromImageAlways: true,
      // A photo taken on its side is turned.
      kCGImageSourceCreateThumbnailWithTransform: true,
      kCGImageSourceThumbnailMaxPixelSize: size,
    ]
    return CGImageSourceCreateThumbnailAtIndex(source, 0, options as CFDictionary)
  }

  /// As JPEG, or as PNG if parts of it can be seen through.
  private func encoded(_ image: CGImage, solid: Bool) -> Data? {
    let without: Set<CGImageAlphaInfo> = [.none, .noneSkipFirst, .noneSkipLast]
    let jpeg = solid || without.contains(image.alphaInfo)
    let type = jpeg ? "public.jpeg" : "public.png"
    let data = NSMutableData()
    guard let to = CGImageDestinationCreateWithData(data, type as CFString, 1, nil)
    else { return nil }
    let quality = [kCGImageDestinationLossyCompressionQuality: 0.8] as CFDictionary
    CGImageDestinationAddImage(to, image, quality)
    return CGImageDestinationFinalize(to) ? data as Data : nil
  }
}
