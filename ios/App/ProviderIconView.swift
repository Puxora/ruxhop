import SwiftUI

struct ProviderIconView: View {
    let provider: OAuthProvider
    var size: CGFloat = 18

    var body: some View {
        switch provider {
        case .linuxdo:
            Image("LinuxDoIcon")
                .resizable()
                .scaledToFill()
                .frame(width: size, height: size)
                .clipShape(Circle())
                .overlay {
                    Circle()
                        .stroke(Color.primary.opacity(0.12), lineWidth: 0.75)
                }
        case .google:
            Image("GoogleIcon")
                .resizable()
                .renderingMode(.original)
                .scaledToFit()
                .frame(width: size, height: size)
        case .github:
            Image("GitHubIcon")
                .resizable()
                .renderingMode(.template)
                .scaledToFit()
                .frame(width: size, height: size)
                .foregroundStyle(.primary)
        }
    }
}
