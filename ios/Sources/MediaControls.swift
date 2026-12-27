import Foundation
import UIKit
import MediaPlayer

final class IosMediaControls {
    static let shared = IosMediaControls()

    private var commandsInstalled = false
    private var lastArtUrl: String = ""
    private var cachedArtwork: MPMediaItemArtwork?

    func installRemoteCommands() {
        guard !commandsInstalled else { return }
        commandsInstalled = true

        let center = MPRemoteCommandCenter.shared()
        center.playCommand.isEnabled = true
        center.playCommand.addTarget { _ in
            Self.emit("play", 0)
            return .success
        }
        center.pauseCommand.isEnabled = true
        center.pauseCommand.addTarget { _ in
            Self.emit("pause", 0)
            return .success
        }
        center.togglePlayPauseCommand.isEnabled = true
        center.togglePlayPauseCommand.addTarget { _ in
            Self.emit("toggle", 0)
            return .success
        }
        center.nextTrackCommand.isEnabled = true
        center.nextTrackCommand.addTarget { _ in
            Self.emit("next", 0)
            return .success
        }
        center.previousTrackCommand.isEnabled = true
        center.previousTrackCommand.addTarget { _ in
            Self.emit("prev", 0)
            return .success
        }
        center.changePlaybackPositionCommand.isEnabled = true
        center.changePlaybackPositionCommand.addTarget { event in
            guard let posEvent = event as? MPChangePlaybackPositionCommandEvent else {
                return .commandFailed
            }
            Self.emit("seek", Int64(max(0, posEvent.positionTime * 1000.0)))
            return .success
        }
    }

    private static func emit(_ action: String, _ posMs: Int64) {
        action.withCString { ptr in
            aeri_ios_on_media_action(ptr, posMs)
        }
    }

    func update(title: String, artist: String, album: String, artUrl: String, playing: Bool, posMs: Int64, durMs: Int64) {
        DispatchQueue.main.async { [weak self] in
            guard let self else { return }
            self.installRemoteCommands()

            var info: [String: Any] = [
                MPMediaItemPropertyTitle: title.isEmpty ? "YouTube Music Rust" : title,
                MPMediaItemPropertyArtist: artist,
                MPMediaItemPropertyAlbumTitle: album,
                MPNowPlayingInfoPropertyElapsedPlaybackTime: Double(max(0, posMs)) / 1000.0,
                MPNowPlayingInfoPropertyPlaybackRate: playing ? 1.0 : 0.0,
            ]
            if durMs > 0 {
                info[MPMediaItemPropertyPlaybackDuration] = Double(durMs) / 1000.0
            }
            if let art = self.cachedArtwork, self.lastArtUrl == artUrl {
                info[MPMediaItemPropertyArtwork] = art
            }
            MPNowPlayingInfoCenter.default().nowPlayingInfo = info

            if !artUrl.isEmpty && artUrl != self.lastArtUrl {
                self.lastArtUrl = artUrl
                self.loadArtwork(from: artUrl)
            }
        }
    }

    private func loadArtwork(from src: String) {
        if src.hasPrefix("file://"), let url = URL(string: src), let img = UIImage(contentsOfFile: url.path) {
            applyArtwork(img, for: src)
            return
        }
        if FileManager.default.fileExists(atPath: src), let img = UIImage(contentsOfFile: src) {
            applyArtwork(img, for: src)
            return
        }
        guard let url = URL(string: src) else { return }
        URLSession.shared.dataTask(with: url) { [weak self] data, _, _ in
            guard let self, let data, let img = UIImage(data: data) else { return }
            DispatchQueue.main.async {
                self.applyArtwork(img, for: src)
            }
        }.resume()
    }

    private func applyArtwork(_ image: UIImage, for src: String) {
        guard lastArtUrl == src else { return }
        let artwork = MPMediaItemArtwork(boundsSize: image.size) { _ in image }
        cachedArtwork = artwork
        var info = MPNowPlayingInfoCenter.default().nowPlayingInfo ?? [:]
        info[MPMediaItemPropertyArtwork] = artwork
        MPNowPlayingInfoCenter.default().nowPlayingInfo = info
    }

    func stop() {
        DispatchQueue.main.async {
            MPNowPlayingInfoCenter.default().nowPlayingInfo = nil
        }
    }
}

@_cdecl("aeri_ios_media_update")
public func aeri_ios_media_update(
    _ titlePtr: UnsafePointer<CChar>?,
    _ artistPtr: UnsafePointer<CChar>?,
    _ albumPtr: UnsafePointer<CChar>?,
    _ artPtr: UnsafePointer<CChar>?,
    _ playing: Int32,
    _ posMs: Int64,
    _ durMs: Int64
) {
    let title = titlePtr.map { String(cString: $0) } ?? ""
    let artist = artistPtr.map { String(cString: $0) } ?? ""
    let album = albumPtr.map { String(cString: $0) } ?? ""
    let artUrl = artPtr.map { String(cString: $0) } ?? ""
    IosMediaControls.shared.update(
        title: title,
        artist: artist,
        album: album,
        artUrl: artUrl,
        playing: playing != 0,
        posMs: posMs,
        durMs: durMs
    )
}

@_cdecl("aeri_ios_media_stop")
public func aeri_ios_media_stop() {
    IosMediaControls.shared.stop()
}
