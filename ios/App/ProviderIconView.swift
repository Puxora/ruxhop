import SwiftUI

struct ProviderIconView: View {
    let provider: String
    var size: CGFloat = 18

    var body: some View {
        if provider == "linuxdo" {
            Image("LinuxDoIcon")
                .resizable()
                .scaledToFill()
                .frame(width: size, height: size)
                .clipShape(Circle())
                .overlay {
                    Circle()
                        .stroke(Color.primary.opacity(0.12), lineWidth: 0.75)
                }
        } else {
            Image("GitHubIcon")
                .resizable()
                .renderingMode(.template)
                .scaledToFit()
                .frame(width: size, height: size)
                .foregroundStyle(.primary)
        }
    }
}
