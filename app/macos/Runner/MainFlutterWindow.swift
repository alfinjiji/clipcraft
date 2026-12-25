import Accelerate
import Cocoa
import CoreVideo
import FlutterMacOS

class MainFlutterWindow: NSWindow {
  private var preview: Preview?

  override func awakeFromNib() {
    let flutterViewController = FlutterViewController()
    self.contentViewController = flutterViewController
    self.setContentSize(NSSize(width: 1280, height: 800))
    self.contentMinSize = NSSize(width: 960, height: 600)
    self.center()

    RegisterGeneratedPlugins(registry: flutterViewController)
    preview = Preview(flutterViewController.registrar(forPlugin: "ClipCraftPreview"))

    super.awakeFromNib()
  }
}

/// Shows the engine's frames as a Flutter texture and answers "clipcraft/preview".
final class Preview: NSObject, FlutterTexture {
  private typealias Callback = @convention(c) (UnsafeMutableRawPointer?) -> Void
  private typealias OnFrame = @convention(c) (Callback?, UnsafeMutableRawPointer?) -> Void
  private typealias TakeFrame = @convention(c) (
    UnsafeMutablePointer<UnsafePointer<UInt8>?>, UnsafeMutablePointer<UInt32>,
    UnsafeMutablePointer<UInt32>
  ) -> UnsafeRawPointer?
  private typealias ReleaseFrame = @convention(c) (UnsafeRawPointer?) -> Void

  private let textures: FlutterTextureRegistry
  private var id: Int64?
  private var takeFrame: TakeFrame?
  private var releaseFrame: ReleaseFrame?
  private var pool: CVPixelBufferPool?
  private var size: (UInt32, UInt32) = (0, 0)
  private var last: CVPixelBuffer?

  init(_ registrar: FlutterPluginRegistrar) {
    textures = registrar.textures
    super.init()
    let channel = FlutterMethodChannel(
      name: "clipcraft/preview", binaryMessenger: registrar.messenger)
    channel.setMethodCallHandler { [weak self] call, result in
      guard call.method == "attach" else { return result(FlutterMethodNotImplemented) }
      if let id = self?.attach() {
        result(id)
      } else {
        result(FlutterError(code: "preview", message: "The preview could not start", details: nil))
      }
    }
  }

  private func attach() -> Int64? {
    if let id { return id }
    // Dart has loaded and started the engine before it asks for the texture.
    let path = Bundle.main.privateFrameworksPath! + "/libclipcraft_engine.dylib"
    guard let engine = dlopen(path, RTLD_NOW),
      let onFrame = dlsym(engine, "cc_on_frame"),
      let take = dlsym(engine, "cc_frame"),
      let release = dlsym(engine, "cc_frame_release")
    else { return nil }
    takeFrame = unsafeBitCast(take, to: TakeFrame.self)
    releaseFrame = unsafeBitCast(release, to: ReleaseFrame.self)
    id = textures.register(self)
    // The window, and this with it, lives as long as the app.
    unsafeBitCast(onFrame, to: OnFrame.self)(
      { user in
        let me = Unmanaged<Preview>.fromOpaque(user!).takeUnretainedValue()
        DispatchQueue.main.async { me.textures.textureFrameAvailable(me.id!) }
      }, Unmanaged.passUnretained(self).toOpaque())
    return id
  }

  /// Flutter takes blue first here; the engine gives red first.
  func copyPixelBuffer() -> Unmanaged<CVPixelBuffer>? {
    var data: UnsafePointer<UInt8>?
    var (width, height): (UInt32, UInt32) = (0, 0)
    guard let frame = takeFrame?(&data, &width, &height) else {
      return last.map { Unmanaged.passRetained($0) }
    }
    defer { releaseFrame?(frame) }
    if size != (width, height) || pool == nil {
      size = (width, height)
      pool = nil
      let shape: [CFString: Any] = [
        kCVPixelBufferPixelFormatTypeKey: kCVPixelFormatType_32BGRA,
        kCVPixelBufferWidthKey: width,
        kCVPixelBufferHeightKey: height,
        kCVPixelBufferMetalCompatibilityKey: true,
        kCVPixelBufferIOSurfacePropertiesKey: [CFString: Any](),
      ]
      CVPixelBufferPoolCreate(nil, nil, shape as CFDictionary, &pool)
    }
    var made: CVPixelBuffer?
    guard let pool, let data, CVPixelBufferPoolCreatePixelBuffer(nil, pool, &made) == kCVReturnSuccess,
      let out = made
    else { return nil }
    CVPixelBufferLockBaseAddress(out, [])
    var from = vImage_Buffer(
      data: UnsafeMutableRawPointer(mutating: data), height: vImagePixelCount(height),
      width: vImagePixelCount(width), rowBytes: Int(width) * 4)
    var to = vImage_Buffer(
      data: CVPixelBufferGetBaseAddress(out), height: vImagePixelCount(height),
      width: vImagePixelCount(width), rowBytes: CVPixelBufferGetBytesPerRow(out))
    vImagePermuteChannels_ARGB8888(&from, &to, [2, 1, 0, 3], vImage_Flags(kvImageNoFlags))
    CVPixelBufferUnlockBaseAddress(out, [])
    last = out
    return Unmanaged.passRetained(out)
  }
}
