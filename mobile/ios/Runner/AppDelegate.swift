import Flutter
import JiyueFfi
import PhotosUI
import UIKit
import UniformTypeIdentifiers

@main
@objc class AppDelegate: FlutterAppDelegate, FlutterImplicitEngineDelegate {
  private static let platformChannelName = "cool.jiyue.jiyue_mobile/platform"
  private static let updaterChannelName = "cool.jiyue.jiyue_mobile/app_updater"
  private static let bookmarksDefaultsKey = "jiyue_security_bookmarks_v1"

  private var platformChannel: FlutterMethodChannel?
  private var updaterChannel: FlutterMethodChannel?
  private var pendingShare: [String: Any]?
  private var pendingDirResult: FlutterResult?
  private var pendingImageResult: FlutterResult?
  private var accessedSecurityURLs: [URL] = []

  override func application(
    _ application: UIApplication,
    didFinishLaunchingWithOptions launchOptions: [UIApplication.LaunchOptionsKey: Any]?
  ) -> Bool {
    // Keep all exported Rust `jiyue_*` C symbols linked in Release builds.
    _ = jiyue_ffi_keep_alive()
    restoreSecurityScopedBookmarks()

    return super.application(application, didFinishLaunchingWithOptions: launchOptions)
  }

  func didInitializeImplicitFlutterEngine(_ engineBridge: FlutterImplicitEngineBridge) {
    GeneratedPluginRegistrant.register(with: engineBridge.pluginRegistry)

    let messenger = engineBridge.applicationRegistrar.messenger()
    let platform = FlutterMethodChannel(
      name: Self.platformChannelName,
      binaryMessenger: messenger
    )
    platform.setMethodCallHandler { [weak self] call, result in
      self?.handlePlatformCall(call, result: result)
    }
    self.platformChannel = platform

    let updater = FlutterMethodChannel(
      name: Self.updaterChannelName,
      binaryMessenger: messenger
    )
    updater.setMethodCallHandler { call, result in
      if call.method == "getAppVersion" {
        let version = Bundle.main.infoDictionary?["CFBundleShortVersionString"] as? String
        result(version)
      } else {
        result(FlutterMethodNotImplemented)
      }
    }
    self.updaterChannel = updater
  }

  func handleIncomingURL(_ url: URL) -> Bool {
    let copied = copyIncomingFileToTemp(url)
    if let copiedPath = copied {
      let payload: [String: Any] = ["filePaths": [copiedPath]]
      pendingShare = payload
      platformChannel?.invokeMethod("onShareReceived", arguments: payload)
      return true
    }
    return false
  }

  override func application(
    _ app: UIApplication,
    open url: URL,
    options: [UIApplication.OpenURLOptionsKey: Any] = [:]
  ) -> Bool {
    if handleIncomingURL(url) {
      return true
    }
    return super.application(app, open: url, options: options)
  }

  private func handlePlatformCall(_ call: FlutterMethodCall, result: @escaping FlutterResult) {
    switch call.method {
    case "hasStoragePermission", "requestStoragePermission":
      result(true)
    case "consumePendingShare":
      let payload = pendingShare
      pendingShare = nil
      result(payload)
    case "pickDirectory":
      presentDirectoryPicker(result: result)
    case "pickImageBytes":
      presentImagePicker(result: result)
    case "shareFile":
      guard
        let args = call.arguments as? [String: Any],
        let filePath = args["filePath"] as? String,
        FileManager.default.fileExists(atPath: filePath)
      else {
        result(false)
        return
      }
      presentShareSheet(fileURL: URL(fileURLWithPath: filePath), result: result)
    default:
      result(FlutterMethodNotImplemented)
    }
  }

  private func topViewController() -> UIViewController? {
    let windowScenes = UIApplication.shared.connectedScenes.compactMap { $0 as? UIWindowScene }
    var current =
      windowScenes
      .first(where: { $0.activationState == .foregroundActive })?
      .windows
      .first(where: \.isKeyWindow)?
      .rootViewController
      ?? windowScenes
      .compactMap({ $0.windows.first(where: \.isKeyWindow)?.rootViewController })
      .first
      ?? self.window?.rootViewController
    while let presented = current?.presentedViewController {
      current = presented
    }
    return current
  }

  private func presentDirectoryPicker(result: @escaping FlutterResult) {
    guard pendingDirResult == nil, let presenter = topViewController() else {
      result(nil)
      return
    }
    pendingDirResult = result
    let picker = UIDocumentPickerViewController(forOpeningContentTypes: [UTType.folder], asCopy: false)
    picker.delegate = self
    picker.allowsMultipleSelection = false
    presenter.present(picker, animated: true)
  }

  private func presentImagePicker(result: @escaping FlutterResult) {
    guard pendingImageResult == nil, let presenter = topViewController() else {
      result(nil)
      return
    }
    pendingImageResult = result
    var config = PHPickerConfiguration(photoLibrary: .shared())
    config.filter = .images
    config.selectionLimit = 1
    let picker = PHPickerViewController(configuration: config)
    picker.delegate = self
    presenter.present(picker, animated: true)
  }

  private func presentShareSheet(fileURL: URL, result: @escaping FlutterResult) {
    guard let presenter = topViewController() else {
      result(false)
      return
    }
    let activity = UIActivityViewController(activityItems: [fileURL], applicationActivities: nil)
    if let popover = activity.popoverPresentationController {
      popover.sourceView = presenter.view
      popover.sourceRect = CGRect(
        x: presenter.view.bounds.midX,
        y: presenter.view.bounds.midY,
        width: 1,
        height: 1
      )
      popover.permittedArrowDirections = []
    }
    presenter.present(activity, animated: true) {
      result(true)
    }
  }

  private func copyIncomingFileToTemp(_ url: URL) -> String? {
    let scoped = url.startAccessingSecurityScopedResource()
    defer {
      if scoped {
        url.stopAccessingSecurityScopedResource()
      }
    }
    let fm = FileManager.default
    let dir = fm.temporaryDirectory.appendingPathComponent("jiyue_inbox_share", isDirectory: true)
    do {
      try fm.createDirectory(at: dir, withIntermediateDirectories: true)
      let name = url.lastPathComponent.isEmpty ? "shared.md" : url.lastPathComponent
      let dest = dir.appendingPathComponent("\(Int(Date().timeIntervalSince1970 * 1000))_\(name)")
      if fm.fileExists(atPath: dest.path) {
        try fm.removeItem(at: dest)
      }
      try fm.copyItem(at: url, to: dest)
      return dest.path
    } catch {
      return nil
    }
  }

  private func persistSecurityScopedBookmark(for url: URL) {
    if url.startAccessingSecurityScopedResource() {
      accessedSecurityURLs.append(url)
    }
    guard let bookmark = try? url.bookmarkData(
      options: .minimalBookmark,
      includingResourceValuesForKeys: nil,
      relativeTo: nil
    ) else {
      return
    }
    var list = UserDefaults.standard.array(forKey: Self.bookmarksDefaultsKey) as? [Data] ?? []
    if !list.contains(bookmark) {
      list.append(bookmark)
      UserDefaults.standard.set(list, forKey: Self.bookmarksDefaultsKey)
    }
  }

  private func restoreSecurityScopedBookmarks() {
    guard let list = UserDefaults.standard.array(forKey: Self.bookmarksDefaultsKey) as? [Data] else {
      return
    }
    var refreshed: [Data] = []
    for data in list {
      var stale = false
      guard let url = try? URL(
        resolvingBookmarkData: data,
        options: [],
        relativeTo: nil,
        bookmarkDataIsStale: &stale
      ) else {
        continue
      }
      if url.startAccessingSecurityScopedResource() {
        accessedSecurityURLs.append(url)
      }
      if stale,
        let updated = try? url.bookmarkData(
          options: .minimalBookmark,
          includingResourceValuesForKeys: nil,
          relativeTo: nil
        )
      {
        refreshed.append(updated)
      } else {
        refreshed.append(data)
      }
    }
    UserDefaults.standard.set(refreshed, forKey: Self.bookmarksDefaultsKey)
  }

  private func finishDirectoryPick(_ path: String?) {
    let callback = pendingDirResult
    pendingDirResult = nil
    DispatchQueue.main.async {
      callback?(path)
    }
  }

  private func finishImagePick(_ data: Data?) {
    let callback = pendingImageResult
    pendingImageResult = nil
    DispatchQueue.main.async {
      if let data = data {
        callback?(FlutterStandardTypedData(bytes: data))
      } else {
        callback?(nil)
      }
    }
  }
}

extension AppDelegate: UIDocumentPickerDelegate {
  func documentPicker(
    _ controller: UIDocumentPickerViewController,
    didPickDocumentsAt urls: [URL]
  ) {
    guard let url = urls.first else {
      finishDirectoryPick(nil)
      return
    }
    persistSecurityScopedBookmark(for: url)
    finishDirectoryPick(url.path)
  }

  func documentPickerWasCancelled(_ controller: UIDocumentPickerViewController) {
    finishDirectoryPick(nil)
  }
}

extension AppDelegate: PHPickerViewControllerDelegate {
  func picker(_ picker: PHPickerViewController, didFinishPicking results: [PHPickerResult]) {
    picker.dismiss(animated: true)
    guard let provider = results.first?.itemProvider else {
      finishImagePick(nil)
      return
    }
    // Re-encode via UIImage to JPEG so HEIC / Live Photos work cleanly with `package:image`.
    if provider.canLoadObject(ofClass: UIImage.self) {
      provider.loadObject(ofClass: UIImage.self) { [weak self] object, _ in
        if let image = object as? UIImage, let jpeg = image.jpegData(compressionQuality: 0.92) {
          self?.finishImagePick(jpeg)
          return
        }
        self?.fallbackLoadImageData(provider)
      }
    } else {
      fallbackLoadImageData(provider)
    }
  }

  private func fallbackLoadImageData(_ provider: NSItemProvider) {
    let typeId = UTType.image.identifier
    guard provider.hasItemConformingToTypeIdentifier(typeId) else {
      finishImagePick(nil)
      return
    }
    provider.loadDataRepresentation(forTypeIdentifier: typeId) { [weak self] data, _ in
      self?.finishImagePick(data)
    }
  }
}
