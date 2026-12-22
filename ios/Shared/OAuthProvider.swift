enum OAuthProvider: String, CaseIterable, Identifiable {
    case linuxdo
    case github
    case google

    var id: String { rawValue }

    var labelKey: String {
        switch self {
        case .linuxdo: return "providerLinuxdo"
        case .github: return "providerGithub"
        case .google: return "providerGoogle"
        }
    }

    var buttonKey: String {
        switch self {
        case .linuxdo: return "loginWithLinuxdo"
        case .github: return "loginWithGithub"
        case .google: return "loginWithGoogle"
        }
    }
}
