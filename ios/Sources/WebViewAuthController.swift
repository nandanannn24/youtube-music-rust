import Foundation
import UIKit
import WebKit

private let safariMobileUA =
    "Mozilla/5.0 (iPhone; CPU iPhone OS 18_4 like Mac OS X) AppleWebKit/605.1.15 (KHTML, like Gecko) Version/18.4 Mobile/15E148 Safari/604.1"

final class WebViewAuthController: UIViewController, WKNavigationDelegate, WKUIDelegate, WKScriptMessageHandler {
    private let reqId: Int64
    private let mode: String
    private var webView: WKWebView!
    private var progressView: UIProgressView!
    private var progressObs: NSKeyValueObservation?
    private var cookieTimer: Timer?
    private var finished = false

    init(reqId: Int64, mode: String) {
        self.reqId = reqId
        self.mode = mode
        super.init(nibName: nil, bundle: nil)
        modalPresentationStyle = .pageSheet
    }

    required init?(coder: NSCoder) {
        fatalError("init(coder:) not supported")
    }

    deinit {
        cookieTimer?.invalidate()
        progressObs?.invalidate()
    }

    override func viewDidLoad() {
        super.viewDidLoad()

        // Authentic YouTube Music Premium obsidian + YouTube Red styling.
        let ytBlack = UIColor(red: 3/255, green: 3/255, blue: 3/255, alpha: 1)
        let ytBar = UIColor(red: 15/255, green: 15/255, blue: 15/255, alpha: 1)
        let ytWhite = UIColor.white
        let ytRed = UIColor(red: 1.0, green: 0.0, blue: 0.0, alpha: 1)

        view.backgroundColor = ytBlack
        navigationController?.navigationBar.barTintColor = ytBar
        navigationController?.navigationBar.tintColor = ytWhite
        navigationController?.navigationBar.titleTextAttributes = [.foregroundColor: ytWhite]
        navigationController?.navigationBar.isTranslucent = false

        title = switch mode {
        case "spotify": "Sign in to Spotify"
        case "turnstile": "Verify lyrics access"
        default: "Sign in to YouTube Music"
        }

        navigationItem.leftBarButtonItem = UIBarButtonItem(
            barButtonSystemItem: .cancel,
            target: self,
            action: #selector(onCancel)
        )
        if mode != "turnstile" {
            navigationItem.rightBarButtonItem = UIBarButtonItem(
                barButtonSystemItem: .done,
                target: self,
                action: #selector(onDoneTapped)
            )
        }

        let config = WKWebViewConfiguration()
        config.websiteDataStore = .nonPersistent()
        config.allowsInlineMediaPlayback = true
        config.applicationNameForUserAgent = "Version/18.4 Mobile/15E148 Safari/604.1"

        if mode == "turnstile" {
            let uc = WKUserContentController()
            uc.add(self, name: "turnstile")
            let script = """
            window.addEventListener('message', function(e) {
              if (e.data && typeof e.data.type === 'string' && e.data.type.indexOf('turnstile-') === 0) {
                window.webkit.messageHandlers.turnstile.postMessage(JSON.stringify(e.data));
              }
            });
            """
            uc.addUserScript(WKUserScript(source: script, injectionTime: .atDocumentStart, forMainFrameOnly: false))
            config.userContentController = uc
        }

        webView = WKWebView(frame: .zero, configuration: config)
        webView.translatesAutoresizingMaskIntoConstraints = false
        webView.navigationDelegate = self
        webView.uiDelegate = self
        webView.customUserAgent = safariMobileUA
        webView.isOpaque = false
        webView.backgroundColor = ytBlack
        view.addSubview(webView)

        progressView = UIProgressView(progressViewStyle: .bar)
        progressView.translatesAutoresizingMaskIntoConstraints = false
        progressView.progressTintColor = ytRed
        progressView.trackTintColor = ytBar
        view.addSubview(progressView)

        NSLayoutConstraint.activate([
            progressView.topAnchor.constraint(equalTo: view.safeAreaLayoutGuide.topAnchor),
            progressView.leadingAnchor.constraint(equalTo: view.leadingAnchor),
            progressView.trailingAnchor.constraint(equalTo: view.trailingAnchor),
            progressView.heightAnchor.constraint(equalToConstant: 2.5),

            webView.topAnchor.constraint(equalTo: progressView.bottomAnchor),
            webView.leadingAnchor.constraint(equalTo: view.leadingAnchor),
            webView.trailingAnchor.constraint(equalTo: view.trailingAnchor),
            webView.bottomAnchor.constraint(equalTo: view.bottomAnchor),
        ])

        progressObs = webView.observe(\.estimatedProgress, options: [.new]) { [weak self] wv, _ in
            guard let self else { return }
            let p = Float(wv.estimatedProgress)
            self.progressView.setProgress(p, animated: true)
            self.progressView.isHidden = p >= 1.0
        }

        let startUrlStr = switch mode {
        case "spotify":
            "https://accounts.spotify.com/en/login?continue=https%3A%2F%2Fopen.spotify.com%2F"
        case "turnstile":
            "https://lyrics.api.dacubeking.com/challenge"
        default:
            "https://accounts.google.com/ServiceLogin?service=youtube&uilel=3&continue=https%3A%2F%2Fmusic.youtube.com%2F&hl=en"
        }
        if let url = URL(string: startUrlStr) {
            webView.load(URLRequest(url: url))
        }

        if mode != "turnstile" {
            cookieTimer = Timer.scheduledTimer(withTimeInterval: 0.8, repeats: true) { [weak self] _ in
                guard let self, !self.finished else { return }
                self.checkSessionCookies(currentUrl: self.webView.url, forceAnyHost: false, notifyIfMissing: false)
            }
        }
    }

    override func viewDidDisappear(_ animated: Bool) {
        super.viewDidDisappear(animated)
        if !finished {
            complete(ok: true, payload: nil)
        }
    }

    @objc private func onCancel() {
        complete(ok: true, payload: nil)
    }

    @objc private func onDoneTapped() {
        checkSessionCookies(currentUrl: webView.url, forceAnyHost: true, notifyIfMissing: true)
    }

    private func complete(ok: Bool, payload: String?) {
        guard !finished else { return }
        finished = true
        cookieTimer?.invalidate()
        cookieTimer = nil
        progressObs?.invalidate()
        progressObs = nil
        if mode == "turnstile" {
            webView?.configuration.userContentController.removeScriptMessageHandler(forName: "turnstile")
        }
        let deliver = {
            if let payload {
                payload.withCString { ptr in
                    aeri_ios_on_auth_result(self.reqId, ok ? 1 : 0, ptr)
                }
            } else {
                aeri_ios_on_auth_result(self.reqId, ok ? 1 : 0, nil)
            }
        }
        if presentingViewController != nil {
            dismiss(animated: true, completion: deliver)
        } else {
            deliver()
        }
    }

    // MARK: - WKScriptMessageHandler (Turnstile)

    func userContentController(_ userContentController: WKUserContentController, didReceive message: WKScriptMessage) {
        guard
            let text = message.body as? String,
            let data = text.data(using: .utf8),
            let obj = try? JSONSerialization.jsonObject(with: data) as? [String: Any],
            let type = obj["type"] as? String
        else { return }
        if type == "turnstile-token", let token = obj["token"] as? String, !token.isEmpty {
            complete(ok: true, payload: token)
        }
    }

    // MARK: - WKNavigationDelegate

    func webView(_ webView: WKWebView, decidePolicyFor navigationAction: WKNavigationAction, decisionHandler: @escaping (WKNavigationActionPolicy) -> Void) {
        if let url = navigationAction.request.url, let scheme = url.scheme?.lowercased(), scheme != "http", scheme != "https" {
            // Prevent external YouTube Music app handoff from hijacking our in-app sign-in flow.
            decisionHandler(.cancel)
            return
        }
        decisionHandler(.allow)
    }

    func webView(_ webView: WKWebView, didCommit navigation: WKNavigation!) {
        checkSessionCookies(currentUrl: webView.url, forceAnyHost: false, notifyIfMissing: false)
    }

    func webView(_ webView: WKWebView, didFinish navigation: WKNavigation!) {
        checkSessionCookies(currentUrl: webView.url, forceAnyHost: false, notifyIfMissing: false)
    }

    func webView(_ webView: WKWebView, createWebViewWith configuration: WKWebViewConfiguration, for navigationAction: WKNavigationAction, windowFeatures: WKWindowFeatures) -> WKWebView? {
        if navigationAction.targetFrame == nil, let url = navigationAction.request.url {
            webView.load(URLRequest(url: url))
        }
        return nil
    }

    private func checkSessionCookies(currentUrl: URL?, forceAnyHost: Bool, notifyIfMissing: Bool) {
        guard !finished, mode != "turnstile" else { return }
        let host = currentUrl?.host?.lowercased() ?? ""
        let store = webView.configuration.websiteDataStore.httpCookieStore
        store.getAllCookies { [weak self] cookies in
            guard let self, !self.finished else { return }
            if self.mode == "spotify" {
                guard forceAnyHost || host.contains("open.spotify.com") else { return }
                if let spDc = cookies.first(where: { $0.name == "sp_dc" && $0.domain.contains("spotify.com") })?.value, !spDc.isEmpty {
                    self.complete(ok: true, payload: spDc)
                    return
                }
            } else {
                let onYt = host.contains("music.youtube.com") || host.contains("www.youtube.com") || host.contains("m.youtube.com") || host == "youtube.com"
                guard forceAnyHost || onYt else { return }
                var merged: [String: String] = [:]
                for c in cookies where c.domain.contains("youtube.com") {
                    merged[c.name] = c.value
                }
                let hasApisid = (merged["SAPISID"]?.isEmpty == false)
                    || (merged["__Secure-1PAPISID"]?.isEmpty == false)
                    || (merged["__Secure-3PAPISID"]?.isEmpty == false)
                let hasSid = (merged["SID"]?.isEmpty == false)
                    || (merged["__Secure-1PSID"]?.isEmpty == false)
                    || (merged["__Secure-3PSID"]?.isEmpty == false)
                if hasApisid && hasSid {
                    let header = merged.map { "\($0.key)=\($0.value)" }.joined(separator: "; ")
                    self.complete(ok: true, payload: header)
                    return
                }
            }
            if notifyIfMissing {
                let alert = UIAlertController(
                    title: "Sign in not finished",
                    message: "Complete Google sign-in until YouTube Music loads, then tap Done.",
                    preferredStyle: .alert
                )
                alert.addAction(UIAlertAction(title: "OK", style: .default))
                self.present(alert, animated: true)
            }
        }
    }
}

@_cdecl("aeri_ios_open_auth")
public func aeri_ios_open_auth(_ reqId: Int64, _ modePtr: UnsafePointer<CChar>?) {
    let mode = modePtr.map { String(cString: $0) } ?? "google"
    DispatchQueue.main.async {
        guard let root = AeriIosRuntime.shared.activeWindow()?.rootViewController else {
            "No active iOS window".withCString { ptr in
                aeri_ios_on_auth_result(reqId, 0, ptr)
            }
            return
        }
        var top = root
        while let presented = top.presentedViewController {
            top = presented
        }
        let vc = WebViewAuthController(reqId: reqId, mode: mode)
        let nav = UINavigationController(rootViewController: vc)
        nav.modalPresentationStyle = .pageSheet
        top.present(nav, animated: true)
    }
}
