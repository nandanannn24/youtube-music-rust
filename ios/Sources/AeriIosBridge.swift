import Foundation
import UIKit
import AVFoundation
import Security
import os.log

private let aeriLog = OSLog(subsystem: "app.aeri.music", category: "Aeri")
private let keychainService = "app.aeri.music.vault"

final class AeriIosRuntime: NSObject {
    static let shared = AeriIosRuntime()

    private var keyboardHeight: CGFloat = 0
    private var edgeGestureAttached = false
    private var observersStarted = false

    func start() {
        guard !observersStarted else { return }
        observersStarted = true

        let nc = NotificationCenter.default
        nc.addObserver(self, selector: #selector(onDidBecomeActive), name: UIApplication.didBecomeActiveNotification, object: nil)
        nc.addObserver(self, selector: #selector(onWillEnterForeground), name: UIApplication.willEnterForegroundNotification, object: nil)
        nc.addObserver(self, selector: #selector(onKeyboardFrameChanged(_:)), name: UIResponder.keyboardWillChangeFrameNotification, object: nil)
        nc.addObserver(self, selector: #selector(onKeyboardHidden(_:)), name: UIResponder.keyboardWillHideNotification, object: nil)
        nc.addObserver(self, selector: #selector(onOrientationChanged), name: UIDevice.orientationDidChangeNotification, object: nil)
        nc.addObserver(self, selector: #selector(onAudioRouteChanged(_:)), name: AVAudioSession.routeChangeNotification, object: nil)
        nc.addObserver(self, selector: #selector(onAudioInterruption(_:)), name: AVAudioSession.interruptionNotification, object: nil)
    }

    func configureAudioSession() {
        let session = AVAudioSession.sharedInstance()
        do {
            try session.setCategory(.playback, mode: .default, options: [])
            try session.setActive(true)
        } catch {
            os_log(.error, log: aeriLog, "AVAudioSession setup failed: %{public}@", error.localizedDescription)
        }
    }

    func activeWindow() -> UIWindow? {
        for scene in UIApplication.shared.connectedScenes {
            guard let ws = scene as? UIWindowScene else { continue }
            if let key = ws.windows.first(where: { $0.isKeyWindow }) {
                return key
            }
            if let first = ws.windows.first {
                return first
            }
        }
        return nil
    }

    func pushInsets() {
        DispatchQueue.main.async { [weak self] in
            guard let self else { return }
            self.attachEdgeBackGestureIfNeeded()
            let winInsets = self.activeWindow()?.safeAreaInsets
            let ins: UIEdgeInsets
            if let wi = winInsets, (wi.top > 0 || wi.bottom > 0) {
                ins = wi
            } else {
                // Before UIWindow completes its first safe-area layout pass, keep sensible
                // iPhone notch/home-indicator defaults and re-query shortly after.
                ins = UIEdgeInsets(top: 54, left: 0, bottom: 34, right: 0)
                DispatchQueue.main.asyncAfter(deadline: .now() + 0.15) { [weak self] in
                    self?.pushInsetsOnce()
                }
            }
            let ime = max(0, self.keyboardHeight - ins.bottom)
            aeri_ios_on_insets_changed(
                Float(ins.top),
                Float(ins.bottom),
                Float(ins.left),
                Float(ins.right),
                Float(ime)
            )
        }
    }

    private func pushInsetsOnce() {
        attachEdgeBackGestureIfNeeded()
        guard let ins = activeWindow()?.safeAreaInsets else { return }
        let ime = max(0, keyboardHeight - ins.bottom)
        aeri_ios_on_insets_changed(
            Float(ins.top),
            Float(ins.bottom),
            Float(ins.left),
            Float(ins.right),
            Float(ime)
        )
    }

    private func attachEdgeBackGestureIfNeeded() {
        guard !edgeGestureAttached, let win = activeWindow() else { return }
        let edge = UIScreenEdgePanGestureRecognizer(target: self, action: #selector(onEdgeSwipe(_:)))
        edge.edges = .left
        edge.cancelsTouchesInView = false
        win.addGestureRecognizer(edge)
        edgeGestureAttached = true
    }

    @objc private func onEdgeSwipe(_ g: UIScreenEdgePanGestureRecognizer) {
        if g.state == .ended {
            let dx = g.translation(in: g.view).x
            let vx = g.velocity(in: g.view).x
            if dx > 64 || vx > 420 {
                aeri_ios_on_back_swipe()
            }
        }
    }

    @objc private func onDidBecomeActive() {
        configureAudioSession()
        pushInsets()
        DispatchQueue.main.asyncAfter(deadline: .now() + 0.35) { [weak self] in
            self?.pushInsets()
        }
    }

    @objc private func onWillEnterForeground() {
        configureAudioSession()
        pushInsets()
    }

    @objc private func onAudioInterruption(_ notif: Notification) {
        guard
            let info = notif.userInfo,
            let typeRaw = info[AVAudioSessionInterruptionTypeKey] as? UInt,
            let type = AVAudioSession.InterruptionType(rawValue: typeRaw)
        else { return }
        switch type {
        case .began:
            "pause".withCString { ptr in
                aeri_ios_on_media_action(ptr, 0)
            }
        case .ended:
            configureAudioSession()
            let optsRaw = info[AVAudioSessionInterruptionOptionKey] as? UInt ?? 0
            let opts = AVAudioSession.InterruptionOptions(rawValue: optsRaw)
            if opts.contains(.shouldResume) {
                "play".withCString { ptr in
                    aeri_ios_on_media_action(ptr, 0)
                }
            }
        @unknown default:
            break
        }
    }

    @objc private func onOrientationChanged() {
        pushInsets()
    }

    @objc private func onKeyboardFrameChanged(_ notif: Notification) {
        guard
            let info = notif.userInfo,
            let endFrame = info[UIResponder.keyboardFrameEndUserInfoKey] as? CGRect
        else { return }
        let screenH = activeWindow()?.bounds.height ?? UIScreen.main.bounds.height
        keyboardHeight = max(0, screenH - endFrame.origin.y)
        pushInsets()
    }

    @objc private func onKeyboardHidden(_ notif: Notification) {
        keyboardHeight = 0
        pushInsets()
    }

    @objc private func onAudioRouteChanged(_ notif: Notification) {
        guard
            let info = notif.userInfo,
            let reasonRaw = info[AVAudioSessionRouteChangeReasonKey] as? UInt,
            let reason = AVAudioSession.RouteChangeReason(rawValue: reasonRaw)
        else { return }
        // Pause smoothly when headphones/AirPods are disconnected (standard iOS music UX).
        if reason == .oldDeviceUnavailable {
            "pause".withCString { ptr in
                aeri_ios_on_media_action(ptr, 0)
            }
        }
    }
}

// MARK: - C FFI Exports called from src/ios.rs and main.m

@_cdecl("aeri_ios_prepare_runtime")
public func aeri_ios_prepare_runtime() {
    AeriIosRuntime.shared.start()
}

@_cdecl("aeri_ios_init_audio_session")
public func aeri_ios_init_audio_session() {
    AeriIosRuntime.shared.start()
    AeriIosRuntime.shared.configureAudioSession()
    IosMediaControls.shared.installRemoteCommands()
    AeriIosRuntime.shared.pushInsets()
}

@_cdecl("aeri_ios_log")
public func aeri_ios_log(_ level: Int32, _ msg: UnsafePointer<CChar>?) {
    guard let msg else { return }
    let text = String(cString: msg)
    let type: OSLogType = switch level {
    case 3: .error
    case 2: .default
    case 1: .info
    default: .debug
    }
    os_log(type, log: aeriLog, "%{public}@", text)
}

private func dupCString(_ s: String) -> UnsafeMutablePointer<CChar>? {
    return strdup(s)
}

@_cdecl("aeri_ios_free_str")
public func aeri_ios_free_str(_ ptr: UnsafeMutablePointer<CChar>?) {
    if let ptr { free(ptr) }
}

@_cdecl("aeri_ios_files_dir")
public func aeri_ios_files_dir() -> UnsafeMutablePointer<CChar>? {
    let fm = FileManager.default
    if let base = fm.urls(for: .applicationSupportDirectory, in: .userDomainMask).first {
        let dir = base.appendingPathComponent("youtube-music-rust", isDirectory: true)
        try? fm.createDirectory(at: dir, withIntermediateDirectories: true)
        return dupCString(dir.path)
    }
    return nil
}

@_cdecl("aeri_ios_music_dir")
public func aeri_ios_music_dir() -> UnsafeMutablePointer<CChar>? {
    let fm = FileManager.default
    if let docs = fm.urls(for: .documentDirectory, in: .userDomainMask).first {
        let dir = docs.appendingPathComponent("Downloads", isDirectory: true)
        try? fm.createDirectory(at: dir, withIntermediateDirectories: true)
        return dupCString(dir.path)
    }
    return nil
}

@_cdecl("aeri_ios_locale")
public func aeri_ios_locale() -> UnsafeMutablePointer<CChar>? {
    let id = Locale.preferredLanguages.first ?? Locale.current.identifier
    return dupCString(id)
}

@_cdecl("aeri_ios_timezone")
public func aeri_ios_timezone() -> UnsafeMutablePointer<CChar>? {
    return dupCString(TimeZone.current.identifier)
}

// MARK: - iOS Keychain Vault

@_cdecl("aeri_ios_vault_get")
public func aeri_ios_vault_get(_ key: UnsafePointer<CChar>?, _ outLen: UnsafeMutablePointer<Int>?) -> UnsafeMutablePointer<UInt8>? {
    guard let key, let outLen else { return nil }
    let account = String(cString: key)
    let query: [String: Any] = [
        kSecClass as String: kSecClassGenericPassword,
        kSecAttrService as String: keychainService,
        kSecAttrAccount as String: account,
        kSecReturnData as String: true,
        kSecMatchLimit as String: kSecMatchLimitOne,
    ]
    var item: CFTypeRef?
    let status = SecItemCopyMatching(query as CFDictionary, &item)
    guard status == errSecSuccess, let data = item as? Data, !data.isEmpty else {
        outLen.pointee = 0
        return nil
    }
    let buf = UnsafeMutablePointer<UInt8>.allocate(capacity: data.count)
    data.copyBytes(to: buf, count: data.count)
    outLen.pointee = data.count
    return buf
}

@_cdecl("aeri_ios_vault_free_bytes")
public func aeri_ios_vault_free_bytes(_ ptr: UnsafeMutablePointer<UInt8>?, _ len: Int) {
    if let ptr {
        ptr.deallocate()
    }
}

@_cdecl("aeri_ios_vault_set")
public func aeri_ios_vault_set(_ key: UnsafePointer<CChar>?, _ data: UnsafePointer<UInt8>?, _ len: Int) -> Int32 {
    guard let key else { return -1 }
    let account = String(cString: key)
    let bytes = (data != nil && len > 0) ? Data(bytes: data!, count: len) : Data()

    let baseQuery: [String: Any] = [
        kSecClass as String: kSecClassGenericPassword,
        kSecAttrService as String: keychainService,
        kSecAttrAccount as String: account,
    ]
    SecItemDelete(baseQuery as CFDictionary)

    var addQuery = baseQuery
    addQuery[kSecValueData as String] = bytes
    addQuery[kSecAttrAccessible as String] = kSecAttrAccessibleAfterFirstUnlockThisDeviceOnly
    let status = SecItemAdd(addQuery as CFDictionary, nil)
    return status == errSecSuccess ? 0 : Int32(status)
}

@_cdecl("aeri_ios_vault_delete")
public func aeri_ios_vault_delete(_ key: UnsafePointer<CChar>?) -> Int32 {
    guard let key else { return -1 }
    let account = String(cString: key)
    let query: [String: Any] = [
        kSecClass as String: kSecClassGenericPassword,
        kSecAttrService as String: keychainService,
        kSecAttrAccount as String: account,
    ]
    let status = SecItemDelete(query as CFDictionary)
    return (status == errSecSuccess || status == errSecItemNotFound) ? 0 : Int32(status)
}

// MARK: - Window, Keyboard & URL Helpers

@_cdecl("aeri_ios_set_keep_screen_on")
public func aeri_ios_set_keep_screen_on(_ on: Int32) {
    DispatchQueue.main.async {
        UIApplication.shared.isIdleTimerDisabled = (on != 0)
    }
}

@_cdecl("aeri_ios_show_keyboard")
public func aeri_ios_show_keyboard() {
    DispatchQueue.main.async {
        if let view = AeriIosRuntime.shared.activeWindow()?.rootViewController?.view {
            view.becomeFirstResponder()
        }
    }
}

@_cdecl("aeri_ios_hide_keyboard")
public func aeri_ios_hide_keyboard() {
    DispatchQueue.main.async {
        AeriIosRuntime.shared.activeWindow()?.endEditing(true)
        if let view = AeriIosRuntime.shared.activeWindow()?.rootViewController?.view {
            view.resignFirstResponder()
        }
    }
}

@_cdecl("aeri_ios_open_url")
public func aeri_ios_open_url(_ urlPtr: UnsafePointer<CChar>?) -> Int32 {
    guard let urlPtr, let url = URL(string: String(cString: urlPtr)) else { return -1 }
    DispatchQueue.main.async {
        UIApplication.shared.open(url, options: [:], completionHandler: nil)
    }
    return 0
}
