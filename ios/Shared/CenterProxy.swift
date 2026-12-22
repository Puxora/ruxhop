import CFNetwork
import Foundation

func centerSystemProxy(
    _ origin: UnsafePointer<CChar>?,
    _ output: UnsafeMutablePointer<CChar>?,
    _ capacity: Int
) -> Bool {
    guard let origin, let output,
          let url = URL(string: String(cString: origin)),
          let settings = CFNetworkCopySystemProxySettings()?.takeRetainedValue(),
          let routes = CFNetworkCopyProxiesForURL(url as CFURL, settings).takeRetainedValue() as? [[String: Any]],
          let route = routes.first,
          let type = route[kCFProxyTypeKey as String] as? String,
          type == kCFProxyTypeHTTP as String || type == kCFProxyTypeHTTPS as String,
          let host = route[kCFProxyHostNameKey as String] as? String,
          let port = route[kCFProxyPortNumberKey as String] as? Int, port > 0, port <= 65535
    else { return false }

    var proxy = URLComponents()
    proxy.scheme = "http"
    proxy.host = host.contains(":") && !host.hasPrefix("[") ? "[\(host)]" : host
    proxy.port = port
    guard let address = proxy.url?.absoluteString.utf8CString, address.count <= capacity else { return false }
    for (index, byte) in address.enumerated() {
        output[index] = byte
    }
    return true
}
